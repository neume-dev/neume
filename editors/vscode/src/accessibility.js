"use strict";

const STATUS = Object.freeze({
  running: Object.freeze({
    text: "$(check) Neume: Ready",
    label: "Neume language server ready",
  }),
  starting: Object.freeze({
    text: "$(sync) Neume: Starting",
    label: "Neume language server starting",
  }),
  stopped: Object.freeze({
    text: "$(warning) Neume: Stopped",
    label: "Neume language server stopped",
  }),
  failed: Object.freeze({
    text: "$(error) Neume: Failed",
    label: "Neume language server failed to start",
  }),
});

function statusPresentation(state, detail) {
  const base = STATUS[state] || STATUS.stopped;
  const tooltip = detail ? `${base.label}. ${detail}` : base.label;
  return {
    text: base.text,
    tooltip,
    accessibilityInformation: {
      label: `${tooltip}. Activate to show the Neume language server output.`,
      role: "button",
    },
  };
}

module.exports = { statusPresentation };
