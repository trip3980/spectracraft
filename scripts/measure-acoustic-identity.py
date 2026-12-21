#!/usr/bin/env python3
"""Independent acoustic identity & timbral fidelity evaluator (Phase 2 / Section 6 & 7).

Pure Python stdlib implementation (no numpy/scipy required) so it runs offline in any
environment. Evaluates rendered WAVs (or float lists) strictly from acoustic signal
properties without reading internal synthesizer state:

- Multi-resolution log-spectral distance (LSD, 512 & 2048 Hann windows, dB)
- Spectral convergence (Frobenius norm ratio)
- Per-harmonic amplitude error (dB MAE & max error, harmonics 1..19)
- Per-harmonic decay slope error (dB/s MAE)
- Spectral centroid trajectory error (Hz MAE & relative %)
- Attack-transient 10%-90% RMS rise time error (ms)
- Dynamic RMS envelope Pearson correlation (r)
- Harmonic-to-noise ratio (HNR dB) delta
- Unintended extra upper-harmonic energy (dB)
- A-vs-B acoustic identity separability (is candidate A closer to ref A than to ref B?)

Also provides `--run-controlled-experiment` to execute a reproducible controlled
synthetic Violin A vs. Violin B + Player 1 vs. Player 2 comparison across:
  A. Original reference recording
  B. Current static 19-partial BowedHigh formula (from reperform.rs:8624-8627)
  C. Experimental source-free measured-harmonic renderer (19 partials, phase discarded)
  D. Independent JSON round-trip cues-only replay (V04-style)
"""

from __future__ import annotations

import argparse
import cmath
import hashlib
import json
import math
import pathlib
import struct
import wave
from typing import Dict, List, Optional, Sequence, Tuple


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_floats(samples: Sequence[float]) -> str:
    buf = struct.pack(f"<{len(samples)}f", *samples)
    return sha256_bytes(buf)


def read_wav_mono(path: pathlib.Path) -> Tuple[int, List[float]]:
    with wave.open(str(path), "rb") as w:
        ch = w.getnchannels()
        sr = w.getframerate()
        sw = w.getsampwidth()
        n = w.getnframes()
        raw = w.readframes(n)
    if ch != 1:
        raise ValueError(f"Expected mono WAV, got {ch} channels: {path}")
    if sw == 2:
        vals = struct.unpack(f"<{n}h", raw)
        return sr, [v / 32768.0 for v in vals]
    if sw == 4:
        vals = struct.unpack(f"<{n}i", raw)
        return sr, [v / 2147483648.0 for v in vals]
    raise ValueError(f"Unsupported PCM sample width {sw} bytes in {path}")


def hann_window(n: int) -> List[float]:
    if n <= 1:
        return [1.0] * n
    denom = float(n - 1)
    return [0.5 * (1.0 - math.cos(2.0 * math.pi * i / denom)) for i in range(n)]


def radix2_fft(buf: List[complex]) -> List[complex]:
    n = len(buf)
    if n <= 1:
        return buf
    # Iterative Cooley-Tukey FFT
    a = list(buf)
    j = 0
    for i in range(1, n):
        bit = n >> 1
        while j & bit:
            j ^= bit
            bit >>= 1
        j ^= bit
        if i < j:
            a[i], a[j] = a[j], a[i]
    length = 2
    while length <= n:
        ang = -2.0 * math.pi / length
        wlen = cmath.exp(1j * ang)
        half = length >> 1
        for i in range(0, n, length):
            w = 1.0 + 0.0j
            for k in range(half):
                u = a[i + k]
                v = a[i + k + half] * w
                a[i + k] = u + v
                a[i + k + half] = u - v
                w *= wlen
        length <<= 1
    return a


def stft_mag_frames(samples: Sequence[float], n_fft: int, hop: int) -> List[List[float]]:
    win = hann_window(n_fft)
    win_sum = sum(win) or 1.0
    frames: List[List[float]] = []
    if len(samples) < n_fft:
        padded = list(samples) + [0.0] * (n_fft - len(samples))
        c = radix2_fft([complex(padded[i] * win[i], 0.0) for i in range(n_fft)])
        frames.append([(2.0 / win_sum) * abs(c[k]) for k in range(n_fft // 2 + 1)])
        return frames
    p = 0
    while p + n_fft <= len(samples):
        c = radix2_fft([complex(samples[p + i] * win[i], 0.0) for i in range(n_fft)])
        frames.append([(2.0 / win_sum) * abs(c[k]) for k in range(n_fft // 2 + 1)])
        p += hop
    return frames


def log_spectral_distance_db(
    ref: Sequence[float], cand: Sequence[float], n_fft: int = 1024, hop: int = 512, floor_lin: float = 1e-5
) -> float:
    mr = stft_mag_frames(ref, n_fft, hop)
    mc = stft_mag_frames(cand, n_fft, hop)
    count = min(len(mr), len(mc))
    if count == 0:
        return 0.0
    bins = len(mr[0])
    total = 0.0
    for f in range(count):
        sq = 0.0
        for b in range(bins):
            dr = 20.0 * math.log10(max(mr[f][b], floor_lin))
            dc = 20.0 * math.log10(max(mc[f][b], floor_lin))
            d = dr - dc
            sq += d * d
        total += math.sqrt(sq / bins)
    return total / count


def spectral_convergence(ref: Sequence[float], cand: Sequence[float], n_fft: int = 1024, hop: int = 512) -> float:
    mr = stft_mag_frames(ref, n_fft, hop)
    mc = stft_mag_frames(cand, n_fft, hop)
    count = min(len(mr), len(mc))
    if count == 0:
        return 0.0
    num = 0.0
    den = 0.0
    for f in range(count):
        for r_v, c_v in zip(mr[f], mc[f]):
            d = r_v - c_v
            num += d * d
            den += r_v * r_v
    if den <= 1e-18:
        return 0.0
    return math.sqrt(num) / math.sqrt(den)


def tone_magnitude(samples: Sequence[float], window: Sequence[float], win_sum: float, rate: float, freq_hz: float) -> float:
    if freq_hz <= 0.0 or freq_hz >= rate * 0.49 or win_sum <= 1e-12:
        return 0.0
    step = 2.0 * math.pi * freq_hz / rate
    re = 0.0
    im = 0.0
    for i, s in enumerate(samples):
        w = s * window[i]
        a = i * step
        re += w * math.cos(a)
        im -= w * math.sin(a)
    return (2.0 / win_sum) * math.hypot(re, im)


def rms_envelope(samples: Sequence[float], rate: int, hop_s: float = 0.020) -> List[float]:
    hop = max(16, int(round(hop_s * rate)))
    out: List[float] = []
    p = 0
    while p + hop <= len(samples):
        sq = sum(s * s for s in samples[p : p + hop])
        out.append(math.sqrt(sq / hop))
        p += hop
    return out


def pearson_r(a: Sequence[float], b: Sequence[float]) -> float:
    n = min(len(a), len(b))
    if n < 2:
        return 0.0
    ma = sum(a[:n]) / n
    mb = sum(b[:n]) / n
    num = 0.0
    da = 0.0
    db = 0.0
    for i in range(n):
        xa = a[i] - ma
        xb = b[i] - mb
        num += xa * xb
        da += xa * xa
        db += xb * xb
    if da <= 1e-18 or db <= 1e-18:
        return 0.0
    return num / math.sqrt(da * db)


def attack_10_90_ms(samples: Sequence[float], rate: int) -> float:
    env = rms_envelope(samples, rate, hop_s=0.005)
    if not env:
        return 0.0
    peak = max(env)
    if peak <= 1e-7:
        return 0.0
    lo = 0.10 * peak
    hi = 0.90 * peak
    i_lo = next((i for i, v in enumerate(env) if v >= lo), None)
    if i_lo is None:
        return 0.0
    i_hi = next((i for i in range(i_lo, len(env)) if env[i] >= hi), None)
    if i_hi is None:
        return 0.0
    return (i_hi - i_lo) * 5.0


def spectral_centroid_series(samples: Sequence[float], rate: int, n_fft: int = 1024, hop: int = 512) -> List[float]:
    frames = stft_mag_frames(samples, n_fft, hop)
    df = rate / float(n_fft)
    out: List[float] = []
    for mag in frames:
        den = sum(mag)
        if den <= 1e-7:
            out.append(0.0)
        else:
            out.append(sum(k * df * v for k, v in enumerate(mag)) / den)
    return out


def measure_harmonic_stats(
    samples: Sequence[float], rate: int, f0_hz: float, t_start: float, t_end: float, max_k: int = 19
) -> Dict[str, object]:
    i0 = max(0, int(round(t_start * rate)))
    i1 = min(len(samples), int(round(t_end * rate)))
    seg = samples[i0:i1]
    min_win = max(512, min(4096, int(math.ceil(6.0 * rate / max(f0_hz, 20.0)))))
    win_len = min(len(seg), min_win)
    win = hann_window(win_len)
    wsum = sum(win) or 1.0
    s_off = max(0, (len(seg) - win_len) // 3)
    s_slice = seg[s_off : s_off + win_len]
    can_decay = len(seg) >= win_len * 2
    l_off = max(0, len(seg) - win_len)
    l_slice = seg[l_off : l_off + win_len]
    dt = (l_off - s_off) / float(rate) if can_decay and l_off > s_off else 0.0

    mags: List[float] = []
    noises: List[float] = []
    decays_db_s: List[float] = []
    decays_per_s: List[float] = []
    for k in range(1, max_k + 1):
        fk = k * f0_hz
        if fk >= rate * 0.46:
            mags.append(0.0)
            noises.append(0.0)
            decays_db_s.append(0.0)
            decays_per_s.append(0.0)
            continue
        m = tone_magnitude(s_slice, win, wsum, float(rate), fk)
        n_hi = tone_magnitude(s_slice, win, wsum, float(rate), fk + 0.5 * f0_hz)
        n_lo = tone_magnitude(s_slice, win, wsum, float(rate), fk - 0.5 * f0_hz) if k > 1 else n_hi
        mags.append(m)
        noises.append(0.5 * (n_hi + n_lo))
        if can_decay and dt >= 0.05 and m > 1e-5:
            lm = tone_magnitude(l_slice, win, wsum, float(rate), fk)
            if lm > 1e-6:
                slope_per_s = max(0.0, min(24.0, -math.log(lm / m) / dt))
                decays_per_s.append(slope_per_s)
                decays_db_s.append(20.0 * math.log10(math.e) * slope_per_s)
            else:
                decays_per_s.append(0.0)
                decays_db_s.append(0.0)
        else:
            decays_per_s.append(0.0)
            decays_db_s.append(0.0)

    l2 = math.sqrt(sum(m * m for m in mags)) or 1e-12
    rel = [m / l2 for m in mags]
    tonal_pow = sum(m * m for m in mags)
    noise_pow = sum(n * n for n in noises)
    hnr_db = max(-20.0, min(80.0, 10.0 * math.log10(tonal_pow / max(noise_pow, 1e-18))))
    return {
        "mags": mags,
        "rel_amps": rel,
        "noises": noises,
        "decays_per_s": decays_per_s,
        "decays_db_s": decays_db_s,
        "hnr_db": hnr_db,
        "win_len": win_len,
    }


def evaluate_reconstruction(
    ref: Sequence[float],
    cand: Sequence[float],
    rate: int,
    f0_hz: float,
    t_start: float,
    t_end: float,
    max_k: int = 19,
) -> Dict[str, float]:
    n = min(len(ref), len(cand))
    r_sig = ref[:n]
    c_sig = cand[:n]

    lsd_512 = log_spectral_distance_db(r_sig, c_sig, n_fft=512, hop=256)
    lsd_2048 = log_spectral_distance_db(r_sig, c_sig, n_fft=2048, hop=512)
    mr_lsd = 0.5 * (lsd_512 + lsd_2048)
    spec_conv = spectral_convergence(r_sig, c_sig, n_fft=1024, hop=512)

    hr = measure_harmonic_stats(r_sig, rate, f0_hz, t_start, t_end, max_k=max_k)
    hc = measure_harmonic_stats(c_sig, rate, f0_hz, t_start, t_end, max_k=max_k)

    amp_errs_db: List[float] = []
    decay_errs_db_s: List[float] = []
    extra_energy_db = 0.0
    extra_count = 0
    for r_rel, c_rel, r_d, c_d in zip(hr["rel_amps"], hc["rel_amps"], hr["decays_db_s"], hc["decays_db_s"]):
        if r_rel > 0.015 or c_rel > 0.015:
            err = abs(20.0 * math.log10(max(c_rel, 1e-5)) - 20.0 * math.log10(max(r_rel, 1e-5)))
            amp_errs_db.append(err)
        if r_rel > 0.03 and c_rel > 0.03 and r_d > 0.0 and c_d > 0.0:
            decay_errs_db_s.append(abs(c_d - r_d))
        if r_rel < 0.01 and c_rel > 0.02:
            extra_energy_db += 20.0 * math.log10(c_rel / max(r_rel, 1e-5))
            extra_count += 1

    c_ref = spectral_centroid_series(r_sig, rate)
    c_cand = spectral_centroid_series(c_sig, rate)
    active_cent_err: List[float] = []
    active_cent_pct: List[float] = []
    for a, b in zip(c_ref, c_cand):
        if a > 50.0:
            active_cent_err.append(abs(b - a))
            active_cent_pct.append(100.0 * abs(b - a) / a)

    env_r = pearson_r(rms_envelope(r_sig, rate), rms_envelope(c_sig, rate))
    atk_err_ms = abs(attack_10_90_ms(c_sig, rate) - attack_10_90_ms(r_sig, rate))

    return {
        "mr_lsd_db": round(mr_lsd, 4),
        "lsd_512_db": round(lsd_512, 4),
        "lsd_2048_db": round(lsd_2048, 4),
        "spectral_convergence": round(spec_conv, 4),
        "harmonic_amp_mae_db": round(sum(amp_errs_db) / max(1, len(amp_errs_db)), 4),
        "harmonic_amp_max_db": round(max(amp_errs_db, default=0.0), 4),
        "harmonic_decay_mae_db_s": round(sum(decay_errs_db_s) / max(1, len(decay_errs_db_s)), 4),
        "centroid_mae_hz": round(sum(active_cent_err) / max(1, len(active_cent_err)), 2),
        "centroid_mae_pct": round(sum(active_cent_pct) / max(1, len(active_cent_pct)), 3),
        "attack_10_90_err_ms": round(atk_err_ms, 2),
        "envelope_pearson_r": round(env_r, 5),
        "hnr_delta_db": round(float(hc["hnr_db"]) - float(hr["hnr_db"]), 3),
        "unintended_extra_harmonic_count": extra_count,
        "unintended_extra_harmonic_mean_db": round(extra_energy_db / max(1, extra_count), 3),
    }


def evaluate_identity_separability(
    ref_a: Sequence[float],
    ref_b: Sequence[float],
    cand_a: Sequence[float],
    cand_b: Sequence[float],
    rate: int,
    f0_hz: float,
    t_start: float,
    t_end: float,
) -> Dict[str, object]:
    """Check whether each candidate stays closer to its own original than to the other instrument."""
    aa = evaluate_reconstruction(ref_a, cand_a, rate, f0_hz, t_start, t_end)
    ab = evaluate_reconstruction(ref_b, cand_a, rate, f0_hz, t_start, t_end)
    bb = evaluate_reconstruction(ref_b, cand_b, rate, f0_hz, t_start, t_end)
    ba = evaluate_reconstruction(ref_a, cand_b, rate, f0_hz, t_start, t_end)

    a_closer = (aa["mr_lsd_db"] < ab["mr_lsd_db"]) and (aa["harmonic_amp_mae_db"] < ab["harmonic_amp_mae_db"])
    b_closer = (bb["mr_lsd_db"] < ba["mr_lsd_db"]) and (bb["harmonic_amp_mae_db"] < ba["harmonic_amp_mae_db"])
    return {
        "a_to_ref_a": aa,
        "a_to_ref_b": ab,
        "b_to_ref_b": bb,
        "b_to_ref_a": ba,
        "a_closer_to_own_ref": a_closer,
        "b_closer_to_own_ref": b_closer,
        "identity_preserved": bool(a_closer and b_closer),
        "margin_a_lsd_db": round(ab["mr_lsd_db"] - aa["mr_lsd_db"], 4),
        "margin_b_lsd_db": round(ba["mr_lsd_db"] - bb["mr_lsd_db"], 4),
    }


# ---------------- Controlled Violin A vs B & Player 1 vs 2 Experiment ----------------


def _static_bowed_high_modes() -> List[Tuple[int, float, float]]:
    """Exact mirror of `reperform.rs:8624-8627` (`SourceRegenKind::BowedHigh`)."""
    out = []
    for k in range(1, 20):
        h = float(k)
        w = (1.0 / (h ** 0.82)) * (1.18 if 3 <= k <= 9 else 0.92)
        d = 0.22 + 0.15 * (h ** 0.58)
        out.append((k, w, d))
    return out


def _synth_violin_controlled(
    rate: int,
    dur_s: float,
    t_start: float,
    t_end: float,
    f0_hz: float,
    partials: Sequence[Tuple[int, float, float]],
    atk_s: float = 0.045,
    rel_s: float = 0.060,
    vibrato_hz: float = 0.0,
    vibrato_cents: float = 0.0,
    gain: float = 0.22,
    phase_seed: float = 0.0,
) -> List[float]:
    n = int(round(rate * dur_s))
    out = [0.0] * n
    phase = 0.0
    for i in range(n):
        t = i / float(rate)
        if t < t_start or t >= t_end:
            continue
        dt = t - t_start
        rem = t_end - t
        env = min(1.0, dt / max(atk_s, 1e-4)) * min(1.0, rem / max(rel_s, 1e-4))
        inst_f0 = f0_hz
        if vibrato_hz > 0.0 and vibrato_cents > 0.0:
            inst_f0 = f0_hz * (2.0 ** ((vibrato_cents * math.sin(2.0 * math.pi * vibrato_hz * dt)) / 1200.0))
        phase += 2.0 * math.pi * inst_f0 / float(rate)
        acc = 0.0
        for k, amp, decay_s in partials:
            if k * inst_f0 >= rate * 0.48:
                continue
            acc += amp * math.exp(-decay_s * dt) * math.sin(k * phase + phase_seed + 0.27 * k)
        out[i] = gain * env * acc
    return out


def _render_from_source_free_cues(cues: Dict[str, object], rate: int, n_samples: int) -> List[float]:
    """Source-free renderer (fresh phase = 0, zero original PCM/phase/residual used)."""
    modes = cues["modes"]
    t_start = float(cues["start_s"])
    t_end = float(cues["end_s"])
    f0_hz = float(cues["f0_hz"])
    atk_s = float(cues["attack_s"])
    rel_s = float(cues["release_s"])
    vib_hz = float(cues.get("vibrato_hz", 0.0))
    vib_c = float(cues.get("vibrato_cents", 0.0))
    target_rms = float(cues["sustain_rms"])

    out = _synth_violin_controlled(
        rate=rate,
        dur_s=n_samples / float(rate),
        t_start=t_start,
        t_end=t_end,
        f0_hz=f0_hz,
        partials=[(int(m[0]), float(m[1]), float(m[2])) for m in modes],
        atk_s=atk_s,
        rel_s=rel_s,
        vibrato_hz=vib_hz,
        vibrato_cents=vib_c,
        gain=1.0,
        phase_seed=0.0,  # strictly fresh phase — zero source phase copied
    )
    i0 = int(round((t_start + 0.10) * rate))
    i1 = int(round((t_end - 0.10) * rate))
    seg = out[i0:i1]
    cur_rms = math.sqrt(sum(s * s for s in seg) / max(1, len(seg))) or 1e-12
    scale = target_rms / cur_rms
    return [s * scale for s in out]


def run_controlled_experiment(out_json: Optional[pathlib.Path] = None) -> Dict[str, object]:
    rate = 44100
    dur_s = 1.80
    t_start = 0.08
    t_end = 1.68
    f0_hz = 440.0
    n_samples = int(round(rate * dur_s))

    # Controlled synthetic Violin A (dark/warm body, strong H1-H2, steep upper rolloff)
    partials_a = [
        (1, 1.00, 0.18), (2, 0.72, 0.24), (3, 0.30, 0.42), (4, 0.12, 0.70),
        (5, 0.06, 0.95), (6, 0.04, 1.20), (7, 0.02, 1.50), (8, 0.015, 1.70),
    ]
    # Controlled synthetic Violin B (bright bridge-hill, weak H1, prominent H3-H7, slower upper decay)
    partials_b = [
        (1, 0.28, 0.24), (2, 0.55, 0.26), (3, 0.92, 0.28), (4, 1.00, 0.30),
        (5, 0.85, 0.34), (6, 0.65, 0.38), (7, 0.48, 0.44), (8, 0.30, 0.52),
        (9, 0.18, 0.60), (10, 0.12, 0.70),
    ]

    ref_a = _synth_violin_controlled(rate, dur_s, t_start, t_end, f0_hz, partials_a, atk_s=0.045, phase_seed=1.1)
    ref_b = _synth_violin_controlled(rate, dur_s, t_start, t_end, f0_hz, partials_b, atk_s=0.045, phase_seed=2.4)

    def sustain_rms(sig: Sequence[float]) -> float:
        s = sig[int(round((t_start + 0.10) * rate)) : int(round((t_end - 0.10) * rate))]
        return math.sqrt(sum(v * v for v in s) / max(1, len(s)))

    # B. Static BowedHigh template renderer (current reperform.rs baseline)
    static_modes = _static_bowed_high_modes()
    static_a = _render_from_source_free_cues(
        {"start_s": t_start, "end_s": t_end, "f0_hz": f0_hz, "attack_s": 0.045, "release_s": 0.060, "sustain_rms": sustain_rms(ref_a), "modes": static_modes},
        rate,
        n_samples,
    )
    static_b = _render_from_source_free_cues(
        {"start_s": t_start, "end_s": t_end, "f0_hz": f0_hz, "attack_s": 0.045, "release_s": 0.060, "sustain_rms": sustain_rms(ref_b), "modes": static_modes},
        rate,
        n_samples,
    )

    # C. Experimental measured-harmonic renderer (phase & residual discarded)
    meas_a = measure_harmonic_stats(ref_a, rate, f0_hz, t_start, t_end, max_k=19)
    meas_b = measure_harmonic_stats(ref_b, rate, f0_hz, t_start, t_end, max_k=19)

    cues_a = {
        "schema_version": 1,
        "source_free": True,
        "start_s": t_start,
        "end_s": t_end,
        "f0_hz": f0_hz,
        "attack_s": 0.045,
        "release_s": 0.060,
        "sustain_rms": sustain_rms(ref_a),
        "modes": [(k + 1, meas_a["rel_amps"][k], meas_a["decays_per_s"][k]) for k in range(19)],
    }
    cues_b = {
        "schema_version": 1,
        "source_free": True,
        "start_s": t_start,
        "end_s": t_end,
        "f0_hz": f0_hz,
        "attack_s": 0.045,
        "release_s": 0.060,
        "sustain_rms": sustain_rms(ref_b),
        "modes": [(k + 1, meas_b["rel_amps"][k], meas_b["decays_per_s"][k]) for k in range(19)],
    }
    exp_a = _render_from_source_free_cues(cues_a, rate, n_samples)
    exp_b = _render_from_source_free_cues(cues_b, rate, n_samples)

    # D. Independent JSON round-trip cues-only replay (V04)
    v04_a = _render_from_source_free_cues(json.loads(json.dumps(cues_a)), rate, n_samples)
    v04_b = _render_from_source_free_cues(json.loads(json.dumps(cues_b)), rate, n_samples)

    v04_match_a = sha256_floats(exp_a) == sha256_floats(v04_a)
    v04_match_b = sha256_floats(exp_b) == sha256_floats(v04_b)

    static_sep = evaluate_identity_separability(ref_a, ref_b, static_a, static_b, rate, f0_hz, t_start, t_end)
    exp_sep = evaluate_identity_separability(ref_a, ref_b, exp_a, exp_b, rate, f0_hz, t_start, t_end)

    report = {
        "schema_version": "1.0.0",
        "experiment_kind": "controlled_synthetic_only_real_violin_pair_pending",
        "warning": "Controlled synthetic identity benchmark (NOT a substitute for two real physical violins in Step S6/real-corpus testing).",
        "sample_rate_hz": rate,
        "f0_hz": f0_hz,
        "v04_cues_only_bit_identical": {"violin_a": v04_match_a, "violin_b": v04_match_b},
        "static_bowed_high_renderer": static_sep,
        "experimental_measured_harmonic_renderer": exp_sep,
        "improvement_summary": {
            "violin_a_lsd_reduction_db": round(
                static_sep["a_to_ref_a"]["mr_lsd_db"] - exp_sep["a_to_ref_a"]["mr_lsd_db"], 4
            ),
            "violin_b_lsd_reduction_db": round(
                static_sep["b_to_ref_b"]["mr_lsd_db"] - exp_sep["b_to_ref_b"]["mr_lsd_db"], 4
            ),
            "violin_a_harmonic_mae_reduction_db": round(
                static_sep["a_to_ref_a"]["harmonic_amp_mae_db"] - exp_sep["a_to_ref_a"]["harmonic_amp_mae_db"], 4
            ),
            "violin_b_harmonic_mae_reduction_db": round(
                static_sep["b_to_ref_b"]["harmonic_amp_mae_db"] - exp_sep["b_to_ref_b"]["harmonic_amp_mae_db"], 4
            ),
            "static_identity_preserved": static_sep["identity_preserved"],
            "experimental_identity_preserved": exp_sep["identity_preserved"],
        },
        "perceptual_listening_status": "NOT_RUN",
    }
    if out_json is not None:
        out_json.parent.mkdir(parents=True, exist_ok=True)
        out_json.write_text(json.dumps(report, indent=2) + "\n")
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description="Independent acoustic identity & fidelity evaluator")
    parser.add_argument("--run-controlled-experiment", action="store_true")
    parser.add_argument("--out-json", type=pathlib.Path, default=None)
    parser.add_argument("--ref-wav", type=pathlib.Path, default=None)
    parser.add_argument("--cand-wav", type=pathlib.Path, default=None)
    parser.add_argument("--f0-hz", type=float, default=None)
    parser.add_argument("--start-s", type=float, default=0.05)
    parser.add_argument("--end-s", type=float, default=None)
    args = parser.parse_args()

    if args.run_controlled_experiment:
        rep = run_controlled_experiment(args.out_json)
        print(json.dumps(rep, indent=2))
        return 0

    if args.ref_wav and args.cand_wav and args.f0_hz:
        sr_r, ref = read_wav_mono(args.ref_wav)
        sr_c, cand = read_wav_mono(args.cand_wav)
        if sr_r != sr_c:
            raise ValueError(f"Sample-rate mismatch: {sr_r} vs {sr_c}")
        t_end = args.end_s if args.end_s is not None else min(len(ref), len(cand)) / float(sr_r)
        rep = evaluate_reconstruction(ref, cand, sr_r, args.f0_hz, args.start_s, t_end)
        if args.out_json:
            args.out_json.parent.mkdir(parents=True, exist_ok=True)
            args.out_json.write_text(json.dumps(rep, indent=2) + "\n")
        print(json.dumps(rep, indent=2))
        return 0

    parser.print_help()
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
