"use strict";

const assert = require("node:assert/strict");
const test = require("node:test");
const path = require("node:path");
const {
  ensureBundledServerExecutable,
  expandConfiguredPath,
  resolveServerCommand,
  serverBinaryName,
} = require("../src/server-path");

test("selects the platform-specific bundled binary", () => {
  assert.equal(serverBinaryName("win32"), "neume-lsp.exe");
  assert.equal(serverBinaryName("linux"), "neume-lsp");
  assert.equal(serverBinaryName("darwin"), "neume-lsp");

  const result = resolveServerCommand({
    configuredPath: "",
    extensionPath: path.join(path.sep, "extension"),
    platform: "win32",
    exists: () => true,
  });
  assert.deepEqual(result, {
    command: path.join(path.sep, "extension", "server", "neume-lsp.exe"),
    source: "bundled",
  });
});

test("expands workspace and home placeholders in configured paths", () => {
  assert.equal(
    expandConfiguredPath(
      "${workspaceFolder}/target/release/neume-lsp",
      path.join(path.sep, "music"),
      path.join(path.sep, "home", "composer"),
    ),
    path.join(path.sep, "music", "target", "release", "neume-lsp"),
  );
  assert.equal(
    expandConfiguredPath(
      `~${path.sep}bin${path.sep}neume-lsp`,
      undefined,
      path.join(path.sep, "home", "composer"),
    ),
    path.join(path.sep, "home", "composer", "bin", "neume-lsp"),
  );
});

test("configured server overrides the bundled runtime", () => {
  const configured = path.join(path.sep, "opt", "neume", "neume-lsp");
  const result = resolveServerCommand({
    configuredPath: configured,
    extensionPath: path.join(path.sep, "extension"),
    exists: (candidate) => candidate === configured,
  });
  assert.deepEqual(result, { command: configured, source: "configured" });
});

test("relative configured paths resolve from the workspace", () => {
  const workspace = path.join(path.sep, "music");
  const command = path.join(workspace, "tools", "neume-lsp");
  const result = resolveServerCommand({
    configuredPath: path.join("tools", "neume-lsp"),
    extensionPath: path.join(path.sep, "extension"),
    workspaceFolder: workspace,
    exists: (candidate) => candidate === command,
  });
  assert.deepEqual(result, { command, source: "configured" });
});

test("missing runtime reports a configuration remedy", () => {
  assert.throws(
    () =>
      resolveServerCommand({
        configuredPath: "",
        extensionPath: path.join(path.sep, "extension"),
        platform: "linux",
        exists: () => false,
      }),
    /set neume\.server\.path/,
  );
});

test("repairs executable permission only for a bundled Unix server", () => {
  let executable = false;
  let chmodCalls = 0;
  ensureBundledServerExecutable({
    command: "/extension/server/neume-lsp",
    source: "bundled",
    platform: "linux",
    access: () => {
      if (!executable) {
        throw new Error("not executable");
      }
    },
    chmod: (_command, mode) => {
      assert.equal(mode, 0o755);
      chmodCalls += 1;
      executable = true;
    },
  });
  assert.equal(chmodCalls, 1);

  ensureBundledServerExecutable({
    command: "/custom/neume-lsp",
    source: "configured",
    platform: "linux",
    access: () => {
      throw new Error("must not inspect configured permissions");
    },
    chmod: () => {
      throw new Error("must not change configured permissions");
    },
  });
});
