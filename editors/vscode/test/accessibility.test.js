"use strict";

const assert = require("node:assert/strict");
const test = require("node:test");
const { statusPresentation } = require("../src/accessibility");

test("every language server state has text independent of its icon", () => {
  for (const state of ["starting", "running", "stopped", "failed"]) {
    const status = statusPresentation(state, "test detail");
    assert.match(status.text, /Neume: (Starting|Ready|Stopped|Failed)/);
    assert.match(status.tooltip, /Neume language server/);
    assert.equal(status.accessibilityInformation.role, "button");
    assert.match(status.accessibilityInformation.label, /Activate to show/);
  }
});

test("reduced motion is the default because no status icon spins", () => {
  for (const state of ["starting", "running", "stopped", "failed"]) {
    assert.doesNotMatch(statusPresentation(state).text, /~spin/);
  }
});
