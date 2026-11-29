// Run the same companion, native application pipe, discovery, and UDP edge as the patch.
"use strict";

const assert = require("node:assert/strict");
const { createSocket } = require("node:dgram");
const { setTimeout: delay } = require("node:timers/promises");

function oscString(value) {
    const bytes = Buffer.from(value);
    const padded = Buffer.alloc(Math.ceil((bytes.length + 1) / 4) * 4);
    bytes.copy(padded);
    return padded;
}

async function send(udp, path, args = []) {
    const packet = Buffer.concat([oscString(path), ...args]);
    await new Promise((resolve, reject) => {
        udp.send(packet, 9012, "127.0.0.1", error => error ? reject(error) : resolve());
    });
}

async function expectTransport(application, check) {
    for (let attempt = 0; attempt < 80; attempt += 1) {
        const state = await application.query("transport");
        if (check(state)) return;
        await delay(15);
    }
    throw new Error("The audio callback did not confirm the OSC command");
}

exports.run = async function run(Application, version, discover) {
    const [binary, profile] = process.argv.slice(3);
    if (!binary || !profile) throw new Error("usage: node neume-max.js --probe COMPANION PROFILE.toml");
    const app = new Application(binary, profile, text => console.error(text));
    const udp = createSocket("udp4");
    try {
        const negotiation = await app.request("negotiate", { versions: [version] });
        assert.deepEqual(negotiation.version, version);
        const host = await discover("/?HOST_INFO");
        assert.equal(host.OSC_IP, "127.0.0.1");
        assert.equal(host.OSC_PORT, 9012);

        const cycle = await app.open("cycle");
        const { realizations, provenance } = await app.inspect();
        assert.ok(realizations.items.length > 0);
        assert.ok(provenance?.items.length > 0);
        const evidence = JSON.stringify({ realizations, provenance });
        for (const role of ["polos", "sangsih", "cycle-gong", "midpoint-marker"]) {
            assert.ok(evidence.includes(role), `missing owner evidence for ${role}`);
        }

        const tempo = await discover("/transport/bpm");
        assert.equal(tempo.TYPE, "f");
        const bpm = Buffer.alloc(4);
        bpm.writeFloatBE(101);
        await send(udp, "/transport/bpm", [oscString(",f"), bpm]);
        await expectTransport(app, state => state.bpm === 101);
        await send(udp, "/transport/play", [oscString(",")]);
        await expectTransport(app, state => state.playing && state.tick > 0);
        await send(udp, "/transport/stop", [oscString(",")]);
        await expectTransport(app, state => !state.playing);

        const edit = await app.editAndReplay();
        assert.ok(edit.document_revision > cycle.draft.document_revision);
        assert.equal(edit.replay, "stale_document_revision");

        const yaman = await app.open("yaman");
        assert.notEqual(yaman.sounding.source_sha256, cycle.sounding.source_sha256);
        const yamanVolume = await discover("/tracks/gat/volume_db");
        assert.equal(yamanVolume.TYPE, "f");
        console.log(JSON.stringify({
            cycle: cycle.sounding.source_sha256, yaman: yaman.sounding.source_sha256,
            endpoint: yamanVolume.FULL_PATH, host, edit,
        }, null, 2));
    } finally {
        udp.close();
        app.close();
    }
};
