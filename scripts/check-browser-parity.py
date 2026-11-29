#!/usr/bin/env python3
"""Check browser work assignments against native and Strudel inventories."""

from argparse import ArgumentParser
from datetime import date
from hashlib import sha256
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import runpy
import sys
import tomllib
from urllib.request import urlopen


ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "docs/architecture/browser-parity.toml"
STRUDEL_BASELINE = ROOT / "docs/architecture/strudel-public-baseline.json"
STRUDEL_MANIFEST = ROOT / "docs/architecture/strudel-parity.toml"
STRUDEL_SITE = "https://strudel.cc"
STRUDEL_UPSTREAM = "https://codeberg.org/uzu/strudel"
STRUDEL_DOC_PATH = re.compile(r"/(?:[a-z0-9-]+/)*")
CATEGORIES = {
    "exact-browser",
    "equivalent-browser",
    "companion",
    "inherently-native",
    "outside-workflow",
}
STRUDEL_CLAIM_TIERS = {
    "exact-musical": {"browser-audio"},
    "equivalent-workflow": {"browser-editor", "browser-audio", "browser-permission"},
    "companion-or-bridge": {"companion"},
    "implementation-detail": {"outside-runtime"},
}
LABELS = {
    "concepts": "concepts",
    "commands": "commands",
    "keys": "key actions",
    "widgets": "widgets",
    "focus": "focus targets",
    "synth_engines": "synth engines",
}


def inventory():
    doc_checks = runpy.run_path(str(ROOT / "scripts/check-doc-coverage.py"))
    command_variants = doc_checks["command_variants"]
    commands = doc_checks["tui_command_registrations"]()
    tui = ROOT / "crates/neume-tui/src"
    keymap = (tui / "keymap.rs").read_text(encoding="utf-8")
    keymap = keymap.split("pub const KEYMAP:", 1)[1].split("= &[", 1)[1].split("];", 1)[0]
    widgets = (tui / "widgets/mod.rs").read_text(encoding="utf-8")
    app = (tui / "app.rs").read_text(encoding="utf-8")
    synth = (ROOT / "crates/neume-synth/src/patch.rs").read_text(encoding="utf-8")
    graph = tomllib.loads((ROOT / "book/feature-graph.toml").read_text(encoding="utf-8"))
    return {
        "concepts": set(graph["concepts"]),
        "commands": set(commands),
        "keys": set(re.findall(r"^\s*([A-Z][A-Z0-9_]*),", keymap, re.MULTILINE)),
        "widgets": set(re.findall(r"^pub mod ([a-z_]+);", widgets, re.MULTILINE)),
        "focus": command_variants(app, "Focus"),
        "synth_engines": command_variants(synth, "VoiceKindTag"),
    }, sum(map(len, commands.values()))


def validate(manifest, actual):
    if manifest["version"] != 1:
        raise ValueError("unknown browser parity inventory version")

    assigned = {kind: set() for kind in actual}
    for name, route in manifest["workflows"].items():
        if route["parity"] not in CATEGORIES or not route["workflow"].strip():
            raise ValueError(f"{name}: expected a parity category and workflow")
        owner = Path(route["owner"])
        if owner.is_absolute() or ".." in owner.parts or not (ROOT / owner).is_file():
            raise ValueError(f"{name}: missing source owner {owner}")
        if not route["work"] or any(not re.fullmatch(r"WEB-[0-9]{3}", item) for item in route["work"]):
            raise ValueError(f"{name}: missing browser work references")
        for kind in route.keys() - {"parity", "workflow", "owner", "work"}:
            entries = route[kind]
            duplicate = assigned[kind] & set(entries)
            if duplicate or len(entries) != len(set(entries)):
                raise ValueError(f"{name}: repeated {kind}: {sorted(duplicate or set(entries))}")
            assigned[kind].update(entries)

    for kind, values in actual.items():
        if not values or assigned[kind] != values:
            missing = sorted(values - assigned[kind])
            obsolete = sorted(assigned[kind] - values)
            raise ValueError(f"{kind}: unclassified {missing}, obsolete {obsolete}")


def baseline_fingerprint(baseline):
    canonical = json.dumps(baseline, sort_keys=True, separators=(",", ":"))
    return sha256(canonical.encode("utf-8")).hexdigest()


def validate_strudel(manifest, baseline):
    if manifest["version"] != 1 or baseline["version"] != 1:
        raise ValueError("unknown Strudel inventory version")
    if baseline["site"] != STRUDEL_SITE or baseline["upstream"] != STRUDEL_UPSTREAM:
        raise ValueError("Strudel baseline must use the official site and repository")
    if date.fromisoformat(baseline["reviewed_on"]).isoformat() != baseline["reviewed_on"]:
        raise ValueError("Strudel baseline review date must use YYYY-MM-DD")
    revision = baseline["upstream_revision"]
    if not re.fullmatch(r"[0-9a-f]{40}", revision) or manifest["upstream_revision"] != revision:
        raise ValueError("Strudel manifest must match the full reviewed upstream revision")

    pages = baseline["pages"]
    if not {"/", "/reference/"} <= pages.keys():
        raise ValueError("Strudel baseline must include the REPL and reference")
    for page, digest in pages.items():
        if not STRUDEL_DOC_PATH.fullmatch(page) or not re.fullmatch(r"[0-9a-f]{64}", digest):
            raise ValueError(f"{page}: expected a public path and rendered page SHA-256")
    reference = set(baseline["reference"])
    if not reference or len(reference) != len(baseline["reference"]) or "" in reference:
        raise ValueError("Strudel baseline must list each reference anchor once")

    reviewed_pages = set()
    assigned = set()
    for name, row in manifest["capabilities"].items():
        if row["tier"] not in STRUDEL_CLAIM_TIERS.get(row["claim"], ()):
            raise ValueError(f"{name}: invalid claim or capability tier")
        if not row["route"].strip() or not row["expected_evidence"].strip():
            raise ValueError(f"{name}: missing user route or expected evidence")
        if not row["work"] or any(not re.fullmatch(r"WEB-[0-9]{3}", item) for item in row["work"]):
            raise ValueError(f"{name}: missing browser work references")

        owner = Path(row["owner"])
        if owner.is_absolute() or ".." in owner.parts or not (ROOT / owner).is_file():
            raise ValueError(f"{name}: missing Neume owner file {owner}")
        evidence = row["evidence_status"]
        marker = row.get("native_marker", "")
        if evidence == "native-reference":
            if not marker or marker not in (ROOT / owner).read_text(encoding="utf-8"):
                raise ValueError(f"{name}: native owner does not contain evidence marker {marker!r}")
        elif evidence != "open" or marker:
            raise ValueError(f"{name}: unsupported evidence status or unexpected marker")

        sources = set(row["sources"])
        if not sources or sources - pages.keys() or len(sources) != len(row["sources"]):
            raise ValueError(f"{name}: missing, unknown, or repeated Strudel source page")
        reviewed_pages.update(sources)
        entries = row.get("reference", [])
        anchors = set(entries)
        if anchors and "/reference/" not in sources:
            raise ValueError(f"{name}: reference anchors require the reference source page")
        if assigned & anchors or len(anchors) != len(entries):
            raise ValueError(f"{name}: repeated Strudel reference anchor assignment")
        assigned.update(anchors)

    if reviewed_pages != pages.keys():
        raise ValueError(f"Strudel source pages without assignments: {sorted(pages.keys() - reviewed_pages)}")
    if assigned != reference:
        raise ValueError(
            f"Strudel reference anchors: unclassified {sorted(reference - assigned)}, "
            f"obsolete {sorted(assigned - reference)}"
        )
    if manifest["baseline_sha256"] != baseline_fingerprint(baseline):
        raise ValueError("Strudel baseline content differs from the reviewed manifest fingerprint")


class StrudelReference(HTMLParser):
    def __init__(self):
        super().__init__()
        self.pages = set()
        self.anchors = []
        self.in_article = False
        self.in_navigation = False

    def handle_starttag(self, tag, attrs):
        attributes = dict(attrs)
        identity = attributes.get("id")
        href = attributes.get("href") or ""
        if tag == "article" and identity == "article":
            self.in_article = True
        if tag == "aside" and attributes.get("title") == "Site Navigation":
            self.in_navigation = True
        if self.in_article and tag == "h2" and identity:
            self.anchors.append(identity)
        if self.in_navigation and tag == "a" and STRUDEL_DOC_PATH.fullmatch(href):
            self.pages.add(href)

    def handle_endtag(self, tag):
        if tag == "article":
            self.in_article = False
        if tag == "aside":
            self.in_navigation = False


def capture_strudel(revision, reviewed_on, fetch):
    if not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise ValueError("capture requires a full Strudel upstream commit")
    reference = fetch("/reference/")
    parser = StrudelReference()
    parser.feed(reference.decode("utf-8"))
    if not parser.anchors or len(set(parser.anchors)) != len(parser.anchors) or not parser.pages:
        raise ValueError("Strudel reference or documentation navigation could not be inventoried")
    pages = {"/reference/": sha256(reference).hexdigest()}
    for page in sorted((parser.pages | {"/"}) - pages.keys()):
        pages[page] = sha256(fetch(page)).hexdigest()
    return {
        "version": 1,
        "reviewed_on": reviewed_on.isoformat(),
        "site": STRUDEL_SITE,
        "upstream_revision": revision,
        "upstream": STRUDEL_UPSTREAM,
        "pages": dict(sorted(pages.items())),
        "reference": sorted(parser.anchors),
    }


def fetch_strudel_page(page):
    with urlopen(STRUDEL_SITE + page, timeout=20) as response:
        return response.read()


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument(
        "--capture-strudel-baseline", metavar="UPSTREAM_COMMIT",
        help="Fetch public documentation and print a new review inventory to stdout",
    )
    options = parser.parse_args()
    try:
        if options.capture_strudel_baseline:
            baseline = capture_strudel(options.capture_strudel_baseline, date.today(), fetch_strudel_page)
            print(json.dumps(baseline, ensure_ascii=False, indent=2))
            print(f"Strudel baseline SHA-256 {baseline_fingerprint(baseline)}", file=sys.stderr)
            return 0
        manifest = tomllib.loads(MANIFEST.read_text(encoding="utf-8"))
        actual, alias_count = inventory()
        validate(manifest, actual)
        baseline = json.loads(STRUDEL_BASELINE.read_text(encoding="utf-8"))
        strudel = tomllib.loads(STRUDEL_MANIFEST.read_text(encoding="utf-8"))
        validate_strudel(strudel, baseline)
    except (ValueError, OSError, KeyError, IndexError, TypeError) as error:
        print(f"Browser parity inventory: {error}", file=sys.stderr)
        return 1
    counts = ", ".join(f"{len(values)} {LABELS[kind]}" for kind, values in actual.items())
    print(f"Browser parity inventory: {counts}, and {alias_count} command aliases")
    print(
        f"Strudel parity inventory: {len(baseline['pages'])} public pages, "
        f"{len(baseline['reference'])} reference anchors, and {len(strudel['capabilities'])} capability groups"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
