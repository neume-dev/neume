#!/usr/bin/env python3
"""Install curated release-rehearsal assets and record their provenance."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import shutil


REPOSITORY_ROOT = Path(__file__).resolve().parent.parent
ASSETS = (
    ("release/rehearsal/README.md", "README.md", "rehearsal instructions"),
    (
        "release/rehearsal/project.neume-spec.toml",
        "project.neume-spec.toml",
        "exact project activation fixture",
    ),
    (
        "release/rehearsal/open-engine.neu",
        "open-engine.neu",
        "semantic open-engine score",
    ),
    (
        "release/rehearsal/acceptance.json",
        "acceptance.json",
        "blocked acceptance record",
    ),
    (
        "examples/golden/synth_simple.neu",
        "first-sound.neu",
        "built-in synthesis and render fixture",
    ),
    (
        "examples/audio/studio.example.toml",
        "audio/studio.example.toml",
        "audio profile fixture",
    ),
    (
        "crates/neume-ext/tests/fixtures/generator.wat",
        "extensions/generator.wat",
        "sandboxed WebAssembly component fixture",
    ),
    (
        "crates/neume-ext/tests/fixtures/generator-manifest.toml",
        "extensions/generator-manifest.toml",
        "WebAssembly component manifest",
    ),
    (
        "examples/integrations/pure-data/neume-vanilla.pd",
        "open-engine/pure-data/neume-vanilla.pd",
        "Pure Data vanilla reference patch",
    ),
    (
        "examples/integrations/pure-data/score.neu",
        "open-engine/pure-data/score.neu",
        "Pure Data integration score",
    ),
    (
        "examples/integrations/pure-data/mapping.json",
        "open-engine/pure-data/mapping.json",
        "Pure Data integration contract",
    ),
    (
        "scripts/rehearse-release.py",
        "rehearse-release.py",
        "installed-artifact rehearsal driver",
    ),
)


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def package(output: Path) -> None:
    output.mkdir(parents=True, exist_ok=True)
    records = []
    for repository_path, installed_path, purpose in ASSETS:
        source = REPOSITORY_ROOT / repository_path
        destination = output / installed_path
        if not source.is_file():
            raise FileNotFoundError(f"release rehearsal source is missing: {source}")
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, destination)
        records.append(
            {
                "repository_source": repository_path,
                "installed_path": installed_path,
                "license": "MIT",
                "sha256": sha256(destination),
                "purpose": purpose,
            }
        )
    document = {"schema_version": 1, "assets": records}
    (output / "provenance.json").write_text(
        json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    arguments = parser.parse_args()
    package(arguments.output.resolve())


if __name__ == "__main__":
    main()
