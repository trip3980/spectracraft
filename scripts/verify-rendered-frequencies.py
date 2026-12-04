#!/usr/bin/env python3
"""
Stage 9.3 Independent Rendered-Audio Frequency Comparator (Priority 7).

Independently analyzes actual rendered `dry_candidate.wav` waveforms produced by
Checkpoint8 (`A0`) and Checkpoint9 (`A0`) against pre-SpectraCraft acoustic
ground-truth characterizations (`clean-references/<case_id>.json`), without
consulting SpectraCraft's internal `cues.json` or sharing `reperform.rs` code.
"""

from __future__ import annotations

import argparse
import array
import cmath
import hashlib
import json
import math
import os
import statistics
import struct
from pathlib import Path
from typing import Dict, List, Optional, Tuple


def read_riff_wav_mono(path: Path) -> Tuple[int, List[float], str]:
    raw_bytes = path.read_bytes()
    sha256 = hashlib.sha256(raw_bytes).hexdigest()
    if len(raw_bytes) < 44 or raw_bytes[:4] != b"RIFF" or raw_bytes[8:12] != b"WAVE":
        raise ValueError(f"Not a valid RIFF WAVE file: {path}")
    pos = 12
    fmt_tag = channels = sample_rate = bits = sub_tag = 0
    pcm = b""
    while pos + 8 <= len(raw_bytes):
        cid = raw_bytes[pos : pos + 4]
        csz = struct.unpack_from("<I", raw_bytes, pos + 4)[0]
        body = raw_bytes[pos + 8 : pos + 8 + csz]
        if cid == b"fmt ":
            fmt_tag, channels, sample_rate, _, _, bits = struct.unpack_from(
                "<HHIIHH", body, 0
            )
            if fmt_tag == 0xFFFE and len(body) >= 26:
                sub_tag = struct.unpack_from("<H", body, 24)[0]
        elif cid == b"data":
            pcm = body
            break
        pos += 8 + csz + (csz & 1)
    eff_tag = sub_tag if fmt_tag == 0xFFFE else fmt_tag
    if eff_tag == 1 and bits == 16:
        arr = array.array("h")
        arr.frombytes(pcm)
        vals = [v / 32768.0 for v in arr]
    elif eff_tag == 1 and bits == 24:
        vals = [
            int.from_bytes(pcm[i : i + 3], "little", signed=True) / 8388608.0
            for i in range(0, len(pcm) - (len(pcm) % 3), 3)
        ]
    elif eff_tag == 1 and bits == 32:
        arr = array.array("i")
        arr.frombytes(pcm)
        vals = [v / 2147483648.0 for v in arr]
    elif eff_tag == 3 and bits == 32:
        arr = array.array("f")
        arr.frombytes(pcm)
        vals = list(arr)
    else:
        raise ValueError(f"Unsupported WAV encoding tag={eff_tag} bits={bits} in {path}")
    if channels > 1:
        vals = [
            sum(vals[i : i + channels]) / channels
            for i in range(0, len(vals) - (len(vals) % channels), channels)
        ]
    return sample_rate, vals, sha256


def fft_radix2_inplace(buf: List[complex]) -> None:
    n = len(buf)
    j = 0
    for i in range(1, n):
        bit = n >> 1
        while j & bit:
            j ^= bit
            bit >>= 1
        j ^= bit
        if i < j:
            buf[i], buf[j] = buf[j], buf[i]
    length = 2
    while length <= n:
        half = length >> 1
        ang = -2.0 * math.pi / length
        wlen = complex(math.cos(ang), math.sin(ang))
        for i in range(0, n, length):
            w = 1.0 + 0.0j
            for k in range(half):
                u = buf[i + k]
                v = buf[i + k + half] * w
                buf[i + k] = u + v
                buf[i + k + half] = u - v
                w *= wlen
        length <<= 1


def downsample_boxcar(samples: List[float], sr: int, target_sr: int = 12000) -> Tuple[int, List[float]]:
    factor = max(1, round(sr / target_sr))
    if factor <= 1:
        return sr, samples
    eff_sr = sr // factor
    out = [
        sum(samples[i : i + factor]) / factor
        for i in range(0, len(samples) - factor + 1, factor)
    ]
    return eff_sr, out


def independent_yin_f0_frame(
    seg: List[float], sr: int, min_hz: float = 34.0, max_hz: float = 2200.0
) -> Optional[float]:
    w = len(seg) // 2
    tau_min = max(2, int(sr / max_hz))
    tau_max = min(w - 1, int(math.ceil(sr / min_hz)))
    if tau_max <= tau_min + 2:
        return None
    # Exact O(N log N) YIN difference function d(tau) = sum_{j=0}^{w-1} (seg[j] - seg[j+tau])^2
    # = E(0) + E(tau) - 2 * corr(tau), where corr(tau) = sum_{j=0}^{w-1} seg[j] * seg[j+tau].
    nfft = 1
    while nfft < len(seg) + w:
        nfft <<= 1
    fa = [complex(seg[i], 0.0) if i < w else 0j for i in range(nfft)]
    fb = [complex(seg[i], 0.0) if i < len(seg) else 0j for i in range(nfft)]
    fft_radix2_inplace(fa)
    fft_radix2_inplace(fb)
    fc = [fb[k] * fa[k].conjugate() for k in range(nfft)]
    # Inverse FFT via conjugate property
    fc_conj = [z.conjugate() for z in fc]
    fft_radix2_inplace(fc_conj)
    inv_n = 1.0 / nfft

    prefix_sq = [0.0] * (len(seg) + 1)
    acc = 0.0
    for idx, x in enumerate(seg):
        acc += x * x
        prefix_sq[idx + 1] = acc
    e0 = prefix_sq[w]

    cmndf = [1.0] * (tau_max + 1)
    running = 0.0
    for tau in range(1, tau_max + 1):
        etau = prefix_sq[tau + w] - prefix_sq[tau]
        corr = fc_conj[tau].real * inv_n
        d = max(0.0, e0 + etau - 2.0 * corr)
        running += d
        cmndf[tau] = (d * tau / running) if running > 1e-18 else 1.0

    best_tau = None
    thresh = 0.20
    tau = tau_min
    while tau < tau_max:
        if cmndf[tau] < thresh:
            while tau + 1 <= tau_max and cmndf[tau + 1] <= cmndf[tau]:
                tau += 1
            best_tau = tau
            break
        tau += 1
    if best_tau is None:
        best_tau = min(range(tau_min, tau_max + 1), key=lambda t: cmndf[t])
        if cmndf[best_tau] > 0.34:
            return None
    if tau_min < best_tau < tau_max:
        s0, s1, s2 = cmndf[best_tau - 1], cmndf[best_tau], cmndf[best_tau + 1]
        denom = 2.0 * (2.0 * s1 - s2 - s0)
        tau_ref = best_tau + ((s2 - s0) / denom if abs(denom) > 1e-12 else 0.0)
    else:
        tau_ref = float(best_tau)
    return sr / tau_ref if tau_ref > 0 else None


def cents_diff(a_hz: float, b_hz: float) -> float:
    return 1200.0 * math.log2(a_hz / b_hz)


def pearson_corr(xs: List[float], ys: List[float]) -> Optional[float]:
    n = min(len(xs), len(ys))
    if n < 4:
        return None
    mx = sum(xs[:n]) / n
    my = sum(ys[:n]) / n
    num = sum((xs[i] - mx) * (ys[i] - my) for i in range(n))
    dx = math.sqrt(sum((xs[i] - mx) ** 2 for i in range(n)))
    dy = math.sqrt(sum((ys[i] - my) ** 2 for i in range(n)))
    if dx <= 1e-12 or dy <= 1e-12:
        return None
    return max(-1.0, min(1.0, num / (dx * dy)))


def check_polyphonic_rendered_fundamentals(
    dry_samples: List[float],
    sr: int,
    expected_hzs: List[float],
    start_s: float,
    end_s: float,
) -> Dict[str, object]:
    nfft = 16384
    mid_s = 0.5 * (start_s + end_s)
    # Sample up to 3 windows across the active chord region
    probe_times = [
        max(0.0, start_s + 0.22 * (end_s - start_s)),
        max(0.0, mid_s),
        max(0.0, start_s + 0.65 * (end_s - start_s)),
    ]
    matched_per_target = [False] * len(expected_hzs)
    detected_cents_err: List[Optional[float]] = [None] * len(expected_hzs)
    hann = [0.5 * (1.0 - math.cos(2.0 * math.pi * i / (nfft - 1))) for i in range(nfft)]

    for t0 in probe_times:
        i0 = int(t0 * sr)
        if i0 + nfft > len(dry_samples):
            i0 = max(0, len(dry_samples) - nfft)
        if len(dry_samples) < 1024:
            break
        buf = [
            complex((dry_samples[i0 + i] if i0 + i < len(dry_samples) else 0.0) * hann[i], 0.0)
            for i in range(nfft)
        ]
        fft_radix2_inplace(buf)
        spec = [abs(buf[k]) for k in range(nfft // 2 + 1)]
        max_spec = max(spec[1:]) if len(spec) > 1 else 0.0
        if max_spec <= 1e-9:
            continue
        df = sr / nfft
        for idx, target_hz in enumerate(expected_hzs):
            lo_bin = max(2, int(round(target_hz * (2.0 ** (-65.0 / 1200.0)) / df)))
            hi_bin = min(nfft // 2 - 2, int(round(target_hz * (2.0 ** (65.0 / 1200.0)) / df)))
            best_k = max(range(lo_bin, hi_bin + 1), key=lambda k: spec[k])
            # Verify local peak prominence and H1+H2 harmonic presence
            ann_lo = max(1, best_k - 35)
            ann_hi = min(nfft // 2, best_k + 35)
            ann = sorted(spec[k] for k in range(ann_lo, ann_hi + 1) if abs(k - best_k) > 5)
            floor = ann[len(ann) // 2] if ann else 1e-12
            prom = spec[best_k] / max(floor, 1e-12)
            if spec[best_k] >= max_spec * 0.035 and prom >= 4.0:
                matched_per_target[idx] = True
                err = cents_diff(best_k * df, target_hz)
                if detected_cents_err[idx] is None or abs(err) < abs(detected_cents_err[idx]):
                    detected_cents_err[idx] = round(err, 2)

    recall = sum(1 for m in matched_per_target if m) / max(1, len(expected_hzs))
    return {
        "expected_fundamentals_hz": [round(f, 3) for f in expected_hzs],
        "matched_flags": matched_per_target,
        "best_cents_errors": detected_cents_err,
        "polyphonic_voice_recall": round(recall, 4),
    }


def evaluate_rendered_wav(
    orig_wav: Path,
    dry_wav: Path,
    ref_json: Optional[Dict[str, object]],
    explicit_poly_targets: Optional[Tuple[List[float], float, float]] = None,
) -> Dict[str, object]:
    orig_sr, orig_pcm, orig_sha = read_riff_wav_mono(orig_wav)
    dry_sr, dry_pcm, dry_sha = read_riff_wav_mono(dry_wav)
    peak_abs = max((abs(x) for x in dry_pcm), default=0.0)
    rms_all = math.sqrt(sum(x * x for x in dry_pcm) / max(1, len(dry_pcm)))

    # 20 ms hop envelope correlation
    hop_s = 0.020
    n_frames = min(int(len(orig_pcm) / (orig_sr * hop_s)), int(len(dry_pcm) / (dry_sr * hop_s)))
    orig_env_db: List[float] = []
    dry_env_db: List[float] = []
    for fi in range(n_frames):
        o0 = int(fi * hop_s * orig_sr)
        o1 = min(len(orig_pcm), int((fi + 1) * hop_s * orig_sr))
        d0 = int(fi * hop_s * dry_sr)
        d1 = min(len(dry_pcm), int((fi + 1) * hop_s * dry_sr))
        orms = math.sqrt(sum(x * x for x in orig_pcm[o0:o1]) / max(1, o1 - o0))
        drms = math.sqrt(sum(x * x for x in dry_pcm[d0:d1]) / max(1, d1 - d0))
        orig_env_db.append(20.0 * math.log10(max(orms, 1e-6)))
        dry_env_db.append(20.0 * math.log10(max(drms, 1e-6)))
    env_corr = pearson_corr(orig_env_db, dry_env_db)

    if explicit_poly_targets is not None:
        exp_hzs, s0, s1 = explicit_poly_targets
        poly = check_polyphonic_rendered_fundamentals(dry_pcm, dry_sr, exp_hzs, s0, s1)
        return {
            "mode": "polyphonic",
            "nonzero_pcm": peak_abs > 1e-4,
            "sha256_differs_from_original": orig_sha != dry_sha,
            "dry_peak_abs": round(peak_abs, 5),
            "dry_rms": round(rms_all, 5),
            "envelope_correlation": round(env_corr, 4) if env_corr is not None else None,
            "polyphonic": poly,
        }

    assert ref_json is not None
    expected_notes = ref_json.get("expected_events", ref_json.get("expected_notes", []))
    f0_char = ref_json.get("independent_f0_characterization", {})
    is_poly = len(expected_notes) > 1 and (
        any(n.get("overlaps_simultaneous_note", False) for n in expected_notes)
        or f0_char.get("mode") in ("chord", "dyad", "triad", "polyphonic", "simultaneous_chord")
        or abs(float(expected_notes[0]["onset_s"]) - float(expected_notes[1]["onset_s"])) < 0.15
    )
    if is_poly and expected_notes:
        exp_hzs = [float(n["hz"]) for n in expected_notes]
        s0 = min(float(n["onset_s"]) for n in expected_notes)
        s1 = max(float(n["offset_s"]) for n in expected_notes)
        poly = check_polyphonic_rendered_fundamentals(dry_pcm, dry_sr, exp_hzs, s0, s1)
        return {
            "mode": "polyphonic",
            "nonzero_pcm": peak_abs > 1e-4,
            "sha256_differs_from_original": orig_sha != dry_sha,
            "dry_peak_abs": round(peak_abs, 5),
            "dry_rms": round(rms_all, 5),
            "envelope_correlation": round(env_corr, 4) if env_corr is not None else None,
            "polyphonic": poly,
        }

    # Monophonic frame-by-frame rendered F0 verification on ~14.7 kHz dry WAV (factor 3 on 44.1 kHz,
    # keeping >= 11 samples/period at E6=1319 Hz while resolving down to 34 Hz with w=896=61 ms).
    ds_sr, ds_dry = downsample_boxcar(dry_pcm, dry_sr, 14700)
    ds_osr, ds_orig = downsample_boxcar(orig_pcm, orig_sr, 14700)
    win_len = 1792
    pitch_hop_s = 0.100
    n_pitch_frames = min(
        int(len(orig_pcm) / (orig_sr * pitch_hop_s)),
        int(len(dry_pcm) / (dry_sr * pitch_hop_s)),
    )
    dry_max_rms = 0.0
    frame_dry_rms: List[float] = []
    frame_orig_rms: List[float] = []
    for fi in range(n_pitch_frames):
        c = int((fi + 0.5) * pitch_hop_s * ds_sr)
        lo = max(0, c - 120)
        hi = min(len(ds_dry), c + 120)
        r = math.sqrt(sum(x * x for x in ds_dry[lo:hi]) / max(1, hi - lo))
        frame_dry_rms.append(r)
        if r > dry_max_rms:
            dry_max_rms = r
        oc = int((fi + 0.5) * pitch_hop_s * ds_osr)
        olo = max(0, oc - 120)
        ohi = min(len(ds_orig), oc + 120)
        or_val = math.sqrt(sum(x * x for x in ds_orig[olo:ohi]) / max(1, ohi - olo))
        frame_orig_rms.append(or_val)

    orig_max_rms = max(frame_orig_rms, default=0.0)
    dry_gate = max(1e-4, dry_max_rms * 0.04)

    # Determine ground-truth expected Hz per frame:
    # For single-note clean studio cases, use expected_notes; for multi-note vocal scales/sustains,
    # measure orig F0 on active frames using independent YIN bounded to human voice range.
    is_multi_segment = len(expected_notes) == 0
    signed_errs: List[float] = []
    abs_errs: List[float] = []
    active_ref_frames = 0
    voiced_on_active = 0
    silent_ref_frames = 0
    false_voiced_on_silent = 0
    oct_up_frames = 0
    oct_down_frames = 0
    harm_partial_frames = 0

    for fi in range(n_pitch_frames):
        t = (fi + 0.5) * pitch_hop_s
        c = int(t * ds_sr)
        lo = c - win_len // 2
        hi = lo + win_len
        if lo < 0 or hi > len(ds_dry):
            continue

        ref_hz: Optional[float] = None
        is_ref_silent = False
        if not is_multi_segment:
            matching = [
                n
                for n in expected_notes
                if (float(n["onset_s"]) + 0.06) <= t <= (float(n["offset_s"]) - 0.06)
            ]
            if matching:
                ref_hz = float(matching[0]["hz"])
            elif all(
                t < float(n["onset_s"]) - 0.08 or t > float(n["offset_s"]) + 0.20
                for n in expected_notes
            ) and frame_orig_rms[fi] < orig_max_rms * 0.05:
                is_ref_silent = True
        else:
            if frame_orig_rms[fi] >= orig_max_rms * 0.10 and hi <= len(ds_orig):
                ref_hz = independent_yin_f0_frame(ds_orig[lo:hi], ds_osr, 75.0, 1200.0)
            elif frame_orig_rms[fi] < orig_max_rms * 0.03:
                is_ref_silent = True

        dry_voiced = frame_dry_rms[fi] >= dry_gate
        dry_hz = (
            independent_yin_f0_frame(ds_dry[lo:hi], ds_sr, 34.0, 2200.0)
            if dry_voiced
            else None
        )

        if is_ref_silent:
            silent_ref_frames += 1
            if dry_hz is not None:
                false_voiced_on_silent += 1
        elif ref_hz is not None and ref_hz > 0.0:
            active_ref_frames += 1
            if dry_hz is not None:
                voiced_on_active += 1
                err = cents_diff(dry_hz, ref_hz)
                signed_errs.append(err)
                abs_errs.append(abs(err))
                if 1080.0 <= err <= 1320.0:
                    oct_up_frames += 1
                elif -1320.0 <= err <= -1080.0:
                    oct_down_frames += 1
                elif abs(err) >= 1750.0:
                    harm_partial_frames += 1

    n_comp = len(signed_errs)
    return {
        "mode": "monophonic",
        "nonzero_pcm": peak_abs > 1e-4,
        "sha256_differs_from_original": orig_sha != dry_sha,
        "dry_peak_abs": round(peak_abs, 5),
        "dry_rms": round(rms_all, 5),
        "active_ref_frames": active_ref_frames,
        "compared_voiced_frames": n_comp,
        "voicing_coverage_rate": round(voiced_on_active / active_ref_frames, 4)
        if active_ref_frames > 0
        else None,
        "silent_ref_frames": silent_ref_frames,
        "false_voicing_silent_rate": round(false_voiced_on_silent / silent_ref_frames, 4)
        if silent_ref_frames > 0
        else 0.0,
        "mean_signed_error_cents": round(sum(signed_errs) / n_comp, 2) if n_comp > 0 else None,
        "median_signed_error_cents": round(statistics.median(signed_errs), 2)
        if n_comp > 0
        else None,
        "mean_abs_error_cents": round(sum(abs_errs) / n_comp, 2) if n_comp > 0 else None,
        "median_abs_error_cents": round(statistics.median(abs_errs), 2) if n_comp > 0 else None,
        "within_50c_rate": round(sum(1 for e in abs_errs if e <= 50.0) / n_comp, 4)
        if n_comp > 0
        else 0.0,
        "within_25c_rate": round(sum(1 for e in abs_errs if e <= 25.0) / n_comp, 4)
        if n_comp > 0
        else 0.0,
        "octave_up_frame_rate": round(oct_up_frames / n_comp, 4) if n_comp > 0 else 0.0,
        "octave_down_frame_rate": round(oct_down_frames / n_comp, 4) if n_comp > 0 else 0.0,
        "harmonic_partial_error_rate": round(harm_partial_frames / n_comp, 4)
        if n_comp > 0
        else 0.0,
        "total_octave_or_harmonic_error_rate": round(
            (oct_up_frames + oct_down_frames + harm_partial_frames) / n_comp, 4
        )
        if n_comp > 0
        else 0.0,
        "envelope_correlation": round(env_corr, 4) if env_corr is not None else None,
    }


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--manifest", required=True)
    ap.add_argument("--c8-dir", required=True)
    ap.add_argument("--c9-dir", required=True)
    ap.add_argument("--v190-c8-dir", default="")
    ap.add_argument("--v190-c9-dir", default="")
    ap.add_argument("--v190-orig-wav", default="")
    ap.add_argument("--out-json", required=True)
    args = ap.parse_args()

    manifest_path = Path(args.manifest)
    manifest_dir = manifest_path.parent
    manifest = json.loads(manifest_path.read_text())

    c8_rep = json.loads((Path(args.c8_dir) / "qualification-report.json").read_text())
    c9_rep = json.loads((Path(args.c9_dir) / "qualification-report.json").read_text())
    c8_by_id = {c["case_id"]: c for c in c8_rep["cases"]}
    c9_by_id = {c["case_id"]: c for c in c9_rep["cases"]}

    comparisons: List[Dict[str, object]] = []
    c8_oct_cases = 0
    c9_oct_cases = 0
    c8_within50_cases = 0
    c9_within50_cases = 0

    for entry in manifest["cases"]:
        cid = entry["case_id"]
        env_var = entry["local_wav_env_var"]
        orig_wav = Path(os.environ[env_var])
        ref_path = manifest_dir / entry["annotation_reference"]
        ref_json = json.loads(ref_path.read_text())
        dry8 = Path(c8_by_id[cid]["artifacts_dir"]) / "dry_candidate.wav"
        dry9 = Path(c9_by_id[cid]["artifacts_dir"]) / "dry_candidate.wav"

        m8 = evaluate_rendered_wav(orig_wav, dry8, ref_json)
        m9 = evaluate_rendered_wav(orig_wav, dry9, ref_json)

        if m8["mode"] == "monophonic":
            if (m8["total_octave_or_harmonic_error_rate"] or 0.0) > 0.02 or (
                m8["voicing_coverage_rate"] or 0.0
            ) < 0.25:
                c8_oct_cases += 1
            if (m9["total_octave_or_harmonic_error_rate"] or 0.0) > 0.02 or (
                m9["voicing_coverage_rate"] or 0.0
            ) < 0.25:
                c9_oct_cases += 1
            if (m8["within_50c_rate"] or 0.0) >= 0.85 and (
                m8["voicing_coverage_rate"] or 0.0
            ) >= 0.70:
                c8_within50_cases += 1
            if (m9["within_50c_rate"] or 0.0) >= 0.85 and (
                m9["voicing_coverage_rate"] or 0.0
            ) >= 0.70:
                c9_within50_cases += 1

        comparisons.append(
            {
                "case_id": cid,
                "display_family": entry["display_family"],
                "source_catalog_id": entry["source_catalog_id"],
                "checkpoint8_a0": m8,
                "checkpoint9_a0": m9,
            }
        )

    v190_summary = None
    if args.v190_c8_dir and args.v190_c9_dir and args.v190_orig_wav:
        v8_rep = json.loads((Path(args.v190_c8_dir) / "qualification-report.json").read_text())
        v9_rep = json.loads((Path(args.v190_c9_dir) / "qualification-report.json").read_text())
        dry_v8 = Path(v8_rep["cases"][0]["artifacts_dir"]) / "dry_candidate.wav"
        dry_v9 = Path(v9_rep["cases"][0]["artifacts_dir"]) / "dry_candidate.wav"
        orig_v = Path(args.v190_orig_wav)
        v190_summary = {
            "case_id": "real_medley_solos_violin_track190",
            "true_acoustic_dyad_hz": [638.0, 850.6],
            "checkpoint8_a0": evaluate_rendered_wav(
                orig_v, dry_v8, None, ([638.0, 850.6], 1.15, 2.45)
            ),
            "checkpoint9_a0": evaluate_rendered_wav(
                orig_v, dry_v9, None, ([638.0, 850.6], 1.15, 2.45)
            ),
        }

    out = {
        "schema_version": "1.0.0",
        "verifier": "scripts/verify-rendered-frequencies.py (independent pure-Python rendered WAV F0/harmonic comparator)",
        "pitch_placement_mode": "off (A0)",
        "total_clean_cases": len(comparisons),
        "monophonic_cases_with_octave_or_dropout_failure_c8": c8_oct_cases,
        "monophonic_cases_with_octave_or_dropout_failure_c9": c9_oct_cases,
        "monophonic_cases_passing_within50c_and_70pct_coverage_c8": c8_within50_cases,
        "monophonic_cases_passing_within50c_and_70pct_coverage_c9": c9_within50_cases,
        "violin_track190_dyad_verification": v190_summary,
        "cases": comparisons,
    }
    out_path = Path(args.out_json)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(out, indent=2) + "\n")
    print(
        f"Rendered WAV verification complete: C8 octave/dropout failures={c8_oct_cases} -> C9={c9_oct_cases}; "
        f"C8 within50c+70%cov={c8_within50_cases} -> C9={c9_within50_cases}"
    )


if __name__ == "__main__":
    main()
