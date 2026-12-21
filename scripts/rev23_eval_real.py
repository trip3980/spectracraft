#!/usr/bin/env python3
"""
Revision 23 Real-World Acoustic Evaluation Harness (pure Python stdlib + measurement only;
all audio reconstruction runs inside native Rust `spectracraft-qa`).
"""

from __future__ import annotations

import argparse
import json
import math
import pathlib
import statistics
import subprocess
import sys
import time
from typing import Dict, List, Sequence, Tuple

SCRIPT_DIR = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))
import rev22_rust_parity_and_generalization as r22
import phase2_dynamic_harmonics as p2

QA_BIN = str(r22.RUST_QA_BIN)
CLEAN_WAV_DIR = pathlib.Path("/tmp/spectracraft-corpus/clean-ref/mono_wav")
PAMIES_DIR = pathlib.Path("/tmp/spectracraft-corpus/pamies-vila")

# (case_id, wav_path, nominal_f0_hz, family, source_type)
ISOLATED_REAL_CASES = [
    ("tinysol_violin_g3_mf", CLEAN_WAV_DIR / "Vn-ord-G3-mf-4c-N.wav", 196.00, "Strings-Bowed", "TinySOL"),
    ("tinysol_violin_a4_mf", CLEAN_WAV_DIR / "Vn-ord-A4-mf-2c-N.wav", 440.00, "Strings-Bowed", "TinySOL"),
    ("tinysol_violin_e5_mf", CLEAN_WAV_DIR / "Vn-ord-E5-mf-1c-N.wav", 659.25, "Strings-Bowed", "TinySOL"),
    ("tinysol_viola_d4_mf", CLEAN_WAV_DIR / "Va-ord-D4-mf-2c-N.wav", 293.66, "Strings-Bowed", "TinySOL"),
    ("tinysol_cello_c3_mf", CLEAN_WAV_DIR / "Vc-ord-C3-mf-3c-N.wav", 130.81, "Strings-Bowed", "TinySOL"),
    ("tinysol_contrabass_e2_mf", CLEAN_WAV_DIR / "Cb-ord-E2-mf-2c-N.wav", 82.41, "Strings-Bowed", "TinySOL"),
    ("guitarset_hex_g3", CLEAN_WAV_DIR / "clean_guitarset_hex_g3_single.wav", 196.34, "Strings-Plucked", "GuitarSet"),
    ("qm_piano_c2", CLEAN_WAV_DIR / "clean_qm_piano_c2_isolated.wav", 65.41, "Keyboard", "Disklavier"),
    ("qm_piano_c4", CLEAN_WAV_DIR / "clean_qm_piano_c4_isolated.wav", 261.63, "Keyboard", "Disklavier"),
    ("qm_piano_c5", CLEAN_WAV_DIR / "clean_qm_piano_c5_isolated.wav", 523.25, "Keyboard", "Disklavier"),
    ("tinysol_flute_c5_pp", CLEAN_WAV_DIR / "Fl-ord-C5-pp-N-N.wav", 523.25, "Woodwind-Flute", "TinySOL"),
    ("tinysol_clarinet_f3_mf", CLEAN_WAV_DIR / "ClBb-ord-F3-mf-N-N.wav", 174.61, "Woodwind-Reed", "TinySOL"),
    ("tinysol_altosax_f3_mf", CLEAN_WAV_DIR / "ASax-ord-F3-mf-N-N.wav", 174.61, "Woodwind-Reed", "TinySOL"),
    ("tinysol_trumpet_g4_ff", CLEAN_WAV_DIR / "TpC-ord-G4-ff-N-N.wav", 392.00, "Brass", "TinySOL"),
    ("tinysol_accordion_a4_mf", CLEAN_WAV_DIR / "Acc-ord-A4-mf-N-N.wav", 440.00, "Keyboard-Reed", "TinySOL"),
]

VOCAL_CASES = [
    ("vocalset_f9_long_a", CLEAN_WAV_DIR / "f9_long_straight_a.wav", 440.00, "Voice-Female", "VocalSet"),
    ("vocalset_m4_long_a", CLEAN_WAV_DIR / "m4_long_pp_a.wav", 146.83, "Voice-Male", "VocalSet"),
]


def detect_active_span(x: Sequence[float], sr: int, thresh_db: float = -45.0) -> Tuple[float, float]:
    hop = max(64, int(0.01 * sr))
    n_frames = len(x) // hop
    if n_frames == 0:
        return 0.0, len(x) / float(sr)
    rms = [math.sqrt(sum(v * v for v in x[i * hop : (i + 1) * hop]) / hop) for i in range(n_frames)]
    pk = max(rms) if rms else 0.0
    if pk <= 1e-7:
        return 0.0, len(x) / float(sr)
    thr = pk * (10.0 ** (thresh_db / 20.0))
    idx = [i for i, v in enumerate(rms) if v >= thr]
    if not idx:
        return 0.0, len(x) / float(sr)
    return max(0.0, (idx[0] * hop) / sr - 0.01), min(len(x) / float(sr), ((idx[-1] + 1) * hop) / sr + 0.02)


def bin_lsd_mr(ref: Sequence[float], cand: Sequence[float], sr: int) -> float:
    n = min(len(ref), len(cand))
    vals = []
    for n_fft in (1024, 2048):
        if n < n_fft:
            continue
        hop = n_fft
        win = p2.rev20.hann_window(n_fft)
        lo_k = max(1, int(80.0 * n_fft / sr))
        hi_k = min(n_fft // 2 - 1, int(min(12000.0, sr * 0.45) * n_fft / sr))
        ferrs = []
        p = 0
        while p + n_fft <= n:
            rs = ref[p : p + n_fft]
            if math.sqrt(sum(v * v for v in rs) / n_fft) < 0.004:
                p += hop
                continue
            cs = cand[p : p + n_fft]
            sr_f = p2.rev20.radix2_fft([complex(rs[i] * win[i], 0.0) for i in range(n_fft)])
            sc_f = p2.rev20.radix2_fft([complex(cs[i] * win[i], 0.0) for i in range(n_fft)])
            sq = 0.0
            cnt = 0
            for k in range(lo_k, hi_k + 1):
                rd = 20.0 * math.log10(max(abs(sr_f[k]), 1e-6))
                cd = 20.0 * math.log10(max(abs(sc_f[k]), 1e-6))
                d = rd - cd
                sq += d * d
                cnt += 1
            if cnt > 0:
                ferrs.append(math.sqrt(sq / cnt))
            p += hop
        if ferrs:
            vals.append(sum(ferrs) / len(ferrs))
    return sum(vals) / len(vals) if vals else float("nan")


def spectral_centroid_hz(x: Sequence[float], sr: int) -> float:
    n_fft = 2048
    hop = 1024
    win = p2.rev20.hann_window(n_fft)
    bin_hz = sr / float(n_fft)
    cents = []
    p = 0
    while p + n_fft <= len(x):
        seg = x[p : p + n_fft]
        if math.sqrt(sum(v * v for v in seg) / n_fft) >= 0.005:
            sp = p2.rev20.radix2_fft([complex(seg[i] * win[i], 0.0) for i in range(n_fft)])
            num = 0.0
            den = 0.0
            for k in range(1, n_fft // 2):
                m = abs(sp[k])
                num += (k * bin_hz) * m
                den += m
            if den > 1e-8:
                cents.append(num / den)
        p += hop
    return statistics.median(cents) if cents else 0.0


def env_correlation(ref: Sequence[float], cand: Sequence[float], sr: int, hop_s: float = 0.01) -> float:
    hop = max(64, int(hop_s * sr))
    n = min(len(ref), len(cand)) // hop
    if n < 4:
        return 0.0
    re = [math.sqrt(sum(v * v for v in ref[i * hop : (i + 1) * hop]) / hop) for i in range(n)]
    ce = [math.sqrt(sum(v * v for v in cand[i * hop : (i + 1) * hop]) / hop) for i in range(n)]
    mr = sum(re) / n
    mc = sum(ce) / n
    num = sum((re[i] - mr) * (ce[i] - mc) for i in range(n))
    dr = math.sqrt(sum((v - mr) ** 2 for v in re))
    dc = math.sqrt(sum((v - mc) ** 2 for v in ce))
    return num / (dr * dc) if dr > 1e-9 and dc > 1e-9 else 0.0


def blackman_harris_window(n: int) -> List[float]:
    if n <= 1:
        return [1.0] * n
    d = float(n - 1)
    return [
        0.35875
        - 0.48829 * math.cos(2.0 * math.pi * i / d)
        + 0.14128 * math.cos(4.0 * math.pi * i / d)
        - 0.01168 * math.cos(6.0 * math.pi * i / d)
        for i in range(n)
    ]


def estimate_hnr_db(x: Sequence[float], sr: int, f0_hint: float, t0: float, t1: float, b_inharm: float = 0.0) -> float:
    i0 = int(t0 * sr)
    i1 = min(len(x), int(t1 * sr))
    if i1 - i0 < 1024:
        return 0.0
    mid = (i0 + i1) // 2
    win_len = min(4096, max(1024, int(math.ceil(12.0 * sr / max(f0_hint, 35.0)))), i1 - i0)
    w0 = max(i0, min(mid - win_len // 2, i1 - win_len))
    seg = x[w0 : w0 + win_len]
    n_fft = 1 << (win_len - 1).bit_length()
    win = blackman_harris_window(win_len)
    buf = [complex(seg[i] * win[i], 0.0) for i in range(win_len)] + [0j] * (n_fft - win_len)
    sp = p2.rev20.radix2_fft(buf)
    bin_hz = sr / float(n_fft)
    nyq = sr * 0.45
    bw = max(3.0 * bin_hz, 0.22 * f0_hint)
    t_freqs = []
    for k in range(1, 25):
        fk = k * f0_hint * math.sqrt(1.0 + b_inharm * k * k)
        if fk >= nyq:
            break
        t_freqs.append(fk)
    tone_p = 0.0
    noise_p = 0.0
    for b in range(2, n_fft // 2):
        hz = b * bin_hz
        if hz < max(40.0, f0_hint * 0.6):
            continue
        if hz > nyq:
            break
        pw = abs(sp[b]) ** 2
        if any(abs(hz - fk) <= bw for fk in t_freqs):
            tone_p += pw
        else:
            noise_p += pw
    if noise_p <= 1e-18:
        return 60.0
    return max(-20.0, min(60.0, 10.0 * math.log10(max(tone_p, 1e-18) / noise_p)))


def harmonic_vec(x: Sequence[float], sr: int, f0_hz: float, t0: float, t1: float, k_max: int = 19, b_inharm: float = 0.0) -> List[float]:
    i0 = int(t0 * sr)
    i1 = min(len(x), int(t1 * sr))
    mid = (i0 + i1) // 2
    win_len = min(4096, max(512, int(math.ceil(10.0 * sr / max(f0_hz, 35.0)))), max(512, i1 - i0), len(x))
    w0 = max(0, min(mid - win_len // 2, len(x) - win_len))
    win = blackman_harris_window(win_len)
    seg = [x[w0 + i] * win[i] for i in range(win_len)]
    mags = []
    for k in range(1, k_max + 1):
        fk = k * f0_hz * math.sqrt(1.0 + b_inharm * k * k)
        if fk >= sr * 0.46:
            mags.append(0.0)
            continue
        step = 2.0 * math.pi * fk / sr
        cs, sn = math.cos(step), math.sin(step)
        ca, sa = 1.0, 0.0
        re = 0.0
        im = 0.0
        for v in seg:
            re += v * ca
            im -= v * sa
            ca, sa = ca * cs - sa * sn, sa * cs + ca * sn
        mags.append(math.hypot(re, im))
    norm = math.sqrt(sum(v * v for v in mags))
    return [v / norm for v in mags] if norm > 1e-12 else mags


def cosine_sim(a: Sequence[float], b: Sequence[float]) -> float:
    na = math.sqrt(sum(v * v for v in a))
    nb = math.sqrt(sum(v * v for v in b))
    if na <= 1e-12 or nb <= 1e-12:
        return 0.0
    return sum(x * y for x, y in zip(a, b)) / (na * nb)


def compute_metrics(ref: Sequence[float], cand: Sequence[float], sr: int, f0_hz: float, t0: float, t1: float, b_inharm: float = 0.0) -> Dict:
    n = min(len(ref), len(cand))
    ref = ref[:n]
    cand = cand[:n]
    rr = r22.rms_of(ref)
    cr = r22.rms_of(cand)
    rms_err_db = 20.0 * math.log10(max(cr, 1e-9) / max(rr, 1e-9))
    rc = spectral_centroid_hz(ref, sr)
    cc = spectral_centroid_hz(cand, sr)
    hnr_r = estimate_hnr_db(ref, sr, f0_hz, t0, t1, b_inharm)
    hnr_c = estimate_hnr_db(cand, sr, f0_hz, t0, t1, b_inharm)
    hr = harmonic_vec(ref, sr, f0_hz, t0, t1, 19, b_inharm)
    hc = harmonic_vec(cand, sr, f0_hz, t0, t1, 19, b_inharm)
    return {
        "mr_bin_lsd_db": round(bin_lsd_mr(ref, cand, sr), 3),
        "third_oct_lsd_db": round(r22.third_octave_band_lsd_db(ref, cand, sr), 3),
        "harm_cosine": round(cosine_sim(hr, hc), 4),
        "env_corr": round(env_correlation(ref, cand, sr), 5),
        "rms_err_db": round(rms_err_db, 3),
        "ref_centroid_hz": round(rc, 1),
        "cand_centroid_hz": round(cc, 1),
        "centroid_err_pct": round(100.0 * (cc - rc) / max(rc, 1.0), 2),
        "ref_hnr_db": round(hnr_r, 2),
        "cand_hnr_db": round(hnr_c, 2),
        "hnr_err_db": round(hnr_c - hnr_r, 2),
    }


def run_qa_analyze_render(
    wav_path: pathlib.Path,
    out_cues: pathlib.Path,
    out_wav: pathlib.Path,
    f0_hz: float,
    start_s: float,
    end_s: float,
    extra_args: List[str],
) -> Tuple[Dict, float]:
    cmd = [
        QA_BIN, "measured-harmonics", "analyze-render",
        str(wav_path), str(out_cues), str(out_wav),
        "--f0", f"{f0_hz:.4f}",
        "--start", f"{start_s:.4f}",
        "--end", f"{end_s:.4f}",
    ] + extra_args
    t0 = time.monotonic()
    subprocess.run(cmd, capture_output=True, text=True, check=True)
    dt = time.monotonic() - t0
    return json.loads(out_cues.read_text()), dt


def cmd_freeze_rev22(out_json: pathlib.Path) -> None:
    tmp = pathlib.Path("/tmp/spectracraft-rev23-work/rev22-freeze")
    tmp.mkdir(parents=True, exist_ok=True)
    rows = []
    for case_id, wav_p, f0_hz, fam, src in ISOLATED_REAL_CASES + VOCAL_CASES:
        sr, ref = r22.read_mono_wav(wav_p)
        t0, t1 = detect_active_span(ref, sr)
        cues_p = tmp / f"{case_id}.cues.json"
        ren_p = tmp / f"{case_id}.wav"
        extra = ["--adaptive-window", "--follow-pitch"]
        cues, dt = run_qa_analyze_render(wav_p, cues_p, ren_p, f0_hz, t0, t1, extra)
        _, cand = r22.read_mono_wav(ren_p)
        m = compute_metrics(ref, cand, sr, f0_hz, t0, t1)

        cues_s_p = tmp / f"{case_id}.static.cues.json"
        ren_s_p = tmp / f"{case_id}.static.wav"
        run_qa_analyze_render(wav_p, cues_s_p, ren_s_p, f0_hz, t0, t1, extra + ["--static-harmonics", "--no-texture"])
        _, cand_s = r22.read_mono_wav(ren_s_p)
        ms = compute_metrics(ref, cand_s, sr, f0_hz, t0, t1)

        f0s = [fr["f0_hz"] for fr in cues["frames"] if fr["confidence"] >= 0.45]
        med_f0 = statistics.median(f0s) if f0s else f0_hz
        dur_s = len(ref) / float(sr)
        mean_nr = sum(fr["noise_ratio"] for fr in cues["frames"]) / max(1, len(cues["frames"]))
        row = {
            "case_id": case_id,
            "family": fam,
            "source": src,
            "dur_s": round(dur_s, 3),
            "supplied_external": {"f0_hz": f0_hz, "start_s": round(t0, 3), "end_s": round(t1, 3)},
            "discovered": {
                "regime": cues["excitation_regime"],
                "interior_drop_db": round(cues["interior_drop_db"], 2),
                "median_tracked_f0_hz": round(med_f0, 2),
                "mean_noise_ratio": round(mean_nr, 4),
                "cue_bytes_pretty": cues_p.stat().st_size,
                "cue_bytes_per_s": round(cues_p.stat().st_size / max(dur_s, 1e-6), 1),
                "runtime_s": round(dt, 3),
            },
            "rev22_dynamic": m,
            "rev22_static_no_tex": ms,
        }
        rows.append(row)
        print(
            f"  {case_id:24s} | reg={cues['excitation_regime'][:6]:6s} | "
            f"3oct={m['third_oct_lsd_db']:5.2f} (st {ms['third_oct_lsd_db']:5.2f}) | "
            f"cos={m['harm_cosine']:.3f} | env={m['env_corr']:.4f} | "
            f"hnr={m['hnr_err_db']:+6.2f}dB | cent={m['centroid_err_pct']:+6.1f}% | "
            f"nr={mean_nr:.3f} | f0={med_f0:6.1f}",
            flush=True,
        )

    report = {
        "schema_version": 1,
        "engine_revision": 22,
        "note": "Unchanged Revision 22 binary baseline on real CC-BY-4.0 recordings BEFORE any Rev 23 DSP edits. External inputs (--f0, --start, --end) explicitly recorded.",
        "n_cases": len(rows),
        "cases": rows,
    }
    out_json.parent.mkdir(parents=True, exist_ok=True)
    out_json.write_text(json.dumps(report, indent=2) + "\n")
    print(f"\nWrote frozen Rev 22 baseline ({len(rows)} cases) to {out_json}")


def _resolve_cases(wav_dir_override: str | None) -> List[Tuple[str, pathlib.Path, float, str, str]]:
    base = ISOLATED_REAL_CASES + VOCAL_CASES
    if not wav_dir_override:
        return base
    ov = pathlib.Path(wav_dir_override)
    return [(cid, ov / wp.name, f0, fam, src) for cid, wp, f0, fam, src in base]


def cmd_4way(out_json: pathlib.Path, wav_dir_override: str | None, noise_bands: int, case_filter: str | None) -> None:
    tmp = pathlib.Path("/tmp/spectracraft-rev23-work/4way")
    tmp.mkdir(parents=True, exist_ok=True)
    cases = _resolve_cases(wav_dir_override)
    if case_filter:
        wanted = {c.strip() for c in case_filter.split(",") if c.strip()}
        cases = [c for c in cases if c[0] in wanted]
    if not cases:
        raise SystemExit("No matching cases selected for --mode 4way.")

    missing = [str(wp) for _, wp, _, _, _ in cases if not wp.is_file()]
    if missing:
        raise SystemExit(
            f"BLOCKED: {len(missing)} required real WAV file(s) missing (first: {missing[0]}). "
            "Supply approved CC-BY-4.0 recordings via --wav-dir or restore /tmp/spectracraft-corpus/clean-ref/mono_wav."
        )

    configs = [
        ("static_no_tex", ["--static-harmonics", "--no-texture"]),
        ("static_tex", ["--static-harmonics"]),
        ("dynamic_no_tex", ["--no-texture"]),
        ("dynamic_tex", []),
    ]
    rows = []
    for case_id, wav_p, f0_hz, fam, src in cases:
        sr, ref = r22.read_mono_wav(wav_p)
        t0, t1 = detect_active_span(ref, sr)
        base_extra = ["--adaptive-window", "--follow-pitch", "--noise-bands", str(noise_bands), "--compact"]
        arms: Dict[str, Dict] = {}
        regime = "unknown"
        interior_drop_db = 0.0
        for label, extra in configs:
            cues_p = tmp / f"{case_id}.{label}.cues.json"
            ren_p = tmp / f"{case_id}.{label}.wav"
            cues, dt = run_qa_analyze_render(wav_p, cues_p, ren_p, f0_hz, t0, t1, base_extra + extra)
            _, cand = r22.read_mono_wav(ren_p)
            m = compute_metrics(ref, cand, sr, f0_hz, t0, t1)
            m["runtime_s"] = round(dt, 3)
            arms[label] = m
            if label == "dynamic_tex":
                regime = cues["excitation_regime"]
                interior_drop_db = round(cues["interior_drop_db"], 2)

        def _effects(metric: str) -> Dict[str, float]:
            a00 = arms["static_no_tex"][metric]
            a01 = arms["static_tex"][metric]
            a10 = arms["dynamic_no_tex"][metric]
            a11 = arms["dynamic_tex"][metric]
            return {
                "harmonic_motion_main_effect": round(0.5 * ((a10 - a00) + (a11 - a01)), 3),
                "texture_main_effect": round(0.5 * ((a01 - a00) + (a11 - a10)), 3),
                "interaction": round((a11 - a10) - (a01 - a00), 3),
            }

        row = {
            "case_id": case_id,
            "family": fam,
            "source": src,
            "supplied_external": {"f0_hz": f0_hz, "start_s": round(t0, 3), "end_s": round(t1, 3), "noise_bands": noise_bands},
            "discovered": {"regime": regime, "interior_drop_db": interior_drop_db},
            "arms": arms,
            "effects": {
                "third_oct_lsd_db": _effects("third_oct_lsd_db"),
                "mr_bin_lsd_db": _effects("mr_bin_lsd_db"),
                "centroid_err_pct": _effects("centroid_err_pct"),
                "hnr_err_db": _effects("hnr_err_db"),
                "env_corr": _effects("env_corr"),
            },
        }
        rows.append(row)
        print(
            f"  {case_id:24s} | 3oct s0={arms['static_no_tex']['third_oct_lsd_db']:5.2f} "
            f"s1={arms['static_tex']['third_oct_lsd_db']:5.2f} "
            f"d0={arms['dynamic_no_tex']['third_oct_lsd_db']:5.2f} "
            f"d1={arms['dynamic_tex']['third_oct_lsd_db']:5.2f} | "
            f"int={row['effects']['third_oct_lsd_db']['interaction']:+5.2f}",
            flush=True,
        )

    report = {
        "schema_version": 1,
        "mode": "controlled_4way_ablation",
        "noise_bands": noise_bands,
        "note": "Isolates harmonic motion (static vs dynamic) from stochastic texture (off vs on) and records interaction term. Supplied hints (--f0, --start, --end) explicitly recorded.",
        "n_cases": len(rows),
        "cases": rows,
    }
    out_json.parent.mkdir(parents=True, exist_ok=True)
    out_json.write_text(json.dumps(report, indent=2) + "\n")
    print(f"\nWrote controlled 4-way report ({len(rows)} cases) to {out_json}")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--mode", choices=["freeze-rev22", "4way"], required=True)
    ap.add_argument("--out", default="docs/checkpoints/checkpoint9/rev23-real-first-attempt-rev22.json")
    ap.add_argument("--wav-dir", default=None, help="Override directory containing approved mono WAVs.")
    ap.add_argument("--noise-bands", type=int, default=4, help="Noise bands for --mode 4way (4 or 8..32).")
    ap.add_argument("--cases", default=None, help="Comma-separated case_id subset for --mode 4way.")
    args = ap.parse_args()
    if args.mode == "freeze-rev22":
        cmd_freeze_rev22(pathlib.Path(args.out))
    elif args.mode == "4way":
        cmd_4way(pathlib.Path(args.out), args.wav_dir, args.noise_bands, args.cases)


if __name__ == "__main__":
    main()
