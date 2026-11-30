import { readFile } from "node:fs/promises";
import { runBrowserFixture } from "../run-browser-fixture.mjs";

const [browserPath] = process.argv.slice(2);
if (!browserPath) throw new Error("Usage: node examples/browser-storage/run.mjs CHROMIUM");

const pages = new Map();
for (const file of ["index.html", "check.js", "repository.js", "stage-worker.js"]) {
  const html = file.endsWith(".html");
  pages.set(html ? "/" : `/${file}`, {
    type: html ? "text/html" : "text/javascript",
    content: await readFile(new URL(file, import.meta.url)),
  });
}

console.log(JSON.stringify(await runBrowserFixture(browserPath, pages), null, 2));
