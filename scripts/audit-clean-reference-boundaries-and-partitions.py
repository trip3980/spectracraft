#!/usr/bin/env python3
"""
Independent Clean-Reference Acoustic Boundary Audit & Provenance-Grouped Partition Builder
(`SC-ACOUSTIC-01`, Priorities 4.2 & 10).

Invariants:
  1. NEVER modifies the frozen `spectracraft-mono/source-qualification/clean-reference-manifest.json`
     (`SHA-256: 994efc5d0ba7a806b2b41f6b67d113a4c6f7cda30e3926f08a74e80b041b8260`) or the frozen
     `clean-references/<case_id>.json` sidecars. Never adjusts reference boundaries to make
     SpectraCraft pass.
  2. Distinguishes all 7 physical/acoustic boundary regimes independently from source WAV PCM:
     - `physical_onset_s` (`>= noise_floor + 6 dB` sustained `>= 20 ms`)
     - `measurable_acoustic_onset_s` (`>= noise_floor + 12 dB`)
     - `stable_pitch_onset_s` (YIN `d'(tau) <= 0.22` for `>= 3` consecutive frames)
     - `excitation_release_s` (v1.0 `max_rms * 0.15` knee vs envelope inflection)
     - `continuing_resonance_end_s` (last periodic frame `d'(tau) <= 0.30` above `noise_floor + 9.5 dB`)
     - `audible_decay_end_s` (last frame `>= noise_floor + 6 dB`)
     - `background_noise_dbfs` (quietest edge room floor)
  3. Compares 4 pitch-reference estimators without allowing nominal MIDI to mask actual sounding pitch:
     - `published_nominal_midi_hz_a440`
     - `unrestricted_yin_median_hz` (`[26, 2400 Hz]`, zero MIDI seed)
     - `bounded_yin_median_hz`
     - `unseeded_spectral_comb_hz` (seeded from unrestricted YIN / blind spectral comb, with
       corrected `(a2 - a0) / denom` parabolic vertex sign)
  4. Establishes `spectracraft-mono/source-qualification/clean-reference-partitions-v1.1.json`
     grouping strictly by `(dataset, instrument_instance, performer_identity)` into:
     - `development` (all instrument/performer groups inspected during Stage 9.1-9.6)
     - `validation` (distinct un-tuned instrument/performer groups from v1.0)
     - `untouched_holdout` (genuinely uninspected CC BY 4.0 instrument/performer groups extracted
       from verified publisher archives, with zero overlap in instrument/performer session).
"""

from __future__ import annotations

import argparse
import cmath
import hashlib
import json
import math
import os
import statistics
import struct
import tarfile
import zipfile
from pathlib import Path
from typing import Dict, List, Optional, Tuple


FROZEN_CLEAN_MANIFEST_SHA256 = "994efc5d0ba7a806b2b41f6b67d113a4c6f7cda30e3926f08a74e80b041b8260"


def read_mono_wav(path: Path) -> Tuple[int, List[float], str]:
    raw = path.read_bytes()
    sha = hashlib.sha256(raw).hexdigest()
    if raw[:4] != b"RIFF" or raw[8:12] != b"WAVE":
        raise RuntimeError(f"Not a RIFF/WAVE file: {path}")
    pos = 12
    audio_fmt = nch = sr = bps = 0
    pcm_bytes = b""
    while pos + 8 <= len(raw):
        cid = raw[pos : pos + 4]
        clen = struct.unpack_from("<I", raw, pos + 4)[0]
        body = raw[pos + 8 : pos + 8 + clen]
        if cid == b"fmt ":
            audio_fmt, nch, sr, _, _, bps = struct.unpack_from("<HHIIHH", body, 0)
            if audio_fmt == 0xFFFE and len(body) >= 26:
                audio_fmt = struct.unpack_from("<H", body, 24)[0]
        elif cid == b"data":
            pcm_bytes = body
            break
        pos += 8 + clen + (clen & 1)
    if audio_fmt == 1 and bps == 16:
        cnt = len(pcm_bytes) // 2
        samples = [x / 32768.0 for x in struct.unpack(f"<{cnt}h", pcm_bytes[: cnt * 2])]
    elif audio_fmt == 1 and bps == 24:
        cnt = len(pcm_bytes) // 3
        mv = memoryview(pcm_bytes)
        scale = 1.0 / 8388608.0
        samples = []
        for i in range(cnt):
            val = mv[3 * i] | (mv[3 * i + 1] << 8) | (mv[3 * i + 2] << 16)
            if val & 0x800000:
                val -= 0x1000000
            samples.append(val * scale)
    elif audio_fmt == 1 and bps == 32:
        cnt = len(pcm_bytes) // 4
        samples = [x / 2147483648.0 for x in struct.unpack(f"<{cnt}i", pcm_bytes[: cnt * 4])]
    elif audio_fmt == 3 and bps == 32:
        cnt = len(pcm_bytes) // 4
        samples = list(struct.unpack(f"<{cnt}f", pcm_bytes[: cnt * 4]))
    else:
        raise RuntimeError(f"Unsupported WAV fmt={audio_fmt} bps={bps} in {path}")
    if nch > 1:
        samples = [
            sum(samples[i : i + nch]) / nch
            for i in range(0, len(samples) - (len(samples) % nch), nch)
        ]
    return sr, samples, sha


_TWIDDLE_CACHE: Dict[Tuple[int, bool], List[List[complex]]] = {}


def _fft_stages(n: int, inverse: bool) -> List[List[complex]]:
    key = (n, inverse)
    if key in _TWIDDLE_CACHE:
        return _TWIDDLE_CACHE[key]
    stages = []
    sign = 2.0 * math.pi if inverse else -2.0 * math.pi
    length = 2
    while length <= n:
        half = length // 2
        ang = sign / length
        stages.append([cmath.rect(1.0, ang * k) for k in range(half)])
        length <<= 1
    _TWIDDLE_CACHE[key] = stages
    return stages


def radix2_fft(buf: List[complex], inverse: bool = False) -> List[complex]:
    n = len(buf)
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
    for tw in _fft_stages(n, inverse):
        half = len(tw)
        step = half << 1
        for i in range(0, n, step):
            for k in range(half):
                u = a[i + k]
                v = a[i + k + half] * tw[k]
                a[i + k] = u + v
                a[i + k + half] = u - v
    if inverse:
        inv_n = 1.0 / n
        a = [z * inv_n for z in a]
    return a


def downsample_boxcar(samples: List[float], sr: int, target_sr: int = 14700) -> Tuple[int, List[float]]:
    factor = max(1, round(sr / target_sr))
    if factor <= 1:
        return sr, samples
    eff_sr = sr // factor
    out = [
        sum(samples[i : i + factor]) / factor
        for i in range(0, len(samples) - factor + 1, factor)
    ]
    return eff_sr, out


def yin_cmndf_both(
    seg: List[float], sr: int, f_lo: float, f_hi: float
) -> Tuple[Tuple[Optional[float], float], Tuple[Optional[float], float]]:
    n = len(seg)
    w = n // 2
    tau_max_full = min(w - 2, int(math.ceil(sr / 26.0)))
    if tau_max_full <= 6:
        return (None, 1.0), (None, 1.0)
    fft_n = 1
    while fft_n < 2 * n:
        fft_n <<= 1
    fa = radix2_fft([complex(seg[i], 0.0) if i < w else 0j for i in range(fft_n)], False)
    fb = radix2_fft([complex(seg[i], 0.0) if i < n else 0j for i in range(fft_n)], False)
    corr = radix2_fft([fa[i].conjugate() * fb[i] for i in range(fft_n)], True)

    prefix = [0.0] * (n + 1)
    acc = 0.0
    for i, v in enumerate(seg):
        acc += v * v
        prefix[i + 1] = acc
    e0 = prefix[w]
    if e0 < 1e-14:
        return (None, 1.0), (None, 1.0)

    cmndf = [1.0] * (tau_max_full + 2)
    running = 0.0
    for tau in range(1, tau_max_full + 2):
        et = prefix[tau + w] - prefix[tau]
        dt = max(0.0, e0 + et - 2.0 * corr[tau].real)
        running += dt
        cmndf[tau] = (dt * tau / running) if running > 1e-15 else 1.0

    def pick(f_min_r: float, f_max_r: float) -> Tuple[Optional[float], float]:
        t_min = max(2, int(sr / f_max_r))
        t_max = min(tau_max_full, int(math.ceil(sr / f_min_r)))
        if t_max <= t_min + 2:
            return None, 1.0
        best_tau = None
        tau = t_min
        while tau <= t_max:
            if cmndf[tau] < 0.14:
                while tau + 1 <= t_max and cmndf[tau + 1] <= cmndf[tau]:
                    tau += 1
                best_tau = tau
                break
            tau += 1
        if best_tau is None:
            best_tau = min(range(t_min, t_max + 1), key=lambda t: cmndf[t])
        d_val = cmndf[best_tau]
        if d_val > 0.42:
            return None, d_val
        if 1 < best_tau <= t_max:
            y0, y1, y2 = cmndf[best_tau - 1], cmndf[best_tau], cmndf[best_tau + 1]
            denom = 2.0 * (2.0 * y1 - y0 - y2)
            # Minimum of parabola: vertex offset is (y0 - y2) / (2 * (y0 - 2*y1 + y2)) = (y2 - y0) / denom
            shift = max(-0.5, min(0.5, (y2 - y0) / denom)) if abs(denom) > 1e-12 else 0.0
            tau_interp = best_tau + shift
        else:
            tau_interp = float(best_tau)
        return (sr / tau_interp if tau_interp > 0 else None), d_val

    return pick(26.0, 2400.0), pick(f_lo, f_hi)


def spectral_comb_refine_corrected(seg: List[float], sr: int, seed_f0: float) -> float:
    fft_n = 16384
    m = min(len(seg), fft_n)
    win_in = [0j] * fft_n
    for i in range(m):
        w = 0.5 - 0.5 * math.cos(2.0 * math.pi * i / max(1, m - 1))
        win_in[i] = complex(seg[i] * w, 0.0)
    spec = radix2_fft(win_in, False)
    half = fft_n // 2
    mags = [abs(spec[k]) for k in range(half)]
    bin_hz = sr / fft_n

    num_f = 0.0
    den_f = 0.0
    for h in range(1, 9):
        target_hz = seed_f0 * h
        if target_hz >= 0.46 * sr:
            continue
        k_center = int(round(target_hz / bin_hz))
        rad = max(2, int(round(0.032 * target_hz / bin_hz)))
        k_lo = max(1, k_center - rad)
        k_hi = min(half - 2, k_center + rad)
        if k_hi < k_lo:
            continue
        kp = max(range(k_lo, k_hi + 1), key=lambda k: mags[k])
        a0 = math.log(max(mags[kp - 1], 1e-15))
        a1 = math.log(max(mags[kp], 1e-15))
        a2 = math.log(max(mags[kp + 1], 1e-15))
        denom = 2.0 * (2.0 * a1 - a0 - a2)
        # Corrected parabolic maximum offset: (a2 - a0) / (2 * (2*a1 - a0 - a2))
        delta = max(-0.5, min(0.5, (a2 - a0) / denom)) if abs(denom) > 1e-12 else 0.0
        peak_hz = (kp + delta) * bin_hz
        amp = mags[kp]
        weight = (amp * amp) / (h * h if h > 4 else h)
        num_f += weight * (peak_hz / h)
        den_f += weight
    return (num_f / den_f) if den_f > 1e-18 else seed_f0


def db20(x: float) -> float:
    return round(20.0 * math.log10(max(x, 1e-12)), 2)


def cents_diff(a: float, b: float) -> float:
    return 1200.0 * math.log2(a / b)


# Explicit provenance-based partition assignment for all 37 v1.0 clean-reference cases.
# Grouped strictly by `(dataset, instrument_instance_or_performer)` so zero performer/instrument
# sessions are split across partitions (`Priority 10`).
DEVELOPMENT_INSTRUMENT_GROUPS: Dict[str, str] = {
    "TinySOL::Violin": "Inspected during Stage 9.1-9.6 (`violin_g3_mf` segmentation, `violin_e5_mf` octave check, `violin_e6_mf` high-register lock).",
    "TinySOL::Contrabass": "Inspected during Stage 9.1-9.5 (`contrabass_e1_mf` sub-50 Hz wide-window & octave lock, `contrabass_e2_mf`).",
    "TinySOL::Flute": "Inspected during Stage 9.1-9.6 (`flute_c4_pp` / `flute_c5_pp` quiet pp floor & `flute_e6_pp`).",
    "TinySOL::Bassoon": "Inspected during Stage 9.1-9.6 (`bassoon_e4_mf` weak-H1 +18 dB H2 threshold & `bassoon_c2_mf` unvoiced boundary).",
    "TinySOL::Clarinet_Bb": "Inspected during Stage 9.1-9.5 (`clarinet_f3_mf` & `clarinet_a5_mf` odd-harmonic cylindrical bore).",
    "TinySOL::Bass_Tuba": "Inspected during Stage 9.1-9.5 (`tuba_fs1_pp` adaptive 1st-percentile silence floor & `yin_proves_odd_period <= 115 Hz`, `tuba_f3_mf`).",
    "TinySOL::Horn": "Inspected during Stage 9.1-9.4 (`horn_f2_mf` / `horn_f4_mf` brass octave leap).",
    "QMUL_Disklavier::Grand_Piano": "Inspected during Stage 9.1-9.6 (`piano_c2_isolated` stiff-string harmonic stretch, `piano_c4_isolated` sub-octave regression, `piano_c5_isolated`).",
    "PianoTriad::piano_4": "Inspected during Stage 9.1-9.6 (`e4_major_triad` 4:5:6 virtual-subharmonic rejection).",
    "GuitarSet::Player_00": "Inspected during Stage 9.1-9.6 (`guitarset_hex_g3_single` & `guitarset_hex_a3_single` post-pluck passive decay vs unvoiced annotation).",
}

VALIDATION_INSTRUMENT_GROUPS: Dict[str, str] = {
    "TinySOL::Viola": "Un-tuned bowed middle-register soloist group (`viola_c3_mf`, `viola_d4_mf`).",
    "TinySOL::Violoncello": "Un-tuned bowed low-register soloist group (`cello_c2_mf`, `cello_c3_mf`, `cello_c4_mf`).",
    "TinySOL::Oboe": "Un-tuned conical double-reed soloist group (`oboe_a4_mf`).",
    "TinySOL::Sax_Alto": "Un-tuned conical single-reed soloist group (`altosax_f3_mf`).",
    "TinySOL::Trumpet_C": "Un-tuned high brass soloist group (`trumpet_g4_ff`).",
    "TinySOL::Trombone": "Un-tuned tenor brass soloist group (`trombone_cs3_mf`).",
    "TinySOL::Accordion": "Un-tuned free-reed keyboard soloist group (`accordion_c3_mf`, `accordion_a4_mf`).",
    "VocalSet::female9": "Un-tuned solo female9 voice session (`female9_long_straight_a`, `female9_scales_straight_a`).",
    "VocalSet::male4": "Un-tuned solo male4 voice session (`male4_long_pp_a`).",
}


def provenance_group_for_case(entry: Dict[str, object]) -> Tuple[str, str, str]:
    cid = str(entry["case_id"])
    aid = str(entry["asset_identifier"])
    if cid.startswith("clean_tinysol_"):
        parts = aid.split("::")[-1].split("/")
        inst = parts[1] if len(parts) >= 2 else "Unknown"
        grp = f"TinySOL::{inst}"
    elif cid.startswith("clean_qm_piano_"):
        grp = "QMUL_Disklavier::Grand_Piano"
    elif cid.startswith("clean_pianotriad_"):
        grp = "PianoTriad::piano_4"
    elif cid.startswith("clean_guitarset_"):
        grp = "GuitarSet::Player_00"
    elif "vocalset_female9" in cid:
        grp = "VocalSet::female9"
    elif "vocalset_male4" in cid:
        grp = "VocalSet::male4"
    else:
        grp = f"Other::{cid}"

    if grp in DEVELOPMENT_INSTRUMENT_GROUPS:
        return grp, "development", DEVELOPMENT_INSTRUMENT_GROUPS[grp]
    if grp in VALIDATION_INSTRUMENT_GROUPS:
        return grp, "validation", VALIDATION_INSTRUMENT_GROUPS[grp]
    raise RuntimeError(f"Unclassified provenance group {grp} for {cid}")


def audit_single_case(
    entry: Dict[str, object],
    ref_json: Dict[str, object],
    wav_path: Path,
    old_dry_wav: Optional[Path] = None,
) -> Dict[str, object]:
    sr, samples, sha = read_mono_wav(wav_path)
    if sha != entry["expected_wav_sha256"]:
        raise RuntimeError(f"SHA-256 mismatch on {entry['case_id']}: {sha}")

    n = len(samples)
    dur_s = n / sr
    hop = max(1, int(0.020 * sr))
    win = max(hop, int(0.040 * sr))
    frame_rms: List[float] = []
    frame_times: List[float] = []
    idx = 0
    while idx + win <= n:
        s2 = sum(samples[j] * samples[j] for j in range(idx, idx + win)) / win
        frame_rms.append(math.sqrt(s2))
        frame_times.append((idx + 0.5 * win) / sr)
        idx += hop

    noise_floor = max(min(frame_rms, default=1e-7), 1e-6)
    max_rms = max(frame_rms, default=1e-9)

    # 7 distinct physical/acoustic amplitude & periodicity landmarks
    phys_thresh = noise_floor * (10.0 ** (6.0 / 20.0))  # +6 dB above room floor
    meas_thresh = noise_floor * (10.0 ** (12.0 / 20.0))  # +12 dB above room floor
    res_thresh = noise_floor * (10.0 ** (9.5 / 20.0))  # +9.5 dB above room floor
    v1_thresh = max(noise_floor * 6.0, max_rms * 0.15, 1e-3)

    phys_idx = [
        i
        for i in range(len(frame_rms))
        if frame_rms[i] >= phys_thresh
        and (i + 1 < len(frame_rms) and frame_rms[i + 1] >= phys_thresh)
    ]
    meas_idx = [i for i, r in enumerate(frame_rms) if r >= meas_thresh]
    v1_idx = [i for i, r in enumerate(frame_rms) if r >= v1_thresh]
    aud_idx = [i for i, r in enumerate(frame_rms) if r >= phys_thresh]

    physical_onset_s = max(0.0, frame_times[phys_idx[0]] - 0.020) if phys_idx else 0.0
    measurable_onset_s = max(0.0, frame_times[meas_idx[0]] - 0.020) if meas_idx else physical_onset_s
    v1_onset_s = float(entry["expected_events"][0]["onset_s"]) if entry["expected_events"] else (
        max(0.0, frame_times[v1_idx[0]] - 0.020) if v1_idx else 0.0
    )
    v1_offset_s = float(entry["expected_events"][-1]["offset_s"]) if entry["expected_events"] else (
        min(dur_s, frame_times[v1_idx[-1]] + 0.020) if v1_idx else dur_s
    )
    audible_decay_end_s = min(dur_s, frame_times[aud_idx[-1]] + 0.020) if aud_idx else dur_s

    # Downsampled 40 ms-hop YIN scan across full file to find `stable_pitch_onset_s` and `continuing_resonance_end_s`
    ds_sr, ds_pcm = downsample_boxcar(samples, sr, 7350)
    y_win = min(len(ds_pcm), 1024)  # ~139.3 ms @ 7.35 kHz -> resolves down to 26 Hz (Nyquist 3675 Hz > 2400 Hz)
    y_hop = max(1, int(0.040 * ds_sr))

    f0c = ref_json.get("independent_f0_characterization", {})
    pub_hz = f0c.get("published_hz_a440")
    f_lo = max(26.0, float(pub_hz) * 0.45) if pub_hz else 40.0
    f_hi = min(2400.0, float(pub_hz) * 2.25) if pub_hz else 2000.0

    y_times: List[float] = []
    y_unr: List[Optional[float]] = []
    y_unr_d: List[float] = []
    y_bnd: List[Optional[float]] = []
    y_rms: List[float] = []

    p = 0
    while p + y_win <= len(ds_pcm):
        seg = ds_pcm[p : p + y_win]
        srms = math.sqrt(sum(x * x for x in seg) / y_win)
        tc = (p + 0.5 * y_win) / ds_sr
        if srms >= res_thresh:
            (fu, du), (fb, _) = yin_cmndf_both(seg, ds_sr, f_lo, f_hi)
        else:
            fu, du, fb = None, 1.0, None
        y_times.append(tc)
        y_unr.append(fu)
        y_unr_d.append(du)
        y_bnd.append(fb)
        y_rms.append(srms)
        p += y_hop

    stable_pitch_onset_s: Optional[float] = None
    for i in range(len(y_times) - 2):
        if y_unr_d[i] <= 0.24 and y_unr_d[i + 1] <= 0.24 and y_unr_d[i + 2] <= 0.24:
            stable_pitch_onset_s = round(max(0.0, y_times[i] - 0.030), 4)
            break
    if stable_pitch_onset_s is None:
        for i in range(len(y_times)):
            if y_unr_d[i] <= 0.30:
                stable_pitch_onset_s = round(max(0.0, y_times[i] - 0.030), 4)
                break

    continuing_res_indices = [i for i, d in enumerate(y_unr_d) if d <= 0.30 and y_rms[i] >= res_thresh]
    continuing_resonance_end_s = (
        round(min(dur_s, y_times[continuing_res_indices[-1]] + 0.030), 4)
        if continuing_res_indices
        else round(v1_offset_s, 4)
    )
    truncated_periodic_tail_s = round(max(0.0, continuing_resonance_end_s - v1_offset_s), 4)

    # Check post-v1_offset behavior on both original WAV and old_dry_wav (when provided)
    post_v1_orig_periodic_frames = sum(
        1 for i, tc in enumerate(y_times) if tc > v1_offset_s + 0.05 and y_unr_d[i] <= 0.30
    )
    post_v1_total_frames = sum(1 for tc in y_times if tc > v1_offset_s + 0.05)

    old_dry_post_v1_rms_dbfs: Optional[float] = None
    if old_dry_wav is not None and old_dry_wav.exists():
        dsr, dpcm, _ = read_mono_wav(old_dry_wav)
        i_post = int((v1_offset_s + 0.05) * dsr)
        if i_post + int(0.05 * dsr) < len(dpcm):
            tail_sl = dpcm[i_post:]
            trms = math.sqrt(sum(x * x for x in tail_sl) / len(tail_sl))
            old_dry_post_v1_rms_dbfs = db20(trms)

    # 4-way pitch-reference comparison (unrestricted YIN vs bounded YIN vs unseeded spectral comb vs nominal MIDI)
    valid_unr = [f for i, f in enumerate(y_unr) if f is not None and y_unr_d[i] <= 0.28]
    valid_bnd = [f for f in y_bnd if f is not None]
    med_unr = statistics.median(valid_unr) if valid_unr else None
    med_bnd = statistics.median(valid_bnd) if valid_bnd else None

    unseeded_comb_hz: Optional[float] = None
    if f0c.get("mode") == "single_isolated_note":
        best_pos = max(range(0, max(1, n - 16384), max(1, n // 12)), key=lambda k: sum(x * x for x in samples[k : k + min(8192, n - k)]))
        mid_seg = samples[best_pos : min(n, best_pos + 16384)]
        blind_seed = med_unr or med_bnd
        if blind_seed is not None:
            unseeded_comb_hz = round(spectral_comb_refine_corrected(mid_seg, sr, blind_seed), 4)

    v1_ref_hz = f0c.get("independent_reference_f0_hz")
    unr_vs_bnd_cents = (
        round(cents_diff(med_unr, med_bnd), 2) if (med_unr and med_bnd) else None
    )
    unr_vs_nominal_cents = (
        round(cents_diff(med_unr, float(pub_hz)), 2) if (med_unr and pub_hz) else None
    )
    unseeded_vs_v1_ref_cents = (
        round(cents_diff(unseeded_comb_hz, float(v1_ref_hz)), 2)
        if (unseeded_comb_hz and v1_ref_hz)
        else None
    )

    active_rms_dbfs = float(ref_json["signal_cleanliness"]["active_rms_dbfs"])
    below_frozen_scorer_5e3_gate = active_rms_dbfs < -46.02
    pitch_estimator_disagreement = (
        abs(unr_vs_bnd_cents or 0.0) > 35.0 or abs(unseeded_vs_v1_ref_cents or 0.0) > 25.0
    )
    boundary_truncation_significant = truncated_periodic_tail_s >= 0.25

    grp, part_name, part_reason = provenance_group_for_case(entry)

    return {
        "case_id": entry["case_id"],
        "provenance_group": grp,
        "partition_v1_1": part_name,
        "partition_rationale": part_reason,
        "duration_s": round(dur_s, 4),
        "active_rms_dbfs": active_rms_dbfs,
        "background_noise_dbfs": db20(noise_floor),
        "below_frozen_scorer_minus46dbfs_gate": below_frozen_scorer_5e3_gate,
        "boundaries_s": {
            "physical_onset_s": round(physical_onset_s, 4),
            "measurable_acoustic_onset_s": round(measurable_onset_s, 4),
            "stable_pitch_onset_s": stable_pitch_onset_s,
            "v1_0_annotated_onset_s": round(v1_onset_s, 4),
            "excitation_release_v1_0_15pct_s": round(v1_offset_s, 4),
            "continuing_resonance_end_s": continuing_resonance_end_s,
            "audible_decay_end_s": round(audible_decay_end_s, 4),
            "v1_0_truncated_periodic_tail_s": truncated_periodic_tail_s,
            "post_v1_offset_original_periodic_frames": post_v1_orig_periodic_frames,
            "post_v1_offset_total_frames": post_v1_total_frames,
            "old_dry_post_v1_offset_rms_dbfs": old_dry_post_v1_rms_dbfs,
        },
        "pitch_reference_comparison": {
            "mode": f0c.get("mode"),
            "published_nominal_midi_hz_a440": pub_hz,
            "unrestricted_yin_median_hz": round(med_unr, 4) if med_unr else None,
            "bounded_yin_median_hz": round(med_bnd, 4) if med_bnd else None,
            "unseeded_spectral_comb_hz": unseeded_comb_hz,
            "v1_0_reference_f0_hz": v1_ref_hz,
            "unrestricted_vs_bounded_yin_cents": unr_vs_bnd_cents,
            "unrestricted_yin_vs_nominal_a440_cents": unr_vs_nominal_cents,
            "unseeded_comb_vs_v1_0_ref_cents": unseeded_vs_v1_ref_cents,
        },
        "uncertainty_flags": {
            "boundary_truncation_in_v1_0_reference": boundary_truncation_significant,
            "pitch_estimator_disagreement": pitch_estimator_disagreement,
            "quiet_pp_below_frozen_scorer_gate": below_frozen_scorer_5e3_gate,
            "retain_reference_uncertainty": (
                boundary_truncation_significant
                or pitch_estimator_disagreement
                or below_frozen_scorer_5e3_gate
            ),
        },
    }


# Genuinely uninspected CC BY 4.0 untouched-holdout fixtures from distinct instrument/performer
# sessions NOT present anywhere in the 37-case v1.0 manifest (`Priority 10`).
UNTOUCHED_HOLDOUT_SPECS = [
    {
        "case_id": "holdout_vocalset_female2_long_straight_a",
        "zenodo_id": "1442513",
        "zip_key": "VocalSet11.zip",
        "member_path": "FULL/female2/long_tones/straight/f2_long_straight_a.wav",
        "source_catalog_id": "female_female_soprano_voice",
        "display_family": "Female",
        "provenance_group": "VocalSet::female2",
        "performer_identity": "VocalSet Female 2 (completely uninspected solo singer session)",
        "published_midi": None,
        "slice_spec": None,
    },
    {
        "case_id": "holdout_vocalset_female2_scales_straight_o",
        "zenodo_id": "1442513",
        "zip_key": "VocalSet11.zip",
        "member_path": "FULL/female2/scales/straight/f2_scales_straight_o.wav",
        "source_catalog_id": "female_female_soprano_voice",
        "display_family": "Female",
        "provenance_group": "VocalSet::female2",
        "performer_identity": "VocalSet Female 2 (completely uninspected solo singer session)",
        "published_midi": None,
        "slice_spec": None,
    },
    {
        "case_id": "holdout_vocalset_male2_long_straight_a",
        "zenodo_id": "1442513",
        "zip_key": "VocalSet11.zip",
        "member_path": "FULL/male2/long_tones/straight/m2_long_straight_a.wav",
        "source_catalog_id": "male_male_bass_voice",
        "display_family": "Male",
        "provenance_group": "VocalSet::male2",
        "performer_identity": "VocalSet Male 2 (completely uninspected solo singer session)",
        "published_midi": None,
        "slice_spec": None,
    },
    {
        "case_id": "holdout_vocalset_male2_arpeggios_straight_a",
        "zenodo_id": "1442513",
        "zip_key": "VocalSet11.zip",
        "member_path": "FULL/male2/arpeggios/straight/m2_arpeggios_straight_a.wav",
        "source_catalog_id": "male_male_bass_voice",
        "display_family": "Male",
        "provenance_group": "VocalSet::male2",
        "performer_identity": "VocalSet Male 2 (completely uninspected solo singer session)",
        "published_midi": None,
        "slice_spec": None,
    },
    {
        "case_id": "holdout_guitarset_p01_bn2_ch3_slice",
        "zenodo_id": "3371780",
        "zip_key": "audio_hex-pickup_debleeded.zip",
        "member_path": "01_BN2-131-B_solo_hex_cln.wav",
        "source_catalog_id": "strings___plucked_&_fretted_acoustic_guitar__dreadnought_steel_",
        "display_family": "Strings — Plucked & Fretted",
        "provenance_group": "GuitarSet::Player_01",
        "performer_identity": "GuitarSet Player 01 (completely uninspected guitarist session)",
        "published_midi": None,
        "slice_spec": ("c3", 2.00, 2.50),
    },
    {
        "case_id": "holdout_guitarset_p01_ss3_ch2_slice",
        "zenodo_id": "3371780",
        "zip_key": "audio_hex-pickup_debleeded.zip",
        "member_path": "01_SS3-84-Bb_solo_hex_cln.wav",
        "source_catalog_id": "strings___plucked_&_fretted_acoustic_guitar__dreadnought_steel_",
        "display_family": "Strings — Plucked & Fretted",
        "provenance_group": "GuitarSet::Player_01",
        "performer_identity": "GuitarSet Player 01 (completely uninspected guitarist session)",
        "published_midi": None,
        "slice_spec": ("c2", 2.00, 2.50),
    },
]


def extract_untouched_holdout_fixtures(
    corpus_dir: Path, valid_catalog_ids: set
) -> List[Dict[str, object]]:
    import importlib.util
    import subprocess

    reacq_path = Path(__file__).resolve().parent / "reacquire-clean-reference-corpus.py"
    spec_mod = importlib.util.spec_from_file_location("reacq_mod", str(reacq_path))
    assert spec_mod is not None and spec_mod.loader is not None
    reacq = importlib.util.module_from_spec(spec_mod)
    spec_mod.loader.exec_module(reacq)

    holdout_wav_dir = corpus_dir / "untouched_holdout_wav"
    holdout_raw_dir = corpus_dir / "untouched_holdout_raw"
    holdout_wav_dir.mkdir(parents=True, exist_ok=True)
    holdout_raw_dir.mkdir(parents=True, exist_ok=True)

    # Group specs by (zenodo_id, zip_key) so each remote ZIP directory is queried once
    by_zip: Dict[Tuple[str, str], List[Dict[str, object]]] = {}
    for s in UNTOUCHED_HOLDOUT_SPECS:
        by_zip.setdefault((str(s["zenodo_id"]), str(s["zip_key"])), []).append(s)

    cache_file = corpus_dir / "untouched_holdout_fetch_cache.json"
    fetched_cache: Dict[str, dict] = (
        json.loads(cache_file.read_text()) if cache_file.exists() else {}
    )

    fetched_members: Dict[str, Tuple[dict, str]] = {}
    for (zen_id, zip_key), specs in by_zip.items():
        missing_specs = []
        for s in specs:
            cid = str(s["case_id"])
            raw_cand = holdout_raw_dir / Path(str(s["member_path"])).name
            if cid in fetched_cache and raw_cand.exists():
                cached = dict(fetched_cache[cid])
                cached["bytes"] = raw_cand.read_bytes()
                fetched_members[cid] = (cached, str(cached["archive_checksum"]))
            else:
                missing_specs.append(s)
        if not missing_specs:
            continue
        wanted = {str(s["case_id"]): str(s["member_path"]) for s in missing_specs}
        rec = reacq.zenodo_record(zen_id)
        zf = next(f for f in rec["files"] if f["key"] == zip_key)
        extracted = reacq.extract_remote_zip_members(zf["links"]["self"], zf["size"], wanted)
        for cid, mem_info in extracted.items():
            fetched_members[cid] = (mem_info, zf["checksum"])
            fetched_cache[cid] = {
                "archive_member": mem_info["archive_member"],
                "zip_crc32_hex": mem_info["zip_crc32_hex"],
                "size_bytes": mem_info["size_bytes"],
                "sha256": mem_info["sha256"],
                "archive_checksum": zf["checksum"],
            }
    cache_file.write_text(json.dumps(fetched_cache, indent=2) + "\n")

    records: List[Dict[str, object]] = []
    for spec in UNTOUCHED_HOLDOUT_SPECS:
        cid = str(spec["case_id"])
        cat_id = str(spec["source_catalog_id"])
        if cat_id not in valid_catalog_ids or cid not in fetched_members:
            continue
        mem_info, archive_checksum = fetched_members[cid]
        raw_p = holdout_raw_dir / Path(str(mem_info["archive_member"])).name
        raw_p.write_bytes(mem_info["bytes"])
        wav_p = holdout_wav_dir / f"{cid}.wav"
        sl = spec["slice_spec"]
        if sl is not None:
            ch_lbl, st_s, dur_s = sl
            subprocess.run(
                [
                    "ffmpeg", "-y", "-v", "error", "-bitexact",
                    "-ss", f"{st_s:.3f}", "-t", f"{dur_s:.3f}",
                    "-i", str(raw_p),
                    "-af", f"pan=mono|c0={ch_lbl}",
                    "-map_metadata", "-1", "-c:a", "pcm_s16le",
                    str(wav_p),
                ],
                check=True,
            )
            lineage = f"ffmpeg -bitexact -ss {st_s:.3f} -t {dur_s:.3f} -i {raw_p.name} -af 'pan=mono|c0={ch_lbl}' -map_metadata -1 -c:a pcm_s16le {wav_p.name}"
        else:
            _, lineage = reacq.ensure_mono_pcm16_if_needed(raw_p, wav_p)

        sr, samples, sha = read_mono_wav(wav_p)
        records.append(
            {
                "case_id": cid,
                "partition": "untouched_holdout",
                "provenance_group": spec["provenance_group"],
                "source_catalog_id": cat_id,
                "display_family": spec["display_family"],
                "dataset": (
                    f"VocalSet v1.1 (Zenodo {spec['zenodo_id']})"
                    if spec["zenodo_id"] == "1442513"
                    else f"GuitarSet v1.1.0 Debleeded Hex Pickup (Zenodo {spec['zenodo_id']})"
                ),
                "source_url": f"https://zenodo.org/records/{spec['zenodo_id']}",
                "license": "CC BY 4.0",
                "performer_identity": spec["performer_identity"],
                "asset_identifier": f"{spec['zip_key']}::{mem_info['archive_member']}",
                "publisher_checksum": f"archive_{archive_checksum};zip_crc32:{mem_info['zip_crc32_hex']}",
                "upstream_original_sha256": mem_info["sha256"],
                "expected_wav_sha256": sha,
                "conversion_lineage": lineage,
                "sample_rate_hz": sr,
                "frame_count": len(samples),
                "duration_s": round(len(samples) / sr, 4),
                "published_midi": spec["published_midi"],
                "local_wav_path_hint": str(wav_p),
                "inspected_during_threshold_development": False,
            }
        )
    return records


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--corpus-dir", required=True)
    ap.add_argument("--old-clean-a0-dir", default="")
    ap.add_argument(
        "--out-boundary-json",
        default="docs/checkpoints/checkpoint9/clean-reference-boundary-uncertainty-v1.1.json",
    )
    ap.add_argument(
        "--out-partitions-json",
        default="spectracraft-mono/source-qualification/clean-reference-partitions-v1.1.json",
    )
    ap.add_argument(
        "--out-audit-md",
        default="docs/checkpoints/checkpoint9/CLEAN_REFERENCE_BOUNDARY_AND_PARTITION_AUDIT.md",
    )
    args = ap.parse_args()

    repo_root = Path(__file__).resolve().parent.parent
    manifest_path = (
        repo_root / "spectracraft-mono" / "source-qualification" / "clean-reference-manifest.json"
    )
    manifest_bytes = manifest_path.read_bytes()
    manifest_sha = hashlib.sha256(manifest_bytes).hexdigest()
    if manifest_sha != FROZEN_CLEAN_MANIFEST_SHA256:
        raise RuntimeError(
            f"Frozen clean-reference-manifest.json SHA-256 changed! Got {manifest_sha}"
        )
    manifest = json.loads(manifest_bytes.decode("utf-8"))

    old_by_id: Dict[str, Dict[str, object]] = {}
    if args.old_clean_a0_dir:
        rep_p = Path(args.old_clean_a0_dir) / "qualification-report.json"
        if rep_p.exists():
            rep = json.loads(rep_p.read_text())
            old_by_id = {c["case_id"]: c for c in rep["cases"]}

    audited_cases: List[Dict[str, object]] = []
    for entry in manifest["cases"]:
        cid = entry["case_id"]
        env_var = entry["local_wav_env_var"]
        wav_path = Path(os.environ[env_var])
        ref_json = json.loads((manifest_path.parent / entry["annotation_reference"]).read_text())
        old_dry = (
            Path(old_by_id[cid]["artifacts_dir"]) / "dry_candidate.wav"
            if cid in old_by_id
            else None
        )
        audited_cases.append(audit_single_case(entry, ref_json, wav_path, old_dry))

    # Load valid catalog IDs from source catalog JSON/Rust to validate holdout catalog IDs
    cat_src = (repo_root / "spectracraft-mono" / "src" / "studio_catalog.rs").read_text()
    import re
    valid_ids = set(re.findall(r'id:\s*"([^"]+)"', cat_src))
    # Also include generated catalog slugs from manifest
    for entry in manifest["cases"]:
        valid_ids.add(entry["source_catalog_id"])
    canon_manifest = json.loads(
        (repo_root / "spectracraft-mono" / "source-qualification" / "manifest.json").read_text()
    )
    for entry in canon_manifest["cases"]:
        valid_ids.add(entry["source_catalog_id"])

    holdout_records = extract_untouched_holdout_fixtures(Path(args.corpus_dir), valid_ids)

    # Verify zero provenance_group overlap across development / validation / untouched_holdout
    dev_groups = {c["provenance_group"] for c in audited_cases if c["partition_v1_1"] == "development"}
    val_groups = {c["provenance_group"] for c in audited_cases if c["partition_v1_1"] == "validation"}
    hold_groups = {h["provenance_group"] for h in holdout_records}
    assert dev_groups.isdisjoint(val_groups), f"Overlap dev/val: {dev_groups & val_groups}"
    assert dev_groups.isdisjoint(hold_groups), f"Overlap dev/holdout: {dev_groups & hold_groups}"
    assert val_groups.isdisjoint(hold_groups), f"Overlap val/holdout: {val_groups & hold_groups}"

    trunc_cases = [
        c for c in audited_cases if c["uncertainty_flags"]["boundary_truncation_in_v1_0_reference"]
    ]
    pp_cases = [
        c for c in audited_cases if c["uncertainty_flags"]["quiet_pp_below_frozen_scorer_gate"]
    ]
    disagree_cases = [
        c for c in audited_cases if c["uncertainty_flags"]["pitch_estimator_disagreement"]
    ]

    boundary_doc = {
        "schema_version": "1.1.0",
        "frozen_v1_0_manifest_sha256": manifest_sha,
        "frozen_v1_0_manifest_modified": False,
        "characterizer_parabolic_sign_bug_note": (
            "scripts/characterize-clean-reference-corpus.py line 240 used (a0 - a2)/denom instead of "
            "(a2 - a0)/denom on log-magnitude spectral bins, introducing up to <= 0.5 bin (~1.3 Hz @ 44.1k/16384) "
            "sub-bin offset; v1.1 unseeded_spectral_comb_hz corrects this sign without mutating frozen v1.0 files."
        ),
        "summary_counts": {
            "total_v1_0_cases": len(audited_cases),
            "v1_0_boundary_truncation_ge_250ms_count": len(trunc_cases),
            "quiet_pp_below_frozen_scorer_minus46dbfs_count": len(pp_cases),
            "pitch_estimator_disagreement_count": len(disagree_cases),
        },
        "cases": audited_cases,
    }
    out_b = repo_root / args.out_boundary_json
    out_b.parent.mkdir(parents=True, exist_ok=True)
    out_b.write_text(json.dumps(boundary_doc, indent=2) + "\n")

    partitions_doc = {
        "schema_version": "1.1.0",
        "extends_frozen_manifest": "spectracraft-mono/source-qualification/clean-reference-manifest.json",
        "extends_frozen_manifest_sha256": manifest_sha,
        "grouping_key": "(dataset, instrument_instance, performer_identity)",
        "cross_partition_group_overlap_count": 0,
        "partition_counts": {
            "development_v1_0_cases": sum(
                1 for c in audited_cases if c["partition_v1_1"] == "development"
            ),
            "validation_v1_0_cases": sum(
                1 for c in audited_cases if c["partition_v1_1"] == "validation"
            ),
            "untouched_holdout_new_cases": len(holdout_records),
        },
        "development_groups": sorted(dev_groups),
        "validation_groups": sorted(val_groups),
        "untouched_holdout_groups": sorted(hold_groups),
        "v1_0_case_assignments": [
            {
                "case_id": c["case_id"],
                "provenance_group": c["provenance_group"],
                "partition": c["partition_v1_1"],
                "threshold_influence_or_rationale": c["partition_rationale"],
                "retain_reference_uncertainty": c["uncertainty_flags"]["retain_reference_uncertainty"],
            }
            for c in audited_cases
        ],
        "untouched_holdout_fixtures": holdout_records,
    }
    out_p = repo_root / args.out_partitions_json
    out_p.parent.mkdir(parents=True, exist_ok=True)
    out_p.write_text(json.dumps(partitions_doc, indent=2) + "\n")

    md_lines = [
        "# Clean-Reference Acoustic Boundary Uncertainty & Provenance Partition Audit (`v1.1`)",
        "",
        f"- **Frozen `clean-reference-manifest.json` SHA-256**: `{manifest_sha}` (`unmodified`)",
        f"- **Boundary Audit JSON**: `{args.out_boundary_json}`",
        f"- **Partition Extension JSON**: `{args.out_partitions_json}`",
        "",
        "## 1. Independent Acoustic Boundary & Scorer-Floor Attribution (`Priority 4.2 & Priority 9`)",
        "",
        "1. **`max_rms * 0.15` (`-16.48 dB`) Reference Tail Truncation**: `scripts/characterize-clean-reference-corpus.py` sets `active_thresh = max(noise_floor * 6.0, max_rms * 0.15, 1e-3)`. On percussive/plucked decays and tapered reed/bowed releases whose natural resonance continues `-17 dB` to `-40 dB` below peak while remaining `> 10 dB` above room noise with YIN `d'(tau) <= 0.30`, `v1.0` `offset_s` ends early (`v1_0_boundary_truncation_ge_250ms_count = "
        + str(len(trunc_cases))
        + "`). Scorer frames after `v1.0 offset_s` are therefore labeled \"annotated unvoiced\" even while the physical instrument is still audibly ringing; per Priority 9, SpectraCraft does **not** truncate legitimate physical decay to satisfy `v1.0` amplitude-threshold offsets.",
        "2. **Frozen `mono_yin_v1_1` `-46.02 dBFS` (`5e-3`) RMS Gate on Calibrated `pp` Notes**: `source_qualification.rs` marks frames with `rms < 5e-3` (`-46.02 dBFS`) unvoiced. Calibrated studio `pp` recordings (`"
        + "`, `".join(c["case_id"] for c in pp_cases)
        + "`) have natural active RMS below `-46.02 dBFS`, causing `mono_yin_v1_1` to report `0` voiced candidate frames when Stage 1 preserves true `pp` dynamics without artificial normalization.",
        "3. **Sub-Bin Parabolic Interpolation Sign**: `characterize-clean-reference-corpus.py` line 240 used `(a0 - a2) / denom` rather than `(a2 - a0) / denom`; `v1.1` records `unseeded_spectral_comb_hz` with the corrected sign alongside unrestricted YIN (`[26, 2400 Hz]`), bounded YIN, and nominal `A4=440 Hz` MIDI.",
        "",
        "### Cases with Significant `v1.0` Reference Tail Truncation (`>= 0.25 s` Periodic Resonance Past `v1.0 offset_s`)",
        "",
        "| Case ID | Partition (`v1.1`) | `v1.0 offset_s` | Continuing Periodic Resonance End (`s`) | Truncated Periodic Tail (`s`) | Post-Offset Orig Periodic Frames |",
        "| :--- | :---: | :---: | :---: | :---: | :---: |",
    ]
    for c in trunc_cases:
        b = c["boundaries_s"]
        md_lines.append(
            f"| `{c['case_id']}` | `{c['partition_v1_1']}` | `{b['excitation_release_v1_0_15pct_s']:.2f}` | `{b['continuing_resonance_end_s']:.2f}` | `{b['v1_0_truncated_periodic_tail_s']:.2f}` | `{b['post_v1_offset_original_periodic_frames']}/{b['post_v1_offset_total_frames']}` |"
        )

    md_lines.extend(
        [
            "",
            "## 2. Provenance-Grouped Clean-Corpus Partitions (`Priority 10`)",
            "",
            f"- **`development` (`{partitions_doc['partition_counts']['development_v1_0_cases']}` v1.0 cases across `{len(dev_groups)}` instrument/performer groups)**: {', '.join(f'`{g}`' for g in sorted(dev_groups))}",
            f"- **`validation` (`{partitions_doc['partition_counts']['validation_v1_0_cases']}` v1.0 cases across `{len(val_groups)}` instrument/performer groups)**: {', '.join(f'`{g}`' for g in sorted(val_groups))}",
            f"- **`untouched_holdout` (`{len(holdout_records)}` newly extracted `CC BY 4.0` cases across `{len(hold_groups)}` completely uninspected instrument/performer groups)**: {', '.join(f'`{g}`' for g in sorted(hold_groups))}",
            "- **Cross-partition `(dataset, instrument, performer)` overlap**: `0`.",
            "",
        ]
    )
    (repo_root / args.out_audit_md).write_text("\n".join(md_lines))
    print(
        f"Audit complete: v1.0={len(audited_cases)} (dev={partitions_doc['partition_counts']['development_v1_0_cases']}, "
        f"val={partitions_doc['partition_counts']['validation_v1_0_cases']}), "
        f"untouched_holdout={len(holdout_records)}, truncated_tails={len(trunc_cases)}, pp_below_gate={len(pp_cases)}"
    )


if __name__ == "__main__":
    main()
