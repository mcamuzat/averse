// Le synthé d'Averse dans le fil audio du navigateur. Le module wasm
// (`web/synth`) arrive en octets par `processorOptions` ; les ordres du jeu
// arrivent par `port`, sous la forme [op, a, b, c, d].
const PLAY = 0, CUE = 1, VOLUME = 2;

class AverseSynth extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const module = new WebAssembly.Module(options.processorOptions.wasm);
    this.wasm = new WebAssembly.Instance(module, {}).exports;
    this.wasm.synth_new(sampleRate);
    this.port.onmessage = ({ data: [op, a, b, c, d] }) => {
      if (op === PLAY) this.wasm.synth_play(a);
      else if (op === CUE) this.wasm.synth_cue(a, b, c, d);
      else if (op === VOLUME) this.wasm.synth_music_volume(a);
    };
  }

  process(_inputs, outputs) {
    const [left, right] = outputs[0];
    const n = left.length;
    const ptr = this.wasm.synth_render(n);
    // La mémoire du module peut avoir grandi : la vue est refaite à chaque bloc.
    const samples = new Float32Array(this.wasm.memory.buffer, ptr, n * 2);
    for (let i = 0; i < n; i++) {
      left[i] = samples[2 * i];
      right[i] = samples[2 * i + 1];
    }
    return true;
  }
}

registerProcessor('averse-synth', AverseSynth);
