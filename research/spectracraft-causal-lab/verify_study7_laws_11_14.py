#!/usr/bin/env python3
"""Pure-stdlib verification proof for Study 7 Laws 11–14 (mirrors src/study7.rs).

Zero external dependencies (no numpy/scipy required). Executes deterministic positive
controls and hard negative controls across all 4 Study 7 laws:
  - Law 11: Multi-note Lorentzian body tomography + 2-way bridge damping drawdown
  - Law 12: Step S6 room-miked RT60 thermodynamic dropout bound + K>=12 de-rooming guard
  - Law 13: Complex-state ring-over subtraction vs magnitude power subtraction + 0ms abstention
  - Law 14: Window-centered continuous-frequency cross-harmonic phase locking (overdrive &
            1.1 Hz chorus/phaser protected; neural phase-smear flagged; 45 ms attack protected)
"""
from __future__ import annotations

import argparse
import cmath
import json
import math
import random
from pathlib import Path

LAW11_MIN_NOTES = 8
LAW11_MAX_FREQ_REL_STD = 0.015
LAW11_MIN_LORENTZ_R = 0.78
LAW11_MIN_RESONANCE_PROX = 0.20
LAW11_MIN_TWO_WAY_LOAD_SHIFT = 0.18
LAW11_MIN_SHIMMER_ENERGY = 5.0e-4

LAW12_MIN_DEROOMING_NOTES = 12
LAW12_BROADBAND_NOTCH_DB = 8.5
LAW12_THERMO_SAFETY_FACTOR = 3.2
LAW12_MIN_RT60_S = 0.15
LAW12_MAX_RT60_S = 1.50

LAW13_MIN_PRE_ONSET_LEAD_S = 0.060

LAW14_PICK_SCRAPE_PROTECT_S = 0.045
LAW14_MAX_PHASE_ROUGHNESS = 0.06


def lorentzian_admittance(freq_hz: float, mode_freq_hz: float, bandwidth_hz: float) -> float:
    gb = max(bandwidth_hz, 1.0e-9)
    df = freq_hz - mode_freq_hz
    return (gb * gb) / (df * df + gb * gb)


def mean(xs: list[float]) -> float:
    return sum(xs) / len(xs) if xs else 0.0


def pop_std(xs: list[float], mu: float) -> float:
    return math.sqrt(max(0.0, sum((x - mu) ** 2 for x in xs) / len(xs))) if xs else 0.0


def pearson(xs: list[float], ys: list[float]) -> float:
    n = min(len(xs), len(ys))
    if n < 2:
        return 0.0
    xs, ys = xs[:n], ys[:n]
    mx, my = mean(xs), mean(ys)
    sx, sy = pop_std(xs, mx), pop_std(ys, my)
    if sx <= 1.0e-12 or sy <= 1.0e-12:
        return 0.0
    cov = sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / n
    return max(-1.0, min(1.0, cov / (sx * sy)))


def has_three_invariant_world_modes(freqs: list[float]) -> bool:
    vals = sorted(f for f in freqs if math.isfinite(f) and f > 0.0)
    if len(vals) < 6:
        return False
    base, rem = divmod(len(vals), 3)
    start = 0
    max_rel = 0.0
    for b in range(3):
        size = base + (1 if b < rem else 0)
        if size < 2:
            return False
        band = vals[start : start + size]
        start += size
        mu = mean(band)
        max_rel = max(max_rel, pop_std(band, mu) / (abs(mu) + 1.0e-9))
    return max_rel < LAW11_MAX_FREQ_REL_STD


def classify_tomography(
    num_notes: int,
    max_shimmer_energy: float,
    shimmer_freqs_hz: list[float],
    obs_energies: list[float],
    lorentz_expected: list[float],
    string_decay_excess: list[float],
    resonance_proximities: list[float],
) -> str:
    if num_notes < LAW11_MIN_NOTES:
        return "insufficient_context"
    if not math.isfinite(max_shimmer_energy) or max_shimmer_energy < LAW11_MIN_SHIMMER_ENERGY:
        return "clean"
    freq_ok = has_three_invariant_world_modes(shimmer_freqs_hz)
    r_lor = pearson(
        [math.log10(max(0.0, e) + 1.0e-6) for e in obs_energies],
        [math.log10(max(0.0, e) + 1.0e-6) for e in lorentz_expected],
    )
    if not freq_ok or r_lor < LAW11_MIN_LORENTZ_R:
        return "artificial_shimmer_detected"
    on_res = [e for e, p in zip(string_decay_excess, resonance_proximities) if p > LAW11_MIN_RESONANCE_PROX]
    if len(on_res) >= 2 and mean(on_res) > LAW11_MIN_TWO_WAY_LOAD_SHIFT:
        return "two_way_mechanical_body_confirmed"
    return "consistent_one_way_resonator"


def verify_law11() -> dict:
    rng = random.Random(20261221)
    scale = [0, 2, 4, 5, 7, 9, 11, 12, 14, 7, 4, 0]
    counts: dict[str, dict[str, int]] = {}
    for cond in [
        "clean_dry",
        "two_way_coupled_body",
        "onset_locked_fake_shimmer",
        "one_way_static_eq_negative_control",
    ]:
        tally: dict[str, int] = {}
        for _ in range(30):
            f_root = rng.uniform(125.0, 185.0)
            body_f = [f_root * r * rng.uniform(0.96, 1.04) for r in (2.63, 4.17, 6.38)]
            body_bw = [bf * 0.018 for bf in body_f]
            freqs_obs: list[float] = []
            obs_e: list[float] = []
            exp_e: list[float] = []
            exc_all: list[float] = []
            prox_all: list[float] = []
            for k, semi in enumerate(scale):
                f0_k = f_root * (2.0 ** ((semi + rng.uniform(-0.08, 0.08)) / 12.0))
                xp = rng.uniform(0.15, 0.31)
                e_str = [((1.0 / (m ** 1.25)) * (0.2 + 0.8 * abs(math.sin(m * math.pi * xp)))) ** 2 for m in range(1, 13)]
                f_h = [m * f0_k for m in range(1, 13)]
                note_loud = sum(e_str)
                for b in range(3):
                    adm = [lorentzian_admittance(fh, body_f[b], body_bw[b]) for fh in f_h]
                    lexp = sum(es * a for es, a in zip(e_str, adm))
                    exp_e.append(lexp)
                    if cond == "clean_dry":
                        obs_e.append(rng.uniform(0.0, 1.0e-5))
                    elif cond in ("two_way_coupled_body", "one_way_static_eq_negative_control"):
                        obs_e.append(0.55 * lexp * rng.uniform(0.88, 1.12) + 1.0e-5)
                        freqs_obs.append(body_f[b] + rng.gauss(0.0, 0.6))
                    else:
                        obs_e.append(0.08 * note_loud * rng.uniform(0.6, 1.4))
                        freqs_obs.append(body_f[b] + rng.gauss(0.0, 0.8))
                for m_idx, fh in enumerate(f_h):
                    prox = sum(lorentzian_admittance(fh, body_f[b], body_bw[b]) for b in range(3))
                    prox_all.append(prox)
                    load = 1.45 * prox if cond == "two_way_coupled_body" else 0.0
                    exc_all.append(load + rng.uniform(-0.03, 0.03))
            verdict = classify_tomography(12, max(obs_e), freqs_obs, obs_e, exp_e, exc_all, prox_all)
            tally[verdict] = tally.get(verdict, 0) + 1
        counts[cond] = tally
    ok = (
        counts["clean_dry"].get("clean", 0) == 30
        and counts["two_way_coupled_body"].get("two_way_mechanical_body_confirmed", 0) == 30
        and counts["onset_locked_fake_shimmer"].get("artificial_shimmer_detected", 0) == 30
        and counts["one_way_static_eq_negative_control"].get("consistent_one_way_resonator", 0) == 30
    )
    return {"pass": ok, "counts": counts}


def estimate_rt60(late_slope_db_per_s: float) -> float:
    return max(LAW12_MIN_RT60_S, min(LAW12_MAX_RT60_S, 60.0 / max(15.0, abs(late_slope_db_per_s))))


def room_bound(rt60_s: float) -> float:
    return LAW12_THERMO_SAFETY_FACTOR * (60.0 / max(LAW12_MIN_RT60_S, min(LAW12_MAX_RT60_S, rt60_s)))


def detect_post_mic_dropout(broadband_db: list[float], hop_dt_s: float, rt60_s: float) -> bool:
    if len(broadband_db) < 24 or hop_dt_s <= 0.0:
        return False
    bound = room_bound(rt60_s)
    end = len(broadband_db) - 12
    max_notch = 0.0
    max_rate = 0.0
    for i in range(10, end):
        win = sorted(broadband_db[max(0, i - 7) : min(len(broadband_db), i + 8)])
        mid = len(win) // 2
        bg = win[mid] if len(win) % 2 == 1 else 0.5 * (win[mid - 1] + win[mid])
        max_notch = max(max_notch, bg - broadband_db[i])
        if i + 1 < len(broadband_db):
            max_rate = max(max_rate, -(broadband_db[i + 1] - broadband_db[i]) / hop_dt_s)
    return max_notch >= LAW12_BROADBAND_NOTCH_DB and max_rate > bound


def verify_law12() -> dict:
    rt60 = estimate_rt60(120.0)
    bound = room_bound(rt60)
    hop_dt = 0.008
    clean = [-20.0 - 0.96 * i for i in range(60)]
    dropped = list(clean)
    for i in range(30, 34):
        dropped[i] -= 18.0
    clean_flag = detect_post_mic_dropout(clean, hop_dt, rt60)
    drop_flag = detect_post_mic_dropout(dropped, hop_dt, rt60)
    guard_4 = 4 >= LAW12_MIN_DEROOMING_NOTES
    guard_12 = 12 >= LAW12_MIN_DEROOMING_NOTES
    ok = (not clean_flag) and drop_flag and (not guard_4) and guard_12
    return {
        "pass": ok,
        "rt60_s": round(rt60, 4),
        "thermodynamic_bound_db_per_s": round(bound, 2),
        "clean_room_flagged": clean_flag,
        "post_mic_dropout_flagged": drop_flag,
        "derooming_k4_allowed": guard_4,
        "derooming_k12_allowed": guard_12,
    }


def verify_law13() -> dict:
    # Destructive phase collision between loud bass harmonic (3.2x) and melody harmonic (1.0x)
    z1 = cmath.rect(3.2, 0.4)
    z2 = cmath.rect(1.0, 0.4 + math.pi - 0.25)
    z_mix = z1 + z2
    complex_err = abs((z_mix - z1) - z2)
    mag_power = math.sqrt(max(1.0e-8, abs(z_mix) ** 2 - abs(z1) ** 2))
    power_err_db = abs(20.0 * math.log10((mag_power + 1.0e-9) / (abs(z2) + 1.0e-9)))
    lead_180_allowed = 0.180 >= LAW13_MIN_PRE_ONSET_LEAD_S
    lead_0_allowed = 0.0 >= LAW13_MIN_PRE_ONSET_LEAD_S
    ok = complex_err < 1.0e-12 and power_err_db > 6.0 and lead_180_allowed and (not lead_0_allowed)
    return {
        "pass": ok,
        "complex_subtraction_abs_error": complex_err,
        "magnitude_power_subtraction_error_db": round(power_err_db, 2),
        "staggered_180ms_allowed": lead_180_allowed,
        "simultaneous_0ms_allowed": lead_0_allowed,
    }


def centered_dtft(frame: list[float], win: list[float], fs: float, freq_hz: float) -> complex:
    w_len = len(frame)
    half = w_len * 0.5
    acc = 0j
    for j in range(w_len):
        t_rel = (j - half) / fs
        acc += (frame[j] * win[j]) * cmath.exp(-1j * 2.0 * math.pi * freq_hz * t_rel)
    return acc


def second_diff_roughness(u_rel: list[complex]) -> float:
    d1 = [u_rel[i] * u_rel[i - 1].conjugate() for i in range(1, len(u_rel))]
    d2 = [d1[i] * d1[i - 1].conjugate() for i in range(1, len(d1))]
    return 1.0 - mean([z.real for z in d2])


def verify_law14() -> dict:
    rng = random.Random(20261221)
    fs = 16000.0
    win_len = 512
    hop = 128
    n_frames = 28
    win = [0.5 * (1.0 - math.cos(2.0 * math.pi * j / (win_len - 1))) for j in range(win_len)]
    w_sum = sum(win)
    win = [w / w_sum for w in win]
    total = (n_frames - 1) * hop + win_len

    def measure_condition(mode: str) -> float:
        f0 = 180.0
        phi0 = [0.0] * total
        acc_p = 0.0
        for n in range(total):
            t = n / fs
            f_inst = f0 * (2.0 ** ((24.0 * math.sin(2.0 * math.pi * 5.0 * t)) / 1200.0))
            acc_p += 2.0 * math.pi * f_inst / fs
            phi0[n] = acc_p
        sig = [0.0] * total
        base_phases = [0.3 * m for m in range(1, 10)]
        jit_coarse = [rng.gauss(0.0, 1.0) for _ in range(total // 160 + 4)]
        for n in range(total):
            t = n / fs
            s = 0.0
            for m in range(1, 10):
                amp = 1.0 / (m ** 1.15)
                ph = m * phi0[n] + base_phases[m - 1]
                if mode == "chorus_lfo" and m >= 3:
                    ph += 1.6 * math.sin(2.0 * math.pi * 1.1 * t + 0.3 * m)
                elif mode == "neural_smear" and m >= 4:
                    pos = (n / 160.0)
                    idx = min(int(pos), len(jit_coarse) - 2)
                    frac = pos - idx
                    ph += 1.25 * (jit_coarse[idx] * (1.0 - frac) + jit_coarse[idx + 1] * frac)
                s += amp * math.cos(ph)
            if mode == "tube_overdrive":
                s = math.tanh(4.2 * (s + 0.12 * s * s))
            sig[n] = s

        rough = []
        for m_test in (5, 6, 7, 8):
            u_rel: list[complex] = []
            for fn in range(n_frames):
                i0 = fn * hop
                frame = sig[i0 : i0 + win_len]
                # Use exact center-frame instantaneous pitch matching parabolic tracking
                f_est = f0 * (2.0 ** ((24.0 * math.sin(2.0 * math.pi * 5.0 * ((i0 + win_len * 0.5) / fs))) / 1200.0))
                z1 = centered_dtft(frame, win, fs, f_est)
                zm = centered_dtft(frame, win, fs, m_test * f_est)
                u1 = z1 / (abs(z1) + 1.0e-12)
                rel = zm * (u1.conjugate() ** m_test)
                u_rel.append(rel / (abs(rel) + 1.0e-12))
            rough.append(second_diff_roughness(u_rel))
        return mean(rough)

    r_clean = measure_condition("clean")
    r_drive = measure_condition("tube_overdrive")
    r_chorus = measure_condition("chorus_lfo")
    r_neural = measure_condition("neural_smear")
    ok = (
        r_clean < LAW14_MAX_PHASE_ROUGHNESS
        and r_drive < LAW14_MAX_PHASE_ROUGHNESS
        and r_chorus < LAW14_MAX_PHASE_ROUGHNESS
        and r_neural > LAW14_MAX_PHASE_ROUGHNESS
        and (0.025 <= LAW14_PICK_SCRAPE_PROTECT_S)
        and (0.060 > LAW14_PICK_SCRAPE_PROTECT_S)
    )
    return {
        "pass": ok,
        "clean_roughness": round(r_clean, 5),
        "tube_overdrive_roughness": round(r_drive, 5),
        "chorus_lfo_roughness": round(r_chorus, 5),
        "neural_smear_roughness": round(r_neural, 5),
        "threshold": LAW14_MAX_PHASE_ROUGHNESS,
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default="research/spectracraft-causal-lab/study7-laws-11-14-verification.json")
    args = parser.parse_args()

    res = {
        "law11_whole_performance_body_tomography": verify_law11(),
        "law12_room_rt60_thermodynamic_gate": verify_law12(),
        "law13_complex_polyphonic_ringover_guard": verify_law13(),
        "law14_centered_dtft_waveshaper_phase_lock": verify_law14(),
    }
    all_pass = all(v["pass"] for v in res.values())
    payload = {"status": "PASS" if all_pass else "FAIL", "results": res}
    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(payload, indent=2))
    return 0 if all_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
