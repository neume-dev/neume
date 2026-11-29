class NeumeWorklet extends AudioWorkletProcessor {
  constructor({ processorOptions: { module, fixture } }) {
    super();
    const wasm = new WebAssembly.Instance(module).exports;
    if (wasm.neume_worklet_init(sampleRate, fixture) !== 0) {
      throw new Error("Neume renderer initialization failed");
    }
    this.wasm = wasm;
    this.memory = wasm.memory.buffer;
    this.input = new Uint8Array(
      this.memory, wasm.neume_worklet_input(), wasm.neume_worklet_input_capacity());
    this.samples = new Float32Array(
      this.memory, wasm.neume_worklet_output(), 2 * wasm.neume_worklet_max_frames());
    this.fault = new Error("Neume renderer rejected a worklet quantum");

    this.port.onmessage = ({ data: packet }) => {
      if (!(packet instanceof ArrayBuffer) || packet.byteLength > this.input.length) {
        this.port.postMessage(2);
        return;
      }
      this.input.set(new Uint8Array(packet));
      this.port.postMessage(wasm.neume_worklet_admit(packet.byteLength));
    };
    this.port.postMessage(0);
  }

  process(_inputs, outputs) {
    const left = outputs[0][0];
    const right = outputs[0][1];
    const frames = left.length;
    const code = this.wasm.neume_worklet_render(
      currentFrame >>> 0, Math.floor(currentFrame / 4294967296), frames);
    if (code !== 0 || this.memory !== this.wasm.memory.buffer) {
      throw this.fault;
    }
    for (let index = 0; index < frames; index += 1) {
      left[index] = this.samples[2 * index];
      right[index] = this.samples[2 * index + 1];
    }
    return true;
  }
}

registerProcessor("neume-smoke", NeumeWorklet);
