import { readFile } from "node:fs/promises";
import { runBrowserFixture } from "../run-browser-fixture.mjs";

const [browserPath, wasmPath] = process.argv.slice(2);
if (!browserPath || !wasmPath) {
  throw new Error("Usage: node examples/audio-worklet/run.mjs BROWSER AUDIO_WORKLET_WASM");
}

const pages = new Map(await Promise.all([
  ["/", "text/html", new URL("index.html", import.meta.url)],
  ["/check.js", "text/javascript", new URL("check.js", import.meta.url)],
  ["/worklet.js", "text/javascript", new URL("worklet.js", import.meta.url)],
  ["/audio_worklet.wasm", "application/wasm", wasmPath],
].map(async ([path, type, source]) => [path, { type, content: await readFile(source) }])));

const { memoryBytes, cases } = await runBrowserFixture(browserPath, pages);
console.log(JSON.stringify({ memoryBytes, cases }, null, 2));
