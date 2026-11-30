const fixtures = ["subtractive", "six-operator FM", "wavetable", "sample", "tonal drum", "GM drum"];
const quantum = 128;
const length = 512;
const noteOnset = 64;

function check(condition, message) {
  if (!condition) throw new Error(message);
}

function receive(port) {
  return new Promise(resolve => {
    port.addEventListener("message", event => resolve(event.data), { once: true });
  });
}

async function transfer(port, packet, expectedStatus) {
  const response = receive(port);
  port.postMessage(packet, [packet]);
  check(packet.byteLength === 0, "the browser did not transfer packet ownership");
  check(await response === expectedStatus, "the worklet returned the wrong admission status");
}

async function checkFixture(module, fixture, sampleRate) {
  const context = new OfflineAudioContext(2, length, sampleRate);
  await context.audioWorklet.addModule("worklet.js");
  const node = new AudioWorkletNode(context, "neume-smoke", {
    numberOfInputs: 0,
    outputChannelCount: [2],
    processorOptions: { module, fixture },
  });
  const processorError = new Promise((_, reject) => {
    node.addEventListener("processorerror", () => reject(new Error("AudioWorklet processor fault")));
  });
  const run = async () => {
    const ready = receive(node.port);
    node.port.start();
    check(await ready === 0, "the worklet did not initialize");

    const reference = new WebAssembly.Instance(module).exports;
    check(reference.neume_worklet_init(sampleRate, fixture) === 0, "reference initialization failed");
    const memory = reference.memory.buffer;
    const inbox = reference.neume_worklet_input();
    const inputCapacity = reference.neume_worklet_input_capacity();
    const referenceSamples = new Float32Array(memory, reference.neume_worklet_output(), 2 * quantum);
    const packet = sequence => {
      const bytes = reference.neume_worklet_fixture(fixture, sequence);
      check(bytes > 0 && bytes <= inputCapacity, "fixture encoding failed");
      return memory.slice(inbox, inbox + bytes);
    };

    // Reject an oversized, corrupt, out-of-order and duplicate delivery. A
    // subsequent clean batch must still be admitted at its original boundary.
    if (fixture === 0) {
      await transfer(node.port, new ArrayBuffer(inputCapacity + 1), 2);
      const corrupt = packet(0);
      const corruptBytes = new Uint8Array(corrupt);
      corruptBytes[corruptBytes.length - 1] ^= 1;
      await transfer(node.port, corrupt, 2);
      await transfer(node.port, packet(1), 5);
    }
    for (let sequence = 0; sequence < 2; sequence += 1) {
      const bytes = reference.neume_worklet_fixture(fixture, sequence);
      check(reference.neume_worklet_admit(bytes) === 0, "reference admission failed");
      await transfer(node.port, packet(sequence), 0);
      if (fixture === 0 && sequence === 0) await transfer(node.port, packet(sequence), 5);
    }

    node.connect(context.destination);
    const result = await context.startRendering();
    const left = result.getChannelData(0);
    const right = result.getChannelData(1);
    let peak = 0;
    let firstSound = -1;
    for (let block = 0; block < length; block += quantum) {
      check(reference.neume_worklet_render(block, 0, quantum) === 0, "reference render failed");
      for (let frame = 0; frame < quantum; frame += 1) {
        const first = left[block + frame];
        const second = right[block + frame];
        check(Number.isFinite(first) && Number.isFinite(second), "render contains nonfinite PCM");
        check(Object.is(first, referenceSamples[2 * frame])
          && Object.is(second, referenceSamples[2 * frame + 1]),
          `worklet PCM differs from the direct WASM reference at frame ${block + frame}`);
        const level = Math.max(Math.abs(first), Math.abs(second));
        if (firstSound === -1 && level > 0) firstSound = block + frame;
        peak = Math.max(peak, level);
      }
    }
    check(firstSound >= noteOnset && firstSound < quantum && peak > 1e-6,
      "audio did not start in the scheduled first-quantum window");
    return { fixture: fixtures[fixture], sampleRate, firstSound, peak, samplesCompared: 2 * length };
  };

  try {
    return await Promise.race([run(), processorError]);
  } finally {
    node.port.close();
    node.disconnect();
  }
}

const report = document.querySelector("#result");
let result;
try {
  const module = await WebAssembly.compileStreaming(fetch("audio_worklet.wasm"));
  const fixed = new WebAssembly.Instance(module).exports.memory;
  const memoryBytes = 16 * 1024 * 1024;
  check(fixed.buffer.byteLength === memoryBytes, "build the probe with the requested 16 MiB memory");
  let capped = false;
  try {
    fixed.grow(1);
  } catch (error) {
    capped = error instanceof RangeError;
  }
  check(capped, "the WASM module allowed memory growth");
  const cases = [];
  for (let fixture = 0; fixture < fixtures.length; fixture += 1) {
    cases.push(await checkFixture(module, fixture, 48000));
  }
  cases.push(await checkFixture(module, 0, 44100));
  result = { ok: true, memoryBytes, cases };
} catch (error) {
  result = { ok: false, error: error.stack ?? String(error) };
}
report.textContent = JSON.stringify(result, null, 2);
await fetch("result", { method: "POST", body: JSON.stringify(result) });
