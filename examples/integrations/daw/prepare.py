#!/usr/bin/env python3
"""Prepare a DAW handoff from the two unchanged Neume integration scores."""

import argparse
from hashlib import sha256
import json
from xml.etree import ElementTree as ET
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo
from pathlib import Path
import shutil
import struct
import subprocess
import wave

ROOT = Path(__file__).resolve().parents[3]
SCORES = {
    "cycle-flower": (ROOT / "examples/book/cyclic-interlocking/cycle-flower.neu", 0, 1),
    "yaman-in-teental": (ROOT / "examples/book/hindustani/04-yaman-in-teental.neu", 1, 4),
}
SECONDS = 3
SAMPLE_RATE = 48000


def run(neume, *arguments):
    return subprocess.run(
        [neume, *arguments], check=True, stdout=subprocess.PIPE, text=True
    ).stdout


def midi_layout(path):
    with path.open("rb") as file:
        marker, length, kind, tracks, division = struct.unpack(">4sIHHH", file.read(14))
        if marker != b"MThd" or length != 6 or division & 0x8000 or division == 0:
            raise ValueError(f"{path.name} does not contain a metrical MIDI header")
        for _ in range(tracks):
            marker, length = struct.unpack(">4sI", file.read(8))
            track = file.read(length)
            if marker != b"MTrk" or len(track) != length or not track.endswith(b"\xff\x2f\0"):
                raise ValueError(f"{path.name} has an invalid track chunk")
        if file.read(1):
            raise ValueError(f"{path.name} has data after the last track")
    return {"type": kind, "tracks": tracks, "ppq": division}


def audio_layout(path):
    with wave.open(str(path), "rb") as file:
        frames = file.getnframes()
        if (file.getframerate(), file.getnchannels(), file.getsampwidth(), frames) != (
            SAMPLE_RATE, 2, 2, SECONDS * SAMPLE_RATE
        ):
            raise ValueError(f"{path.name} does not match the 48 kHz stereo excerpt")
        if len(file.readframes(frames)) != frames * 4:
            raise ValueError(f"{path.name} has truncated samples")


def add_dawproject(dest, reaper, stems, version):
    # The reference RPP writer supplies the same initial tempo and meter
    # already chosen by Neume's public export path.
    _, bpm, numerator, denominator = next(
        line.split() for line in reaper.splitlines() if line.startswith("  TEMPO ")
    )
    project = ET.Element("Project", version="1.0")
    ET.SubElement(project, "Application", name="Neume", version=version)
    transport = ET.SubElement(project, "Transport")
    ET.SubElement(transport, "Tempo", unit="bpm", value=bpm)
    ET.SubElement(transport, "TimeSignature", numerator=numerator, denominator=denominator)
    structure = ET.SubElement(project, "Structure")
    master = ET.SubElement(structure, "Track", id="master-track", name="Master", contentType="audio")
    ET.SubElement(master, "Channel", id="master", role="master", audioChannels="2")
    arrangement = ET.SubElement(project, "Arrangement")
    timeline = ET.SubElement(arrangement, "Lanes", timeUnit="seconds")

    files = {}
    for index, stem in enumerate(stems["stems"]):
        track_id = f"stem-track-{index}"
        name = stem["source"]["name"]
        track = ET.SubElement(structure, "Track", id=track_id, name=name, contentType="audio")
        ET.SubElement(track, "Channel", id=f"stem-{index}", audioChannels="2",
                      role="regular", destination="master")
        lane = ET.SubElement(timeline, "Lanes", track=track_id)
        clips = ET.SubElement(lane, "Clips")
        duration = str(stem["frame_count"] / SAMPLE_RATE)
        clip = ET.SubElement(clips, "Clip", time="0", duration=duration, playStart="0",
                             contentTimeUnit="seconds", name=name)
        audio = ET.SubElement(clip, "Audio", channels="2", sampleRate=str(SAMPLE_RATE), duration=duration)
        file = stem["relative_path"]
        embedded = f"audio/{file}"
        ET.SubElement(audio, "File", path=embedded)
        files[embedded] = (dest / "stems" / file).read_bytes()

    metadata = ET.Element("MetaData")
    ET.SubElement(metadata, "Title").text = dest.name
    files["project.xml"] = ET.tostring(project, encoding="utf-8", xml_declaration=True)
    files["metadata.xml"] = ET.tostring(metadata, encoding="utf-8", xml_declaration=True)
    project_path = dest / "stems.dawproject"
    with ZipFile(project_path, "x") as archive:
        for filename, payload in sorted(files.items()):
            archive.writestr(ZipInfo(filename), payload, compress_type=ZIP_DEFLATED)
    with ZipFile(project_path) as archive:
        if archive.namelist() != sorted(files) or any(
            archive.read(filename) != payload for filename, payload in files.items()
        ):
            raise ValueError("DAWproject ZIP does not preserve its referenced files")
    return {
        "initial_bpm": float(bpm),
        "initial_meter": [int(numerator), int(denominator)],
        "stereo_tracks": len(stems["stems"]),
        "profile": "aligned_audio_contributions",
        "retained_in_source": ["musical_structure", "notes", "tuning", "device_graph", "editable_automation"],
        "editable_note_carriers": ["score.mid", "score.mpe.mid", "score.rpp"],
    }

def prepare(neume, name, source, midi_type, midi_tracks, output, version):
    dest = output / name
    dest.mkdir()
    shutil.copyfile(source, dest / "source.neu")
    exported = {}
    for kind, artifact in (("midi", "score.mid"), ("mpe", "score.mpe.mid"), ("rpp", "score.rpp")):
        reported = run(neume, "export", "--input", source, "--format", kind, "--output", dest / artifact)
        if reported.strip():
            exported[kind] = json.loads(reported)
    midi = midi_layout(dest / "score.mid")
    mpe = midi_layout(dest / "score.mpe.mid")
    if (midi["type"], midi["tracks"]) != (midi_type, midi_tracks) or (
        mpe["type"], mpe["tracks"], mpe["ppq"]
    ) != (0, 1, midi["ppq"]):
        raise ValueError(f"{name} has an unexpected MIDI or MPE layout")
    reaper = (dest / "score.rpp").read_text()
    voices = exported["rpp"]["voices"]["exported"]
    if reaper.count("\n  <TRACK\n") != len(voices) or reaper.count("\n      POSITION 0\n") != len(voices):
        raise ValueError(f"{name} RPP does not contain one zero-origin item per voice")
    run(neume, "play", source, "--output", dest / "master.wav", "--stems", dest / "stems",
        "--seconds", str(SECONDS))
    audio_layout(dest / "master.wav")
    stems_path = dest / "stems" / "stems.neume-stems.json"
    stems = json.loads(stems_path.read_text())
    if (stems["start_frame"], stems["total_frames"], stems["channels"], stems["sample_rate_hz"]) != (
        0, SECONDS * SAMPLE_RATE, 2, SAMPLE_RATE
    ) or not stems["stems"]:
        raise ValueError(f"{name} stems do not identify the master window")
    for stem in stems["stems"]:
        stem_file = Path(stem["relative_path"])
        if stem_file.name != stem["relative_path"] or stem[
            "recombination"
        ]["kind"] != "contribution" or (stem["start_frame"], stem["frame_count"]) != (
            0, SECONDS * SAMPLE_RATE
        ):
            raise ValueError(f"{name} has an invalid aligned contribution")
        audio_layout(stems_path.parent / stem_file)
    return {
        "source": source.relative_to(ROOT).as_posix(),
        "midi": midi,
        "mpe": mpe,
        "export_reports": exported,
        "dawproject": add_dawproject(dest, reaper, stems, version),
        "sha256": {
            (path.relative_to(output)).as_posix(): sha256(path.read_bytes()).hexdigest()
            for path in sorted(dest.rglob("*")) if path.is_file()
        },
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new directory for the handoff")
    parser.add_argument("--neume", default="neume", help="path to the Neume CLI")
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir()
    banner = run(args.neume, "--version").strip()
    version = banner.rsplit(maxsplit=1)[-1]
    receipt = {
        "schema_version": 1,
        "neume": banner,
        "preview": {"start_frame": 0, "frame_count": SECONDS * SAMPLE_RATE, "sample_rate_hz": SAMPLE_RATE},
        "scores": {
            name: prepare(args.neume, name, source, midi_type, midi_tracks, output, version)
            for name, (source, midi_type, midi_tracks) in SCORES.items()
        },
    }
    (output / "handoff.json").write_text(
        json.dumps(receipt, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    print(output / "handoff.json")


if __name__ == "__main__":
    main()
