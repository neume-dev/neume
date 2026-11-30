"""Check the Max patch's LOM and OSC wiring against the Neume example."""

import json
from pathlib import Path
import re
import unittest


ROOT = Path(__file__).resolve().parents[2]
PATCH = ROOT / "integrations/ableton-osc/neume-transport.maxpat"
HOST = ROOT / "crates/neume-live/examples/ableton_osc_edge.rs"


class AbletonOscReferenceTests(unittest.TestCase):
    def setUp(self) -> None:
        patcher = json.loads(PATCH.read_text(encoding="utf-8"))["patcher"]
        self.boxes = {entry["box"]["varname"]: entry["box"] for entry in patcher["boxes"]}
        names = {box["id"]: name for name, box in self.boxes.items()}
        self.wires = {
            (
                (names[entry["patchline"]["source"][0]], entry["patchline"]["source"][1]),
                (names[entry["patchline"]["destination"][0]], entry["patchline"]["destination"][1]),
            )
            for entry in patcher["lines"]
        }
        self.assertEqual(len(self.boxes), len(patcher["boxes"]))
        self.assertEqual(len(names), len(self.boxes))
        self.assertEqual(len(self.wires), len(patcher["lines"]))

    def test_live_device_follows_transport_only_after_operator_arms_it(self) -> None:
        self.assertEqual(self.boxes["ready"]["text"], "live.thisdevice")
        self.assertEqual(self.boxes["song"]["text"], "path live_set")
        self.assertEqual(self.boxes["song-path"]["text"], "live.path")
        self.assertEqual(self.boxes["observe"]["text"], "live.observer is_playing")
        self.assertEqual(self.boxes["follow"]["maxclass"], "toggle")
        self.assertEqual(self.boxes["follow"]["parameter_enable"], 0)
        self.assertEqual(self.boxes["arm-then-read"]["text"], "t b i")
        self.assertEqual(self.boxes["gate"]["text"], "gate 1 0")
        self.assertEqual(self.boxes["route"]["text"], "sel 0 1")
        transport_boxes = {
            "ready", "song", "song-path", "observe", "follow", "arm-then-read",
            "gate", "route", "stop", "play", "udp",
        }
        self.assertEqual(
            {wire for wire in self.wires if any(end[0] in transport_boxes for end in wire)},
            {
                (("ready", 0), ("song", 0)),
                (("song", 0), ("song-path", 0)),
                (("song-path", 0), ("observe", 1)),
                (("observe", 0), ("gate", 1)),
                (("follow", 0), ("arm-then-read", 0)),
                (("arm-then-read", 1), ("gate", 0)),
                (("arm-then-read", 0), ("observe", 0)),
                (("gate", 0), ("route", 0)),
                (("route", 0), ("stop", 0)),
                (("route", 1), ("play", 0)),
                (("stop", 0), ("udp", 0)),
                (("play", 0), ("udp", 0)),
            },
        )

    def test_patch_targets_the_hosts_canonical_loopback_triggers(self) -> None:
        source = HOST.read_text(encoding="utf-8")
        port = re.search(r"const OSC_PORT: u16 = (\d+);", source)
        assert port is not None
        self.assertIn("SocketAddr::from((Ipv4Addr::LOCALHOST, OSC_PORT))", source)
        self.assertEqual(self.boxes["udp"]["text"], f"udpsend 127.0.0.1 {port[1]}")
        paths = re.search(r"const TRANSPORT_PATHS: \[&str; 2\] = \[(.+?)\];", source)
        assert paths is not None
        self.assertEqual(paths[1], '"/transport/play", "/transport/stop"')
        self.assertEqual(self.boxes["play"]["text"], "/transport/play")
        self.assertEqual(self.boxes["stop"]["text"], "/transport/stop")

    def test_clip_inspection_resolves_selection_before_requesting_read_only_metadata(self) -> None:
        self.assertEqual(self.boxes["select-then-inspect"]["text"], "t b b")
        self.assertEqual(self.boxes["clip"]["text"], "path live_set view detail_clip")
        self.assertEqual(self.boxes["clip-path"]["text"], "live.path")
        self.assertEqual(self.boxes["clip-object"]["text"], "live.object")
        self.assertEqual(self.boxes["info"]["text"], "getinfo")
        self.assertEqual(self.boxes["clip-console"]["text"], "print neume-live-clip")
        self.assertIn((("select-then-inspect", 1), ("clip", 0)), self.wires)
        self.assertIn((("select-then-inspect", 0), ("info", 0)), self.wires)
        self.assertIn((("clip-path", 0), ("clip-object", 1)), self.wires)
        self.assertIn((("info", 0), ("clip-object", 0)), self.wires)
        self.assertIn((("clip-object", 0), ("clip-console", 0)), self.wires)


if __name__ == "__main__":
    unittest.main()
