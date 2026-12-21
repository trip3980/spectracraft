#!/usr/bin/env python3
"""
Deterministic reacquisition and publisher-checksum verification script for the
SpectraCraft Checkpoint9 Clean-Source Single-Instrument & Controlled Polyphonic
Reference Corpus (`SC-ACOUSTIC-01`).

Sources (100% CC BY 4.0, verified against upstream publisher checksums):
1. TinySOL v6.0 (Zenodo 3685367, CC BY 4.0, IRCAM Studio isolated notes):
   - Streams `TinySOL.tar.gz` while verifying exact publisher MD5
     (`36030a7fe389da86c3419e5ee48e3b7f`) and `TinySOL_metadata.csv` MD5
     (`a86c9bb115f69e61f2f25872e397fc4a`).
   - Selects 28 un-retuned (`Needed digital retuning == FALSE`) isolated notes
     across all 14 TinySOL studio instruments, registers (low/mid/high), and
     dynamics (`pp`, `mf`, `ff`).
2. Dataset for Analysing Effects of Piano Pedalling Techniques (Zenodo 3242149,
   CC BY 4.0, Queen Mary University of London Yamaha Disklavier Concert Grand):
   - Verifies exact publisher MD5 on `isolated-note_no-pedal.aif`
     (`47b1c174251d12e72a5ab3a205ee0477`) and `isolated-note_no-pedal.mid`
     (`92d4642b99b10129d48e89012de33b47`).
   - Extracts deterministic bitexact 1-ch PCM16 WAV single-note windows for
     low `C2` (`MIDI 36`, `19.5..24.5s`), middle `C4` (`MIDI 60`, `47.5..52.5s`),
     and high `C5` (`MIDI 72`, `59.5..64.5s`).
3. Audio Piano Triad Dataset (Zenodo 5217057, CC BY 4.0):
   - Extracts unaugmented studio grand piano major triad
     `audioPianoTriadDataset/audio/piano_4_En_j_m_07.wav` (`E4-G#4-B4`, Level 5)
     via HTTP Range with exact ZIP CRC-32 verification.
4. GuitarSet v1.1.0 (Zenodo 3371780, CC BY 4.0):
   - Extracts debleeded hexaphonic pickup `00_BN1-129-Eb_solo_hex_cln.wav`
     with exact ZIP CRC-32 verification (`c520127b`) and produces two clean
     deterministic single-string / two-string studio excerpts aligned with
     `00_BN1-129-Eb_solo.jams`:
       * Single string `ch=3` (`G3` string, `8.75..10.15s`, `MIDI ~55.03`)
       * Single string `ch=2` (`D3` string, `2.70..4.22s`, `MIDI ~57.10`)
5. VocalSet v1.1 (Zenodo 1442513, CC BY 4.0):
   - Extracts unmodified 1-ch PCM16 WAV studio vocal long tones & scale with
     exact ZIP CRC-32 verification:
       * `FULL/female9/long_tones/straight/f9_long_straight_a.wav`
       * `FULL/male4/long_tones/pp/m4_long_pp_a.wav`
       * `FULL/female9/scales/straight/f9_scales_straight_a.wav`

No copyrighted audio is committed to Git; run:
  python3 scripts/reacquire-clean-reference-corpus.py --out-dir /tmp/sc-clean-corpus
"""

import argparse
import csv
import hashlib
import io
import json
import pathlib
import shutil
import struct
import subprocess
import tarfile
import time
import urllib.error
import urllib.parse
import urllib.request
import zlib

UA = "SpectraCraftCleanReferenceReacquire/1.0 (https://github.com/trip3980/spectracraft)"

TINYSOL_SELECTIONS = [
    # BowedHighPitched — Violin (low G3, mid A4, bridge-hill E5, high E6)
    ("clean_tinysol_violin_g3_mf", "Strings/Violin/ordinario/Vn-ord-G3-mf-4c-N.wav", "strings___bowed_violin__solo_", "Strings — Bowed", "L2"),
    ("clean_tinysol_violin_a4_mf", "Strings/Violin/ordinario/Vn-ord-A4-mf-2c-N.wav", "strings___bowed_violin__solo_", "Strings — Bowed", "L1"),
    ("clean_tinysol_violin_e5_mf", "Strings/Violin/ordinario/Vn-ord-E5-mf-1c-N.wav", "strings___bowed_violin__solo_", "Strings — Bowed", "L2"),
    ("clean_tinysol_violin_e6_mf", "Strings/Violin/ordinario/Vn-ord-E6-mf-1c-N.wav", "strings___bowed_violin__solo_", "Strings — Bowed", "L2"),
    # BowedLowWidePitched — Viola, Cello, Contrabass (Arco)
    ("clean_tinysol_viola_c3_mf", "Strings/Viola/ordinario/Va-ord-C3-mf-4c-N.wav", "strings___bowed_viola", "Strings — Bowed", "L2"),
    ("clean_tinysol_viola_d4_mf", "Strings/Viola/ordinario/Va-ord-D4-mf-2c-N.wav", "strings___bowed_viola", "Strings — Bowed", "L1"),
    ("clean_tinysol_cello_c2_mf", "Strings/Violoncello/ordinario/Vc-ord-C2-mf-4c-N.wav", "strings___bowed_cello", "Strings — Bowed", "L2"),
    ("clean_tinysol_cello_c3_mf", "Strings/Violoncello/ordinario/Vc-ord-C3-mf-3c-N.wav", "strings___bowed_cello", "Strings — Bowed", "L1"),
    ("clean_tinysol_cello_c4_mf", "Strings/Violoncello/ordinario/Vc-ord-C4-mf-1c-N.wav", "strings___bowed_cello", "Strings — Bowed", "L2"),
    ("clean_tinysol_contrabass_e1_mf", "Strings/Contrabass/ordinario/Cb-ord-E1-mf-4c-N.wav", "strings___bowed_double_bass__arco_", "Strings — Bowed", "L2"),
    ("clean_tinysol_contrabass_e2_mf", "Strings/Contrabass/ordinario/Cb-ord-E2-mf-2c-N.wav", "strings___bowed_double_bass__arco_", "Strings — Bowed", "L1"),
    # WoodwindFlutePitched — Concert Flute
    ("clean_tinysol_flute_c4_pp", "Winds/Flute/ordinario/Fl-ord-C4-pp-N-N.wav", "winds___woodwinds_concert_flute__c_", "Winds — Woodwinds", "L2"),
    ("clean_tinysol_flute_c5_pp", "Winds/Flute/ordinario/Fl-ord-C5-pp-N-N.wav", "winds___woodwinds_concert_flute__c_", "Winds — Woodwinds", "L1"),
    ("clean_tinysol_flute_e6_pp", "Winds/Flute/ordinario/Fl-ord-E6-pp-N-N.wav", "winds___woodwinds_concert_flute__c_", "Winds — Woodwinds", "L2"),
    # WoodwindReedPitched — Clarinet, Oboe, Bassoon, Alto Saxophone
    ("clean_tinysol_clarinet_f3_mf", "Winds/Clarinet_Bb/ordinario/ClBb-ord-F3-mf-N-N.wav", "winds___woodwinds_bb_clarinet", "Winds — Woodwinds", "L2"),
    ("clean_tinysol_clarinet_a5_mf", "Winds/Clarinet_Bb/ordinario/ClBb-ord-A5-mf-N-N.wav", "winds___woodwinds_bb_clarinet", "Winds — Woodwinds", "L2"),
    ("clean_tinysol_oboe_a4_mf", "Winds/Oboe/ordinario/Ob-ord-A4-mf-N-N.wav", "winds___woodwinds_oboe", "Winds — Woodwinds", "L1"),
    ("clean_tinysol_bassoon_c2_mf", "Winds/Bassoon/ordinario/Bn-ord-C2-mf-N-N.wav", "winds___woodwinds_bassoon", "Winds — Woodwinds", "L2"),
    ("clean_tinysol_bassoon_e4_mf", "Winds/Bassoon/ordinario/Bn-ord-E4-mf-N-N.wav", "winds___woodwinds_bassoon", "Winds — Woodwinds", "L1"),
    ("clean_tinysol_altosax_f3_mf", "Winds/Sax_Alto/ordinario/ASax-ord-F3-mf-N-N.wav", "winds___woodwinds_alto_saxophone", "Winds — Woodwinds", "L1"),
    # BrassPitched — Trumpet, French Horn, Trombone, Bass Tuba
    ("clean_tinysol_trumpet_g4_ff", "Brass/Trumpet_C/ordinario/TpC-ord-G4-ff-N-N.wav", "winds___brass_c_trumpet", "Winds — Brass", "L1"),
    ("clean_tinysol_horn_f2_mf", "Brass/Horn/ordinario/Hn-ord-F2-mf-N-N.wav", "winds___brass_french_horn", "Winds — Brass", "L2"),
    ("clean_tinysol_horn_f4_mf", "Brass/Horn/ordinario/Hn-ord-F4-mf-N-N.wav", "winds___brass_french_horn", "Winds — Brass", "L1"),
    ("clean_tinysol_trombone_cs3_mf", "Brass/Trombone/ordinario/Tbn-ord-C#3-mf-N-N.wav", "winds___brass_tenor_trombone", "Winds — Brass", "L1"),
    ("clean_tinysol_tuba_fs1_pp", "Brass/Bass_Tuba/ordinario/BTb-ord-F#1-pp-N-N.wav", "winds___brass_bbb_tuba", "Winds — Brass", "L2"),
    ("clean_tinysol_tuba_f3_mf", "Brass/Bass_Tuba/ordinario/BTb-ord-F3-mf-N-N.wav", "winds___brass_bbb_tuba", "Winds — Brass", "L1"),
    # KeyboardSustainedPitched — Piano Accordion
    ("clean_tinysol_accordion_c3_mf", "Keyboards/Accordion/ordinario/Acc-ord-C3-mf-N-N.wav", "keyboards_&_free_reed_piano_accordion", "Keyboards & Free-Reed", "L2"),
    ("clean_tinysol_accordion_a4_mf", "Keyboards/Accordion/ordinario/Acc-ord-A4-mf-N-N.wav", "keyboards_&_free_reed_piano_accordion", "Keyboards & Free-Reed", "L1"),
]


def _require_https_url(url: str) -> str:
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme != "https" or not parsed.netloc:
        raise ValueError(f"Refusing non-HTTPS or malformed download URL: {url!r}")
    return url


def http_get(url: str, byte_range: str | None = None, timeout: int = 90) -> bytes:
    _require_https_url(url)
    headers = {"User-Agent": UA}
    if byte_range is not None:
        headers["Range"] = byte_range
    last_err: Exception | None = None
    for attempt in range(5):
        try:
            req = urllib.request.Request(url, headers=headers)
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                return resp.read()
        except urllib.error.HTTPError as err:
            last_err = err
            if err.code not in (429, 500, 502, 503, 504) or attempt == 4:
                raise
            time.sleep(1.5 * (attempt + 1))
        except (urllib.error.URLError, TimeoutError) as err:
            last_err = err
            if attempt == 4:
                raise
            time.sleep(1.5 * (attempt + 1))
    assert last_err is not None
    raise last_err


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def md5_hex(data: bytes) -> str:
    return hashlib.md5(data).hexdigest()


def zenodo_record(record_id: str) -> dict:
    return json.loads(http_get(f"https://zenodo.org/api/records/{record_id}").decode("utf-8"))


def extract_remote_zip_members(
    zip_url: str,
    zip_size: int,
    wanted_exact_or_substr: dict[str, str],
) -> dict[str, dict]:
    tail_len = min(zip_size, 4 * 1024 * 1024)
    tail = http_get(zip_url, byte_range=f"bytes={zip_size - tail_len}-{zip_size - 1}")
    eocd = tail.rfind(b"PK\x05\x06")
    if eocd < 0:
        raise RuntimeError(f"EOCD not found in remote ZIP {zip_url}")
    eocd_abs = zip_size - tail_len + eocd
    _, _, _, _, cd_size, cd_offset32, _ = struct.unpack_from("<HHHHIIH", tail, eocd + 4)
    real_cd_offset = eocd_abs - cd_size if zip_size > 0xFFFFFFFF else cd_offset32
    cd = http_get(zip_url, byte_range=f"bytes={real_cd_offset}-{real_cd_offset + cd_size - 1}")

    pos = 0
    prev_lhoff = 0
    high_add = 0
    matched: dict[str, tuple[str, int, int, int, int, int]] = {}
    while pos + 46 <= len(cd) and cd[pos : pos + 4] == b"PK\x01\x02":
        comp_method = struct.unpack_from("<H", cd, pos + 10)[0]
        crc, comp_sz, uncomp_sz = struct.unpack_from("<III", cd, pos + 16)
        fn_len, ex_len, cm_len = struct.unpack_from("<HHH", cd, pos + 28)
        lhoff32 = struct.unpack_from("<I", cd, pos + 42)[0]
        if zip_size > 0xFFFFFFFF and (lhoff32 + high_add < prev_lhoff - (1 << 31)):
            high_add += 1 << 32
        real_lhoff = lhoff32 + high_add
        prev_lhoff = real_lhoff
        name = cd[pos + 46 : pos + 46 + fn_len].decode("utf-8", "replace")
        if not name.startswith("__MACOSX") and "/._" not in name:
            for key, pat in wanted_exact_or_substr.items():
                if key not in matched and (name == pat or pat in name):
                    matched[key] = (name, comp_method, comp_sz, uncomp_sz, real_lhoff, crc)
        pos += 46 + fn_len + ex_len + cm_len

    missing = set(wanted_exact_or_substr) - set(matched)
    if missing:
        raise RuntimeError(f"Missing expected ZIP members in {zip_url}: {sorted(missing)}")

    out: dict[str, dict] = {}
    for key, (name, comp_method, comp_sz, uncomp_sz, real_lhoff, crc) in matched.items():
        chunk = http_get(zip_url, byte_range=f"bytes={real_lhoff}-{real_lhoff + 256 + comp_sz}")
        if chunk[:4] != b"PK\x03\x04":
            raise RuntimeError(f"Invalid local ZIP header for {name} at offset {real_lhoff}")
        l_fn, l_ex = struct.unpack_from("<HH", chunk, 26)
        payload = chunk[30 + l_fn + l_ex : 30 + l_fn + l_ex + comp_sz]
        if comp_method == 0:
            raw_bytes = payload
        elif comp_method == 8:
            raw_bytes = zlib.decompress(payload, -15)
        else:
            raise RuntimeError(f"Unsupported ZIP compression method {comp_method} for {name}")
        actual_crc = zlib.crc32(raw_bytes) & 0xFFFFFFFF
        if actual_crc != crc or len(raw_bytes) != uncomp_sz:
            raise RuntimeError(f"ZIP integrity mismatch on {name}")
        out[key] = {
            "archive_member": name,
            "bytes": raw_bytes,
            "zip_crc32_hex": f"{crc:08x}",
            "size_bytes": uncomp_sz,
            "sha256": sha256_hex(raw_bytes),
        }
    return out


class HashingReader:
    def __init__(self, raw_stream):
        self.raw = raw_stream
        self.md5 = hashlib.md5()
        self.total_bytes = 0

    def read(self, size=-1):
        chunk = self.raw.read(size)
        if chunk:
            self.md5.update(chunk)
            self.total_bytes += len(chunk)
        return chunk


def ensure_mono_pcm16_if_needed(raw_path: pathlib.Path, out_wav: pathlib.Path) -> tuple[bool, str]:
    """Keep 1-ch 16-bit/32f WAV untouched if hound-compatible 1-ch WAV; convert 24-bit or multi-ch deterministically."""
    data = raw_path.read_bytes()
    if data[:4] == b"RIFF" and data[8:12] == b"WAVE":
        # Inspect fmt chunk
        pos = 12
        while pos + 8 <= len(data):
            cid = data[pos : pos + 4]
            clen = struct.unpack_from("<I", data, pos + 4)[0]
            if cid == b"fmt ":
                audio_fmt, nch, sr, _, _, bps = struct.unpack_from("<HHIIHH", data, pos + 8)
                # spectracraft-mono hound reader supports 1-ch PCM 16/24/32 or IEEE float 32!
                if nch == 1 and audio_fmt in (1, 3) and bps in (16, 24, 32):
                    shutil.copy2(raw_path, out_wav)
                    return False, "none (unmodified publisher 1-ch WAV)"
                break
            pos += 8 + clen + (clen & 1)
    cmd = [
        "ffmpeg",
        "-y",
        "-v",
        "error",
        "-bitexact",
        "-i",
        str(raw_path),
        "-af",
        "pan=mono|c0=c0",
        "-map_metadata",
        "-1",
        "-c:a",
        "pcm_s16le",
        str(out_wav),
    ]
    subprocess.run(cmd, check=True)
    return True, f"ffmpeg -bitexact -i {raw_path.name} -af 'pan=mono|c0=c0' -map_metadata -1 -c:a pcm_s16le {out_wav.name}"


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out-dir", default="/tmp/sc-clean-corpus")
    args = ap.parse_args()

    out_dir = pathlib.Path(args.out_dir).resolve()
    raw_dir = out_dir / "raw"
    wav_dir = out_dir / "mono_wav"
    raw_dir.mkdir(parents=True, exist_ok=True)
    wav_dir.mkdir(parents=True, exist_ok=True)

    ledger: list[dict] = []

    # 1. TinySOL v6.0 (Zenodo 3685367, CC BY 4.0)
    print("Fetching TinySOL metadata and streaming TinySOL.tar.gz with full MD5 verification...")
    ts_rec = zenodo_record("3685367")
    ts_csv_f = next(f for f in ts_rec["files"] if f["key"] == "TinySOL_metadata.csv")
    ts_tar_f = next(f for f in ts_rec["files"] if f["key"] == "TinySOL.tar.gz")
    csv_bytes = http_get(ts_csv_f["links"]["self"])
    assert f"md5:{md5_hex(csv_bytes)}" == ts_csv_f["checksum"], "TinySOL CSV MD5 mismatch"
    (out_dir / "TinySOL_metadata.csv").write_bytes(csv_bytes)

    ts_meta_by_path = {
        r["Path"].strip(): r for r in csv.DictReader(io.StringIO(csv_bytes.decode("utf-8")))
    }
    wanted_ts = {rel_path: (case_id, cat_id, fam, level) for case_id, rel_path, cat_id, fam, level in TINYSOL_SELECTIONS}
    for rel_path in wanted_ts:
        assert rel_path in ts_meta_by_path, f"Missing {rel_path} in TinySOL_metadata.csv"
        assert ts_meta_by_path[rel_path]["Needed digital retuning"].strip().upper() == "FALSE"

    extracted_ts: dict[str, bytes] = {}
    tar_url = _require_https_url(ts_tar_f["links"]["self"])
    req = urllib.request.Request(tar_url, headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=300) as resp:
        hreader = HashingReader(resp)
        with tarfile.open(fileobj=hreader, mode="r|gz") as tf:
            for member in tf:
                if not member.isfile():
                    continue
                norm_name = member.name.lstrip("./")
                # Handle optional top-level folder prefix if present
                matched_rel = None
                if norm_name in wanted_ts:
                    matched_rel = norm_name
                else:
                    parts = norm_name.split("/", 1)
                    if len(parts) == 2 and parts[1] in wanted_ts:
                        matched_rel = parts[1]
                if matched_rel is not None:
                    fobj = tf.extractfile(member)
                    assert fobj is not None
                    extracted_ts[matched_rel] = fobj.read()
        # Drain any trailing gzip trailer bytes so full-archive MD5 is verified!
        while hreader.read(1024 * 1024):
            pass
        actual_tar_md5 = f"md5:{hreader.md5.hexdigest()}"
        assert actual_tar_md5 == ts_tar_f["checksum"], (
            f"TinySOL.tar.gz MD5 mismatch: got {actual_tar_md5}, expected {ts_tar_f['checksum']}"
        )
    print(f"Verified TinySOL.tar.gz full stream ({actual_tar_md5}); extracted {len(extracted_ts)}/{len(wanted_ts)} notes.")
    assert len(extracted_ts) == len(wanted_ts), f"Missing TinySOL members: {set(wanted_ts) - set(extracted_ts)}"

    for case_id, rel_path, cat_id, fam, level in TINYSOL_SELECTIONS:
        raw_bytes = extracted_ts[rel_path]
        orig_sha = sha256_hex(raw_bytes)
        fname = pathlib.Path(rel_path).name
        raw_p = raw_dir / fname
        wav_p = wav_dir / fname
        raw_p.write_bytes(raw_bytes)
        is_deriv, lineage = ensure_mono_pcm16_if_needed(raw_p, wav_p)
        wav_sha = sha256_hex(wav_p.read_bytes())
        row = ts_meta_by_path[rel_path]
        env_var = "SPECTRACRAFT_" + case_id.upper() + "_WAV"
        ledger.append(
            {
                "case_id": case_id,
                "env_var": env_var,
                "level": level,
                "source_catalog_id": cat_id,
                "display_family": fam,
                "dataset": "TinySOL v6.0 (Zenodo 3685367, IRCAM Studio)",
                "source_url": "https://zenodo.org/records/3685367",
                "asset_identifier": f"TinySOL.tar.gz::{rel_path}",
                "attribution": "Carmine Emanuele Cella, Daniele Ghisi, Vincent Lostanlen, Fabien Lévy, Joshua Fineberg, Yan Maresz (TinySOL / IRCAM Studio Online)",
                "license": "CC BY 4.0",
                "performer_identity": f"IRCAM Studio Online soloist ({row['Instrument (in full)']})",
                "release_identifier": "doi:10.5281/zenodo.3685367",
                "publisher_checksum": f"archive_{ts_tar_f['checksum']};metadata_{ts_csv_f['checksum']}",
                "upstream_original_sha256": orig_sha,
                "runnable_wav_path": str(wav_p),
                "expected_wav_sha256": wav_sha,
                "derivative": is_deriv,
                "conversion_lineage": lineage,
                "published_midi": int(row["Pitch ID"]),
                "published_pitch_label": row["Pitch"],
                "published_dynamic": row["Dynamics"],
                "needed_digital_retuning": False,
            }
        )

    # 2. Queen Mary Disklavier Concert Grand Piano (Zenodo 3242149, CC BY 4.0)
    print("Fetching Zenodo 3242149 Disklavier isolated piano notes...")
    qm_rec = zenodo_record("3242149")
    qm_aif_f = next(f for f in qm_rec["files"] if f["key"] == "isolated-note_no-pedal.aif")
    qm_mid_f = next(f for f in qm_rec["files"] if f["key"] == "isolated-note_no-pedal.mid")
    qm_mid_bytes = http_get(qm_mid_f["links"]["self"])
    assert f"md5:{md5_hex(qm_mid_bytes)}" == qm_mid_f["checksum"]
    qm_aif_bytes = http_get(qm_aif_f["links"]["self"], timeout=180)
    assert f"md5:{md5_hex(qm_aif_bytes)}" == qm_aif_f["checksum"]
    qm_aif_sha = sha256_hex(qm_aif_bytes)
    qm_mid_sha = sha256_hex(qm_mid_bytes)
    qm_aif_path = raw_dir / "isolated-note_no-pedal.aif"
    qm_mid_path = raw_dir / "isolated-note_no-pedal.mid"
    qm_aif_path.write_bytes(qm_aif_bytes)
    qm_mid_path.write_bytes(qm_mid_bytes)

    qm_slices = [
        ("clean_qm_piano_c2_isolated", 36, "C2", 19.5, 5.0, "L2"),
        ("clean_qm_piano_c4_isolated", 60, "C4", 47.5, 5.0, "L1"),
        ("clean_qm_piano_c5_isolated", 72, "C5", 59.5, 5.0, "L2"),
    ]
    for case_id, midi_num, pitch_lbl, start_s, dur_s, level in qm_slices:
        out_wav = wav_dir / f"{case_id}.wav"
        cmd = [
            "ffmpeg", "-y", "-v", "error", "-bitexact",
            "-ss", f"{start_s:.3f}", "-t", f"{dur_s:.3f}",
            "-i", str(qm_aif_path),
            "-af", "pan=mono|c0=0.5*c0+0.5*c1",
            "-map_metadata", "-1", "-c:a", "pcm_s16le",
            str(out_wav),
        ]
        subprocess.run(cmd, check=True)
        wav_sha = sha256_hex(out_wav.read_bytes())
        env_var = "SPECTRACRAFT_" + case_id.upper() + "_WAV"
        ledger.append(
            {
                "case_id": case_id,
                "env_var": env_var,
                "level": level,
                "source_catalog_id": "keyboards_&_free_reed_concert_grand_piano__lid_open_",
                "display_family": "Keyboards & Free-Reed",
                "dataset": "Piano Pedalling Techniques Dataset (Zenodo 3242149, QMUL Yamaha Disklavier)",
                "source_url": "https://zenodo.org/records/3242149",
                "asset_identifier": f"isolated-note_no-pedal.aif[{start_s:.1f}s..{start_s+dur_s:.1f}s]",
                "attribution": "Beici Liang, György Fazekas, Mark Sandler (Queen Mary University of London)",
                "license": "CC BY 4.0",
                "performer_identity": "Yamaha Disklavier Concert Grand Piano (MIDI velocity 96, no pedal)",
                "release_identifier": "doi:10.5281/zenodo.3242149",
                "publisher_checksum": f"aif_{qm_aif_f['checksum']};mid_{qm_mid_f['checksum']}",
                "annotation_reference": "isolated-note_no-pedal.mid",
                "annotation_sha256": qm_mid_sha,
                "upstream_original_sha256": qm_aif_sha,
                "runnable_wav_path": str(out_wav),
                "expected_wav_sha256": wav_sha,
                "derivative": True,
                "conversion_lineage": f"ffmpeg -bitexact -ss {start_s:.3f} -t {dur_s:.3f} -i isolated-note_no-pedal.aif -af 'pan=mono|c0=0.5*c0+0.5*c1' -map_metadata -1 -c:a pcm_s16le {out_wav.name}",
                "published_midi": midi_num,
                "published_pitch_label": pitch_lbl,
                "published_dynamic": "f",
            }
        )
    # Remove 75MB raw AIFF after verified slice generation to keep /tmp lean
    qm_aif_path.unlink(missing_ok=True)

    # 3. Audio Piano Triad Dataset (Zenodo 5217057, CC BY 4.0) — Level 5 simultaneous 3-note triad
    print("Fetching Zenodo 5217057 unaugmented studio piano triad...")
    pt_rec = zenodo_record("5217057")
    pt_zip = pt_rec["files"][0]
    pt_mems = extract_remote_zip_members(
        pt_zip["links"]["self"],
        pt_zip["size"],
        {"e4_maj": "audioPianoTriadDataset/audio/piano_4_En_j_m_07.wav"},
    )
    pt_mem = pt_mems["e4_maj"]
    pt_raw = raw_dir / "piano_4_En_j_m_07.wav"
    pt_wav = wav_dir / "piano_4_En_j_m_07.wav"
    pt_raw.write_bytes(pt_mem["bytes"])
    pt_deriv, pt_lineage = ensure_mono_pcm16_if_needed(pt_raw, pt_wav)
    pt_wav_sha = sha256_hex(pt_wav.read_bytes())
    ledger.append(
        {
            "case_id": "clean_pianotriad_e4_major_triad",
            "env_var": "SPECTRACRAFT_CLEAN_PIANOTRIAD_E4_MAJOR_TRIAD_WAV",
            "level": "L5",
            "source_catalog_id": "keyboards_&_free_reed_concert_grand_piano__lid_open_",
            "display_family": "Keyboards & Free-Reed",
            "dataset": "Audio Piano Triad Dataset (Zenodo 5217057)",
            "source_url": "https://zenodo.org/records/5217057",
            "asset_identifier": "audioPianoTriadDataset.zip::audioPianoTriadDataset/audio/piano_4_En_j_m_07.wav",
            "attribution": "Audio Piano Triad Dataset authors (doi:10.5281/zenodo.5217057)",
            "license": "CC BY 4.0",
            "performer_identity": "Studio Piano Triad (E4 Major: E4-G#4-B4, mf)",
            "release_identifier": "doi:10.5281/zenodo.5217057",
            "publisher_checksum": f"archive_{pt_zip['checksum']};zip_crc32:{pt_mem['zip_crc32_hex']}",
            "upstream_original_sha256": pt_mem["sha256"],
            "runnable_wav_path": str(pt_wav),
            "expected_wav_sha256": pt_wav_sha,
            "derivative": pt_deriv,
            "conversion_lineage": pt_lineage,
            "published_triad_midis": [64, 68, 71],
            "published_pitch_label": "E4-G#4-B4",
            "published_dynamic": "mf",
        }
    )

    # 4. GuitarSet v1.1.0 Debleeded Single-String Studio Pickup (Zenodo 3371780, CC BY 4.0)
    print("Fetching GuitarSet debleeded hexaphonic pickup single-string notes...")
    gs_rec = zenodo_record("3371780")
    gs_hex_f = next(f for f in gs_rec["files"] if f["key"] == "audio_hex-pickup_debleeded.zip")
    gs_ann_f = next(f for f in gs_rec["files"] if f["key"] == "annotation.zip")
    gs_hex_mems = extract_remote_zip_members(
        gs_hex_f["links"]["self"],
        gs_hex_f["size"],
        {"bn1_hex": "00_BN1-129-Eb_solo_hex_cln.wav"},
    )
    gs_jams_mems = extract_remote_zip_members(
        gs_ann_f["links"]["self"],
        gs_ann_f["size"],
        {"bn1_jams": "00_BN1-129-Eb_solo.jams"},
    )
    hex_mem = gs_hex_mems["bn1_hex"]
    jams_mem = gs_jams_mems["bn1_jams"]
    hex_path = raw_dir / "00_BN1-129-Eb_solo_hex_cln.wav"
    hex_path.write_bytes(hex_mem["bytes"])

    gs_clean_slices = [
        ("clean_guitarset_hex_g3_single", 3, 8.75, 1.40, 55.03, "G3", "L1"),
        ("clean_guitarset_hex_a3_single", 2, 2.72, 1.48, 57.10, "A3", "L1"),
    ]
    for case_id, ch_idx, start_s, dur_s, midi_val, pitch_lbl, level in gs_clean_slices:
        out_wav = wav_dir / f"{case_id}.wav"
        cmd = [
            "ffmpeg", "-y", "-v", "error", "-bitexact",
            "-ss", f"{start_s:.3f}", "-t", f"{dur_s:.3f}",
            "-i", str(hex_path),
            "-af", f"pan=mono|c0=c{ch_idx}",
            "-map_metadata", "-1", "-c:a", "pcm_s16le",
            str(out_wav),
        ]
        subprocess.run(cmd, check=True)
        wav_sha = sha256_hex(out_wav.read_bytes())
        env_var = "SPECTRACRAFT_" + case_id.upper() + "_WAV"
        ledger.append(
            {
                "case_id": case_id,
                "env_var": env_var,
                "level": level,
                "source_catalog_id": "strings___plucked_&_fretted_acoustic_guitar__dreadnought_steel_",
                "display_family": "Strings — Plucked & Fretted",
                "dataset": "GuitarSet v1.1.0 Debleeded Hex Pickup (Zenodo 3371780)",
                "source_url": "https://zenodo.org/records/3371780",
                "asset_identifier": f"audio_hex-pickup_debleeded.zip::00_BN1-129-Eb_solo_hex_cln.wav[ch{ch_idx},{start_s:.2f}..{start_s+dur_s:.2f}s]",
                "attribution": "Qingyang Xi, Rachel M. Bittner, Johan Pauwels, Xuzhou Ye, Juan P. Bello (GuitarSet); Player 00",
                "license": "CC BY 4.0",
                "performer_identity": "GuitarSet Player 00 (isolated debleeded hexaphonic string channel)",
                "release_identifier": "doi:10.5281/zenodo.3371780",
                "publisher_checksum": f"archive_{gs_hex_f['checksum']};zip_crc32:{hex_mem['zip_crc32_hex']}",
                "annotation_reference": "annotation.zip::00_BN1-129-Eb_solo.jams",
                "annotation_sha256": jams_mem["sha256"],
                "upstream_original_sha256": hex_mem["sha256"],
                "runnable_wav_path": str(out_wav),
                "expected_wav_sha256": wav_sha,
                "derivative": True,
                "conversion_lineage": f"ffmpeg -bitexact -ss {start_s:.3f} -t {dur_s:.3f} -i 00_BN1-129-Eb_solo_hex_cln.wav -af 'pan=mono|c0=c{ch_idx}' -map_metadata -1 -c:a pcm_s16le {out_wav.name}",
                "published_midi": round(midi_val),
                "published_midi_exact": midi_val,
                "published_pitch_label": pitch_lbl,
                "published_dynamic": "mf",
            }
        )
    hex_path.unlink(missing_ok=True)

    # 5. VocalSet v1.1 Studio Long Tones & Scale (Zenodo 1442513, CC BY 4.0)
    print("Fetching VocalSet studio long tones and straight scale...")
    vs_rec = zenodo_record("1442513")
    vs_zip = next(f for f in vs_rec["files"] if f["key"] == "VocalSet11.zip")
    vs_mems = extract_remote_zip_members(
        vs_zip["links"]["self"],
        vs_zip["size"],
        {
            "f9_long_a": "FULL/female9/long_tones/straight/f9_long_straight_a.wav",
            "m4_long_a": "FULL/male4/long_tones/pp/m4_long_pp_a.wav",
            "f9_scale_a": "FULL/female9/scales/straight/f9_scales_straight_a.wav",
        },
    )
    vs_specs = [
        ("f9_long_a", "clean_vocalset_female9_long_straight_a", "female_female_soprano_voice", "Female", "L3", "Female 9"),
        ("m4_long_a", "clean_vocalset_male4_long_pp_a", "male_male_bass_voice", "Male", "L3", "Male 4"),
        ("f9_scale_a", "clean_vocalset_female9_scales_straight_a", "female_female_soprano_voice", "Female", "L3", "Female 9"),
    ]
    for key, case_id, cat_id, fam, level, perf in vs_specs:
        mem = vs_mems[key]
        fname = pathlib.Path(mem["archive_member"]).name
        raw_p = raw_dir / fname
        wav_p = wav_dir / fname
        raw_p.write_bytes(mem["bytes"])
        is_deriv, lineage = ensure_mono_pcm16_if_needed(raw_p, wav_p)
        wav_sha = sha256_hex(wav_p.read_bytes())
        env_var = "SPECTRACRAFT_" + case_id.upper() + "_WAV"
        ledger.append(
            {
                "case_id": case_id,
                "env_var": env_var,
                "level": level,
                "source_catalog_id": cat_id,
                "display_family": fam,
                "dataset": "VocalSet v1.1 (Zenodo 1442513)",
                "source_url": "https://zenodo.org/records/1442513",
                "asset_identifier": f"VocalSet11.zip::{mem['archive_member']}",
                "attribution": "Julia Wilkins, Prem Seetharaman, Alison Wahl, Bryan Pardo (VocalSet, ISMIR 2018)",
                "license": "CC BY 4.0",
                "performer_identity": f"VocalSet {perf}",
                "release_identifier": "doi:10.5281/zenodo.1442513",
                "publisher_checksum": f"archive_{vs_zip['checksum']};zip_crc32:{mem['zip_crc32_hex']}",
                "upstream_original_sha256": mem["sha256"],
                "runnable_wav_path": str(wav_p),
                "expected_wav_sha256": wav_sha,
                "derivative": is_deriv,
                "conversion_lineage": lineage,
            }
        )

    (out_dir / "clean-provenance-ledger.json").write_text(json.dumps(ledger, indent=2) + "\n")
    env_lines = [f'export {item["env_var"]}="{item["runnable_wav_path"]}"' for item in ledger]
    (out_dir / "clean-env-exports.sh").write_text("\n".join(env_lines) + "\n")
    print(f"Verified and populated {len(ledger)} clean-reference fixtures in {out_dir}")


if __name__ == "__main__":
    main()
