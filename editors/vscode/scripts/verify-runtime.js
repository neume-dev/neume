"use strict";

const fs = require("node:fs");
const path = require("node:path");
const { serverBinaryName } = require("../src/server-path");

const runtime = path.join(__dirname, "..", "server", serverBinaryName());
if (!fs.existsSync(runtime)) {
  console.error(
    `Missing ${runtime}. Build neume-lsp and copy it into editors/vscode/server before packaging.`,
  );
  process.exit(1);
}
if (process.platform !== "win32") {
  const mode = fs.statSync(runtime).mode;
  if ((mode & 0o111) === 0) {
    console.error(`Bundled language server is not executable: ${runtime}`);
    process.exit(1);
  }
}
console.log(`Verified bundled language server: ${runtime}`);
