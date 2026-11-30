#!/usr/bin/env python3
"""Exercise the checked Neume score against the real SuperCollider 3.14.1 server."""

import argparse
import contextlib
import os
import re
import shutil
import socket
import subprocess
import tempfile
import time
from pathlib import Path


HOST = "127.0.0.1"
LANGUAGE = (HOST, 9012)
SERVER = (HOST, 57111)
GRAPH = r"Neume SuperCollider graph installed on UDP 57111"
LOST = r"Neume SuperCollider edge lost scsynth UDP 57111"
MEASURE = r"MEASURE bass=(\d+) bell=(\d+) air=(\d+) level=([-+0-9.eE]+)"


def osc_string(value):
    data = value.encode("ascii") + b"\0"
    return data + b"\0" * (-len(data) % 4)


def send(client, target, path, argument=None):
    message = osc_string(path) + osc_string("," if argument is None else ",s")
    if argument is not None:
        message += osc_string(argument)
    client.sendto(message, target)


def wait_log(path, pattern, start=0, timeout=15):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        contents = path.read_text(encoding="utf-8", errors="replace")
        if any(marker in contents for marker in ("ERROR:", "EXCEPTION:", "\nError:")) or contents.startswith("Error:"):
            raise RuntimeError(f"error from child process in {path}")
        if match := re.search(pattern, contents[start:], flags=re.MULTILINE):
            return match
        time.sleep(0.05)
    raise RuntimeError(f"timed out waiting for {pattern!r} in {path}")


@contextlib.contextmanager
def logged_child(command, path, **kwargs):
    with path.open("w", encoding="utf-8") as output:
        with subprocess.Popen(command, stdout=output, stderr=subprocess.STDOUT, **kwargs) as child:
            try:
                yield child
            finally:
                if child.poll() is None:
                    child.terminate()
                    try:
                        child.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        child.kill()


def runtime_status(runtime, path):
    offset = len(path.read_text(encoding="utf-8", errors="replace"))
    runtime.stdin.write("status\n")
    runtime.stdin.flush()
    line = wait_log(path, r"^STATUS ([^\n]+)\n", start=offset, timeout=3).group(1)
    return dict(field.split("=", 1) for field in line.split())


def wait_status(runtime, path, predicate):
    deadline = time.monotonic() + 4
    while time.monotonic() < deadline:
        current = runtime_status(runtime, path)
        if predicate(current):
            return current
        time.sleep(0.08)
    raise RuntimeError(f"unexpected Neume runtime state {current}, see {path}")


def wait_server(client):
    deadline = time.monotonic() + 12
    while time.monotonic() < deadline:
        send(client, SERVER, "/status")
        try:
            response, origin = client.recvfrom(4096)
        except TimeoutError:
            continue
        if origin == SERVER and response.startswith(osc_string("/status.reply")):
            return
    raise RuntimeError("scsynth did not respond to /status")


def stop_adapter(client, mode, language, log):
    if language.poll() is None and "Neume SuperCollider edge stopped" not in log.read_text():
        send(client, LANGUAGE, "/neume/smoke", "shutdown")
        if mode == "start":
            send(client, SERVER, "/quit")


def run(args, logs):
    for address, family in ((SERVER, socket.SOCK_DGRAM), (LANGUAGE, socket.SOCK_DGRAM),
                            ((HOST, 9000), socket.SOCK_DGRAM), ((HOST, 5679), socket.SOCK_STREAM)):
        with socket.socket(socket.AF_INET, family) as probe:
            probe.bind(address)

    fixture = Path(__file__).resolve().with_name("smoke.scd")
    environment = dict(os.environ, NEUME_SC_OUTPUT_DEVICE=args.device)
    language_command = [args.sclang, "-D"]
    if args.sclang_config:
        language_command += ["-l", args.sclang_config]
    language_command += [fixture, args.mode]
    server_command = [args.scsynth, "-u", str(SERVER[1]), "-B", HOST, "-i", "0",
                      "-o", "2", "-z", "64", "-l", "1", "-R", "0", "-H", args.device]
    if args.plugins:
        server_command += ["-U", args.plugins]

    language_log = logs / "sclang.log"
    runtime_log = logs / "neume.log"
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as client, contextlib.ExitStack() as processes:
        client.settimeout(0.3)
        if args.mode == "attach":
            server = processes.enter_context(logged_child(server_command, logs / "scsynth-first.log"))
            wait_server(client)
        language = processes.enter_context(logged_child(language_command, language_log, env=environment))
        processes.callback(stop_adapter, client, args.mode, language, language_log)
        wait_log(language_log, GRAPH)
        runtime = processes.enter_context(logged_child(
            [args.neume, args.profile], runtime_log, stdin=subprocess.PIPE, text=True,
        ))
        wait_log(runtime_log, r"^Neume OSC input:", timeout=12)
        send(client, LANGUAGE, "/neume/smoke", "stop")
        wait_status(runtime, runtime_log, lambda state: state["playing"] == "false"
                    and int(state["osc_writes"]) == 1)
        send(client, LANGUAGE, "/neume/smoke", "controls")
        wait_status(runtime, runtime_log, lambda state: float(state["bpm"]) == 114
                    and float(state["pan"]) == -0.35
                    and int(state["osc_writes"]) == 4)

        def measure(writes):
            offset = len(language_log.read_text(encoding="utf-8", errors="replace"))
            send(client, LANGUAGE, "/neume/smoke", "measure")
            state = wait_status(runtime, runtime_log, lambda state: state["playing"] == "true"
                                and int(state["osc_writes"]) == writes and float(state["peak"]) > 0.001)
            result = wait_log(language_log, MEASURE, start=offset, timeout=8)
            if min(map(int, result.groups()[:3])) < 1 or not float(result[4]) > 0.001:
                raise RuntimeError(f"missing routed gates or SC audio in {result.group(0)}")
            print(f"{args.mode} {result.group(0)} neume_peak={state['peak']}", flush=True)
            send(client, LANGUAGE, "/neume/smoke", "stop")
            wait_status(runtime, runtime_log, lambda state: state["playing"] == "false"
                        and int(state["osc_writes"]) == writes + 1)

        measure(5)
        offset = len(language_log.read_text(encoding="utf-8", errors="replace"))
        send(client, SERVER, "/quit")
        wait_log(language_log, LOST, start=offset)
        if args.mode == "attach":
            server.wait(timeout=5)
            server = processes.enter_context(logged_child(server_command, logs / "scsynth-restart.log"))
            wait_server(client)
            send(client, LANGUAGE, "/neume/smoke", "reconnect")
        wait_log(language_log, GRAPH, start=offset)
        measure(7)

        send(client, LANGUAGE, "/neume/smoke", "shutdown")
        wait_log(language_log, "Neume SuperCollider edge stopped")
        if args.mode == "attach":
            wait_server(client)
            if server.poll() is not None:
                raise RuntimeError("the attach adapter shut down the external server")
        runtime.stdin.write("\n")
        runtime.stdin.flush()
        if runtime.wait(timeout=5) != 0 or language.poll() is not None:
            raise RuntimeError("unexpected child process exit")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["start", "attach"])
    parser.add_argument("--neume", type=Path, required=True, help="built supercollider_edge example")
    parser.add_argument("--profile", type=Path, required=True, help="strict Neume audio profile")
    parser.add_argument("--device", required=True, help="SuperCollider output device, preferably silent loopback")
    parser.add_argument("--sclang", default=shutil.which("sclang") or "sclang")
    parser.add_argument("--scsynth", default=shutil.which("scsynth") or "scsynth")
    parser.add_argument("--sclang-config", type=Path)
    parser.add_argument("--plugins", type=Path, help="official plug-in directory for an unpacked scsynth")
    args = parser.parse_args()
    for binary in (args.sclang, args.scsynth):
        version = subprocess.check_output([binary, "-v"], text=True, stderr=subprocess.STDOUT, timeout=8)
        if not re.search(r"\b3\.14\.1\b", version):
            parser.error(f"expected SuperCollider 3.14.1 from {binary}, got {version.strip()}")
    logs = Path(tempfile.mkdtemp(prefix=f"neume-supercollider-{args.mode}-"))
    print(f"Local child-process logs are in {logs}", flush=True)
    run(args, logs)
    print(f"PASS supercollider mode={args.mode} voices=3 osc_writes=8 loss_reported=true recovered=true")


if __name__ == "__main__":
    main()
