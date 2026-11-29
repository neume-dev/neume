// Standalone Max companion. Application requests stay on the child process pipe.
"use strict";

const { spawn } = require("node:child_process");
const { randomBytes } = require("node:crypto");
const { access, readFile } = require("node:fs/promises");
const { get } = require("node:http");
const { isAbsolute, resolve } = require("node:path");
const { setTimeout: delay } = require("node:timers/promises");

const version = { major: 2, minor: 0 };
const fixtures = {
    cycle: "../../book/cyclic-interlocking/cycle-flower.neu",
    yaman: "../../book/hindustani/04-yaman-in-teental.neu",
};
const maxReplyBytes = 1024 * 1024;

class Application {
    constructor(binary, profile, diagnostic) {
        this.child = spawn(binary, [profile], {
            env: { ...process.env, NEUME_MAX_LOCAL_BEARER: randomBytes(32).toString("hex") },
            stdio: ["pipe", "pipe", "pipe"],
        });
        this.buffer = Buffer.alloc(0);
        this.id = 0;
        this.exited = new Promise(resolve => this.child.once("close", resolve));
        this.child.stdout.on("data", chunk => {
            try {
                this.receive(chunk);
            } catch (error) {
                this.close(error);
            }
        });
        this.child.stderr.on("data", data => diagnostic(data.toString().trimEnd()));
        this.child.on("error", error => this.close(error));
        this.child.on("exit", () => this.close(new Error("Neume companion exited")));
        this.child.stdin.on("error", error => this.close(error));
    }

    close(error = new Error("Neume companion disconnected")) {
        this.closed = true;
        if (this.pending) {
            this.pending.reject(error);
        }
        this.child.stdin.end();
        return this.exited;
    }

    receive(chunk) {
        this.buffer = Buffer.concat([this.buffer, chunk]);
        const separator = this.buffer.indexOf("\r\n\r\n");
        if (this.buffer.length > maxReplyBytes + 64 || separator > 64) {
            throw new Error("Oversized application reply");
        }
        if (separator < 0) return;
        const header = this.buffer.subarray(0, separator).toString();
        const length = Number(/^Content-Length: ([0-9]+)$/i.exec(header)?.[1]);
        if (!Number.isSafeInteger(length) || length <= 0 || length > maxReplyBytes) {
            throw new Error("Invalid application reply header");
        }
        const end = separator + 4 + length;
        if (this.buffer.length < end) return;
        if (this.buffer.length !== end || !this.pending) {
            throw new Error("Unexpected application reply");
        }
        const reply = JSON.parse(this.buffer.subarray(separator + 4, end).toString("utf8"));
        if (reply.jsonrpc !== "2.0" || reply.id !== this.id) {
            throw new Error("Unexpected application reply identity");
        }
        this.buffer = Buffer.alloc(0);
        if (reply.error) {
            const error = new Error(reply.error.message);
            error.kind = reply.error.data?.kind;
            this.pending.reject(error);
        } else {
            this.pending.resolve(reply.result);
        }
    }

    async request(method, params) {
        if (this.closed || this.pending) throw new Error("Application pipe is unavailable");
        const body = Buffer.from(JSON.stringify({
            jsonrpc: "2.0", id: ++this.id, method: `neume/${method}`, params,
        }));
        const frame = Buffer.concat([
            Buffer.from(`Content-Length: ${body.length}\r\n\r\n`), body,
        ]);
        let timer;
        try {
            return await new Promise((resolve, reject) => {
                this.pending = { resolve, reject };
                timer = setTimeout(() => this.close(new Error("Application request timed out")), 5000);
                this.child.stdin.write(frame);
            });
        } finally {
            clearTimeout(timer);
            this.pending = null;
        }
    }

    async query(view, request) {
        const reply = await this.request("query", { version, query: { view, request } });
        return reply.data;
    }

    async command(expected_application_revision, family, request) {
        return this.request("command", {
            version, expected_application_revision, command: { family, request },
        });
    }

    async settle() {
        for (let read = 0; read < 120; read += 1) {
            const document = await this.query("document");
            if (document.diagnostic) throw new Error(document.diagnostic.message);
            if (document.draft && document.sounding?.document_revision === document.draft.document_revision) {
                return document;
            }
            await delay(25);
        }
        throw new Error("The audio callback did not adopt the document");
    }

    async open(name) {
        if (!Object.hasOwn(fixtures, name)) throw new Error("Choose cycle or yaman");
        const label = resolve(__dirname, fixtures[name]);
        const source = await readFile(label, "utf8");
        const { revision } = await this.query("application");
        await this.command(revision, "document", { operation: "open", label, source });
        return this.settle();
    }

    async inspect() {
        const document = await this.settle();
        const { document_revision } = document.sounding;
        const page = { expected_revision: document_revision, offset: 0, limit: 8 };
        const realizations = await this.query("realizations", page);
        const provenance = realizations.items.length ? await this.query("realization_details", {
            kind: "provenance", realization_index: 0, page,
        }) : null;
        return { document, realizations, provenance };
    }

    async editAndReplay() {
        const document = await this.settle();
        const page = await this.query("document_text", {
            source: "sounding", document_revision: document.sounding.document_revision,
            offset: 0, limit_bytes: 65536,
        });
        const source = Buffer.from(page.text);
        const replacements = [
            ["@bars 12", "@bars 24"],
            ["voice cycle_flower on bronze = rendered", "voice cycle_flower on bronze = rendered |> repeat(2)"],
        ];
        const edits = replacements.map(([original, replacement]) => {
            const start = source.indexOf(original);
            if (start < 0 || source.indexOf(original, start + 1) >= 0 || page.next_offset !== null) {
                throw new Error("Open the unedited Cycle Flower score first");
            }
            return { start, end: start + Buffer.byteLength(original), replacement };
        });
        const request = {
            operation: "apply_edits",
            expected_document_revision: document.draft.document_revision,
            edits,
        };
        await this.command(document.revision, "document", request);
        const updated = await this.settle();
        try {
            // Refresh the application precondition but deliberately keep the old document precondition.
            await this.command(updated.revision, "document", request);
        } catch (error) {
            if (error.kind === "stale_document_revision") {
                const edited = await this.query("document_text", {
                    source: "sounding", document_revision: updated.sounding.document_revision,
                    offset: 0, limit_bytes: 65536,
                });
                if (edited.next_offset !== null || replacements.some(([, text]) => !edited.text.includes(text))) {
                    throw new Error("The sounding revision is missing the checked edit");
                }
                return { document_revision: updated.draft.document_revision, replay: error.kind };
            }
            throw error;
        }
        throw new Error("The application accepted a stale document edit");
    }
}

async function filesystemPath(path) {
    if (isAbsolute(path)) return path;
    const volumePath = process.platform === "darwin" && /^([^/]+):\/(.*)$/.exec(path);
    if (volumePath) {
        const [, volume, rest] = volumePath;
        const mounted = `/Volumes/${volume}/${rest}`;
        if (await access(mounted).then(() => true, () => false)) return mounted;
        const boot = `/${rest}`;
        await access(boot);
        return boot;
    }
    throw new Error("Choose an absolute file path");
}

function discover(path) {
    return new Promise((resolve, reject) => {
        const request = get({ hostname: "127.0.0.1", port: 5680, path, timeout: 2000 }, response => {
            if (response.statusCode !== 200) {
                response.resume();
                reject(new Error(`OSCQuery returned HTTP ${response.statusCode}`));
                return;
            }
            const chunks = [];
            let size = 0;
            response.on("data", chunk => {
                size += chunk.length;
                if (size > maxReplyBytes) request.destroy(new Error("Oversized OSCQuery response"));
                else chunks.push(chunk);
            });
            response.on("error", reject);
            response.on("end", () => {
                try {
                    resolve(JSON.parse(Buffer.concat(chunks).toString("utf8")));
                } catch (error) {
                    reject(error);
                }
            });
        });
        request.on("error", reject);
        request.on("timeout", () => request.destroy(new Error("OSCQuery request timed out")));
    });
}

if (require.main === module && process.argv[2] === "--probe") {
    require("./probe").run(Application, version, discover).catch(error => {
        console.error(error.message);
        process.exitCode = 1;
    });
} else {
    const max = require("max-api");
    let binary;
    let profile;
    let application;
    let busy = false;

    function task(name, run) {
        max.addHandler(name, async (...args) => {
            if (busy) {
                await max.outlet("busy");
                return;
            }
            busy = true;
            try {
                const result = await run(...args);
                await max.outlet("ready", name);
                if (result !== undefined) max.post(JSON.stringify(result, null, 2));
            } catch (error) {
                await max.outlet("error", error.message);
            } finally {
                busy = false;
            }
        });
    }

    max.addHandler("binary", path => { binary = path; });
    max.addHandler("profile", path => { profile = path; });
    task("connect", async () => {
        if (!binary || !profile) throw new Error("Choose the companion executable and audio profile");
        await application?.close();
        application = new Application(await filesystemPath(binary), await filesystemPath(profile),
            diagnostic => max.post(diagnostic));
        return application.request("negotiate", { versions: [version] });
    });
    task("open", name => application.open(name));
    task("inspect", () => application.inspect());
    task("edit", () => application.editAndReplay());
    task("discover", async () => ({
        host: await discover("/?HOST_INFO"), tempo: await discover("/transport/bpm"),
    }));
    task("status", () => application.query("transport"));
    task("disconnect", async () => {
        await application?.close();
        application = null;
    });
}
