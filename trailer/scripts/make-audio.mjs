// Synthesises the trailer's original score and sound effects into public/audio/.
// Everything is generated from oscillators and noise, so there is nothing to license.
// Run: node scripts/make-audio.mjs
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const SR = 44100;
const OUT = join(dirname(fileURLToPath(import.meta.url)), "..", "public", "audio");
mkdirSync(OUT, { recursive: true });

// ---------- tiny DSP kit ----------
const mtof = (m) => 440 * 2 ** ((m - 69) / 12);
let seed = 1234567;
const rand = () => ((seed = (seed * 1664525 + 1013904223) >>> 0) / 4294967296) * 2 - 1;
const stereo = (sec) => [new Float32Array(Math.ceil(sec * SR)), new Float32Array(Math.ceil(sec * SR))];

class Biquad {
  constructor() { this.x1 = this.x2 = this.y1 = this.y2 = 0; this.set("lowpass", 1000, 0.707); }
  set(type, f, q) {
    const w = (2 * Math.PI * Math.min(f, SR * 0.45)) / SR, c = Math.cos(w), a = Math.sin(w) / (2 * q);
    let b0, b1, b2;
    if (type === "lowpass") { b0 = (1 - c) / 2; b1 = 1 - c; b2 = b0; }
    else if (type === "highpass") { b0 = (1 + c) / 2; b1 = -(1 + c); b2 = b0; }
    else { b0 = a; b1 = 0; b2 = -a; } // bandpass, 0 dB peak
    const a0 = 1 + a;
    this.b0 = b0 / a0; this.b1 = b1 / a0; this.b2 = b2 / a0; this.a1 = (-2 * c) / a0; this.a2 = (1 - a) / a0;
  }
  run(x) {
    const y = this.b0 * x + this.b1 * this.x1 + this.b2 * this.x2 - this.a1 * this.y1 - this.a2 * this.y2;
    this.x2 = this.x1; this.x1 = x; this.y2 = this.y1; this.y1 = y;
    return y;
  }
}

// Freeverb-style plate: 6 damped combs + 3 allpasses per side, slightly offset for width.
function reverb([L, R], { size = 0.84, damp = 0.35, wet = 0.3, pre = 0.02 } = {}) {
  const combs = [1557, 1617, 1491, 1422, 1277, 1356], aps = [556, 441, 341];
  const side = (input, spread) => {
    const out = new Float32Array(input.length);
    const preN = Math.floor(pre * SR);
    for (const len of combs) {
      const n = len + spread, buf = new Float32Array(n); let i = 0, lp = 0;
      for (let t = 0; t < input.length; t++) {
        const y = buf[i]; lp = y * (1 - damp) + lp * damp;
        const x = t >= preN ? input[t - preN] : 0;
        buf[i] = x * 0.015 + lp * size; out[t] += y; i = (i + 1) % n;
      }
    }
    for (const len of aps) {
      const n = len + spread, buf = new Float32Array(n); let i = 0;
      for (let t = 0; t < out.length; t++) {
        const b = buf[i], x = out[t]; out[t] = -x + b; buf[i] = x + b * 0.5; i = (i + 1) % n;
      }
    }
    return out;
  };
  const wl = side(L, 0), wr = side(R, 23);
  for (let t = 0; t < L.length; t++) { L[t] += wl[t] * wet; R[t] += wr[t] * wet; }
}

function mixInto(dst, src, gain = 1, at = 0) {
  const o = Math.floor(at * SR);
  for (let c = 0; c < 2; c++) for (let t = 0; t < src[c].length && t + o < dst[c].length; t++) if (t + o >= 0) dst[c][t + o] += src[c][t] * gain;
}

function writeWav(name, [L, R], peak = 0.89) {
  let m = 0; for (let t = 0; t < L.length; t++) m = Math.max(m, Math.abs(L[t]), Math.abs(R[t]));
  const g = m > 0 ? peak / m : 1, n = L.length, buf = Buffer.alloc(44 + n * 4);
  buf.write("RIFF", 0); buf.writeUInt32LE(36 + n * 4, 4); buf.write("WAVEfmt ", 8);
  buf.writeUInt32LE(16, 16); buf.writeUInt16LE(1, 20); buf.writeUInt16LE(2, 22); buf.writeUInt32LE(SR, 24);
  buf.writeUInt32LE(SR * 4, 28); buf.writeUInt16LE(4, 32); buf.writeUInt16LE(16, 34); buf.write("data", 36); buf.writeUInt32LE(n * 4, 40);
  for (let t = 0; t < n; t++) {
    buf.writeInt16LE(Math.round(Math.max(-1, Math.min(1, L[t] * g)) * 32767), 44 + t * 4);
    buf.writeInt16LE(Math.round(Math.max(-1, Math.min(1, R[t] * g)) * 32767), 46 + t * 4);
  }
  writeFileSync(join(OUT, name), buf);
  console.log(`${name}  ${(n / SR).toFixed(2)}s`);
}

// ---------- score ----------
// The grid is locked to the video: bar 0 lands on the Hero cut (frame 139),
// bar 10 on the Outro cut (frame 724). 30 fps, ~123 BPM.
const FPS = 30, HERO = 139 / FPS, OUTRO = 724 / FPS, END = 864 / FPS;
const BAR = (OUTRO - HERO) / 10, BEAT = BAR / 4;
const barT = (k) => HERO + k * BAR;

const CHORDS = [
  { root: 38, notes: [50, 57, 61, 64, 66] }, // Dmaj9
  { root: 35, notes: [47, 54, 57, 61, 62] }, // Bm9
  { root: 43, notes: [43, 59, 62, 66, 69] }, // Gmaj7
  { root: 45, notes: [45, 52, 59, 61, 66] }, // A6/9
];
const chordAt = (t) => (t < HERO ? CHORDS[0] : t >= OUTRO ? CHORDS[0] : CHORDS[Math.floor((t - HERO) / (2 * BAR)) % 4]);

function pad() {
  const out = stereo(END + 1);
  const lp = [new Biquad(), new Biquad()];
  const voices = [];
  // One voice per chord change, each with its own fade so chords crossfade.
  const changes = [{ t: 0, c: CHORDS[0] }];
  for (let k = 0; k < 10; k += 2) changes.push({ t: barT(k), c: CHORDS[(k / 2) % 4] });
  changes.push({ t: OUTRO, c: CHORDS[0] });
  changes.forEach((ch, i) => {
    const end = i + 1 < changes.length ? changes[i + 1].t : END + 1;
    voices.push({ start: ch.t, end, notes: ch.c.notes, intro: i === 0 });
  });
  for (const v of voices) {
    const s0 = Math.floor(v.start * SR), s1 = Math.min(out[0].length, Math.floor((v.end + 0.6) * SR));
    const phases = v.notes.map(() => [Math.random(), Math.random(), Math.random()]);
    const attack = v.intro ? 2.2 : 0.35;
    for (let t = s0; t < s1; t++) {
      const time = (t - s0) / SR;
      let env = Math.min(1, time / attack);
      if (t / SR > v.end) env *= Math.max(0, 1 - (t / SR - v.end) / 0.6);
      let l = 0, r = 0;
      v.notes.forEach((m, ni) => {
        const f = mtof(m);
        [-0.09, 0, 0.11].forEach((det, di) => {
          const p = (phases[ni][di] += (f * 2 ** (det / 12)) / SR) % 1;
          phases[ni][di] = p;
          const saw = 2 * p - 1;
          if (di === 0) l += saw; else if (di === 2) r += saw; else { l += saw * 0.7; r += saw * 0.7; }
        });
      });
      out[0][t] += l * env * 0.05; out[1][t] += r * env * 0.05;
    }
  }
  // Slow filter swell: dark in the intro, opening up through the groove.
  for (let t = 0; t < out[0].length; t++) {
    const sec = t / SR;
    const cut = sec < HERO ? 500 + 900 * (sec / HERO) : sec < OUTRO ? 1400 + 900 * Math.sin(((sec - HERO) / (4 * BAR)) * Math.PI) ** 2 : 2600 - 1800 * Math.min(1, (sec - OUTRO) / 4);
    if (t % 64 === 0) { lp[0].set("lowpass", cut, 0.8); lp[1].set("lowpass", cut, 0.8); }
    out[0][t] = lp[0].run(out[0][t]); out[1][t] = lp[1].run(out[1][t]);
  }
  return out;
}

function pluckNote(m, dur = 0.5) {
  const out = stereo(dur), f = mtof(m);
  for (let t = 0; t < out[0].length; t++) {
    const s = t / SR, env = Math.exp(-s * 9) * Math.min(1, s / 0.003);
    const v = (Math.sin(2 * Math.PI * f * s) + 0.35 * Math.sin(4 * Math.PI * f * s) * Math.exp(-s * 20) + 0.12 * Math.sin(6 * Math.PI * f * s) * Math.exp(-s * 30)) * env;
    out[0][t] = v; out[1][t] = v;
  }
  return out;
}

function arp() {
  const out = stereo(END + 1);
  const steps = [0, 2, 1, 3, 2, 4, 3, 1];
  // Sparse notes in the intro, steady eighths through the groove, a last few after the hit.
  for (let t = HERO - 2 * BAR; t < END - 1.5; t += BEAT / 2) {
    const i = Math.round((t - (HERO - 2 * BAR)) / (BEAT / 2));
    if (t < HERO && i % 4 !== 0) continue;
    if (t >= barT(9.5) && t < OUTRO) continue;
    if (t >= OUTRO && (i % 4 !== 0 || t > OUTRO + 2.5)) continue;
    const c = chordAt(t + 0.001), m = c.notes[steps[i % 8]] + 12;
    const n = pluckNote(m, 0.6), pan = i % 2 ? 0.75 : 1.25;
    const g = (t < HERO ? 0.12 : 0.16) * (i % 4 === 0 ? 1 : 0.7);
    mixInto(out, [n[0].map((x) => x * (2 - pan)), n[1].map((x) => x * pan)], g, t);
  }
  // Ping-pong delay, dotted eighth.
  const d = Math.floor(BEAT * 0.75 * SR);
  for (let t = d; t < out[0].length; t++) {
    const l = out[0][t - d], r = out[1][t - d];
    out[0][t] += r * 0.32; out[1][t] += l * 0.32;
  }
  return out;
}

function kick() {
  const out = stereo(0.5);
  let ph = 0;
  for (let t = 0; t < out[0].length; t++) {
    const s = t / SR, f = 46 + 110 * Math.exp(-s * 28);
    ph += (2 * Math.PI * f) / SR;
    const v = Math.tanh(Math.sin(ph) * Math.exp(-s * 7) * 1.6) + rand() * Math.exp(-s * 300) * 0.25;
    out[0][t] = v; out[1][t] = v;
  }
  return out;
}

function hat(open = false) {
  const out = stereo(open ? 0.25 : 0.08), hp = [new Biquad(), new Biquad()];
  hp.forEach((b) => b.set("highpass", 7500, 0.7));
  for (let t = 0; t < out[0].length; t++) {
    const env = Math.exp((-t / SR) * (open ? 18 : 60));
    out[0][t] = hp[0].run(rand()) * env; out[1][t] = hp[1].run(rand()) * env;
  }
  return out;
}

function bassline() {
  const out = stereo(END + 1);
  let ph = 0;
  for (let t = Math.floor(HERO * SR); t < Math.floor(barT(9.5) * SR); t++) {
    const s = t / SR, c = chordAt(s), f = mtof(c.root < 36 ? c.root + 12 : c.root);
    const inEighth = ((s - HERO) % (BEAT / 2)) / (BEAT / 2);
    const env = Math.exp(-inEighth * 2.2) * Math.min(1, inEighth * 60);
    ph += (2 * Math.PI * f) / SR;
    const v = Math.tanh((Math.sin(ph) + 0.3 * Math.sin(2 * ph)) * 1.4) * env * 0.5;
    out[0][t] = v; out[1][t] = v;
  }
  return out;
}

function riser(len) {
  const out = stereo(len), bp = [new Biquad(), new Biquad()];
  for (let t = 0; t < out[0].length; t++) {
    const p = t / out[0].length;
    if (t % 32 === 0) bp.forEach((b) => b.set("bandpass", 300 * 2 ** (p * 4.5), 2.5));
    const env = p ** 2.2;
    out[0][t] = bp[0].run(rand()) * env; out[1][t] = bp[1].run(rand()) * env;
  }
  return out;
}

function impact() {
  const out = stereo(4), lp = [new Biquad(), new Biquad()];
  let ph = 0;
  for (let t = 0; t < out[0].length; t++) {
    const s = t / SR, f = 38 + 60 * Math.exp(-s * 12);
    ph += (2 * Math.PI * f) / SR;
    if (t % 64 === 0) lp.forEach((b) => b.set("lowpass", 9000 * Math.exp(-s * 2.2) + 300, 0.7));
    const boom = Math.tanh(Math.sin(ph) * 2) * Math.exp(-s * 1.6);
    const air = Math.exp(-s * 2.4) * 0.35;
    out[0][t] = boom + lp[0].run(rand()) * air; out[1][t] = boom + lp[1].run(rand()) * air;
  }
  return out;
}

function music() {
  const bus = stereo(END + 1);
  const padL = pad();
  const arpL = arp();
  reverb(padL, { wet: 0.45, size: 0.86 });
  reverb(arpL, { wet: 0.5, size: 0.84 });
  const drums = stereo(END + 1), k = kick(), h = hat(), ho = hat(true);
  const kicks = [];
  for (let b = 0; b < 38; b++) {
    const t = HERO + b * BEAT;
    if (t >= barT(9.5)) break;
    kicks.push(t); mixInto(drums, k, 0.9, t);
    if (b >= 8) mixInto(drums, b % 4 === 3 ? ho : h, b % 4 === 3 ? 0.16 : 0.12, t + BEAT / 2);
    if (b >= 16 && b % 2 === 1) mixInto(drums, h, 0.06, t + BEAT / 4 * 3);
  }
  const bass = bassline();
  // Sidechain: pad and bass dip under every kick, the classic "breathing" pulse.
  const duck = new Float32Array(bus[0].length).fill(1);
  for (const t0 of kicks) {
    const s = Math.floor(t0 * SR);
    for (let t = 0; t < 0.3 * SR && s + t < duck.length; t++) duck[s + t] = Math.min(duck[s + t], 1 - 0.55 * Math.exp((-t / SR) * 11));
  }
  for (let c = 0; c < 2; c++) for (let t = 0; t < bus[0].length; t++) {
    bus[c][t] = padL[c][t] * 1.0 * duck[t] + arpL[c][t] * 0.9 + bass[c][t] * 0.55 * duck[t] + drums[c][t] * 0.75;
  }
  mixInto(bus, riser(BAR / 2 + 0.05), 0.18, barT(9.5));
  const imp = impact(); reverb(imp, { wet: 0.35, size: 0.88, damp: 0.5 });
  mixInto(bus, imp, 0.95, OUTRO);
  // Fade the tail to silence with the picture.
  const f0 = Math.floor((END - 1.2) * SR), f1 = Math.floor(END * SR);
  for (let c = 0; c < 2; c++) for (let t = f0; t < bus[c].length; t++) bus[c][t] *= t >= f1 ? 0 : (1 - (t - f0) / (f1 - f0)) ** 2;
  // Gentle bus glue and soft clip.
  for (let c = 0; c < 2; c++) for (let t = 0; t < bus[c].length; t++) bus[c][t] = Math.tanh(bus[c][t] * 1.3);
  return [bus[0].slice(0, f1), bus[1].slice(0, f1)];
}

// ---------- sound effects ----------
function whoosh() {
  const len = 1.0, out = stereo(len + 0.8), bp = [new Biquad(), new Biquad()], lp = [new Biquad(), new Biquad()];
  for (let t = 0; t < len * SR; t++) {
    const p = t / (len * SR);
    const shape = p < 0.55 ? (p / 0.55) ** 2.4 : Math.exp(-(p - 0.55) * 9);
    if (t % 32 === 0) {
      const f = 250 * 2 ** (4 * Math.sin(Math.PI * Math.min(1, p / 0.9)));
      bp.forEach((b) => b.set("bandpass", f, 1.1)); lp.forEach((b) => b.set("lowpass", f * 2.2, 0.7));
    }
    const pan = Math.min(1, p * 1.25);
    const n = rand();
    out[0][t] = lp[0].run(bp[0].run(n)) * shape * (1.15 - pan * 0.6);
    out[1][t] = lp[1].run(bp[1].run(n)) * shape * (0.55 + pan * 0.6);
  }
  reverb(out, { wet: 0.4, size: 0.78, damp: 0.5 });
  return out;
}

function tick() {
  const out = stereo(0.4);
  for (let t = 0; t < 0.05 * SR; t++) {
    const s = t / SR;
    const v = Math.sin(2 * Math.PI * 1900 * s) * Math.exp(-s * 140) + Math.sin(2 * Math.PI * 3400 * s) * Math.exp(-s * 260) * 0.4 + rand() * Math.exp(-s * 900) * 0.3;
    out[0][t] = v; out[1][t] = v;
  }
  reverb(out, { wet: 0.25, size: 0.7, damp: 0.6 });
  return out;
}

function shimmer() {
  const out = stereo(3.5);
  [86, 93, 97, 100, 105].forEach((m, i) => {
    const n = pluckNote(m, 1.6);
    const pan = 0.6 + i * 0.2;
    mixInto(out, [n[0].map((x) => x * (2 - pan)), n[1].map((x) => x * pan)], 0.3, i * 0.07);
  });
  reverb(out, { wet: 0.7, size: 0.9, damp: 0.2 });
  return out;
}

function swell() {
  // Soft reversed-cymbal style swell leading into the first frame of the logo.
  const len = 1.4, out = stereo(len), hp = [new Biquad(), new Biquad()];
  hp.forEach((b) => b.set("highpass", 2500, 0.7));
  for (let t = 0; t < out[0].length; t++) {
    const p = t / out[0].length, env = p ** 3 * (p > 0.97 ? (1 - p) / 0.03 : 1);
    out[0][t] = hp[0].run(rand()) * env; out[1][t] = hp[1].run(rand()) * env;
  }
  return out;
}

writeWav("music.wav", music(), 0.9);
writeWav("whoosh.wav", whoosh());
writeWav("tick.wav", tick());
writeWav("shimmer.wav", shimmer());
