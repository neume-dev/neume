"use strict";

const fs = require("node:fs");
const path = require("node:path");

function serverBinaryName(platform = process.platform) {
  return platform === "win32" ? "neume-lsp.exe" : "neume-lsp";
}

function expandConfiguredPath(value, workspaceFolder, homeDirectory, platform = process.platform) {
  const paths = platform === "win32" ? path.win32 : path.posix;
  let expanded = value.trim();
  if (workspaceFolder) {
    expanded = expanded.replaceAll("${workspaceFolder}", () => workspaceFolder);
  }
  if (homeDirectory && (
    expanded === "~" ||
    expanded.startsWith("~/") ||
    (platform === "win32" && expanded.startsWith("~\\"))
  )) {
    expanded = paths.join(homeDirectory, expanded.slice(2));
  }
  return paths.resolve(workspaceFolder || process.cwd(), expanded);
}

function resolveServerCommand({
  configuredPath,
  extensionPath,
  workspaceFolder,
  homeDirectory,
  platform = process.platform,
  exists = fs.existsSync,
}) {
  if (configuredPath && configuredPath.trim()) {
    const command = expandConfiguredPath(
      configuredPath,
      workspaceFolder,
      homeDirectory,
      platform,
    );
    if (!exists(command)) {
      throw new Error(`Configured Neume language server does not exist: ${command}`);
    }
    return { command, source: "configured" };
  }

  const paths = platform === "win32" ? path.win32 : path.posix;
  const command = paths.join(extensionPath, "server", serverBinaryName(platform));
  if (!exists(command)) {
    throw new Error(
      `This extension does not contain a Neume language server for ${platform}. ` +
        "Install the VSIX for your platform or set neume.server.path.",
    );
  }
  return { command, source: "bundled" };
}

function ensureBundledServerExecutable({
  command,
  source,
  platform = process.platform,
  access = fs.accessSync,
  chmod = fs.chmodSync,
}) {
  if (source !== "bundled" || platform === "win32") {
    return;
  }
  try {
    access(command, fs.constants.X_OK);
  } catch {
    chmod(command, 0o755);
    access(command, fs.constants.X_OK);
  }
}

module.exports = {
  ensureBundledServerExecutable,
  expandConfiguredPath,
  resolveServerCommand,
  serverBinaryName,
};
