#!/usr/bin/env python3
"""
SpectraCraft Clean-Strings Validation Harness (SC-VALIDATE-01)

Executes deterministic, one-family-at-a-time clean bowed-string validation
against known ground-truth reference values under neutral Profile A0
(PitchPlacementMode::Off, NoteConsistency: off, 0 manual patches, Stages 2-5 bypassed).

Tiers supported:
  - pass1 (CSB-STR-01):
      Fixture 1A: TinySOL v6.0 isolated bowed violin A4 (Vn-ord-A4-mf-2c-N.wav, CC BY 4.0)
      Fixture 1B: Deterministic 48 kHz controlled bowed violin single-note (A4 440.00 Hz)
                  + two-note fifth overlap (A4 440.00 Hz + E5 659.2551 Hz)
  - pass2_violin_registers (CSB-STR-02):
      TinySOL v6.0 isolated bowed violin G3, E5, E6 + controlled 3:4 fourth overlap (638.00 + 850.67 Hz)
  - pass3_bowed_family (CSB-STR-03):
      TinySOL v6.0 isolated bowed Viola (C3, D4), Cello (C2, C3, C4), Contrabass Arco (E1, E2)
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import math
import shutil
import struct
import subprocess
import sys
import wave
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple

REPO_ROOT = Path(__file__).resolve().parent.parent
VRF_PATH = REPO_ROOT / "scripts" / "verify-rendered-frequencies.py"

_spec = importlib.util.spec_from_file_location("vrf", VRF_PATH)
assert _spec is not None and _spec.loader is not None
vrf = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(vrf)


SOURCE_CATALOG_INDEX: Dict[str, int] = {
    "strings___plucked_&_fretted_acoustic_guitar__dreadnought_steel_": 6,
    "strings___bowed_violin__solo_": 23,
    "strings___bowed_viola": 24,
    "strings___bowed_cello": 25,
    "strings___bowed_double_bass__arco_": 27,
    "winds___woodwinds_concert_flute__c_": 34,
    "winds___woodwinds_oboe": 44,
    "winds___woodwinds_bb_clarinet": 46,
    "winds___woodwinds_bassoon": 49,
    "winds___woodwinds_alto_saxophone": 52,
    "winds___brass_c_trumpet": 55,
    "winds___brass_french_horn": 59,
    "winds___brass_tenor_trombone": 60,
    "winds___brass_bbb_tuba": 65,
    "keyboards_&_free_reed_concert_grand_piano__lid_open_": 92,
    "keyboards_&_free_reed_piano_accordion": 102,
    "male_male_bass_voice": 115,
    "female_female_soprano_voice": 125,
}

NEUTRAL_A0_VOICING: Dict[str, Any] = {
    "pitch_placement_mode": "off",
    "pitch_interpretation": {
        "note_consistency_enabled": False,
        "note_consistency_strength": 0.0,
    },
}

SUBHARMONIC_AND_OCTAVE_RATIOS: Tuple[float, ...] = (
    0.25,
    1.0 / 3.0,
    0.5,
    2.0 / 3.0,
    2.0,
    3.0,
    4.0,
)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while True:
            chunk = f.read(1024 * 1024)
            if not chunk:
                break
            h.update(chunk)
    return h.hexdigest()


def resolve_corpus_wav(corpus_dir: Path, entry: Dict[str, Any]) -> Path:
    rel_asset = entry["asset_identifier"].split("::")[-1]
    cand1 = corpus_dir / Path(rel_asset).name
    if cand1.exists():
        return cand1
    cand2 = corpus_dir / f"{entry['case_id']}.wav"
    if cand2.exists():
        return cand2
    expected_sha = entry["expected_wav_sha256"]
    for p in sorted(corpus_dir.glob("*.wav")):
        if sha256_file(p) == expected_sha:
            return p
    return cand1


def generate_controlled_violin_wav(
    out_wav: Path,
    single_hz: float = 440.0,
    dyad_hz: Tuple[float, float] = (440.0, 659.2551),
    sr: int = 48000,
) -> Dict[str, Any]:
    """
    Generate deterministic 3.000000 s (144,000 samples @ 48 kHz) clean bowed-violin WAV:
      [0.0000, 0.1500): silence
      [0.1500, 0.9500): active single-note bowed excitation (single_hz)
      [0.9500, 1.0800): passive exponential string decay (tau = 0.038 s)
      [1.0800, 1.2500): inter-passage silence
      [1.2500, 2.4500): active simultaneous two-note bowed overlap (dyad_hz[0] + dyad_hz[1])
      [2.4500, 2.6000): passive exponential string decay (tau = 0.038 s)
      [2.6000, 3.0000]: post-termination silence
    """
    n_samples = sr * 3
    nyq_guard = 0.45 * sr
    attack_s = 0.035
    tau_rel = 0.038

    def render_bowed_voice(
        f0: float,
        t_on: float,
        t_active_off: float,
        t_passive_end: float,
        phase_seed: float,
        voice_gain: float,
    ) -> List[float]:
        buf = [0.0] * n_samples
        harmonics: List[Tuple[int, float, float]] = []
        for k in range(1, 15):
            fh = k * f0
            if fh >= nyq_guard:
                break
            bridge_emph = 1.0 + 0.35 * math.exp(-(((fh - 2650.0) / 650.0) ** 2))
            amp_k = (1.0 / (k ** 1.15)) * bridge_emph
            ph_k = phase_seed * k + 0.13 * (k - 1)
            harmonics.append((k, amp_k, ph_k))
        norm = sum(a for _, a, _ in harmonics) or 1.0
        i_start = max(0, int(round(t_on * sr)))
        i_end = min(n_samples, int(round(t_passive_end * sr)))
        two_pi_f0_sr = 2.0 * math.pi * f0 / sr
        for i in range(i_start, i_end):
            t = i / sr
            if t < t_active_off:
                dt = t - t_on
                if dt < attack_s:
                    env = 0.5 * (1.0 - math.cos(math.pi * dt / attack_s))
                else:
                    env = 1.0
            else:
                env = math.exp(-(t - t_active_off) / tau_rel)
            base_ph = two_pi_f0_sr * i
            val = 0.0
            for k, amp_k, ph_k in harmonics:
                val += amp_k * math.sin(k * base_ph + ph_k)
            buf[i] = voice_gain * env * (val / norm)
        return buf

    v_single = render_bowed_voice(single_hz, 0.15, 0.95, 1.08, 0.17, 0.24)
    v_dyad_lo = render_bowed_voice(dyad_hz[0], 1.25, 2.45, 2.60, 0.31, 0.18)
    v_dyad_hi = render_bowed_voice(dyad_hz[1], 1.25, 2.45, 2.60, 0.73, 0.18)

    out_wav.parent.mkdir(parents=True, exist_ok=True)
    pcm_bytes = bytearray(n_samples * 2)
    for i in range(n_samples):
        s = v_single[i] + v_dyad_lo[i] + v_dyad_hi[i]
        q = max(-32767, min(32767, int(round(s * 32767.0))))
        struct.pack_into("<h", pcm_bytes, i * 2, q)

    with wave.open(str(out_wav), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(sr)
        wf.writeframes(bytes(pcm_bytes))

    return {
        "sample_rate_hz": sr,
        "samples": n_samples,
        "duration_s": 3.0,
        "single_hz": single_hz,
        "dyad_hz": [dyad_hz[0], dyad_hz[1]],
        "wav_sha256": sha256_file(out_wav),
    }


def run_deterministic_a0_renders(
    qa_bin: Path,
    input_wav: Path,
    catalog_source_id: str,
    work_dir: Path,
) -> Dict[str, Any]:
    """
    Execute Run 1, Run 2 (repeatable determinism check), and V04 (source-free cues-only
    fresh synthesis after deleting ephemeral source WAV copy) under neutral Profile A0.
    """
    work_dir.mkdir(parents=True, exist_ok=True)
    source_idx = str(SOURCE_CATALOG_INDEX[catalog_source_id])
    voicing_path = work_dir / "voicing-a0.json"
    voicing_path.write_text(json.dumps(NEUTRAL_A0_VOICING, indent=2) + "\n")

    run1_cues = work_dir / "run1-cues.json"
    run1_dry = work_dir / "run1-dry.wav"
    run2_cues = work_dir / "run2-cues.json"
    run2_dry = work_dir / "run2-dry.wav"

    for cues_p, dry_p in ((run1_cues, run1_dry), (run2_cues, run2_dry)):
        subprocess.run(
            [
                str(qa_bin),
                "analyze-source-cues",
                str(input_wav),
                source_idx,
                str(cues_p),
            ],
            check=True,
            capture_output=True,
            text=True,
        )
        subprocess.run(
            [
                str(qa_bin),
                "render-dry-source",
                str(cues_p),
                source_idx,
                str(dry_p),
                str(voicing_path),
            ],
            check=True,
            capture_output=True,
            text=True,
        )

    # V04 source-free replay: analyze from an ephemeral copy, delete the source WAV,
    # and synthesize fresh audio in a separate process solely from cues.json.
    v04_dir = work_dir / "v04_isolation"
    v04_dir.mkdir(parents=True, exist_ok=True)
    ephemeral_wav = v04_dir / "ephemeral-input.wav"
    v04_cues = v04_dir / "v04-cues.json"
    v04_dry = v04_dir / "v04-dry.wav"
    shutil.copy2(input_wav, ephemeral_wav)
    subprocess.run(
        [str(qa_bin), "analyze-source-cues", str(ephemeral_wav), source_idx, str(v04_cues)],
        check=True,
        capture_output=True,
        text=True,
    )
    ephemeral_wav.unlink()
    assert not ephemeral_wav.exists(), "ephemeral WAV must be absent before V04 render"
    subprocess.run(
        [
            str(qa_bin),
            "render-dry-source",
            str(v04_cues),
            source_idx,
            str(v04_dry),
            str(voicing_path),
        ],
        check=True,
        capture_output=True,
        text=True,
    )

    r1_cues_sha = sha256_file(run1_cues)
    r2_cues_sha = sha256_file(run2_cues)
    v04_cues_sha = sha256_file(v04_cues)
    r1_dry_sha = sha256_file(run1_dry)
    r2_dry_sha = sha256_file(run2_dry)
    v04_dry_sha = sha256_file(v04_dry)

    cues_obj = json.loads(run1_cues.read_text())
    raw_notes = cues_obj.get("notes", [])
    parsed_notes: List[Dict[str, Any]] = []
    for n in raw_notes:
        hz_list = n.get("hz") or []
        med_hz = sorted(hz_list)[len(hz_list) // 2] if hz_list else 0.0
        start_s = float(n.get("start", 0.0))
        end_s = float(n.get("end", start_s))
        parsed_notes.append(
            {
                "string_id": n.get("string_id", 0) or 0,
                "start_s": round(start_s, 6),
                "end_s": round(end_s, 6),
                "duration_s": round(max(0.0, end_s - start_s), 6),
                "median_hz": round(float(med_hz), 4),
                "frame_count": len(hz_list),
                "accent": float(n.get("accent") or 0.0),
                "re_picks_count": len(n.get("re_picks") or []),
            }
        )

    return {
        "catalog_source_id": catalog_source_id,
        "catalog_source_index": int(source_idx),
        "run1_cues_sha256": r1_cues_sha,
        "run2_cues_sha256": r2_cues_sha,
        "v04_cues_sha256": v04_cues_sha,
        "run1_dry_wav_sha256": r1_dry_sha,
        "run2_dry_wav_sha256": r2_dry_sha,
        "v04_dry_wav_sha256": v04_dry_sha,
        "determinism_cues_match": r1_cues_sha == r2_cues_sha == v04_cues_sha,
        "determinism_dry_wav_match": r1_dry_sha == r2_dry_sha == v04_dry_sha,
        "dry_wav_path": str(run1_dry),
        "cue_notes": parsed_notes,
    }


def measure_acoustic_envelope_boundaries(
    pcm: Sequence[float],
    sr: int,
    search_start_s: float,
    search_end_s: float,
) -> Dict[str, Any]:
    """
    Measure acoustic onset and termination on rendered dry audio using non-overlapping
    5 ms RMS frames so zero-valued pre-onset samples are not smeared backward by lookahead.
    """
    hop = max(1, int(round(0.005 * sr)))
    i_lo = max(0, int(round(search_start_s * sr)))
    i_hi = min(len(pcm), int(round(search_end_s * sr)))
    frames: List[Tuple[float, float]] = []
    idx = i_lo
    while idx + hop <= i_hi:
        seg = pcm[idx : idx + hop]
        rms = math.sqrt(sum(x * x for x in seg) / len(seg))
        t_mid = (idx + 0.5 * hop) / sr
        frames.append((t_mid, rms))
        idx += hop
    if not frames:
        return {"peak_rms": 0.0, "acoustic_onset_s": None, "acoustic_offset_s": None}

    peak_rms = max(r for _, r in frames)
    if peak_rms <= 1e-7:
        return {"peak_rms": peak_rms, "acoustic_onset_s": None, "acoustic_offset_s": None}

    # -35 dB relative to passage peak (1.78% amplitude) marks physical excitation emergence/termination
    thresh = max(1e-5, peak_rms * (10.0 ** (-35.0 / 20.0)))
    active_times = [t for t, r in frames if r >= thresh]
    if not active_times:
        return {"peak_rms": peak_rms, "acoustic_onset_s": None, "acoustic_offset_s": None}

    return {
        "peak_rms": round(peak_rms, 6),
        "threshold_rms": round(thresh, 6),
        "acoustic_onset_s": round(active_times[0], 5),
        "acoustic_offset_s": round(active_times[-1], 5),
    }


def evaluate_monophonic_passage_against_ref(
    dry_pcm: Sequence[float],
    dry_sr: int,
    f_ref_hz: float,
    t_onset_s: float,
    t_active_release_s: float,
    t_passive_end_s: float,
    silent_intervals: Sequence[Tuple[float, float]],
    search_window_s: Tuple[float, float],
    cue_notes: Sequence[Dict[str, Any]],
) -> Dict[str, Any]:
    """
    Evaluate unfolded pitch/octave, timing, post-release re-attacks, and silent-region false voicing
    for a known single-note passage.
    """
    win = max(2048, int(round(0.093 * dry_sr)))
    if win % 2 == 1:
        win += 1
    hop = max(1, int(round(0.040 * dry_sr)))
    f_min = max(32.0, min(55.0, f_ref_hz * 0.40))
    f_max = max(2600.0, f_ref_hz * 2.6)

    # Interior active-excitation frames (avoiding 45 ms window boundary straddle at edges)
    eval_lo_s = min(t_onset_s + 0.055, 0.5 * (t_onset_s + t_active_release_s))
    eval_hi_s = max(eval_lo_s + 0.050, t_active_release_s - 0.055)
    i_start = max(0, int(round(eval_lo_s * dry_sr)))
    i_stop = min(len(dry_pcm) - win, int(round(eval_hi_s * dry_sr)))

    raw_errors_cents: List[float] = []
    wrong_octave_frames = 0
    unvoiced_active_frames = 0
    total_active_frames = 0

    all_rms = []
    for p in range(0, max(1, len(dry_pcm) - win), hop):
        seg = dry_pcm[p : p + win]
        all_rms.append(math.sqrt(sum(x * x for x in seg) / len(seg)))
    peak_global_rms = max(all_rms) if all_rms else 0.0
    active_floor = max(1e-5, peak_global_rms * 0.015)

    pos = i_start
    while pos <= i_stop:
        total_active_frames += 1
        frame = list(dry_pcm[pos : pos + win])
        fr_rms = math.sqrt(sum(x * x for x in frame) / len(frame))
        f_est = (
            vrf.independent_f0_frame_v3(frame, dry_sr, f_min, f_max)
            if fr_rms >= active_floor
            else None
        )
        if f_est is None or f_est <= 0.0:
            unvoiced_active_frames += 1
        else:
            err_c = 1200.0 * math.log2(f_est / f_ref_hz)
            raw_errors_cents.append(err_c)
            abs_c = abs(err_c)
            if any(abs(abs_c - oct_c) <= 150.0 for oct_c in (1200.0, 2400.0, 3600.0)) or abs(
                abs_c - 702.0
            ) <= 90.0:
                wrong_octave_frames += 1
        pos += hop

    denom = max(1, total_active_frames)
    within_50c = sum(1 for e in raw_errors_cents if abs(e) <= 50.0) / denom
    mae_c = (
        sum(abs(e) for e in raw_errors_cents) / len(raw_errors_cents)
        if raw_errors_cents
        else 9999.0
    )
    sorted_abs = sorted(abs(e) for e in raw_errors_cents)
    med_abs_c = sorted_abs[len(sorted_abs) // 2] if sorted_abs else 9999.0
    p95_abs_c = (
        sorted_abs[min(len(sorted_abs) - 1, int(math.floor(0.95 * len(sorted_abs))))]
        if sorted_abs
        else 9999.0
    )

    # Silent-interval false voicing check
    silent_total = 0
    silent_voiced = 0
    for s_lo, s_hi in silent_intervals:
        # Leave 25 ms margin from active boundaries for 93 ms analysis window
        p_lo = max(0, int(round((s_lo + 0.010) * dry_sr)))
        p_hi = min(len(dry_pcm) - win, int(round((s_hi - 0.025) * dry_sr)) - win)
        q = p_lo
        while q <= p_hi:
            silent_total += 1
            fr = list(dry_pcm[q : q + win])
            fr_rms = math.sqrt(sum(x * x for x in fr) / len(fr))
            fe = (
                vrf.independent_f0_frame_v3(fr, dry_sr, f_min, f_max)
                if fr_rms >= active_floor
                else None
            )
            if fe is not None and fe > 0.0:
                silent_voiced += 1
            q += hop
    silent_false_rate = (silent_voiced / silent_total) if silent_total > 0 else 0.0

    # Cue & acoustic timing within passage search window
    win_lo, win_hi = search_window_s
    matching_notes = [
        n
        for n in cue_notes
        if n["end_s"] > win_lo + 0.02 and n["start_s"] < win_hi - 0.02
    ]
    env_bounds = measure_acoustic_envelope_boundaries(dry_pcm, dry_sr, win_lo, win_hi)

    if matching_notes:
        cue_onset_s = min(n["start_s"] for n in matching_notes)
        cue_offset_s = max(n["end_s"] for n in matching_notes)
    else:
        cue_onset_s = None
        cue_offset_s = None

    det_onset_s = (
        cue_onset_s if cue_onset_s is not None else env_bounds["acoustic_onset_s"]
    )
    det_offset_s = (
        cue_offset_s if cue_offset_s is not None else env_bounds["acoustic_offset_s"]
    )

    onset_abs_err_s = (
        abs(det_onset_s - t_onset_s) if det_onset_s is not None else 999.0
    )
    release_in_window = (
        det_offset_s is not None
        and (t_active_release_s - 0.050) <= det_offset_s <= (t_passive_end_s + 0.050)
    )

    post_release_reattacks = sum(
        1
        for n in matching_notes
        if n["start_s"] > t_active_release_s + 0.020
    )

    return {
        "pitch_and_octave": {
            "reference_f0_hz": round(f_ref_hz, 4),
            "active_frames": total_active_frames,
            "voiced_frames": len(raw_errors_cents),
            "unvoiced_active_frames": unvoiced_active_frames,
            "within_50c_rate": round(within_50c, 5),
            "mae_cents": round(mae_c, 3),
            "median_abs_cents": round(med_abs_c, 3),
            "p95_abs_cents": round(p95_abs_c, 3),
            "wrong_octave_frame_count": wrong_octave_frames,
            "wrong_octave_rate": round(wrong_octave_frames / denom, 5),
        },
        "timing": {
            "known_onset_s": round(t_onset_s, 5),
            "known_active_release_s": round(t_active_release_s, 5),
            "known_passive_end_s": round(t_passive_end_s, 5),
            "detected_cue_onset_s": cue_onset_s,
            "detected_cue_offset_s": cue_offset_s,
            "acoustic_onset_s": env_bounds["acoustic_onset_s"],
            "acoustic_offset_s": env_bounds["acoustic_offset_s"],
            "onset_abs_error_s": round(onset_abs_err_s, 5),
            "release_within_valid_envelope": release_in_window,
            "post_release_reattack_count": post_release_reattacks,
            "silent_frames_evaluated": silent_total,
            "silent_false_voiced_frames": silent_voiced,
            "silent_false_voiced_rate": round(silent_false_rate, 5),
        },
        "matching_cue_notes": matching_notes,
    }


def evaluate_two_note_overlap_passage(
    orig_pcm: Sequence[float],
    orig_sr: int,
    dry_pcm: Sequence[float],
    dry_sr: int,
    f1_hz: float,
    f2_hz: float,
    t_onset_s: float,
    t_active_release_s: float,
    t_passive_end_s: float,
    search_window_s: Tuple[float, float],
    cue_notes: Sequence[Dict[str, Any]],
) -> Dict[str, Any]:
    """
    Evaluate simultaneous two-voice bowed overlap using independent time-resolved
    multi-F0 evaluator v3 on 40 ms hops.
    """
    events = [
        {"onset_s": t_onset_s, "offset_s": t_active_release_s, "hz": f1_hz},
        {"onset_s": t_onset_s, "offset_s": t_active_release_s, "hz": f2_hz},
    ]
    poly_v3 = vrf.evaluate_polyphonic_time_resolved_v3(
        list(dry_pcm), dry_sr, list(orig_pcm), orig_sr, events, hop_s=0.040
    )
    frame_rows = poly_v3.get("time_resolved_candidates", [])

    overlap_frames = [
        row
        for row in frame_rows
        if (t_onset_s + 0.045) <= float(row["t_s"]) <= (t_active_release_s - 0.045)
    ]
    interior_frames = [
        row
        for row in frame_rows
        if (t_onset_s + 0.080) <= float(row["t_s"]) <= (t_active_release_s - 0.080)
    ]

    def score_frames(rows: Sequence[Dict[str, Any]]) -> Dict[str, Any]:
        n_f = len(rows)
        both = 0
        v1_errs: List[float] = []
        v2_errs: List[float] = []
        missing_v1 = 0
        missing_v2 = 0
        extra_frames = 0
        subharm_frames = 0
        for row in rows:
            cands = [float(c) for c in row.get("candidates_hz", [])]
            m1 = [c for c in cands if abs(1200.0 * math.log2(c / f1_hz)) <= 50.0]
            m2 = [c for c in cands if abs(1200.0 * math.log2(c / f2_hz)) <= 50.0]
            if m1:
                best1 = min(m1, key=lambda c: abs(1200.0 * math.log2(c / f1_hz)))
                v1_errs.append(abs(1200.0 * math.log2(best1 / f1_hz)))
            else:
                missing_v1 += 1
            if m2:
                best2 = min(m2, key=lambda c: abs(1200.0 * math.log2(c / f2_hz)))
                v2_errs.append(abs(1200.0 * math.log2(best2 / f2_hz)))
            else:
                missing_v2 += 1
            if m1 and m2:
                both += 1

            unmatched = [
                c
                for c in cands
                if abs(1200.0 * math.log2(c / f1_hz)) > 50.0
                and abs(1200.0 * math.log2(c / f2_hz)) > 50.0
            ]
            if unmatched:
                extra_frames += 1
                for u in unmatched:
                    for base_f in (f1_hz, f2_hz):
                        for ratio in SUBHARMONIC_AND_OCTAVE_RATIOS:
                            if abs(1200.0 * math.log2(u / (base_f * ratio))) <= 65.0:
                                subharm_frames += 1
                                break
        denom = max(1, n_f)
        return {
            "frame_count": n_f,
            "both_voices_retained_frames": both,
            "dual_voice_retention_rate": round(both / denom, 5),
            "voice_1_mae_cents": round(sum(v1_errs) / len(v1_errs), 3) if v1_errs else 9999.0,
            "voice_2_mae_cents": round(sum(v2_errs) / len(v2_errs), 3) if v2_errs else 9999.0,
            "missing_voice_1_frames": missing_v1,
            "missing_voice_2_frames": missing_v2,
            "false_extra_voice_frames": extra_frames,
            "false_extra_voice_rate": round(extra_frames / denom, 5),
            "virtual_subharmonic_or_octave_frames": subharm_frames,
        }

    full_stats = score_frames(overlap_frames)
    interior_stats = score_frames(interior_frames)

    win_lo, win_hi = search_window_s
    ov_notes = [
        n
        for n in cue_notes
        if n["end_s"] > win_lo + 0.02 and n["start_s"] < win_hi - 0.02
    ]
    v1_notes = [
        n for n in ov_notes if abs(1200.0 * math.log2(max(1.0, n["median_hz"]) / f1_hz)) <= 65.0
    ]
    v2_notes = [
        n for n in ov_notes if abs(1200.0 * math.log2(max(1.0, n["median_hz"]) / f2_hz)) <= 65.0
    ]
    missing_voice_count = (0 if v1_notes else 1) + (0 if v2_notes else 1)

    v1_on_err = abs(min(n["start_s"] for n in v1_notes) - t_onset_s) if v1_notes else 999.0
    v2_on_err = abs(min(n["start_s"] for n in v2_notes) - t_onset_s) if v2_notes else 999.0
    v1_off = max(n["end_s"] for n in v1_notes) if v1_notes else -1.0
    v2_off = max(n["end_s"] for n in v2_notes) if v2_notes else -1.0

    rel_ok = (
        (t_active_release_s - 0.050) <= v1_off <= (t_passive_end_s + 0.050)
        and (t_active_release_s - 0.050) <= v2_off <= (t_passive_end_s + 0.050)
    )
    post_rel_reattacks = sum(
        1 for n in ov_notes if n["start_s"] > t_active_release_s + 0.020
    )

    return {
        "target_voices_hz": [round(f1_hz, 4), round(f2_hz, 4)],
        "full_overlap": full_stats,
        "interior_overlap": interior_stats,
        "missing_voice_count": missing_voice_count,
        "persistent_false_additional_voices_v3": poly_v3.get("false_additional_voices", []),
        "v3_simultaneous_voice_coverage": round(
            float(poly_v3.get("simultaneous_voice_coverage", 0.0)), 5
        ),
        "timing": {
            "voice_1_onset_abs_error_s": round(v1_on_err, 5),
            "voice_2_onset_abs_error_s": round(v2_on_err, 5),
            "voice_1_offset_s": round(v1_off, 5),
            "voice_2_offset_s": round(v2_off, 5),
            "both_voices_release_within_valid_envelope": rel_ok,
            "post_release_reattack_count": post_rel_reattacks,
        },
        "matching_cue_notes": ov_notes,
    }


def evaluate_tinysol_case(
    qa_bin: Path,
    case_id: str,
    tinysol_dir: Path,
    work_root: Path,
) -> Dict[str, Any]:
    manifest = json.loads(
        (
            REPO_ROOT
            / "spectracraft-mono"
            / "source-qualification"
            / "clean-reference-manifest.json"
        ).read_text()
    )
    entry = next(c for c in manifest["cases"] if c["case_id"] == case_id)
    ref_path = (
        REPO_ROOT
        / "spectracraft-mono"
        / "source-qualification"
        / "clean-references-v1.1"
        / f"{case_id}.json"
    )
    ref = json.loads(ref_path.read_text())

    wav_path = resolve_corpus_wav(tinysol_dir, entry)
    actual_sha = sha256_file(wav_path)
    expected_sha = entry["expected_wav_sha256"]
    assert actual_sha == expected_sha, f"SHA-256 mismatch on {case_id}: {actual_sha} != {expected_sha}"

    renders = run_deterministic_a0_renders(
        qa_bin, wav_path, entry["source_catalog_id"], work_root / case_id
    )
    orig_sr, orig_pcm, _ = vrf.read_riff_wav_mono(wav_path)
    dry_sr, dry_pcm, _ = vrf.read_riff_wav_mono(Path(renders["dry_wav_path"]))

    f0_char = ref["independent_f0_characterization"]
    v1_1_comb_hz = float(f0_char["spectral_comb_f0_hz"])
    v1_1_yin_hz = float(f0_char.get("independent_yin_unrestricted_median_hz") or v1_1_comb_hz)
    pub_hz = float(f0_char["published_hz_a440"])
    if v1_1_comb_hz < 180.0 and v1_1_yin_hz > 0.0:
        f_ref = v1_1_yin_hz
        f_ref_source = "clean_references_v1.1:independent_yin_unrestricted_median_hz (<180 Hz sub-sample lag)"
    else:
        f_ref = v1_1_comb_hz
        f_ref_source = "clean_references_v1.1:spectral_comb_f0_hz (>=180 Hz spectral comb)"

    reg = ref["acoustic_regime_decomposition"]
    t_onset = float(reg["active_excitation_interval_s"][0])
    t_active_rel = float(reg["active_excitation_interval_s"][1])
    t_passive_end = float(reg["actual_note_termination_s"])
    pre_sil = reg["background_pre_onset_interval_s"]
    post_sil = reg["background_post_termination_interval_s"]
    silent_ivs: List[Tuple[float, float]] = []
    if float(pre_sil[1]) - float(pre_sil[0]) >= 0.08:
        silent_ivs.append((float(pre_sil[0]), float(pre_sil[1])))
    if float(post_sil[1]) - float(post_sil[0]) >= 0.08:
        silent_ivs.append((float(post_sil[0]), float(post_sil[1])))

    dur_s = float(ref["signal_cleanliness"]["duration_s"])
    passage = evaluate_monophonic_passage_against_ref(
        dry_pcm,
        dry_sr,
        f_ref,
        t_onset,
        t_active_rel,
        t_passive_end,
        silent_ivs,
        (0.0, dur_s),
        renders["cue_notes"],
    )
    passage["reference_f0_source"] = f_ref_source
    passage["v1_1_spectral_comb_hz"] = v1_1_comb_hz
    passage["v1_1_yin_unrestricted_median_hz"] = v1_1_yin_hz

    c_win = max(2048, int(round(0.093 * dry_sr)))
    if c_win % 2 == 1:
        c_win += 1
    c_hop = max(1, int(round(0.080 * dry_sr)))
    contour_diffs: List[float] = []
    f_min_track = max(32.0, pub_hz * 0.65)
    for i0 in range(
        int(round((t_onset + 0.12) * dry_sr)),
        max(0, int(round((t_active_rel - 0.12) * dry_sr)) - c_win),
        c_hop,
    ):
        if orig_sr == dry_sr and i0 + c_win <= len(orig_pcm) and i0 + c_win <= len(dry_pcm):
            fo = vrf.independent_f0_frame_v3(orig_pcm[i0 : i0 + c_win], orig_sr, f_min_track, 3500.0)
            fd = vrf.independent_f0_frame_v3(dry_pcm[i0 : i0 + c_win], dry_sr, f_min_track, 3500.0)
            if fo and fd:
                contour_diffs.append(abs(1200.0 * math.log2(fd / fo)))
    passage["orig_vs_dry_contour_mae_cents"] = (
        round(sum(contour_diffs) / len(contour_diffs), 3) if contour_diffs else None
    )

    vrf_out = work_root / case_id / "vrf_single_v3.json"
    subprocess.run(
        [
            sys.executable,
            str(VRF_PATH),
            "--evaluator-version",
            "v3",
            "--single-orig-wav",
            str(wav_path),
            "--single-dry-wav",
            renders["dry_wav_path"],
            "--single-ref-json",
            str(ref_path),
            "--expected-orig-sha256",
            expected_sha,
            "--expected-dry-sha256",
            renders["run1_dry_wav_sha256"],
            "--out-json",
            str(vrf_out),
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    vrf_rep = json.loads(vrf_out.read_text())["result"]

    p_m = passage["pitch_and_octave"]
    t_m = passage["timing"]
    checks = {
        "determinism_run1_run2_v04": bool(
            renders["determinism_cues_match"] and renders["determinism_dry_wav_match"]
        ),
        "within_50c_gte_0_98": p_m["within_50c_rate"] >= 0.98,
        "mae_cents_lte_15": p_m["mae_cents"] <= 15.0,
        "zero_wrong_octave_frames": p_m["wrong_octave_frame_count"] == 0,
        "onset_abs_error_lte_50ms": t_m["onset_abs_error_s"] <= 0.050,
        "release_within_valid_envelope": bool(t_m["release_within_valid_envelope"]),
        "zero_post_release_reattacks": t_m["post_release_reattack_count"] == 0,
        "silent_false_voicing_lte_0_01": t_m["silent_false_voiced_rate"] <= 0.01,
    }

    return {
        "case_id": case_id,
        "source_wav": wav_path.name,
        "source_wav_sha256": actual_sha,
        "published_midi": f0_char["published_midi"],
        "published_f0_hz": pub_hz,
        "catalog_source_id": entry["source_catalog_id"],
        "renders": renders,
        "passage": passage,
        "vrf_single_fixture_v3": {
            "within_50c_rate": vrf_rep.get("within_50c_rate"),
            "median_abs_error_cents": vrf_rep.get("median_abs_error_cents"),
            "total_octave_or_harmonic_error_rate": vrf_rep.get("total_octave_or_harmonic_error_rate"),
            "blind_false_additional_voices": vrf_rep.get("blind_false_additional_voices"),
        },
        "acceptance_checks": checks,
        "all_checks_passed": all(checks.values()),
    }


def evaluate_controlled_overlap_fixture(
    qa_bin: Path,
    fixture_id: str,
    single_hz: float,
    dyad_hz: Tuple[float, float],
    work_root: Path,
) -> Dict[str, Any]:
    f_dir = work_root / fixture_id
    f_dir.mkdir(parents=True, exist_ok=True)
    wav_path = f_dir / f"{fixture_id}.wav"
    gen_meta = generate_controlled_violin_wav(
        wav_path, single_hz=single_hz, dyad_hz=dyad_hz, sr=48000
    )

    renders = run_deterministic_a0_renders(
        qa_bin, wav_path, "strings___bowed_violin__solo_", f_dir
    )
    orig_sr, orig_pcm, _ = vrf.read_riff_wav_mono(wav_path)
    dry_sr, dry_pcm, _ = vrf.read_riff_wav_mono(Path(renders["dry_wav_path"]))

    seg1_eval = evaluate_monophonic_passage_against_ref(
        dry_pcm,
        dry_sr,
        single_hz,
        0.150,
        0.950,
        1.080,
        [(0.0, 0.140), (1.090, 1.240), (2.620, 3.000)],
        (0.050, 1.180),
        renders["cue_notes"],
    )
    seg2_eval = evaluate_two_note_overlap_passage(
        orig_pcm,
        orig_sr,
        dry_pcm,
        dry_sr,
        dyad_hz[0],
        dyad_hz[1],
        1.250,
        2.450,
        2.600,
        (1.180, 2.950),
        renders["cue_notes"],
    )

    vrf_poly_out = f_dir / "vrf_poly_v3.json"
    poly_targets = json.dumps(
        [
            {"onset_s": 1.25, "offset_s": 2.45, "hz": dyad_hz[0]},
            {"onset_s": 1.25, "offset_s": 2.45, "hz": dyad_hz[1]},
        ]
    )
    subprocess.run(
        [
            sys.executable,
            str(VRF_PATH),
            "--evaluator-version",
            "v3",
            "--single-orig-wav",
            str(wav_path),
            "--single-dry-wav",
            renders["dry_wav_path"],
            "--single-poly-targets",
            poly_targets,
            "--expected-orig-sha256",
            gen_meta["wav_sha256"],
            "--expected-dry-sha256",
            renders["run1_dry_wav_sha256"],
            "--out-json",
            str(vrf_poly_out),
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    vrf_poly_rep = json.loads(vrf_poly_out.read_text())["result"]

    s1_p = seg1_eval["pitch_and_octave"]
    s1_t = seg1_eval["timing"]
    s2_full = seg2_eval["full_overlap"]
    s2_int = seg2_eval["interior_overlap"]
    s2_t = seg2_eval["timing"]

    checks = {
        "determinism_run1_run2_v04": bool(
            renders["determinism_cues_match"] and renders["determinism_dry_wav_match"]
        ),
        "seg1_within_50c_gte_0_98": s1_p["within_50c_rate"] >= 0.98,
        "seg1_mae_cents_lte_15": s1_p["mae_cents"] <= 15.0,
        "seg1_zero_wrong_octave_frames": s1_p["wrong_octave_frame_count"] == 0,
        "seg1_onset_abs_error_lte_50ms": s1_t["onset_abs_error_s"] <= 0.050,
        "seg1_release_within_valid_envelope": bool(s1_t["release_within_valid_envelope"]),
        "seg1_zero_post_release_reattacks": s1_t["post_release_reattack_count"] == 0,
        "silent_false_voicing_lte_0_01": s1_t["silent_false_voiced_rate"] <= 0.01,
        "seg2_full_dual_voice_retention_gte_0_90": s2_full["dual_voice_retention_rate"] >= 0.90,
        "seg2_interior_dual_voice_retention_gte_0_95": s2_int["dual_voice_retention_rate"] >= 0.95,
        "seg2_voice1_mae_lte_15c": s2_full["voice_1_mae_cents"] <= 15.0,
        "seg2_voice2_mae_lte_15c": s2_full["voice_2_mae_cents"] <= 15.0,
        "seg2_zero_missing_voices": seg2_eval["missing_voice_count"] == 0,
        "seg2_false_extra_voice_rate_lte_0_02": s2_full["false_extra_voice_rate"] <= 0.02,
        "seg2_zero_persistent_false_voices": len(
            seg2_eval["persistent_false_additional_voices_v3"]
        )
        == 0,
        "seg2_zero_virtual_subharmonics": s2_full["virtual_subharmonic_or_octave_frames"] == 0,
        "seg2_onsets_lte_50ms": (
            s2_t["voice_1_onset_abs_error_s"] <= 0.050
            and s2_t["voice_2_onset_abs_error_s"] <= 0.050
        ),
        "seg2_releases_within_valid_envelope": bool(
            s2_t["both_voices_release_within_valid_envelope"]
        ),
        "seg2_zero_post_release_reattacks": s2_t["post_release_reattack_count"] == 0,
    }

    return {
        "fixture_id": fixture_id,
        "generator_metadata": gen_meta,
        "renders": renders,
        "passage_1_single_note": seg1_eval,
        "passage_2_two_note_overlap": seg2_eval,
        "vrf_single_fixture_poly_v3": {
            "simultaneous_voice_coverage": vrf_poly_rep.get("simultaneous_voice_coverage"),
            "false_additional_voices": vrf_poly_rep.get("false_additional_voices"),
            "frame_level_precision": vrf_poly_rep.get("frame_level_precision"),
            "frame_level_recall": vrf_poly_rep.get("frame_level_recall"),
        },
        "acceptance_checks": checks,
        "all_checks_passed": all(checks.values()),
    }


def measure_rms_envelope_pearson_r(
    orig_pcm: Sequence[float],
    orig_sr: int,
    dry_pcm: Sequence[float],
    dry_sr: int,
    t_lo_s: float,
    t_hi_s: float,
    hop_s: float = 0.040,
) -> float:
    hop_o = max(1, int(round(hop_s * orig_sr)))
    hop_d = max(1, int(round(hop_s * dry_sr)))
    n_steps = max(0, int(math.floor((t_hi_s - t_lo_s) / hop_s)))
    ro_vals: List[float] = []
    rd_vals: List[float] = []
    for k in range(n_steps):
        t0 = t_lo_s + k * hop_s
        io = int(round(t0 * orig_sr))
        id0 = int(round(t0 * dry_sr))
        if io + hop_o > len(orig_pcm) or id0 + hop_d > len(dry_pcm):
            break
        so = orig_pcm[io : io + hop_o]
        sd = dry_pcm[id0 : id0 + hop_d]
        ro_vals.append(math.sqrt(sum(x * x for x in so) / len(so)))
        rd_vals.append(math.sqrt(sum(x * x for x in sd) / len(sd)))
    if len(ro_vals) < 4:
        return 0.0
    mo = sum(ro_vals) / len(ro_vals)
    md = sum(rd_vals) / len(rd_vals)
    num = sum((a - mo) * (b - md) for a, b in zip(ro_vals, rd_vals))
    den_o = sum((a - mo) ** 2 for a in ro_vals)
    den_d = sum((b - md) ** 2 for b in rd_vals)
    denom = math.sqrt(den_o * den_d)
    return (num / denom) if denom > 1e-18 else 0.0


def evaluate_plucked_guitar_case(
    qa_bin: Path,
    case_id: str,
    corpus_dir: Path,
    work_root: Path,
) -> Dict[str, Any]:
    res = evaluate_tinysol_case(qa_bin, case_id, corpus_dir, work_root)
    ref_path = (
        REPO_ROOT
        / "spectracraft-mono"
        / "source-qualification"
        / "clean-references-v1.1"
        / f"{case_id}.json"
    )
    ref = json.loads(ref_path.read_text())
    reg = ref["acoustic_regime_decomposition"]
    t_on = float(reg["active_excitation_interval_s"][0])
    t_act_rel = float(reg["active_excitation_interval_s"][1])
    t_audible_end = float(reg.get("audible_decay_end_s", reg["actual_note_termination_s"]))
    orig_wav = corpus_dir / res["source_wav"]
    orig_sr, orig_pcm, _ = vrf.read_riff_wav_mono(orig_wav)
    dry_sr, dry_pcm, _ = vrf.read_riff_wav_mono(Path(res["renders"]["dry_wav_path"]))
    env_r = measure_rms_envelope_pearson_r(
        orig_pcm, orig_sr, dry_pcm, dry_sr, t_on + 0.02, max(t_on + 0.25, t_audible_end)
    )
    t_m = res["passage"]["timing"]
    det_off = (
        t_m["detected_cue_offset_s"]
        if t_m["detected_cue_offset_s"] is not None
        else t_m["acoustic_offset_s"]
    )
    plucked_rel_ok = (
        det_off is not None
        and (t_act_rel - 0.050) <= float(det_off) <= (t_audible_end + 0.050)
    )
    t_m["known_audible_decay_end_s"] = round(t_audible_end, 5)
    t_m["release_within_valid_envelope"] = plucked_rel_ok
    res["passage"]["plucked_decay_envelope_pearson_r"] = round(env_r, 5)
    res["acceptance_checks"]["release_within_valid_envelope"] = plucked_rel_ok
    res["acceptance_checks"]["plucked_decay_envelope_corr_gte_0_90"] = env_r >= 0.90
    res["all_checks_passed"] = all(res["acceptance_checks"].values())
    return res


def generate_controlled_plucked_guitar_wav(
    out_wav: Path,
    single_hz: float = 220.0,
    dyad_hz: Tuple[float, float] = (220.0, 329.6276),
    sr: int = 48000,
) -> Dict[str, Any]:
    """
    Generate deterministic 3.000000 s (144,000 samples @ 48 kHz) clean plucked steel-string guitar WAV:
      [0.0000, 0.1500): silence
      [0.1500, 1.0800): single plucked string exponential decay (single_hz)
      [1.0800, 1.2500): inter-passage silence
      [1.2500, 2.5800): simultaneous two-string fifth pluck exponential decay (dyad_hz)
      [2.5800, 3.0000]: post-termination silence
    """
    n_samples = sr * 3
    nyq_guard = 0.45 * sr

    def render_plucked_voice(
        f0: float,
        t_on: float,
        t_cut: float,
        phase_seed: float,
        voice_gain: float,
    ) -> List[float]:
        buf = [0.0] * n_samples
        harmonics: List[Tuple[int, float, float, float]] = []
        for k in range(1, 13):
            fh = k * f0
            if fh >= nyq_guard:
                break
            amp_k = 1.0 / (k ** 1.08)
            tau_k = 0.58 / (1.0 + 0.14 * (k - 1))
            ph_k = phase_seed * k + 0.11 * (k - 1)
            harmonics.append((k, amp_k, tau_k, ph_k))
        norm = sum(a for _, a, _, _ in harmonics) or 1.0
        i_start = max(0, int(round(t_on * sr)))
        i_end = min(n_samples, int(round(t_cut * sr)))
        two_pi_f0_sr = 2.0 * math.pi * f0 / sr
        for i in range(i_start, i_end):
            dt = (i / sr) - t_on
            atk = min(1.0, dt / 0.004)
            tail_fade = min(1.0, (t_cut - (i / sr)) / 0.025)
            base_ph = two_pi_f0_sr * i
            val = 0.0
            for k, amp_k, tau_k, ph_k in harmonics:
                val += amp_k * math.exp(-dt / tau_k) * math.sin(k * base_ph + ph_k)
            buf[i] = voice_gain * atk * tail_fade * (val / norm)
        return buf

    v_single = render_plucked_voice(single_hz, 0.15, 1.08, 0.19, 0.28)
    v_dyad_lo = render_plucked_voice(dyad_hz[0], 1.25, 2.58, 0.31, 0.21)
    v_dyad_hi = render_plucked_voice(dyad_hz[1], 1.25, 2.58, 0.73, 0.20)

    out_wav.parent.mkdir(parents=True, exist_ok=True)
    pcm_bytes = bytearray(n_samples * 2)
    for i in range(n_samples):
        s = v_single[i] + v_dyad_lo[i] + v_dyad_hi[i]
        q = max(-32767, min(32767, int(round(s * 32767.0))))
        struct.pack_into("<h", pcm_bytes, i * 2, q)

    with wave.open(str(out_wav), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(sr)
        wf.writeframes(bytes(pcm_bytes))

    return {
        "sample_rate_hz": sr,
        "samples": n_samples,
        "duration_s": 3.0,
        "single_hz": single_hz,
        "dyad_hz": [dyad_hz[0], dyad_hz[1]],
        "wav_sha256": sha256_file(out_wav),
    }


def evaluate_controlled_plucked_overlap_fixture(
    qa_bin: Path,
    fixture_id: str,
    single_hz: float,
    dyad_hz: Tuple[float, float],
    work_root: Path,
) -> Dict[str, Any]:
    f_dir = work_root / fixture_id
    f_dir.mkdir(parents=True, exist_ok=True)
    wav_path = f_dir / f"{fixture_id}.wav"
    gen_meta = generate_controlled_plucked_guitar_wav(
        wav_path, single_hz=single_hz, dyad_hz=dyad_hz, sr=48000
    )
    catalog_id = "strings___plucked_&_fretted_acoustic_guitar__dreadnought_steel_"
    renders = run_deterministic_a0_renders(qa_bin, wav_path, catalog_id, f_dir)
    orig_sr, orig_pcm, _ = vrf.read_riff_wav_mono(wav_path)
    dry_sr, dry_pcm, _ = vrf.read_riff_wav_mono(Path(renders["dry_wav_path"]))

    seg1_eval = evaluate_monophonic_passage_against_ref(
        dry_pcm,
        dry_sr,
        single_hz,
        0.150,
        0.880,
        1.080,
        [(0.0, 0.140), (1.095, 1.240), (2.620, 3.000)],
        (0.050, 1.180),
        renders["cue_notes"],
    )
    seg1_env_r = measure_rms_envelope_pearson_r(
        orig_pcm, orig_sr, dry_pcm, dry_sr, 0.160, 1.050
    )
    seg1_eval["plucked_decay_envelope_pearson_r"] = round(seg1_env_r, 5)

    seg2_eval = evaluate_two_note_overlap_passage(
        orig_pcm,
        orig_sr,
        dry_pcm,
        dry_sr,
        dyad_hz[0],
        dyad_hz[1],
        1.250,
        2.150,
        2.580,
        (1.180, 2.950),
        renders["cue_notes"],
    )

    s1_p = seg1_eval["pitch_and_octave"]
    s1_t = seg1_eval["timing"]
    s2_full = seg2_eval["full_overlap"]
    s2_int = seg2_eval["interior_overlap"]
    s2_t = seg2_eval["timing"]
    seg1_single_string_only = all(
        n.get("string_id", 0) == 0 for n in seg1_eval["matching_cue_notes"]
    )

    checks = {
        "determinism_run1_run2_v04": bool(
            renders["determinism_cues_match"] and renders["determinism_dry_wav_match"]
        ),
        "seg1_within_50c_gte_0_98": s1_p["within_50c_rate"] >= 0.98,
        "seg1_mae_cents_lte_15": s1_p["mae_cents"] <= 15.0,
        "seg1_zero_wrong_octave_frames": s1_p["wrong_octave_frame_count"] == 0,
        "seg1_onset_abs_error_lte_50ms": s1_t["onset_abs_error_s"] <= 0.050,
        "seg1_release_within_valid_envelope": bool(s1_t["release_within_valid_envelope"]),
        "seg1_zero_false_second_string": seg1_single_string_only,
        "seg1_plucked_decay_envelope_corr_gte_0_90": seg1_env_r >= 0.90,
        "silent_false_voicing_lte_0_01": s1_t["silent_false_voiced_rate"] <= 0.01,
        "seg2_full_dual_voice_retention_gte_0_90": s2_full["dual_voice_retention_rate"] >= 0.90,
        "seg2_interior_dual_voice_retention_gte_0_95": s2_int["dual_voice_retention_rate"] >= 0.95,
        "seg2_voice1_mae_lte_15c": s2_full["voice_1_mae_cents"] <= 15.0,
        "seg2_voice2_mae_lte_15c": s2_full["voice_2_mae_cents"] <= 15.0,
        "seg2_zero_missing_voices": seg2_eval["missing_voice_count"] == 0,
        "seg2_false_extra_voice_rate_lte_0_02": s2_full["false_extra_voice_rate"] <= 0.02,
        "seg2_zero_persistent_false_voices": len(
            seg2_eval["persistent_false_additional_voices_v3"]
        )
        == 0,
        "seg2_zero_virtual_subharmonics": s2_full["virtual_subharmonic_or_octave_frames"] == 0,
        "seg2_onsets_lte_50ms": (
            s2_t["voice_1_onset_abs_error_s"] <= 0.050
            and s2_t["voice_2_onset_abs_error_s"] <= 0.050
        ),
        "seg2_releases_within_valid_envelope": bool(
            s2_t["both_voices_release_within_valid_envelope"]
        ),
    }

    return {
        "fixture_id": fixture_id,
        "generator_metadata": gen_meta,
        "renders": renders,
        "passage_1_single_note": seg1_eval,
        "passage_2_two_note_overlap": seg2_eval,
        "acceptance_checks": checks,
        "all_checks_passed": all(checks.values()),
    }


def evaluate_polyphonic_triad_case(
    qa_bin: Path,
    case_id: str,
    corpus_dir: Path,
    work_root: Path,
) -> Dict[str, Any]:
    manifest = json.loads(
        (
            REPO_ROOT
            / "spectracraft-mono"
            / "source-qualification"
            / "clean-reference-manifest.json"
        ).read_text()
    )
    entry = next(c for c in manifest["cases"] if c["case_id"] == case_id)
    ref_path = (
        REPO_ROOT
        / "spectracraft-mono"
        / "source-qualification"
        / "clean-references-v1.1"
        / f"{case_id}.json"
    )
    ref = json.loads(ref_path.read_text())
    parent_v1 = json.loads(
        (
            REPO_ROOT
            / "spectracraft-mono"
            / "source-qualification"
            / "clean-references"
            / f"{case_id}.json"
        ).read_text()
    )
    orig_blind_cov = float(parent_v1.get("original_blind_simultaneous_coverage", 0.80))

    wav_path = resolve_corpus_wav(corpus_dir, entry)
    actual_sha = sha256_file(wav_path)
    expected_sha = entry["expected_wav_sha256"]
    assert actual_sha == expected_sha, f"SHA-256 mismatch on {case_id}: {actual_sha} != {expected_sha}"

    renders = run_deterministic_a0_renders(
        qa_bin, wav_path, entry["source_catalog_id"], work_root / case_id
    )
    orig_sr, orig_pcm, _ = vrf.read_riff_wav_mono(wav_path)
    dry_sr, dry_pcm, _ = vrf.read_riff_wav_mono(Path(renders["dry_wav_path"]))

    f0_char = ref["independent_f0_characterization"]
    triad_hz = [float(x) for x in f0_char["published_triad_hz_a440"]]
    reg = ref["acoustic_regime_decomposition"]
    act_lo = float(reg["active_excitation_interval_s"][0])
    act_hi = float(reg["active_excitation_interval_s"][1])
    pas_hi = float(reg["actual_note_termination_s"])

    act_events = [{"onset_s": act_lo, "offset_s": act_hi, "hz": f} for f in triad_hz]
    full_events = [{"onset_s": act_lo, "offset_s": pas_hi, "hz": f} for f in triad_hz]

    act_poly = vrf.evaluate_polyphonic_time_resolved_v3(
        dry_pcm, dry_sr, orig_pcm, orig_sr, act_events, hop_s=0.040
    )
    full_poly = vrf.evaluate_polyphonic_time_resolved_v3(
        dry_pcm, dry_sr, orig_pcm, orig_sr, full_events, hop_s=0.040
    )

    missing_voices = 0
    for f_target in triad_hz:
        matched = any(
            abs(1200.0 * math.log2(max(1.0, n["median_hz"]) / f_target)) <= 50.0
            for n in renders["cue_notes"]
        )
        if not matched:
            missing_voices += 1

    checks = {
        "determinism_run1_run2_v04": bool(
            renders["determinism_cues_match"] and renders["determinism_dry_wav_match"]
        ),
        "active_triad_simultaneous_coverage_gte_0_90": (
            float(act_poly["simultaneous_voice_coverage"]) >= 0.90
        ),
        "full_decay_coverage_gte_orig_blind_reference": (
            float(full_poly["simultaneous_voice_coverage"]) >= orig_blind_cov
        ),
        "zero_missing_triad_voices": missing_voices == 0,
        "zero_persistent_false_voices_active": len(act_poly["false_additional_voices"]) == 0,
        "zero_persistent_false_voices_full": len(full_poly["false_additional_voices"]) == 0,
        "false_voice_frame_rate_lte_0_02": float(full_poly["false_voice_frame_rate"]) <= 0.02,
        "frame_level_precision_gte_0_98": float(full_poly["frame_level_precision"]) >= 0.98,
        "median_pitch_displacement_lte_15c": (
            float(full_poly["median_abs_pitch_displacement_cents"]) <= 15.0
        ),
    }

    return {
        "case_id": case_id,
        "source_wav": wav_path.name,
        "source_wav_sha256": actual_sha,
        "published_triad_midis": f0_char["published_triad_midis"],
        "published_triad_hz": triad_hz,
        "catalog_source_id": entry["source_catalog_id"],
        "renders": renders,
        "active_interval_poly_v3": {
            "interval_s": [act_lo, act_hi],
            "simultaneous_voice_coverage": act_poly["simultaneous_voice_coverage"],
            "false_additional_voices": act_poly["false_additional_voices"],
            "false_voice_frame_rate": act_poly["false_voice_frame_rate"],
            "frame_level_precision": act_poly["frame_level_precision"],
            "frame_level_recall": act_poly["frame_level_recall"],
            "median_abs_pitch_displacement_cents": act_poly["median_abs_pitch_displacement_cents"],
        },
        "full_decay_poly_v3": {
            "interval_s": [act_lo, pas_hi],
            "original_blind_simultaneous_coverage": orig_blind_cov,
            "simultaneous_voice_coverage": full_poly["simultaneous_voice_coverage"],
            "false_additional_voices": full_poly["false_additional_voices"],
            "false_voice_frame_rate": full_poly["false_voice_frame_rate"],
            "frame_level_precision": full_poly["frame_level_precision"],
            "frame_level_recall": full_poly["frame_level_recall"],
            "median_abs_pitch_displacement_cents": full_poly["median_abs_pitch_displacement_cents"],
        },
        "acceptance_checks": checks,
        "all_checks_passed": all(checks.values()),
    }


def evaluate_expressive_voice_case(
    qa_bin: Path,
    case_id: str,
    corpus_dir: Path,
    work_root: Path,
) -> Dict[str, Any]:
    manifest = json.loads(
        (
            REPO_ROOT
            / "spectracraft-mono"
            / "source-qualification"
            / "clean-reference-manifest.json"
        ).read_text()
    )
    entry = next(c for c in manifest["cases"] if c["case_id"] == case_id)
    ref_path = (
        REPO_ROOT
        / "spectracraft-mono"
        / "source-qualification"
        / "clean-references-v1.1"
        / f"{case_id}.json"
    )
    ref = json.loads(ref_path.read_text())

    wav_path = resolve_corpus_wav(corpus_dir, entry)
    actual_sha = sha256_file(wav_path)
    expected_sha = entry["expected_wav_sha256"]
    assert actual_sha == expected_sha, f"SHA-256 mismatch on {case_id}: {actual_sha} != {expected_sha}"

    renders = run_deterministic_a0_renders(
        qa_bin, wav_path, entry["source_catalog_id"], work_root / case_id
    )
    orig_sr, orig_pcm, _ = vrf.read_riff_wav_mono(wav_path)
    dry_sr, dry_pcm, _ = vrf.read_riff_wav_mono(Path(renders["dry_wav_path"]))

    vm = vrf.evaluate_monophonic_fullband_v3(
        orig_pcm, orig_sr, dry_pcm, dry_sr, expected_notes=[], pitch_hop_s=0.040
    )

    checks = {
        "determinism_run1_run2_v04": bool(
            renders["determinism_cues_match"] and renders["determinism_dry_wav_match"]
        ),
        "within_50c_gte_0_95": float(vm["within_50c_rate"]) >= 0.95,
        "median_abs_error_cents_lte_15": float(vm["median_abs_error_cents"]) <= 15.0,
        "zero_octave_up_frames": float(vm["octave_up_frame_rate"]) == 0.0,
        "octave_down_rate_lte_0_01": float(vm["octave_down_frame_rate"]) <= 0.01,
        "silent_false_voicing_lte_0_01": float(vm["false_voicing_silent_rate"]) <= 0.01,
        "voicing_coverage_gte_0_95": float(vm["voicing_coverage_rate"]) >= 0.95,
    }

    return {
        "case_id": case_id,
        "source_wav": wav_path.name,
        "source_wav_sha256": actual_sha,
        "catalog_source_id": entry["source_catalog_id"],
        "reference_f0_characterization": ref["independent_f0_characterization"],
        "renders": renders,
        "contour_evaluation_v3": vm,
        "acceptance_checks": checks,
        "all_checks_passed": all(checks.values()),
    }


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--tier",
        choices=[
            "pass1",
            "pass2_violin_registers",
            "pass3_bowed_family",
            "pass4_plucked_strings",
            "pass5_woodwinds",
            "pass6_brass",
            "pass7_keyboards",
            "pass8_solo_voice",
        ],
        required=True,
    )
    ap.add_argument(
        "--qa-bin",
        default="/tmp/spectracraft-target/debug/spectracraft-qa",
    )
    ap.add_argument(
        "--tinysol-dir",
        default="/tmp/spectracraft-clean-strings/tinysol",
    )
    ap.add_argument(
        "--work-dir",
        default="/tmp/spectracraft-clean-strings/runs",
    )
    ap.add_argument("--out-json", required=True)
    args = ap.parse_args()

    qa_bin = Path(args.qa_bin)
    tinysol_dir = Path(args.tinysol_dir)
    work_dir = Path(args.work_dir) / args.tier
    work_dir.mkdir(parents=True, exist_ok=True)

    results: List[Dict[str, Any]] = []
    if args.tier == "pass1":
        f1a = evaluate_tinysol_case(
            qa_bin, "clean_tinysol_violin_a4_mf", tinysol_dir, work_dir
        )
        f1b = evaluate_controlled_overlap_fixture(
            qa_bin,
            "ctrl_clean_violin_single_and_fifth_overlap_v1",
            single_hz=440.0,
            dyad_hz=(440.0, 659.2551),
            work_root=work_dir,
        )
        results = [f1a, f1b]
        baseline_id = "CSB-STR-01"
        scope = (
            "Clean solo bowed violin (strings___bowed_violin__solo_), ordinario sustain, "
            "mf dynamic, middle/upper-middle register (A4-E5), single note + A4+E5 fifth overlap, Profile A0"
        )
    elif args.tier == "pass2_violin_registers":
        for cid in (
            "clean_tinysol_violin_g3_mf",
            "clean_tinysol_violin_e5_mf",
            "clean_tinysol_violin_e6_mf",
        ):
            results.append(evaluate_tinysol_case(qa_bin, cid, tinysol_dir, work_dir))
        results.append(
            evaluate_controlled_overlap_fixture(
                qa_bin,
                "ctrl_clean_violin_fourth_overlap_v1",
                single_hz=638.0,
                dyad_hz=(638.0, 850.67),
                work_root=work_dir,
            )
        )
        baseline_id = "CSB-STR-02"
        scope = (
            "Clean solo bowed violin across remaining registers (G3 196 Hz, E5 659 Hz bridge-hill, "
            "E6 1319 Hz high E-string) + controlled 3:4 fourth overlap (638.00 + 850.67 Hz), Profile A0"
        )
    elif args.tier == "pass3_bowed_family":
        for cid in (
            "clean_tinysol_viola_c3_mf",
            "clean_tinysol_viola_d4_mf",
            "clean_tinysol_cello_c2_mf",
            "clean_tinysol_cello_c3_mf",
            "clean_tinysol_cello_c4_mf",
            "clean_tinysol_contrabass_e1_mf",
            "clean_tinysol_contrabass_e2_mf",
        ):
            results.append(evaluate_tinysol_case(qa_bin, cid, tinysol_dir, work_dir))
        baseline_id = "CSB-STR-03"
        scope = (
            "Clean isolated bowed low/wide string family: Viola (C3, D4), Cello (C2, C3, C4), "
            "and Contrabass Arco (E1, E2), ordinario mf, Profile A0"
        )
    elif args.tier == "pass4_plucked_strings":
        for cid in (
            "clean_guitarset_hex_g3_single",
            "clean_guitarset_hex_a3_single",
        ):
            results.append(evaluate_plucked_guitar_case(qa_bin, cid, tinysol_dir, work_dir))
        results.append(
            evaluate_controlled_plucked_overlap_fixture(
                qa_bin,
                "ctrl_clean_plucked_guitar_single_and_fifth_overlap_v1",
                single_hz=220.0,
                dyad_hz=(220.0, 329.6276),
                work_root=work_dir,
            )
        )
        baseline_id = "CSB-STR-04"
        scope = (
            "Clean plucked steel-string acoustic guitar: GuitarSet v1.1.0 debleeded hex-pickup "
            "isolated G3 & A3 single notes (exponential decay correlation >= 0.90) + controlled "
            "2-string A3+E4 fifth chord overlap, Profile A0"
        )
    elif args.tier == "pass5_woodwinds":
        for cid in (
            "clean_tinysol_flute_c4_pp",
            "clean_tinysol_flute_c5_pp",
            "clean_tinysol_flute_e6_pp",
            "clean_tinysol_clarinet_f3_mf",
            "clean_tinysol_clarinet_a5_mf",
            "clean_tinysol_oboe_a4_mf",
            "clean_tinysol_bassoon_c2_mf",
            "clean_tinysol_bassoon_e4_mf",
            "clean_tinysol_altosax_f3_mf",
        ):
            results.append(evaluate_tinysol_case(qa_bin, cid, tinysol_dir, work_dir))
        baseline_id = "CSB-WND-01"
        scope = (
            "Clean orchestral woodwinds (TinySOL v6.0 CC BY 4.0): Concert Flute (C4, C5, E6 pp), "
            "Bb Clarinet (F3 chalumeau, A5 clarion mf), Oboe (A4 mf), Bassoon (C2, E4 mf), "
            "Alto Saxophone (F3 mf), Profile A0"
        )
    elif args.tier == "pass6_brass":
        for cid in (
            "clean_tinysol_trumpet_g4_ff",
            "clean_tinysol_horn_f2_mf",
            "clean_tinysol_horn_f4_mf",
            "clean_tinysol_trombone_cs3_mf",
            "clean_tinysol_tuba_fs1_pp",
            "clean_tinysol_tuba_f3_mf",
        ):
            results.append(evaluate_tinysol_case(qa_bin, cid, tinysol_dir, work_dir))
        baseline_id = "CSB-BRS-01"
        scope = (
            "Clean orchestral brass (TinySOL v6.0 CC BY 4.0): C Trumpet (G4 ff), French Horn "
            "(F2, F4 mf), Tenor Trombone (C#3 mf), BBb Tuba (F#1 pp, F3 mf), Profile A0"
        )
    elif args.tier == "pass7_keyboards":
        for cid in (
            "clean_tinysol_accordion_c3_mf",
            "clean_tinysol_accordion_a4_mf",
            "clean_qm_piano_c2_isolated",
            "clean_qm_piano_c4_isolated",
            "clean_qm_piano_c5_isolated",
        ):
            results.append(evaluate_tinysol_case(qa_bin, cid, tinysol_dir, work_dir))
        results.append(
            evaluate_polyphonic_triad_case(
                qa_bin, "clean_pianotriad_e4_major_triad", tinysol_dir, work_dir
            )
        )
        baseline_id = "CSB-KEY-01"
        scope = (
            "Clean keyboards & free-reed: TinySOL Piano Accordion (C3, A4 mf), QMUL Concert Grand "
            "Piano isolated notes (C2, C4, C5), and Audio Piano Triad E4 major triad (E4+G#4+B4), Profile A0"
        )
    else:
        for cid in (
            "clean_vocalset_female9_long_straight_a",
            "clean_vocalset_male4_long_pp_a",
            "clean_vocalset_female9_scales_straight_a",
        ):
            results.append(evaluate_expressive_voice_case(qa_bin, cid, tinysol_dir, work_dir))
        baseline_id = "CSB-VOC-01"
        scope = (
            "Clean solo human voice (VocalSet v1.1 CC BY 4.0): Female Soprano /a/ arpeggio & scale "
            "(female9_long_straight_a, female9_scales_straight_a) and Male Bass pp /a/ arpeggio "
            "(male4_long_pp_a), Profile A0"
        )

    all_passed = all(r["all_checks_passed"] for r in results)
    source_manifest_sha = sha256_file(REPO_ROOT / "spectracraft-mono" / "SOURCE-SHA256.json")

    report = {
        "schema_version": "1.0.0",
        "governing_rule": "SC-VALIDATE-01",
        "baseline_slot": baseline_id,
        "tier": args.tier,
        "claim_scope": scope,
        "pitch_placement_mode": "off (Profile A0)",
        "note_consistency_enabled": False,
        "manual_patch_count": 0,
        "source_manifest_sha256": source_manifest_sha,
        "all_fixtures_passed": all_passed,
        "fixture_count": len(results),
        "passed_fixture_count": sum(1 for r in results if r["all_checks_passed"]),
        "fixtures": results,
    }
    out_path = Path(args.out_json)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(report, indent=2) + "\n")

    for r in results:
        fid = r.get("case_id", r.get("fixture_id"))
        failed = [k for k, v in r["acceptance_checks"].items() if not v]
        status = "PASS" if r["all_checks_passed"] else f"FAIL ({', '.join(failed)})"
        print(f"[{baseline_id}] {fid}: {status}")
    print(f"[{baseline_id}] OVERALL: {'PASS' if all_passed else 'FAIL'} -> {out_path}")
    if not all_passed:
        sys.exit(1)


if __name__ == "__main__":
    main()
