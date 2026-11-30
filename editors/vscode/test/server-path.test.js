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

const platformPaths = [
  { platform: "linux", paths: path.posix, root: "/" },
  { platform: "win32", paths: path.win32, root: "C:/" },
];

test("selects the platform-specific bundled binary", () => {
  assert.equal(serverBinaryName("win32"), "neume-lsp.exe");
  assert.equal(serverBinaryName("linux"), "neume-lsp");
  assert.equal(serverBinaryName("darwin"), "neume-lsp");

  const result = resolveServerCommand({
    configuredPath: "",
    extensionPath: "C:/extension",
    platform: "win32",
    exists: () => true,
  });
  assert.deepEqual(result, {
    command: path.win32.join("C:/extension", "server", "neume-lsp.exe"),
    source: "bundled",
  });
});

for (const { platform, paths, root } of platformPaths) {
  const workspace = paths.join(root, "music");
  const extensionPath = paths.join(root, "extension");
  const binary = serverBinaryName(platform);

  test(`expands workspace and home placeholders on ${platform}`, () => {
    const home = paths.join(root, "home", "composer");
    assert.equal(
      expandConfiguredPath(
        "${workspaceFolder}/target/release/" + binary, workspace, home, platform,
      ),
      paths.join(workspace, "target", "release", binary),
    );
    for (const prefix of new Set(["~/", `~${paths.sep}`])) {
      assert.equal(
        expandConfiguredPath(`${prefix}bin/${binary}`, undefined, home, platform),
        paths.join(home, "bin", binary),
      );
    }
  });

  test(`configured server overrides the bundled runtime on ${platform}`, () => {
    const configuredPath = paths.join(root, "opt", "neume", binary);
    const result = resolveServerCommand({
      configuredPath,
      extensionPath,
      platform,
      exists: (candidate) => candidate === configuredPath,
    });
    assert.deepEqual(result, { command: configuredPath, source: "configured" });
  });

  test(`relative configured paths resolve from the workspace on ${platform}`, () => {
    const command = paths.join(workspace, "tools", binary);
    const result = resolveServerCommand({
      configuredPath: paths.join("tools", binary),
      extensionPath,
      workspaceFolder: workspace,
      platform,
      exists: (candidate) => candidate === command,
    });
    assert.deepEqual(result, { command, source: "configured" });
  });
}

test("missing runtime reports a configuration remedy", () => {
  assert.throws(
    () =>
      resolveServerCommand({
        configuredPath: "",
        extensionPath: "/extension",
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
