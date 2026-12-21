#!/usr/bin/env python3
"""
Cycle 1 Blind Multi-Event Bundle Replay & Controlled 4-Way Verification Harness.

Pure Python stdlib + native Rust `spectracraft-qa` only (zero numpy/scipy dependency).
Generates a deterministic synthetic string fixture WAV (strictly SOFTWARE EVIDENCE —
never real-world acoustic proof or V18 human listening evidence) and verifies:

1. `auto-reconstruct` emits a source-free `DynamicPerformanceBundle` JSON and first WAV.
2. Fresh-process `render-bundle` in an isolated directory containing ONLY `bundle.json`
   (no source WAV, no cached analysis, no prior WAV) reproduces identical sample count,
   sample rate, decoded PCM samples, and SHA-256.
3. Repeat `auto-reconstruct` is deterministic (`FIRST.wav == SECOND.wav`).
4. Silence gap between notes remains strictly zero; empty bundle renders exact silence.
5. Invalid/malformed/unsafe bundles and unknown flags are rejected with non-zero exit.
6. Controlled 4-way (`static/dynamic x texture off/on`) `analyze-render` comparison
   confirms `--static-harmonics` and `--no-texture` independently affect output and
   records main effects and interaction (synthetic software control only).
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import pathlib
import random
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import wave
from typing import Dict, List, Sequence, Tuple


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def read_wav_f32(path: pathlib.Path) -> Tuple[int, List[float]]:
    data = path.read_bytes()
    if len(data) < 44 or data[:4] != b"RIFF" or data[8:12] != b"WAVE":
        raise ValueError(f"Unsupported WAV header: {path}")
    pos = 12
    fmt = None
    pcm = None
    while pos + 8 <= len(data):
        cid = data[pos : pos + 4]
        csz = struct.unpack_from("<I", data, pos + 4)[0]
        body = data[pos + 8 : pos + 8 + csz]
        if cid == b"fmt ":
            fmt = struct.unpack_from("<HHIIHH", body, 0)
        elif cid == b"data":
            pcm = body
        pos += 8 + csz + (csz & 1)
    if fmt is None or pcm is None:
        raise ValueError(f"Missing fmt/data chunk: {path}")
    audio_fmt, channels, rate, _, _, bps = fmt
    if channels != 1:
        raise ValueError(f"Expected mono WAV, got {channels} channels")
    if audio_fmt == 3 and bps == 32:
        count = len(pcm) // 4
        return rate, list(struct.unpack_from(f"<{count}f", pcm, 0))
    if audio_fmt == 1 and bps == 16:
        count = len(pcm) // 2
        ints = struct.unpack_from(f"<{count}h", pcm, 0)
        return rate, [v / 32768.0 for v in ints]
    raise ValueError(f"Unsupported WAV format audio_fmt={audio_fmt} bps={bps}")


def write_mono_wav_pcm16(path: pathlib.Path, rate: int, samples: Sequence[float]) -> None:
    clamped = [max(-1.0, min(1.0, s)) for s in samples]
    raw = struct.pack(f"<{len(clamped)}h", *(int(round(s * 32767.0)) for s in clamped))
    with wave.open(str(path), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(rate)
        wf.writeframes(raw)


def generate_two_note_string_fixture(rate: int = 44100) -> List[float]:
    """Deterministic plucked/bowed-style two-note string fixture with strict silence gap."""
    dur_s = 1.60
    n = int(round(rate * dur_s))
    samples = [0.0] * n
    rng = random.Random(20261220)

    def add_note(t0: float, t1: float, f0: float, partials: Sequence[Tuple[int, float, float]], noise_amp: float) -> None:
        i0 = int(round(t0 * rate))
        i1 = min(n, int(round(t1 * rate)))
        phases = [0.25 * k for k, _, _ in partials]
        for i in range(i0, i1):
            dt = (i - i0) / float(rate)
            rem = (i1 - i) / float(rate)
            env = min(1.0, dt / 0.015) * min(1.0, rem / 0.045)
            val = 0.0
            for idx, (k, amp, decay) in enumerate(partials):
                fk = k * f0 * math.sqrt(1.0 + 4.0e-5 * k * k)
                phases[idx] += 2.0 * math.pi * fk / rate
                val += amp * math.exp(-decay * dt) * math.sin(phases[idx])
            if noise_amp > 0.0:
                val += noise_amp * (rng.random() * 2.0 - 1.0) * math.exp(-1.5 * dt)
            samples[i] += 0.20 * env * val

    # Note 1: A3 (220 Hz) [0.06 .. 0.56s], Note 2: E4 (329.63 Hz) [0.96 .. 1.50s], gap [0.56 .. 0.96s]
    add_note(0.06, 0.56, 220.0, [(1, 1.0, 0.4), (2, 0.65, 0.9), (3, 0.45, 1.6), (4, 0.30, 2.2), (5, 0.18, 2.8)], 0.04)
    add_note(0.96, 1.50, 329.63, [(1, 1.0, 0.35), (2, 0.55, 0.8), (3, 0.35, 1.4), (4, 0.22, 2.0), (5, 0.14, 2.6)], 0.03)
    return samples


def rms(xs: Sequence[float]) -> float:
    return math.sqrt(sum(v * v for v in xs) / len(xs)) if xs else 0.0


def simple_centroid_hz(xs: Sequence[float], rate: int) -> float:
    n_fft = 2048
    if len(xs) < n_fft:
        return 0.0
    # Use deterministic mid-segment DFT via simple cosine/sine bank over 64 log bins (pure stdlib, fast)
    start = max(0, len(xs) // 2 - n_fft // 2)
    seg = xs[start : start + n_fft]
    num = 0.0
    den = 0.0
    for b in range(64):
        hz = 80.0 * ((12000.0 / 80.0) ** (b / 63.0))
        if hz >= rate * 0.45:
            break
        step = 2.0 * math.pi * hz / rate
        re = 0.0
        im = 0.0
        for i, v in enumerate(seg):
            w = 0.5 * (1.0 - math.cos(2.0 * math.pi * i / (n_fft - 1)))
            ang = step * i
            re += v * w * math.cos(ang)
            im -= v * w * math.sin(ang)
        mag = math.hypot(re, im)
        num += hz * mag
        den += mag
    return num / den if den > 1e-12 else 0.0


def run_qa(args: List[str], check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(args, capture_output=True, text=True, check=check)


def main() -> int:
    ap = argparse.ArgumentParser(description="Verify fresh-process blind bundle replay & 4-way controls.")
    ap.add_argument("--qa-bin", default="/tmp/spectracraft-target/debug/spectracraft-qa")
    ap.add_argument("--json-out", default="")
    ap.add_argument("--keep-temp", action="store_true")
    cli = ap.parse_args()

    qa_bin = pathlib.Path(cli.qa_bin)
    if not qa_bin.is_file():
        print(f"ERROR: spectracraft-qa binary not found at {qa_bin}", file=sys.stderr)
        return 2

    work = pathlib.Path(tempfile.mkdtemp(prefix="sc-blind-replay-"))
    try:
        rate = 44100
        fixture = generate_two_note_string_fixture(rate)
        input_wav = work / "string_fixture.wav"
        write_mono_wav_pcm16(input_wav, rate, fixture)
        dur_s = len(fixture) / float(rate)

        # 1. Run auto-reconstruct (first pass)
        bundle_path = work / "bundle.json"
        first_wav = work / "first.wav"
        t0 = time.monotonic()
        p1 = run_qa([str(qa_bin), "measured-harmonics", "auto-reconstruct", str(input_wav), str(bundle_path), str(first_wav)])
        auto_ms = (time.monotonic() - t0) * 1000.0
        j1 = json.loads(p1.stdout)

        # 2. Isolated fresh-process replay (ONLY bundle.json in isolated dir)
        isolated = work / "isolated"
        isolated.mkdir()
        iso_bundle = isolated / "bundle.json"
        shutil.copy2(bundle_path, iso_bundle)
        assert [p.name for p in isolated.iterdir()] == ["bundle.json"]
        replay_wav = isolated / "replay.wav"
        t1 = time.monotonic()
        p_rep = run_qa([str(qa_bin), "measured-harmonics", "render-bundle", str(iso_bundle), str(replay_wav)])
        replay_ms = (time.monotonic() - t1) * 1000.0
        j_rep = json.loads(p_rep.stdout)

        r_first, s_first = read_wav_f32(first_wav)
        r_rep, s_rep = read_wav_f32(replay_wav)
        assert r_first == r_rep == rate
        assert len(s_first) == len(s_rep) == len(fixture)
        assert s_first == s_rep, "Fresh-process render-bundle samples differ from auto-reconstruct!"
        assert j1["output_sha256"] == j_rep["output_sha256"]
        assert sha256_file(first_wav) == sha256_file(replay_wav)

        # Silence gap check [0.62s .. 0.90s]
        gap_lo = int(0.62 * rate)
        gap_hi = int(0.90 * rate)
        gap_max_abs = max(abs(v) for v in s_rep[gap_lo:gap_hi])
        assert gap_max_abs == 0.0, f"Expected strictly silent gap, got max_abs={gap_max_abs}"

        # 3. Determinism check (second full auto-reconstruct)
        bundle2_path = work / "bundle2.json"
        second_wav = work / "second.wav"
        p2 = run_qa([str(qa_bin), "measured-harmonics", "auto-reconstruct", str(input_wav), str(bundle2_path), str(second_wav)])
        j2 = json.loads(p2.stdout)
        assert j1["output_sha256"] == j2["output_sha256"], "auto-reconstruct is not deterministic!"
        assert bundle_path.read_bytes() == bundle2_path.read_bytes()

        # 4. Empty bundle renders exact silence
        empty_json = work / "empty.json"
        empty_wav = work / "empty.wav"
        empty_json.write_text(json.dumps({
            "schema_version": 1,
            "source_free": True,
            "sample_rate": rate,
            "total_samples": 1024,
            "discovery_mode": "blind_autonomous_rms_autocorr",
            "events": [],
        }))
        run_qa([str(qa_bin), "measured-harmonics", "render-bundle", str(empty_json), str(empty_wav)])
        r_e, s_e = read_wav_f32(empty_wav)
        assert r_e == rate and len(s_e) == 1024 and all(v == 0.0 for v in s_e)

        # 5. Negative bundle rejection tests (must exit non-zero before allocation)
        valid_bundle = json.loads(bundle_path.read_text())
        neg_cases: List[Tuple[str, str]] = []
        mutated_specs = [
            ("invalid_json", "{not valid json"),
            ("bad_schema", json.dumps({**valid_bundle, "schema_version": 99})),
            ("source_free_false", json.dumps({**valid_bundle, "source_free": False})),
            ("sample_rate_zero", json.dumps({**valid_bundle, "sample_rate": 0})),
            ("oversized_total_samples", json.dumps({**valid_bundle, "total_samples": rate * 3601})),
            ("empty_discovery_mode", json.dumps({**valid_bundle, "discovery_mode": "   "})),
        ]
        if valid_bundle.get("events"):
            ev_mismatch = json.loads(json.dumps(valid_bundle))
            ev_mismatch["events"][0]["sample_rate"] = 48000
            mutated_specs.append(("event_rate_mismatch", json.dumps(ev_mismatch)))
            ev_bad_ts = json.loads(json.dumps(valid_bundle))
            ev_bad_ts["events"][0]["frames"][0]["t_s"] = -1.0
            mutated_specs.append(("negative_frame_timestamp", json.dumps(ev_bad_ts)))

        for name, payload in mutated_specs:
            bad_p = work / f"bad_{name}.json"
            bad_w = work / f"bad_{name}.wav"
            bad_p.write_text(payload)
            res = run_qa([str(qa_bin), "measured-harmonics", "render-bundle", str(bad_p), str(bad_w)], check=False)
            assert res.returncode != 0, f"Negative case '{name}' unexpectedly succeeded!"
            assert not bad_w.exists(), f"Negative case '{name}' unexpectedly wrote output WAV!"
            neg_cases.append((name, "REJECTED"))

        # Unknown flag rejected
        bad_flag = run_qa([str(qa_bin), "measured-harmonics", "render-bundle", str(iso_bundle), str(work / "bad_flag.wav"), "--bogus"], check=False)
        assert bad_flag.returncode != 0
        neg_cases.append(("unknown_flag", "REJECTED"))

        # 6. Controlled 4-way (static/dynamic x texture off/on) on note 1 [0.06..0.56s]
        note1_wav = work / "note1.wav"
        n1_end = int(round(0.60 * rate))
        note1_ref = fixture[:n1_end]
        write_mono_wav_pcm16(note1_wav, rate, note1_ref)
        ref_cent = simple_centroid_hz(note1_ref, rate)
        four_way: Dict[str, Dict[str, object]] = {}
        for label, extra in [
            ("static_no_tex", ["--static-harmonics", "--no-texture"]),
            ("static_tex", ["--static-harmonics"]),
            ("dynamic_no_tex", ["--no-texture"]),
            ("dynamic_tex", []),
        ]:
            c_p = work / f"fw_{label}.json"
            w_p = work / f"fw_{label}.wav"
            p_fw = run_qa([
                str(qa_bin), "measured-harmonics", "analyze-render",
                str(note1_wav), str(c_p), str(w_p),
                "--f0", "220.0", "--start", "0.06", "--end", "0.56",
                "--adaptive-window", "--follow-pitch", "--compact",
            ] + extra)
            j_fw = json.loads(p_fw.stdout)
            _, s_fw = read_wav_f32(w_p)
            four_way[label] = {
                "output_sha256": j_fw["output_sha256"],
                "rms": round(rms(s_fw), 6),
                "mid_centroid_hz": round(simple_centroid_hz(s_fw, rate), 1),
            }

        hashes_4way = {k: v["output_sha256"] for k, v in four_way.items()}
        assert len(set(hashes_4way.values())) == 4, f"Expected 4 distinct outputs for 4-way control, got {hashes_4way}"

        bundle_bytes = bundle_path.stat().st_size
        report = {
            "schema_version": 1,
            "evidence_class": "synthetic_software_evidence_only",
            "status": "PASS",
            "note": "Deterministic synthetic 2-note string fixture only. Does NOT establish real-world acoustic proof, Rev 23 completion, or V18 human listening.",
            "fixture": {
                "sample_rate": rate,
                "duration_s": dur_s,
                "samples": len(fixture),
                "notes": "220.0 Hz [0.06..0.56s], silence gap [0.56..0.96s], 329.63 Hz [0.96..1.50s]",
                "note1_mid_centroid_hz": round(ref_cent, 1),
            },
            "blind_replay": {
                "events_count": j1["events_count"],
                "auto_reconstruct_sha256": j1["output_sha256"],
                "isolated_replay_sha256": j_rep["output_sha256"],
                "second_run_sha256": j2["output_sha256"],
                "wav_file_sha256_match": True,
                "samples_bit_identical": True,
                "gap_max_abs": gap_max_abs,
                "empty_bundle_exact_silence": True,
                "cue_bytes": bundle_bytes,
                "cue_bytes_per_s": round(bundle_bytes / max(dur_s, 1e-6), 1),
                "auto_reconstruct_ms": round(auto_ms, 2),
                "isolated_replay_ms": round(replay_ms, 2),
            },
            "negative_rejections": dict(neg_cases),
            "controlled_4way_synthetic_only": four_way,
        }

        if cli.json_out:
            out_p = pathlib.Path(cli.json_out)
            out_p.parent.mkdir(parents=True, exist_ok=True)
            out_p.write_text(json.dumps(report, indent=2) + "\n")
        print(json.dumps(report, indent=2))
        return 0
    finally:
        if not cli.keep_temp:
            shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(main())
