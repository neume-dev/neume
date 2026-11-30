"""Check that browser parity fails closed on inventory drift."""

from copy import deepcopy
from datetime import date
import json
from pathlib import Path
import runpy
import tomllib
import unittest


CHECKER = runpy.run_path(str(Path(__file__).resolve().parents[1] / "check-browser-parity.py"))


class BrowserParityTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.manifest = tomllib.loads(CHECKER["MANIFEST"].read_text(encoding="utf-8"))
        cls.actual, cls.alias_count = CHECKER["inventory"]()

    def test_assigns_every_owner_inventory(self):
        CHECKER["validate"](self.manifest, self.actual)
        self.assertGreater(self.alias_count, 0)

    def test_new_native_entries_require_classification(self):
        for kind in self.actual:
            with self.subTest(kind=kind):
                observed = dict(self.actual)
                observed[kind] = observed[kind] | {"new-capability"}
                with self.assertRaisesRegex(ValueError, rf"{kind}: unclassified .*new-capability"):
                    CHECKER["validate"](self.manifest, observed)

    def test_removed_native_entries_leave_obsolete_assignments(self):
        observed = dict(self.actual)
        removed = min(observed["commands"])
        observed["commands"] = observed["commands"] - {removed}
        with self.assertRaisesRegex(ValueError, rf"commands: .*obsolete .*{removed}"):
            CHECKER["validate"](self.manifest, observed)

    def test_repeated_assignments_fail(self):
        manifest = deepcopy(self.manifest)
        route = next(group for group in manifest["workflows"].values() if "commands" in group)
        route["commands"].append(route["commands"][0])
        with self.assertRaisesRegex(ValueError, "repeated commands"):
            CHECKER["validate"](manifest, self.actual)


class StrudelParityTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.manifest = tomllib.loads(CHECKER["STRUDEL_MANIFEST"].read_text(encoding="utf-8"))
        cls.baseline = json.loads(CHECKER["STRUDEL_BASELINE"].read_text(encoding="utf-8"))

    def test_all_reviewed_public_pages_and_anchors_are_classified(self):
        CHECKER["validate_strudel"](self.manifest, self.baseline)

    def test_an_advanced_baseline_requires_assignments(self):
        baseline = deepcopy(self.baseline)
        baseline["pages"]["/learn/another-capability/"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "source pages without assignments"):
            CHECKER["validate_strudel"](self.manifest, baseline)

        baseline = deepcopy(self.baseline)
        baseline["reference"].append("Pattern#newCapability")
        with self.assertRaisesRegex(ValueError, "unclassified .*Pattern#newCapability"):
            CHECKER["validate_strudel"](self.manifest, baseline)

    def test_changed_pages_require_a_reviewed_fingerprint(self):
        baseline = deepcopy(self.baseline)
        baseline["pages"]["/learn/mini-notation/"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "differs from the reviewed manifest fingerprint"):
            CHECKER["validate_strudel"](self.manifest, baseline)

    def test_revision_must_match_the_reviewed_source(self):
        manifest = deepcopy(self.manifest)
        manifest["upstream_revision"] = "0" * 40
        with self.assertRaisesRegex(ValueError, "full reviewed upstream revision"):
            CHECKER["validate_strudel"](manifest, self.baseline)

    def test_duplicate_reference_assignment_fails(self):
        manifest = deepcopy(self.manifest)
        row = next(row for row in manifest["capabilities"].values() if "reference" in row)
        row["reference"].append(row["reference"][0])
        with self.assertRaisesRegex(ValueError, "repeated Strudel reference anchor"):
            CHECKER["validate_strudel"](manifest, self.baseline)

    def test_browser_acceptance_requires_a_future_evidence_schema(self):
        manifest = deepcopy(self.manifest)
        row = next(row for row in manifest["capabilities"].values() if "native_marker" in row)
        row["native_marker"] = "missing_native_witness"
        with self.assertRaisesRegex(ValueError, "native owner does not contain evidence marker"):
            CHECKER["validate_strudel"](manifest, self.baseline)
        row["evidence_status"] = "tested"
        with self.assertRaisesRegex(ValueError, "unsupported evidence status"):
            CHECKER["validate_strudel"](manifest, self.baseline)

    def test_capture_pins_navigation_and_reference_article_only(self):
        pages = {
            "/reference/": b"""<aside title="Site Navigation">
                <a href="/new-section/new-capability/">new</a>
                <a href="https://example.com/">external</a></aside>
                <h2 id="menu">menu</h2><article id="article">
                <h2 id="Pattern#foo">foo</h2>
                <a href="/article-only/">article link</a></article>""",
            "/": b"home",
            "/new-section/new-capability/": b"public documentation",
        }
        baseline = CHECKER["capture_strudel"]("a" * 40, date(2026, 11, 29), pages.__getitem__)
        self.assertEqual(set(baseline["pages"]), set(pages))
        self.assertEqual(baseline["reference"], ["Pattern#foo"])
        self.assertEqual(baseline["reviewed_on"], "2026-11-29")


if __name__ == "__main__":
    unittest.main()
