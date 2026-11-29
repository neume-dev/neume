import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [browserPath, wasmPath] = process.argv.slice(2);
if (!browserPath || !wasmPath) {
  throw new Error("Usage: node examples/audio-worklet/run.mjs BROWSER AUDIO_WORKLET_WASM");
}

const pages = new Map(await Promise.all([
  ["/", "text/html", new URL("index.html", import.meta.url)],
  ["/check.js", "text/javascript", new URL("check.js", import.meta.url)],
  ["/worklet.js", "text/javascript", new URL("worklet.js", import.meta.url)],
  ["/audio_worklet.wasm", "application/wasm", wasmPath],
].map(async ([path, contentType, source]) => [
  path, { contentType, bytes: await readFile(source) },
])));
const { promise: result, resolve: finish, reject: fail } = Promise.withResolvers();
const server = createServer(async (request, response) => {
  if (request.method === "POST" && request.url === "/result") {
    try {
      let body = "";
      for await (const chunk of request) {
        body += chunk.toString();
        if (body.length > 16384) throw new Error("Smoke test report is too long");
      }
      const report = JSON.parse(body);
      response.writeHead(204).end();
      finish(report);
    } catch (error) {
      response.writeHead(400).end();
      fail(error);
    }
    return;
  }
  const page = request.method === "GET" && pages.get(request.url);
  if (page) {
    response.writeHead(200, { "Content-Type": page.contentType }).end(page.bytes);
  } else {
    response.writeHead(404).end();
  }
});

const profile = await mkdtemp(join(tmpdir(), "neume-worklet-"));
let browser;
let timeout;
try {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const url = `http://127.0.0.1:${server.address().port}/`;
  browser = spawn(browserPath, [
    "--headless", "--disable-gpu", "--disable-background-networking",
    "--disable-component-update", "--no-first-run", `--user-data-dir=${profile}`, url,
  ], { stdio: ["ignore", "ignore", "inherit"] });
  browser.once("error", fail);
  browser.once("exit", (code, signal) => {
    fail(new Error(`Browser exited before reporting a result (${code ?? signal})`));
  });
  timeout = setTimeout(() => fail(new Error("Browser did not report an AudioWorklet result")), 30_000);
  const report = await result;
  if (report.ok !== true) throw new Error(report.error ?? "AudioWorklet failed");
  console.log(JSON.stringify({ memoryBytes: report.memoryBytes, cases: report.cases }, null, 2));
} finally {
  clearTimeout(timeout);
  server.close();
  server.closeAllConnections();
  if (browser?.pid !== undefined && browser.exitCode === null && browser.signalCode === null) {
    const exited = once(browser, "exit");
    const forceExit = setTimeout(() => browser.kill("SIGKILL"), 2000).unref();
    browser.kill();
    await exited;
    clearTimeout(forceExit);
  }
  await rm(profile, { recursive: true, force: true });
}
