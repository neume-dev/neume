#!/usr/bin/env python3
"""Turn one checked 48 kHz shared preview into a local firmware header."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import struct

MAX_EVENTS = 128


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path, help="shared fixture JSON")
    parser.add_argument("header", type=Path, help="write prepared_score_data.h")
    parser.add_argument("--approve-fixed-pitch", action="store_true")
    args = parser.parse_args()

    manifest = json.loads(args.manifest.read_text())
    profile = manifest["profile"]
    if profile["id"] != "neume.preview.prepared-notes.v1":
        raise ValueError("unknown preview profile")
    if profile["losses"]["tuning"] != "12_edo" and not args.approve_fixed_pitch:
        parser.error("use --approve-fixed-pitch to select the documented tuning approximation")
    preview = next(item for item in manifest["previews"] if item["sample_rate"] == 48000)
    packet_path = Path(preview["packet_file"])
    if packet_path.name != preview["packet_file"]:
        raise ValueError("the NEUB file must be next to its manifest")
    packet_path = args.manifest.parent / packet_path
    if packet_path.stat().st_size > 8192:
        raise ValueError("packet stream exceeds firmware preflight bound")
    data = packet_path.read_bytes()
    if sha256(data).hexdigest() != preview["packet_sha256"]:
        raise ValueError("prepared file does not match its manifest")
    count = 0
    offset = 0
    while offset < len(data):
        records = struct.unpack_from("<H", data, offset + 20)[0]
        count += records
        offset += 48 + records * 24
        if records > 16:
            raise ValueError("a prepared packet exceeds the 16-record limit")
    if offset != len(data) or not 0 < count <= MAX_EVENTS:
        raise ValueError("prepared stream does not fit the firmware")
    tracks = profile["tracks"]
    if not 0 < len(tracks) <= 8:
        raise ValueError("prepared score exceeds configured track count")
    frames = preview["end_frame_exclusive"]
    if type(frames) is not int or not 0 < frames <= 48000 * 10:
        raise ValueError("expected an excerpt no longer than ten seconds")

    rows = ["    " + ", ".join(str(value) for value in data[i:i + 16]) for i in range(0, len(data), 16)]
    header = (
        "// Generated from the checked Neume preview.\n"
        "#pragma once\n#include <stdint.h>\n"
        f"constexpr uint16_t score_handles = {len(tracks)};\n"
        f"constexpr uint64_t score_end = {frames};\n"
        "constexpr uint8_t score_packets[] = {\n" + ",\n".join(rows) + "\n};\n"
    )
    args.header.write_text(header)
    print(f"{count} events in {frames} frames, SHA-256 {sha256(data).hexdigest()}")


if __name__ == "__main__":
    main()
