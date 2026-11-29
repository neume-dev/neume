#!/usr/bin/env python3
"""Check one UNO R4 Minima from a locally selected serial port."""

import argparse
import binascii
import secrets
import struct
import time

HELLO, HEARTBEAT, ARM, LED, STOP = range(1, 6)
ACK = 128
FORMAT = struct.Struct("<BBBQHBB")
PACKET_SIZE = FORMAT.size + 4


def encode(kind, session, sequence, value):
    payload = FORMAT.pack(0x4E, 1, kind, session, sequence, value, 1)
    raw = payload + binascii.crc_hqx(payload, 0xFFFF).to_bytes(2, "little")
    parts = raw.split(b"\0")
    return b"".join(bytes([len(part) + 1]) + part for part in parts) + b"\0"


def exchange(port, kind, session, sequence, value=0):
    request = encode(kind, session, sequence, value)
    expected = encode(ACK, session, sequence, kind)
    for _ in range(2):
        port.write(request)
        if port.read_until(b"\0", PACKET_SIZE) == expected:
            return
    raise TimeoutError(f"no matching acknowledgement for command {kind}, sequence {sequence}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("port", help="serial port from arduino-cli board list")
    args = parser.parse_args()

    import serial

    session = secrets.randbelow((1 << 64) - 1) + 1
    with serial.Serial(args.port, 115200, timeout=0.06, write_timeout=0.06) as port:
        time.sleep(0.3)
        port.reset_input_buffer()
        port.write(b"\0")
        exchange(port, HELLO, session, 0)
        exchange(port, ARM, session, 1)
        exchange(port, LED, session, 2, 1)
        for sequence in range(3, 13):
            time.sleep(0.06)
            exchange(port, HEARTBEAT, session, sequence)
        exchange(port, STOP, session, 13)
    print("The Minima acknowledged arm, LED on, ten heartbeats, and stop.")


if __name__ == "__main__":
    main()
