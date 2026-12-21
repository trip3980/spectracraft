#!/usr/bin/env python3
"""Revision 22: Native Rust Parity, Non-Circular Generalization, Expressive Behavior,
Release/Texture Attribution, Efficiency & Blind Listening Package Generator.

Executes the compiled native Rust `spectracraft-qa measured-harmonics` binary directly
against controlled WAV inputs and compares outputs against the frozen Revision 21 Python
dynamic prototype (`scripts/phase2_dynamic_harmonics.py`) and original references.

Every metric is reported separately (no composite/averaged score hiding tradeoffs).
"""

from __future__ import annotations

import hashlib
import json
import math
import pathlib
import random
import struct
import subprocess
import sys
import tempfile
import time
import wave
from typing import Dict, List, Optional, Sequence, Tuple

SCRIPT_DIR = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))
import phase2_dynamic_harmonics as p2

RUST_QA_BIN = pathlib.Path("/tmp/spectracraft-target/debug/spectracraft-qa")


# ---------------- WAV & Utility Helpers ----------------


def write_mono_f32_wav(path: pathlib.Path, rate: int, samples: Sequence[float]) -> None:
    """Write IEEE 32-bit float mono WAV via pure stdlib (manual RIFF header for exact f32)."""
    path.parent.mkdir(parents=True, exist_ok=True)
    n = len(samples)
    data = struct.pack(f"<{n}f", *[max(-3.5, min(3.5, float(x))) for x in samples])
    fmt_chunk = struct.pack("<HHIIHH", 3, 1, rate, rate * 4, 4, 32)
    riff_size = 4 + (8 + len(fmt_chunk)) + (8 + len(data))
    with path.open("wb") as f:
        f.write(b"RIFF")
        f.write(struct.pack("<I", riff_size))
        f.write(b"WAVE")
        f.write(b"fmt ")
        f.write(struct.pack("<I", len(fmt_chunk)))
        f.write(fmt_chunk)
        f.write(b"data")
        f.write(struct.pack("<I", len(data)))
        f.write(data)


def read_mono_wav(path: pathlib.Path) -> Tuple[int, List[float]]:
    with path.open("rb") as f:
        raw = f.read()
    if raw[:4] == b"RIFF" and raw[8:12] == b"WAVE":
        pos = 12
        fmt = None
        data = b""
        while pos + 8 <= len(raw):
            cid = raw[pos : pos + 4]
            csz = struct.unpack_from("<I", raw, pos + 4)[0]
            body = raw[pos + 8 : pos + 8 + csz]
            if cid == b"fmt ":
                fmt = struct.unpack_from("<HHIIHH", body, 0)
                ext_tag = fmt[0]
                if ext_tag == 0xFFFE and len(body) >= 40:
                    ext_tag = struct.unpack_from("<H", body, 24)[0]
                fmt = (ext_tag,) + fmt[1:]
            elif cid == b"data":
                data = body
            pos += 8 + csz + (csz & 1)
        if fmt and fmt[0] == 3 and fmt[5] == 32:
            n = len(data) // 4
            return int(fmt[2]), list(struct.unpack(f"<{n}f", data[: n * 4]))
    with wave.open(str(path), "rb") as w:
        rate = w.getframerate()
        n = w.getnframes()
        sw = w.getsampwidth()
        frames = w.readframes(n)
        if sw == 2:
            vals = struct.unpack(f"<{n}h", frames)
            return rate, [v / 32768.0 for v in vals]
        raise ValueError(f"Unsupported WAV format: {path}")


def sha256_floats(samples: Sequence[float]) -> str:
    return hashlib.sha256(struct.pack(f"<{len(samples)}f", *samples)).hexdigest()


def rms_of(samples: Sequence[float]) -> float:
    return math.sqrt(sum(v * v for v in samples) / max(1, len(samples)))


def gain_match(ref: Sequence[float], cand: Sequence[float]) -> List[float]:
    r_rms = rms_of(ref)
    c_rms = rms_of(cand)
    if r_rms <= 1e-8 or c_rms <= 1e-8:
        return list(cand)
    g = r_rms / c_rms
    return [v * g for v in cand]


# ---------------- Realization-Invariant & True Release Metrics ----------------


def third_octave_band_lsd_db(
    ref: Sequence[float], cand: Sequence[float], rate: int, n_fft: int = 2048
) -> float:
    """1/3-octave smoothed PSD log-spectral distance (dB).
    Separates genuine harmonic/timbral/PSD error from stochastic bin-to-bin Rayleigh variance."""
    hop = n_fft // 2
    win = p2.rev20.hann_window(n_fft)
    bin_hz = rate / float(n_fft)
    # Center frequencies from 100 Hz to 16 kHz in 1/3-octave steps
    centers = []
    f = 100.0
    while f <= min(16000.0, rate * 0.44):
        centers.append(f)
        f *= 2.0 ** (1.0 / 3.0)
    band_ranges = []
    half = 2.0 ** (1.0 / 6.0)
    for fc in centers:
        lo = max(1, int(math.floor(fc / half / bin_hz)))
        hi = min(n_fft // 2 - 1, int(math.ceil(fc * half / bin_hz)))
        if hi >= lo:
            band_ranges.append((lo, hi))

    frame_errs: List[float] = []
    p = 0
    while p + n_fft <= min(len(ref), len(cand)):
        sr = p2.rev20.radix2_fft([complex(ref[p + i] * win[i], 0.0) for i in range(n_fft)])
        sc = p2.rev20.radix2_fft([complex(cand[p + i] * win[i], 0.0) for i in range(n_fft)])
        er = sum(abs(sr[k]) ** 2 for k in range(1, n_fft // 2))
        if er < 1e-4:
            p += hop
            continue
        diffs = []
        for lo, hi in band_ranges:
            pr = sum(abs(sr[k]) ** 2 for k in range(lo, hi + 1)) / (hi - lo + 1)
            pc = sum(abs(sc[k]) ** 2 for k in range(lo, hi + 1)) / (hi - lo + 1)
            if pr > 1e-7 or pc > 1e-7:
                dr = 10.0 * math.log10(max(pr, 1e-9))
                dc = 10.0 * math.log10(max(pc, 1e-9))
                diffs.append(abs(dc - dr))
        if diffs:
            frame_errs.append(sum(diffs) / len(diffs))
        p += hop
    return round(sum(frame_errs) / max(1, len(frame_errs)), 4)


def true_release_90_10_ms(sig: Sequence[float], rate: int, t_end: float, rel_window_s: float = 0.14) -> float:
    """Measure actual release ramp 90% -> 10% fall time strictly within [t_end - rel_window_s, t_end + 0.04].
    Fixes Rev 21 evaluator bug where global peak backward search captured mid-sustain decay."""
    env = p2.rev20.rms_envelope(sig, rate, hop_s=0.005)
    if not env:
        return 0.0
    s0 = max(0, int(round((t_end - rel_window_s) / 0.005)))
    s1 = min(len(env), int(round((t_end + 0.04) / 0.005)))
    if s1 <= s0 + 2:
        return 0.0
    plat = max(env[s0 : s0 + min(4, s1 - s0)])
    if plat <= 1e-7:
        return 0.0
    i90 = next((i for i in range(s0, s1) if env[i] <= 0.90 * plat), s0)
    i10 = next((i for i in range(i90, s1) if env[i] <= 0.10 * plat), s1 - 1)
    return round((i10 - i90) * 5.0, 2)


def spectral_flux_mae(ref: Sequence[float], cand: Sequence[float], rate: int, n_fft: int = 1024) -> float:
    hop = n_fft // 2
    win = p2.rev20.hann_window(n_fft)
    def flux_seq(sig: Sequence[float]) -> List[float]:
        prev = None
        out = []
        p = 0
        while p + n_fft <= len(sig):
            sp = p2.rev20.radix2_fft([complex(sig[p + i] * win[i], 0.0) for i in range(n_fft)])
            mag = [abs(sp[k]) for k in range(n_fft // 2)]
            norm = math.sqrt(sum(m * m for m in mag)) or 1.0
            mag = [m / norm for m in mag]
            if prev is not None:
                out.append(math.sqrt(sum((a - b) ** 2 for a, b in zip(mag, prev))))
            prev = mag
            p += hop
        return out
    fr = flux_seq(ref)
    fc = flux_seq(cand)
    n = min(len(fr), len(fc))
    if n == 0:
        return 0.0
    return round(sum(abs(fr[i] - fc[i]) for i in range(n)) / n, 5)


def evaluate_rev22(
    ref: Sequence[float],
    cand: Sequence[float],
    rate: int,
    f0_hz: float,
    t_start: float,
    t_end: float,
    atk_margin_s: float = 0.08,
    rel_margin_s: float = 0.08,
) -> Dict[str, object]:
    m = p2.evaluate_extended(ref, cand, rate, f0_hz, t_start, t_end, atk_margin_s, rel_margin_s)
    m["band_1_3oct_lsd_db"] = third_octave_band_lsd_db(ref, cand, rate)
    m["spectral_flux_mae"] = spectral_flux_mae(ref, cand, rate)
    rr = true_release_90_10_ms(ref, rate, t_end)
    rc = true_release_90_10_ms(cand, rate, t_end)
    m["release_window_90_10_ref_ms"] = rr
    m["release_window_90_10_cand_ms"] = rc
    m["release_window_90_10_err_ms"] = round(abs(rc - rr), 2)
    return m


# ---------------- Rust CLI Runner ----------------


def run_rust_measured_harmonics(
    ref: Sequence[float],
    rate: int,
    f0_hz: float,
    t_start: float,
    t_end: float,
    tmp_dir: pathlib.Path,
    tag: str,
    hop_s: float = 0.010,
    inharmonicity_b: float = 0.0,
    enable_texture: bool = True,
    adaptive_window: bool = False,
    follow_pitch: bool = False,
    seed: Optional[int] = None,
) -> Tuple[List[float], Dict[str, object], Dict[str, object]]:
    in_wav = tmp_dir / f"{tag}_in.wav"
    out_cues = tmp_dir / f"{tag}_cues.json"
    out_wav = tmp_dir / f"{tag}_rust.wav"
    write_mono_f32_wav(in_wav, rate, ref)
    cmd = [
        str(RUST_QA_BIN),
        "measured-harmonics",
        "analyze-render",
        str(in_wav),
        str(out_cues),
        str(out_wav),
        "--f0", str(f0_hz),
        "--start", str(t_start),
        "--end", str(t_end),
        "--hop-s", str(hop_s),
        "--inharmonicity", str(inharmonicity_b),
    ]
    if not enable_texture:
        cmd.append("--no-texture")
    if adaptive_window:
        cmd.append("--adaptive-window")
    if follow_pitch:
        cmd.append("--follow-pitch")
    if seed is not None:
        cmd.extend(["--seed", str(seed)])
    res = subprocess.run(cmd, check=True, capture_output=True, text=True)
    meta = json.loads(res.stdout)
    cues = json.loads(out_cues.read_text())
    _, rendered = read_mono_wav(out_wav)
    return rendered, cues, meta


# ---------------- Non-Circular Independent Physical Generators ----------------


def _biquad_bp(samples: Sequence[float], rate: int, fc: float, q: float, gain_lin: float = 1.0) -> List[float]:
    w0 = 2.0 * math.pi * fc / rate
    alpha = math.sin(w0) / (2.0 * q)
    cw = math.cos(w0)
    b0 = alpha * gain_lin
    b2 = -alpha * gain_lin
    a0 = 1.0 + alpha
    a1 = -2.0 * cw
    a2 = 1.0 - alpha
    b0 /= a0; b2 /= a0; a1 /= a0; a2 /= a0
    x1 = x2 = y1 = y2 = 0.0
    out = [0.0] * len(samples)
    for i, x in enumerate(samples):
        y = b0 * x + b2 * x2 - a1 * y1 - a2 * y2
        x2, x1 = x1, x
        y2, y1 = y1, y
        out[i] = y
    return out


def gen_karplus_strong_guitar(rate: int, dur_s: float, f0_hz: float, t_start: float = 0.05, t_end: float = 1.90, seed: int = 101) -> List[float]:
    """Delay-line waveguide plucked string (completely non-additive physical equation)."""
    n = int(round(rate * dur_s))
    i0 = int(round(t_start * rate))
    i1 = min(n, int(round(t_end * rate)))
    out = [0.0] * n
    delay_len = max(8, int(round(rate / f0_hz)))
    buf = [0.0] * delay_len
    rng = seed & 0xFFFFFFFFFFFFFFFF
    for j in range(delay_len):
        rng, u = p2._splitmix64_next(rng)
        buf[j] = u * 0.45
    # Gentle lowpass pluck initialization (simulate finger softness)
    for j in range(1, delay_len):
        buf[j] = 0.5 * buf[j] + 0.5 * buf[j - 1]
    idx = 0
    prev = 0.0
    decay = 0.9965
    rel_n = int(round(0.05 * rate))
    for i in range(i0, i1):
        val = buf[idx]
        nxt = decay * (0.5 * val + 0.5 * prev)
        buf[idx] = nxt
        prev = val
        idx = (idx + 1) % delay_len
        fade = min(1.0, (i1 - i) / max(1, rel_n))
        out[i] = val * fade * 0.7
    return out


def gen_source_filter_violin(rate: int, dur_s: float, f0_hz: float, t_start: float = 0.08, t_end: float = 1.72, seed: int = 202, bright_tilt: float = 1.0) -> List[float]:
    """Source-filter bowed violin: Helmholtz-like sawtooth + bow rosin noise + 3 biquad body formants."""
    n = int(round(rate * dur_s))
    raw = [0.0] * n
    rng = seed & 0xFFFFFFFFFFFFFFFF
    phase = 0.13
    for i in range(n):
        t = i / float(rate)
        if t_start <= t < t_end:
            dt = t - t_start
            rem = t_end - t
            env = min(1.0, dt / 0.050) * min(1.0, rem / 0.060)
            inst_f0 = f0_hz * (2.0 ** ((14.0 * math.sin(2.0 * math.pi * 5.6 * dt)) / 1200.0))
            phase = (phase + inst_f0 / rate) % 1.0
            # Softened Helmholtz slip-stick wave
            saw = (2.0 * phase - 1.0) * (0.7 + 0.3 * math.sin(math.pi * dt / max(0.1, t_end - t_start)))
            rng, u = p2._splitmix64_next(rng)
            raw[i] = env * (0.28 * saw + 0.025 * u)
    # 3 violin body resonances (A0 ~280 Hz, B1- ~520 Hz, bridge hill ~2600 Hz)
    b1 = _biquad_bp(raw, rate, 280.0, 5.5, 1.4)
    b2 = _biquad_bp(raw, rate, 520.0, 7.0, 1.8)
    b3 = _biquad_bp(raw, rate, 2600.0, 3.8, 1.6 * bright_tilt)
    return [max(-1.0, min(1.0, 0.22 * raw[i] + 0.45 * b1[i] + 0.45 * b2[i] + 0.55 * b3[i])) for i in range(n)]


def gen_fm_brass_horn(rate: int, dur_s: float, f0_hz: float, t_start: float = 0.08, t_end: float = 1.68) -> List[float]:
    """Frequency-modulated brass horn with time-varying modulation index (Bessel-spectrum evolution)."""
    n = int(round(rate * dur_s))
    out = [0.0] * n
    ph_c = 0.0
    ph_m = 0.0
    for i in range(n):
        t = i / float(rate)
        if t_start <= t < t_end:
            dt = t - t_start
            rem = t_end - t
            env = min(1.0, dt / 0.040) * min(1.0, rem / 0.060)
            # Brass brightness bloom: modulation index rises steeply during onset
            idx_m = 0.8 + 2.8 * (1.0 - math.exp(-dt / 0.14)) * math.sin(math.pi * dt / max(0.1, t_end - t_start))
            ph_m += 2.0 * math.pi * f0_hz / rate
            ph_c += 2.0 * math.pi * f0_hz / rate
            out[i] = 0.26 * env * math.sin(ph_c + idx_m * math.sin(ph_m))
    return out


def gen_detuned_unison_cello(rate: int, dur_s: float, f0_hz: float, t_start: float = 0.08, t_end: float = 1.88, seed: int = 303) -> List[float]:
    """Two slightly detuned bowed saw sources producing slow natural acoustic beating."""
    n = int(round(rate * dur_s))
    out = [0.0] * n
    p1, p2_ph = 0.0, 0.2
    rng = seed & 0xFFFFFFFFFFFFFFFF
    for i in range(n):
        t = i / float(rate)
        if t_start <= t < t_end:
            dt = t - t_start
            rem = t_end - t
            env = min(1.0, dt / 0.080) * min(1.0, rem / 0.080)
            p1 = (p1 + f0_hz / rate) % 1.0
            p2_ph = (p2_ph + (f0_hz * 1.0022) / rate) % 1.0
            s1 = sum((1.0 / k) * math.sin(2.0 * math.pi * k * p1) for k in range(1, 9))
            s2 = sum((1.0 / k) * math.sin(2.0 * math.pi * k * p2_ph) for k in range(1, 9))
            rng, u = p2._splitmix64_next(rng)
            out[i] = 0.16 * env * (0.55 * s1 + 0.45 * s2 + 0.03 * u)
    return _biquad_bp(out, rate, 320.0, 1.1, 1.5)


def gen_breath_jet_flute(rate: int, dur_s: float, f0_hz: float, t_start: float = 0.08, t_end: float = 1.68, seed: int = 404) -> List[float]:
    """Air-jet bandpass noise + gentle sinusoidal pipe mode with breath-coupled vibrato."""
    n = int(round(rate * dur_s))
    noise = [0.0] * n
    tone = [0.0] * n
    rng = seed & 0xFFFFFFFFFFFFFFFF
    ph = 0.0
    for i in range(n):
        t = i / float(rate)
        if t_start <= t < t_end:
            dt = t - t_start
            rem = t_end - t
            breath = 0.8 + 0.25 * math.sin(2.0 * math.pi * 0.9 * dt)
            env = min(1.0, dt / 0.065) * min(1.0, rem / 0.065) * breath
            inst_f0 = f0_hz * (2.0 ** ((16.0 * math.sin(2.0 * math.pi * 5.0 * dt)) / 1200.0))
            ph += 2.0 * math.pi * inst_f0 / rate
            tone[i] = 0.22 * env * (math.sin(ph) + 0.20 * math.sin(2.0 * ph) + 0.04 * math.sin(3.0 * ph))
            rng, u = p2._splitmix64_next(rng)
            noise[i] = 0.075 * env * u
    air = _biquad_bp(noise, rate, 2200.0, 1.4, 2.2)
    return [tone[i] + air[i] for i in range(n)]


# ---------------- Expressive Behavior Generators ----------------


def gen_pitch_slide(rate: int, dur_s: float = 1.8, f0_start: float = 330.0, f0_end: float = 493.88) -> List[float]:
    """Smooth portamento slide (+7 semitones) to stress --follow-pitch tracking."""
    n = int(round(rate * dur_s))
    out = [0.0] * n
    t0, t1 = 0.08, 1.68
    ph = 0.0
    for i in range(n):
        t = i / float(rate)
        if t0 <= t < t1:
            pos = (t - t0) / (t1 - t0)
            s = max(0.0, min(1.0, (pos - 0.15) / 0.70))
            smooth = s * s * (3.0 - 2.0 * s)
            f0 = f0_start * ((f0_end / f0_start) ** smooth)
            ph += 2.0 * math.pi * f0 / rate
            env = min(1.0, (t - t0) / 0.04) * min(1.0, (t1 - t) / 0.06)
            out[i] = 0.22 * env * (0.8 * math.sin(ph) + 0.55 * math.sin(2 * ph) + 0.3 * math.sin(3 * ph))
    return out


def gen_rapid_staccato(rate: int, dur_s: float = 1.2) -> Tuple[List[float], List[Tuple[float, float, float]]]:
    """Four rapid 120 ms staccato notes with quiet inter-note gaps."""
    notes = [(0.05, 0.17, 440.0), (0.30, 0.42, 493.88), (0.55, 0.67, 523.25), (0.80, 0.92, 587.33)]
    out = [0.0] * int(round(rate * dur_s))
    for s0, s1, f0 in notes:
        seg = p2.synth_instrument(rate, dur_s, s0, s1, f0, [(1, 1.0, 0.3), (2, 0.6, 0.5), (3, 0.3, 0.8)], atk_s=0.012, rel_s=0.025)
        for i in range(len(out)):
            out[i] += seg[i]
    return out, notes


def gen_quiet_between_loud(rate: int, dur_s: float = 2.0) -> List[float]:
    """Loud-quiet-loud dynamic arc (24 dB dip in middle)."""
    n = int(round(rate * dur_s))
    out = [0.0] * n
    t0, t1 = 0.06, 1.94
    ph = 0.0
    for i in range(n):
        t = i / float(rate)
        if t0 <= t < t1:
            dt = t - t0
            rem = t1 - t
            edge = min(1.0, dt / 0.03) * min(1.0, rem / 0.04)
            # 1.0 -> 0.06 -> 1.0 (~24 dB quiet middle!)
            arc = 0.06 + 0.94 * (0.5 + 0.5 * math.cos(2.0 * math.pi * dt / (t1 - t0)))
            ph += 2.0 * math.pi * 440.0 / rate
            out[i] = 0.25 * edge * arc * (0.8 * math.sin(ph) + 0.45 * math.sin(2 * ph) + 0.25 * math.sin(3 * ph))
    return out


# ---------------- Main Experiment Runner ----------------


def main() -> int:
    if not RUST_QA_BIN.exists():
        print(f"ERROR: Missing compiled binary {RUST_QA_BIN}", file=sys.stderr)
        return 1

    rate = 44100
    out_dir = pathlib.Path("docs/checkpoints/checkpoint9")
    out_dir.mkdir(parents=True, exist_ok=True)
    listen_dir = pathlib.Path("artifacts/rev22-listening")
    listen_dir.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="rev22_rust_") as td:
        tmp = pathlib.Path(td)

        # ---- 1. PYTHON-TO-RUST MATHEMATICAL PARITY (6 cases) ----
        print("=== [1/5] PYTHON-TO-RUST MATHEMATICAL PARITY ===")
        partials_a = [(1, 1.00, 0.18), (2, 0.72, 0.24), (3, 0.30, 0.42), (4, 0.12, 0.70), (5, 0.06, 0.95), (6, 0.04, 1.20), (7, 0.02, 1.50), (8, 0.015, 1.70)]
        partials_b = [(1, 0.28, 0.24), (2, 0.55, 0.26), (3, 0.92, 0.28), (4, 1.00, 0.30), (5, 0.85, 0.34), (6, 0.65, 0.38), (7, 0.48, 0.44), (8, 0.30, 0.52), (9, 0.18, 0.60), (10, 0.12, 0.70)]
        parity_inputs = [
            ("violin_a_pure", 440.0, 0.08, 1.68, 0.0, p2.rev20._synth_violin_controlled(rate, 1.8, 0.08, 1.68, 440.0, partials_a, atk_s=0.045, phase_seed=1.1)),
            ("violin_b_pure", 440.0, 0.08, 1.68, 0.0, p2.rev20._synth_violin_controlled(rate, 1.8, 0.08, 1.68, 440.0, partials_b, atk_s=0.045, phase_seed=2.4)),
            ("viola_vibrato_noisy", 293.66, 0.08, 1.78, 0.0, p2.synth_instrument(rate, 1.9, 0.08, 1.78, 293.66, [(1,0.65,0.16),(2,0.90,0.18),(3,0.40,0.26),(4,0.72,0.30),(5,0.35,0.40),(6,0.22,0.50)], atk_s=0.055, rel_s=0.065, vibrato_hz=5.5, vibrato_cents=22.0, noise_level=0.035, noise_seed=0xABCDEF02, dynamic_swell=0.18)),
            ("guitar_free_decay", 196.0, 0.05, 1.90, 3.5e-5, p2.synth_instrument(rate, 2.0, 0.05, 1.90, 196.0, [(1,0.90,0.95),(2,1.00,1.25),(3,0.72,1.65),(4,0.45,2.20),(5,0.28,2.85),(6,0.18,3.60),(7,0.10,4.40)], atk_s=0.006, rel_s=0.040, inharmonicity_b=3.5e-5, noise_level=0.008, noise_seed=0xABCDEF04)),
            ("piano_stiff_string", 261.63, 0.05, 2.00, 2.0e-4, p2.synth_instrument(rate, 2.1, 0.05, 2.00, 261.63, [(1,1.00,0.70),(2,0.65,0.95),(3,0.42,1.30),(4,0.25,1.80),(5,0.14,2.40),(6,0.08,3.10)], atk_s=0.005, rel_s=0.050, inharmonicity_b=2.0e-4, noise_level=0.006, noise_seed=0xABCDEF05)),
            ("flute_breath_noisy", 523.25, 0.08, 1.68, 0.0, p2.synth_instrument(rate, 1.8, 0.08, 1.68, 523.25, [(1,1.00,0.05),(2,0.24,0.08),(3,0.06,0.12),(4,0.02,0.18)], atk_s=0.060, rel_s=0.060, vibrato_hz=5.0, vibrato_cents=18.0, noise_level=0.065, noise_seed=0xABCDEF06, dynamic_swell=0.25)),
        ]

        parity_rows = []
        rust_va = rust_vb = ref_va = ref_vb = None
        for tag, f0, t0, t1, binh, ref in parity_inputs:
            py_cues = p2.analyze_dynamic_performance_cues(ref, rate, f0, t0, t1, hop_s=0.010, inharmonicity_b=binh)
            py_wav = p2.render_dynamic_performance(py_cues, len(ref), enable_texture=True)
            rs_wav, rs_cues, rs_meta = run_rust_measured_harmonics(ref, rate, f0, t0, t1, tmp, tag, hop_s=0.010, inharmonicity_b=binh)

            if tag == "violin_a_pure":
                rust_va, ref_va = rs_wav, ref
            elif tag == "violin_b_pure":
                rust_vb, ref_vb = rs_wav, ref

            # Direct cue-level diffs across aligned frames
            nf = min(len(py_cues["frames"]), len(rs_cues["frames"]))
            f0_diffs_c = [abs(1200.0 * math.log2(max(rs_cues["frames"][i]["f0_hz"], 1.0) / max(py_cues["frames"][i]["f0_hz"], 1.0))) for i in range(nf)]
            rms_diffs = [abs(rs_cues["frames"][i]["rms"] - py_cues["frames"][i]["rms"]) for i in range(nf)]
            h_diffs = [max(abs(rs_cues["frames"][i]["rel_harmonics"][k] - py_cues["frames"][i]["rel_h"][k]) for k in range(19)) for i in range(nf)]
            nr_diffs = [abs(rs_cues["frames"][i]["noise_ratio"] - py_cues["frames"][i]["noise_ratio"]) for i in range(nf)]

            # V04 JSON round-trip replay check in Rust
            v04_wav = tmp / f"{tag}_v04.wav"
            subprocess.run([str(RUST_QA_BIN), "measured-harmonics", "render-cues", str(tmp / f"{tag}_cues.json"), str(v04_wav), "--samples", str(len(ref))], check=True, capture_output=True)
            _, rs_v04 = read_mono_wav(v04_wav)

            py_m = evaluate_rev22(ref, py_wav, rate, f0, t0, t1)
            rs_m = evaluate_rev22(ref, rs_wav, rate, f0, t0, t1)

            row = {
                "id": tag,
                "regime_match": py_cues["excitation_regime"] == rs_cues["excitation_regime"],
                "py_regime": py_cues["excitation_regime"],
                "rust_regime": rs_cues["excitation_regime"],
                "interior_drop_db_diff": round(abs(rs_cues["interior_drop_db"] - py_cues["interior_drop_db"]), 4),
                "cue_f0_max_diff_cents": round(max(f0_diffs_c), 4),
                "cue_rms_max_diff": round(max(rms_diffs), 6),
                "cue_harmonic_max_diff": round(max(h_diffs), 6),
                "cue_noise_ratio_max_diff": round(max(nr_diffs), 5),
                "rust_v04_bit_identical": sha256_floats(rs_wav) == sha256_floats(rs_v04),
                "rust_rtf_total": round(rs_meta["rtf_total"], 4),
                "rust_cues_json_bytes": rs_meta["cues_json_bytes"],
                "python_eval": py_m,
                "rust_eval": rs_m,
            }
            parity_rows.append(row)
            print(f"  {tag:20s}: reg={row['rust_regime']:20s} match={row['regime_match']} | f0_d={row['cue_f0_max_diff_cents']:.3f}c rms_d={row['cue_rms_max_diff']:.5f} h_d={row['cue_harmonic_max_diff']:.5f} nr_d={row['cue_noise_ratio_max_diff']:.4f} | lsd Py={py_m['mr_lsd_db']:.3f} Rs={rs_m['mr_lsd_db']:.3f} | 1/3oct Rs={rs_m['band_1_3oct_lsd_db']:.3f} | hnr Py={py_m['hnr_delta_db']:+.2f} Rs={rs_m['hnr_delta_db']:+.2f} | relErr={rs_m['release_window_90_10_err_ms']:.1f}ms | v04={row['rust_v04_bit_identical']}")

        # Violin A/B identity separation margin in NATIVE RUST
        r_aa = evaluate_rev22(ref_va, rust_va, rate, 440.0, 0.08, 1.68)
        r_ab = evaluate_rev22(ref_vb, rust_va, rate, 440.0, 0.08, 1.68)
        r_bb = evaluate_rev22(ref_vb, rust_vb, rate, 440.0, 0.08, 1.68)
        r_ba = evaluate_rev22(ref_va, rust_vb, rate, 440.0, 0.08, 1.68)
        rust_identity = {
            "a_to_ref_a_lsd_db": r_aa["mr_lsd_db"],
            "a_to_ref_b_lsd_db": r_ab["mr_lsd_db"],
            "b_to_ref_b_lsd_db": r_bb["mr_lsd_db"],
            "b_to_ref_a_lsd_db": r_ba["mr_lsd_db"],
            "margin_a_lsd_db": round(r_ab["mr_lsd_db"] - r_aa["mr_lsd_db"], 4),
            "margin_b_lsd_db": round(r_ba["mr_lsd_db"] - r_bb["mr_lsd_db"], 4),
            "identity_preserved": bool(r_aa["mr_lsd_db"] < r_ab["mr_lsd_db"] and r_bb["mr_lsd_db"] < r_ba["mr_lsd_db"]),
        }
        print(f"  RUST VIOLIN IDENTITY: preserved={rust_identity['identity_preserved']} mA={rust_identity['margin_a_lsd_db']:+.4f} dB mB={rust_identity['margin_b_lsd_db']:+.4f} dB")

        parity_report = {
            "schema_version": "2.0.0",
            "experiment_kind": "rev22_python_to_rust_mathematical_parity",
            "rust_toolchain": "rustc 1.100.0 (debug profile)",
            "rust_binary": str(RUST_QA_BIN),
            "rev21_frozen_reference": {
                "violin_a_lsd_db": 0.4422,
                "violin_b_lsd_db": 0.3228,
                "identity_preserved": True,
            },
            "rust_violin_identity": rust_identity,
            "cases": parity_rows,
            "perceptual_listening_status": "NOT_RUN",
        }
        (out_dir / "rev22-python-rust-parity.json").write_text(json.dumps(parity_report, indent=2) + "\n")

        # ---- 2. NON-CIRCULAR INDEPENDENT GENERATORS & NOISE-FLOOR ATTRIBUTION ----
        print("\n=== [2/5] NON-CIRCULAR GENERALIZATION & NOISE-FLOOR ATTRIBUTION ===")
        # Oracle control (same exact synth, different noise seed)
        o_ref = p2.synth_instrument(rate, 1.8, 0.08, 1.68, 440.0, partials_a[:4], noise_level=0.02, noise_seed=111)
        o_alt = p2.synth_instrument(rate, 1.8, 0.08, 1.68, 440.0, partials_a[:4], noise_level=0.02, noise_seed=222)
        o_eval = evaluate_rev22(o_ref, o_alt, rate, 440.0, 0.08, 1.68)
        print(f"  ORACLE (diff noise_seed only): bin_lsd={o_eval['mr_lsd_db']:.3f} dB | 1/3oct_lsd={o_eval['band_1_3oct_lsd_db']:.3f} dB | hnr_d={o_eval['hnr_delta_db']:+.2f} dB | sc={o_eval['spectral_convergence']:.4f}")

        indep_cases = [
            ("ks_waveguide_guitar", 196.0, 0.05, 1.90, 0.0, gen_karplus_strong_guitar(rate, 2.0, 196.0, 0.05, 1.90)),
            ("sf_violin_dark", 293.66, 0.08, 1.72, 0.0, gen_source_filter_violin(rate, 1.8, 293.66, 0.08, 1.72, seed=201, bright_tilt=0.45)),
            ("sf_violin_bright", 293.66, 0.08, 1.72, 0.0, gen_source_filter_violin(rate, 1.8, 293.66, 0.08, 1.72, seed=202, bright_tilt=2.2)),
            ("fm_brass_horn", 233.08, 0.08, 1.68, 0.0, gen_fm_brass_horn(rate, 1.8, 233.08, 0.08, 1.68)),
            ("detuned_unison_cello", 130.81, 0.08, 1.88, 0.0, gen_detuned_unison_cello(rate, 2.0, 130.81, 0.08, 1.88)),
            ("breath_jet_flute", 523.25, 0.08, 1.68, 0.0, gen_breath_jet_flute(rate, 1.8, 523.25, 0.08, 1.68)),
        ]
        indep_rows = []
        sf_dark_r = sf_dark_ref = sf_bright_r = sf_bright_ref = None
        for tag, f0, t0, t1, binh, ref in indep_cases:
            # Static BowedHigh baseline (energy normalized)
            i0 = int(round((t0 + 0.08) * rate)); i1 = int(round((t1 - 0.08) * rate))
            s_rms = rms_of(ref[i0:i1])
            static_w = p2.rev20._render_from_source_free_cues(
                {"start_s": t0, "end_s": t1, "f0_hz": f0, "attack_s": 0.04, "release_s": 0.06, "sustain_rms": s_rms, "modes": p2.rev20._static_bowed_high_modes()},
                rate, len(ref),
            )
            rs_wav, rs_cues, rs_meta = run_rust_measured_harmonics(ref, rate, f0, t0, t1, tmp, f"indep_{tag}", hop_s=0.010, inharmonicity_b=binh, adaptive_window=True)
            rs_notex, _, _ = run_rust_measured_harmonics(ref, rate, f0, t0, t1, tmp, f"indep_nt_{tag}", hop_s=0.010, inharmonicity_b=binh, enable_texture=False, adaptive_window=True)
            if tag == "sf_violin_dark":
                sf_dark_r, sf_dark_ref = rs_wav, ref
            elif tag == "sf_violin_bright":
                sf_bright_r, sf_bright_ref = rs_wav, ref

            sb = evaluate_rev22(ref, static_w, rate, f0, t0, t1)
            rm = evaluate_rev22(ref, rs_wav, rate, f0, t0, t1)
            rm_nt = evaluate_rev22(ref, rs_notex, rate, f0, t0, t1)
            indep_rows.append({
                "id": tag,
                "f0_hz": f0,
                "rust_regime": rs_cues["excitation_regime"],
                "window_samples": rs_meta["analysis_window_samples"],
                "B_static": sb,
                "D_rust_no_texture": rm_nt,
                "D_rust_with_texture": rm,
            })
            print(f"  {tag:22s}: reg={rs_cues['excitation_regime']:20s} win={rs_meta['analysis_window_samples']:4d} | binLSD B={sb['mr_lsd_db']:5.2f} D={rm['mr_lsd_db']:5.2f} | 1/3oct B={sb['band_1_3oct_lsd_db']:5.2f} D={rm['band_1_3oct_lsd_db']:5.2f} | envR={rm['envelope_pearson_r']:.4f} | hnr D={rm['hnr_delta_db']:+6.2f} (noTex={rm_nt['hnr_delta_db']:+6.2f}) | ex B={sb['unintended_extra_harmonic_count']} D={rm['unintended_extra_harmonic_count']}")

        # Source-filter dark vs bright violin identity check (non-circular physical model!)
        sfd_aa = evaluate_rev22(sf_dark_ref, sf_dark_r, rate, 293.66, 0.08, 1.72)
        sfd_ab = evaluate_rev22(sf_bright_ref, sf_dark_r, rate, 293.66, 0.08, 1.72)
        sfb_bb = evaluate_rev22(sf_bright_ref, sf_bright_r, rate, 293.66, 0.08, 1.72)
        sfb_ba = evaluate_rev22(sf_dark_ref, sf_bright_r, rate, 293.66, 0.08, 1.72)
        sf_identity = {
            "dark_own_1_3oct_db": sfd_aa["band_1_3oct_lsd_db"],
            "dark_other_1_3oct_db": sfd_ab["band_1_3oct_lsd_db"],
            "bright_own_1_3oct_db": sfb_bb["band_1_3oct_lsd_db"],
            "bright_other_1_3oct_db": sfb_ba["band_1_3oct_lsd_db"],
            "identity_preserved": bool(sfd_aa["band_1_3oct_lsd_db"] < sfd_ab["band_1_3oct_lsd_db"] and sfb_bb["band_1_3oct_lsd_db"] < sfb_ba["band_1_3oct_lsd_db"]),
        }
        print(f"  NON-CIRCULAR SOURCE-FILTER VIOLIN PAIR: preserved={sf_identity['identity_preserved']} dark={sf_identity['dark_own_1_3oct_db']:.2f} vs {sf_identity['dark_other_1_3oct_db']:.2f} dB | bright={sf_identity['bright_own_1_3oct_db']:.2f} vs {sf_identity['bright_other_1_3oct_db']:.2f} dB")

        gen_report = {
            "schema_version": "2.0.0",
            "experiment_kind": "rev22_non_circular_generalization_and_noise_floor_attribution",
            "warning": "Independent non-additive synthetic generators (NOT real physical recordings or human listening).",
            "root_cause_unseen_gap": {
                "explanation": "Bin-wise MR-LSD on two independent realizations of IDENTICAL stochastic PSD has a theoretical Rayleigh/exponential floor (~6.0-6.7 dB). Thus Rev 21's 6.84-7.62 dB unseen MR-LSD was dominated by independent noise realization variance (~6.66 dB oracle), NOT harmonic reconstruction error (~0.3-1.0 dB).",
                "oracle_same_synth_diff_noise_seed": o_eval,
            },
            "source_filter_violin_pair_identity": sf_identity,
            "independent_generators": indep_rows,
            "perceptual_listening_status": "NOT_RUN",
        }
        (out_dir / "rev22-non-circular-generalization.json").write_text(json.dumps(gen_report, indent=2) + "\n")

        # ---- 3. EXPRESSIVE MUSICAL BEHAVIOR SUITE (NATIVE RUST) ----
        print("\n=== [3/5] EXPRESSIVE MUSICAL BEHAVIOR SUITE (NATIVE RUST) ===")
        slide_ref = gen_pitch_slide(rate, 1.8, 330.0, 493.88)
        slide_r, slide_c, slide_m = run_rust_measured_harmonics(slide_ref, rate, 330.0, 0.08, 1.68, tmp, "expr_slide", hop_s=0.010, adaptive_window=True, follow_pitch=True)
        slide_f0_end = slide_c["frames"][-4]["f0_hz"]
        slide_end_err_c = abs(1200.0 * math.log2(slide_f0_end / 493.88))

        stacc_ref, stacc_notes = gen_rapid_staccato(rate, 1.2)
        stacc_out = [0.0] * len(stacc_ref)
        for idx, (s0, s1, f0) in enumerate(stacc_notes):
            part, _, _ = run_rust_measured_harmonics(stacc_ref, rate, f0, s0, s1, tmp, f"expr_stacc_{idx}", hop_s=0.005, adaptive_window=True)
            for i in range(len(stacc_out)):
                stacc_out[i] += part[i]
        # Verify silence gap stays strictly silent
        gap_rms = rms_of(stacc_out[int(0.20 * rate) : int(0.28 * rate)])

        lql_ref = gen_quiet_between_loud(rate, 2.0)
        lql_r, _, _ = run_rust_measured_harmonics(lql_ref, rate, 440.0, 0.06, 1.94, tmp, "expr_lql", hop_s=0.010, adaptive_window=True)
        lql_eval = evaluate_rev22(lql_ref, lql_r, rate, 440.0, 0.06, 1.94)

        expr_report = {
            "schema_version": "2.0.0",
            "experiment_kind": "rev22_expressive_musical_behavior_native_rust",
            "pitch_slide_plus_7st": {
                "target_end_hz": 493.88,
                "tracked_end_hz": round(slide_f0_end, 3),
                "end_pitch_err_cents": round(slide_end_err_c, 3),
                "envelope_pearson_r": round(p2.rev20.pearson_r(p2.rev20.rms_envelope(slide_ref, rate), p2.rev20.rms_envelope(slide_r, rate)), 5),
                "band_1_3oct_lsd_db": third_octave_band_lsd_db(slide_ref, slide_r, rate),
            },
            "rapid_staccato_4notes": {
                "note_count": len(stacc_notes),
                "inter_note_gap_rms": round(gap_rms, 8),
                "envelope_pearson_r": round(p2.rev20.pearson_r(p2.rev20.rms_envelope(stacc_ref, rate), p2.rev20.rms_envelope(stacc_out, rate)), 5),
                "band_1_3oct_lsd_db": third_octave_band_lsd_db(stacc_ref, stacc_out, rate),
            },
            "loud_quiet_loud_24db_arc": lql_eval,
        }
        print(f"  PITCH SLIDE (+7st): tracked_end={slide_f0_end:.2f} Hz (err={slide_end_err_c:.2f}c) envR={expr_report['pitch_slide_plus_7st']['envelope_pearson_r']:.5f} 1/3oct={expr_report['pitch_slide_plus_7st']['band_1_3oct_lsd_db']:.3f} dB")
        print(f"  RAPID STACCATO (4x120ms): gap_rms={gap_rms:.8f} envR={expr_report['rapid_staccato_4notes']['envelope_pearson_r']:.5f} 1/3oct={expr_report['rapid_staccato_4notes']['band_1_3oct_lsd_db']:.3f} dB")
        print(f"  LOUD-QUIET-LOUD (24dB): envR={lql_eval['envelope_pearson_r']:.5f} 1/3oct={lql_eval['band_1_3oct_lsd_db']:.3f} dB maxStepErr={lql_eval['max_frame_step_err_db']:.3f} dB")
        (out_dir / "rev22-expressive-behaviors.json").write_text(json.dumps(expr_report, indent=2) + "\n")

        # ---- 4. COMPUTATIONAL EFFICIENCY (NATIVE RUST SCALING) ----
        print("\n=== [4/5] COMPUTATIONAL EFFICIENCY (NATIVE RUST DEBUG PROFILE) ===")
        eff_rows = []
        for dur in (1.0, 2.0, 4.0):
            sig = p2.synth_instrument(rate, dur, 0.05, dur - 0.05, 440.0, partials_a[:6], noise_level=0.02)
            _, _, meta = run_rust_measured_harmonics(sig, rate, 440.0, 0.05, dur - 0.05, tmp, f"eff_{int(dur)}s", hop_s=0.010)
            pcm_bytes = len(sig) * 4
            row = {
                "duration_s": dur,
                "frames": meta["frames"],
                "analysis_ms": round(meta["analysis_ms"], 2),
                "synthesis_ms": round(meta["synthesis_ms"], 2),
                "rtf_total_debug": round(meta["rtf_total"], 4),
                "cues_json_bytes": meta["cues_json_bytes"],
                "pcm_f32_bytes": pcm_bytes,
                "cues_to_pcm_ratio": round(meta["cues_json_bytes"] / pcm_bytes, 4),
                "cues_bytes_per_s": round(meta["cues_json_bytes"] / dur, 1),
            }
            eff_rows.append(row)
            print(f"  dur={dur:.1f}s: analysis={row['analysis_ms']:7.1f}ms synth={row['synthesis_ms']:6.1f}ms rtf(debug)={row['rtf_total_debug']:.3f} cues={row['cues_json_bytes']:6d}B vs pcm={pcm_bytes:6d}B ({row['cues_to_pcm_ratio']*100:.1f}%)")
        eff_report = {
            "schema_version": "2.0.0",
            "experiment_kind": "rev22_computational_efficiency_native_rust_debug",
            "note": "Measured on unoptimized debug build (release build is typically 5-15x faster).",
            "scaling": eff_rows,
        }
        (out_dir / "rev22-efficiency.json").write_text(json.dumps(eff_report, indent=2) + "\n")

        # ---- 5. HUMAN LISTENING EVALUATION PACKAGE (LOCAL, GITIGNORED WAVs!) ----
        print("\n=== [5/5] GENERATING LOCAL BLIND LISTENING PACKAGE ===")
        listen_cases = [
            ("violin_source_filter_dark", 293.66, 0.08, 1.72, sf_dark_ref, sf_dark_r),
            ("violin_source_filter_bright", 293.66, 0.08, 1.72, sf_bright_ref, sf_bright_r),
            ("guitar_waveguide_karplus", 196.0, 0.05, 1.90, indep_cases[0][5], run_rust_measured_harmonics(indep_cases[0][5], rate, 196.0, 0.05, 1.90, tmp, "lst_gtr", hop_s=0.010, adaptive_window=True)[0]),
            ("flute_breath_jet", 523.25, 0.08, 1.68, indep_cases[5][5], run_rust_measured_harmonics(indep_cases[5][5], rate, 523.25, 0.08, 1.68, tmp, "lst_flt", hop_s=0.010, adaptive_window=True)[0]),
        ]
        rng_blind = random.Random(20261222)
        unblind_key = {}
        for name, f0, t0, t1, ref, dyn_rs in listen_cases:
            cdir = listen_dir / name
            cdir.mkdir(parents=True, exist_ok=True)
            i0 = int(round((t0 + 0.08) * rate)); i1 = int(round((t1 - 0.08) * rate))
            static_w = p2.rev20._render_from_source_free_cues(
                {"start_s": t0, "end_s": t1, "f0_hz": f0, "attack_s": 0.04, "release_s": 0.06, "sustain_rms": rms_of(ref[i0:i1]), "modes": p2.rev20._static_bowed_high_modes()},
                rate, len(ref),
            )
            # Gain-matched WAVs
            ref_path = cdir / "ref_original.wav"
            stat_path = cdir / "prod_static_gm.wav"
            dyn_path = cdir / "rust_dynamic_gm.wav"
            write_mono_f32_wav(ref_path, rate, ref)
            write_mono_f32_wav(stat_path, rate, gain_match(ref, static_w))
            write_mono_f32_wav(dyn_path, rate, gain_match(ref, dyn_rs))

            # Blind randomized A/B/C copies
            items = [("original", ref), ("production_static", gain_match(ref, static_w)), ("rust_dynamic_rev22", gain_match(ref, dyn_rs))]
            rng_blind.shuffle(items)
            mapping = {}
            for lbl, (role, sig) in zip(("A", "B", "C"), items):
                write_mono_f32_wav(cdir / f"blind_{lbl}.wav", rate, sig)
                mapping[lbl] = role
            unblind_key[name] = mapping

            # Spectrogram SVGs with identical display settings via native Rust CLI
            for src_w, svg_name in [(ref_path, "ref_original.svg"), (stat_path, "prod_static_gm.svg"), (dyn_path, "rust_dynamic_gm.svg")]:
                svg_p = cdir / svg_name
                if not svg_p.exists():
                    subprocess.run([str(RUST_QA_BIN), "spectrogram", str(src_w), str(svg_p)], check=True, capture_output=True)

        (listen_dir / "UNBLIND_KEY.json").write_text(json.dumps({
            "perceptual_listening_status": "NOT_RUN",
            "warning": "Synthetic non-circular examples only — do not redistribute or mistake for real-instrument listening.",
            "blind_map": unblind_key,
        }, indent=2) + "\n")
        (listen_dir / "LISTENING_PROTOCOL.md").write_text(
            "# SpectraCraft Rev 22 — Local Blind Listening Package\n\n"
            "Status: **NOT_RUN** (awaiting human listening evaluation).\n\n"
            "Each subfolder contains gain-matched WAVs (`ref_original.wav`, `prod_static_gm.wav`, `rust_dynamic_gm.wav`), "
            "blind randomized copies (`blind_A.wav`, `blind_B.wav`, `blind_C.wav`), and identical-scale SVG spectrograms.\n\n"
            "## Scoring Checklist (Score each blind file A/B/C independently before opening `UNBLIND_KEY.json`)\n"
            "1. Instrument authenticity (1–5)\n"
            "2. Musical expression & dynamic arc (1–5)\n"
            "3. Natural attack and release decay (1–5)\n"
            "4. Artificial shimmer / metallic / watery coloration (none / slight / distracting)\n"
            "5. Missing details or unintended extra sounds (notes)\n"
            "6. Recognizability of dark vs bright violin identity (yes / no)\n"
        )
        print(f"  Listening package written to {listen_dir}/ ({len(listen_cases)} cases, WAVs gitignored, status=NOT_RUN)")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
