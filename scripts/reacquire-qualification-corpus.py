#!/usr/bin/env python3
"""
Deterministic reacquisition and checksum-verification script for the SpectraCraft
initial 10-recording real-corpus qualification batch.

Preserves untouched upstream downloads in `<out-dir>/raw/`, verifies publisher
checksums (Zenodo MD5 / Wikimedia SHA-1 / ZIP member CRC-32 + uncompressed size)
and exact SHA-256 digests, writes the single explicit channel-0 mono PCM16 WAV
derivative for Wikimedia `File:Slow_solo_20110108.ogg` into `<out-dir>/mono_wav/`,
copies the 9 unmodified native 1-channel mono WAVs into `<out-dir>/mono_wav/`,
saves non-audio publisher reference files into
`spectracraft-mono/source-qualification/references/`, and emits
`<out-dir>/provenance-ledger.json`, `<out-dir>/monniaux-archive-manifest.json`,
and `<out-dir>/env-exports.sh`.

Usage:
  python3 scripts/reacquire-qualification-corpus.py --out-dir evidence/real-corpus-cache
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
import urllib.parse
import urllib.request
import zlib

UA = "SpectraCraftQualificationReacquire/1.0 (https://github.com/trip3980/spectracraft)"


import time
import urllib.error


def _require_https_url(url: str) -> str:
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme != "https" or not parsed.netloc:
        raise ValueError(f"Refusing non-HTTPS or malformed download URL: {url!r}")
    return url


def http_get(url: str, byte_range: str | None = None, timeout: int = 60) -> bytes:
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


def sha1_hex(data: bytes) -> str:
    return hashlib.sha1(data).hexdigest()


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
    # Handle >4 GiB ZIP archives (such as Medley-solos-DB v1.0, 6.66 GB) where
    # standard 32-bit cd_offset wraps modulo 2^32 immediately before EOCD.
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
            raise RuntimeError(
                f"ZIP integrity mismatch on {name}: crc={actual_crc:#010x} (expected {crc:#010x}), "
                f"len={len(raw_bytes)} (expected {uncomp_sz})"
            )
        out[key] = {
            "archive_member": name,
            "bytes": raw_bytes,
            "zip_crc32_hex": f"{crc:08x}",
            "size_bytes": uncomp_sz,
            "sha256": sha256_hex(raw_bytes),
        }
    return out


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--out-dir",
        default="evidence/real-corpus-cache",
        help="Output directory for raw downloads, runnable 1-ch WAVs, and ledger files",
    )
    ap.add_argument(
        "--update-references",
        action="store_true",
        help="Write non-audio publisher metadata files into spectracraft-mono/source-qualification/references/",
    )
    args = ap.parse_args()

    repo_root = pathlib.Path(__file__).resolve().parent.parent
    out_dir = (repo_root / args.out_dir).resolve()
    raw_dir = out_dir / "raw"
    wav_dir = out_dir / "mono_wav"
    raw_dir.mkdir(parents=True, exist_ok=True)
    wav_dir.mkdir(parents=True, exist_ok=True)

    refs_dir = repo_root / "spectracraft-mono" / "source-qualification" / "references"
    if args.update_references:
        refs_dir.mkdir(parents=True, exist_ok=True)

    ledger: list[dict] = []

    # 1. Wikimedia Commons: David Monniaux Slow_solo_20110108.ogg
    wm_q = urllib.parse.urlencode(
        {
            "action": "query",
            "titles": "File:Slow_solo_20110108.ogg",
            "prop": "imageinfo",
            "iiprop": "url|size|sha1",
            "format": "json",
        }
    )
    wm_info = json.loads(http_get(f"https://commons.wikimedia.org/w/api.php?{wm_q}").decode("utf-8"))
    wm_ii = next(iter(wm_info["query"]["pages"].values()))["imageinfo"][0]
    ogg_bytes = http_get(wm_ii["url"])
    assert len(ogg_bytes) == int(wm_ii["size"]), "Wikimedia size mismatch"
    assert sha1_hex(ogg_bytes) == wm_ii["sha1"], "Wikimedia publisher SHA-1 mismatch"
    ogg_sha256 = sha256_hex(ogg_bytes)
    assert ogg_sha256 == "85157aae1d4c34861d18113622efd17fb84beee8d698863ef700c44727cf455d"
    ogg_path = raw_dir / "Slow_solo_20110108.ogg"
    ogg_path.write_bytes(ogg_bytes)

    monniaux_wav = wav_dir / "Slow_solo_20110108_ch0_mono.wav"
    conv_cmd = [
        "ffmpeg",
        "-y",
        "-v",
        "error",
        "-bitexact",
        "-i",
        str(ogg_path),
        "-af",
        "pan=mono|c0=c0",
        "-map_metadata",
        "-1",
        "-c:a",
        "pcm_s16le",
        str(monniaux_wav),
    ]
    subprocess.run(conv_cmd, check=True)
    monniaux_wav_sha = sha256_hex(monniaux_wav.read_bytes())
    assert monniaux_wav_sha == "9001becdbe7d45e944bb5c3da09066819f9880babab40bea09e591480c598bf3"
    ledger.append(
        {
            "case_id": "real_monniaux_slow_solo_20110108",
            "env_var": "SPECTRACRAFT_MONNIAUX_WAV",
            "dataset": "Wikimedia Commons",
            "release_id": "File:Slow_solo_20110108.ogg (2011-01-08)",
            "publisher_checksum": f"sha1:{wm_ii['sha1']}",
            "publisher_checksum_verified": True,
            "upstream_original_sha256": ogg_sha256,
            "runnable_wav_path": str(monniaux_wav),
            "expected_wav_sha256": monniaux_wav_sha,
            "derivative": True,
            "conversion_command": "ffmpeg -bitexact -i Slow_solo_20110108.ogg -af 'pan=mono|c0=c0' -map_metadata -1 -c:a pcm_s16le Slow_solo_20110108_ch0_mono.wav",
        }
    )

    # 2. GuitarSet v1.1.0 (Zenodo 3371780):
    #    - 04_Jazz1-200-B_solo_mic.wav (reclassified to development/regression after 65-event diagnosis)
    #    - 00_BN1-129-Eb_solo_mic.wav (untouched Player 00 held-out validation recording)
    gs_rec = zenodo_record("3371780")
    gs_audio = next(f for f in gs_rec["files"] if f["key"] == "audio_mono-mic.zip")
    gs_ann = next(f for f in gs_rec["files"] if f["key"] == "annotation.zip")
    gs_wav_mems = extract_remote_zip_members(
        gs_audio["links"]["self"],
        gs_audio["size"],
        {
            "guitar_dev": "04_Jazz1-200-B_solo_mic.wav",
            "guitar_val": "00_BN1-129-Eb_solo_mic.wav",
        },
    )
    gs_jams_mems = extract_remote_zip_members(
        gs_ann["links"]["self"],
        gs_ann["size"],
        {
            "jams_dev": "04_Jazz1-200-B_solo.jams",
            "jams_val": "00_BN1-129-Eb_solo.jams",
        },
    )
    gs_specs = [
        (
            "guitar_dev",
            "jams_dev",
            "real_guitarset_04_jazz1_200_b_solo_mic",
            "SPECTRACRAFT_GUITARSET_04_JAZZ1_WAV",
            "04_Jazz1-200-B_solo_mic.wav",
            "04_Jazz1-200-B_solo.jams",
            "4f567c6c6501ae25086ed7423eb3f9d3c653c002d3fb75373d17bf3136730bda",
            "a7019e2939476823503fbf3a4d723ac26846f08d9f3a5fe6d1657fa0bc7cdfb7",
        ),
        (
            "guitar_val",
            "jams_val",
            "real_guitarset_00_bn1_129_eb_solo_mic",
            "SPECTRACRAFT_GUITARSET_00_BN1_WAV",
            "00_BN1-129-Eb_solo_mic.wav",
            "00_BN1-129-Eb_solo.jams",
            "2a6057d0485d8ee2f4a04175ee085d610c0f7a13194e083b13ce803bec091d43",
            "2258ef6f5dc58437f2807dfc0c05416ad8498cd345f95d6563b13d19283e6d54",
        ),
    ]
    for w_key, j_key, case_id, env_var, wav_fname, jams_fname, exp_wav_sha, exp_jams_sha in gs_specs:
        w_mem = gs_wav_mems[w_key]
        j_mem = gs_jams_mems[j_key]
        assert w_mem["sha256"] == exp_wav_sha, f"GuitarSet WAV SHA-256 mismatch on {wav_fname}"
        assert j_mem["sha256"] == exp_jams_sha, f"GuitarSet JAMS SHA-256 mismatch on {jams_fname}"
        (raw_dir / wav_fname).write_bytes(w_mem["bytes"])
        (raw_dir / jams_fname).write_bytes(j_mem["bytes"])
        shutil.copy2(raw_dir / wav_fname, wav_dir / wav_fname)
        if args.update_references:
            (refs_dir / f"GuitarSet_{jams_fname}").write_bytes(j_mem["bytes"])
        ledger.append(
            {
                "case_id": case_id,
                "env_var": env_var,
                "dataset": "GuitarSet",
                "release_id": "doi:10.5281/zenodo.3371780 (v1.1.0)",
                "parent_archive_publisher_checksum": gs_audio["checksum"],
                "member_zip_crc32": w_mem["zip_crc32_hex"],
                "annotation_archive_publisher_checksum": gs_ann["checksum"],
                "annotation_member": j_mem["archive_member"],
                "annotation_sha256": j_mem["sha256"],
                "upstream_original_sha256": w_mem["sha256"],
                "runnable_wav_path": str(wav_dir / wav_fname),
                "expected_wav_sha256": w_mem["sha256"],
                "derivative": False,
            }
        )

    # 3. VocalSet v1.1 (Zenodo 1442513) + readme-anon.txt
    vs_rec = zenodo_record("1442513")
    vs_zip = next(f for f in vs_rec["files"] if f["key"] == "VocalSet11.zip")
    vs_mems = extract_remote_zip_members(
        vs_zip["links"]["self"],
        vs_zip["size"],
        {
            "readme": "readme-anon.txt",
            "male4": "FULL/male4/excerpts/straight/m4_caro_straight.wav",
            "male10": "FULL/male10/excerpts/vibrato/dona_vibrato.wav",
            "female1": "FULL/female1/excerpts/vibrato/f1_caro_vibrato.wav",
            "female9": "FULL/female9/excerpts/straight/f9_dona_straight.wav",
        },
    )
    (raw_dir / "VocalSet_readme-anon.txt").write_bytes(vs_mems["readme"]["bytes"])
    if args.update_references:
        (refs_dir / "VocalSet_readme-anon.txt").write_bytes(vs_mems["readme"]["bytes"])

    vs_specs = [
        ("male4", "real_vocalset_male4_caro_straight", "SPECTRACRAFT_VOCALSET_MALE4_WAV", "m4_caro_straight.wav", "813edbc62c4f2273a5d1c52e0264b778a174c4141ab159271152794dbb94f763"),
        ("male10", "real_vocalset_male10_dona_vibrato", "SPECTRACRAFT_VOCALSET_MALE10_WAV", "dona_vibrato.wav", "9453521c5bcedc1a4404a8a9931f53acbd66073af5c8864a24b7485dc898fc2d"),
        ("female1", "real_vocalset_female1_caro_vibrato", "SPECTRACRAFT_VOCALSET_FEMALE1_WAV", "f1_caro_vibrato.wav", "75734abff1fb6bb61dfd4063b4cc7c675335702465301889f782e3ca1f9a4725"),
        ("female9", "real_vocalset_female9_dona_straight", "SPECTRACRAFT_VOCALSET_FEMALE9_WAV", "f9_dona_straight.wav", "cfda9ee64305dbd6feb1a606650104c7ef42072fe5e8574ce1aa3b23e90e121f"),
    ]
    for key, case_id, env_var, fname, exp_sha in vs_specs:
        mem = vs_mems[key]
        assert mem["sha256"] == exp_sha, f"SHA-256 mismatch on {fname}"
        (raw_dir / fname).write_bytes(mem["bytes"])
        shutil.copy2(raw_dir / fname, wav_dir / fname)
        ledger.append(
            {
                "case_id": case_id,
                "env_var": env_var,
                "dataset": "VocalSet",
                "release_id": "doi:10.5281/zenodo.1442513 (VocalSet11.zip)",
                "parent_archive_publisher_checksum": vs_zip["checksum"],
                "member_zip_crc32": mem["zip_crc32_hex"],
                "upstream_original_sha256": mem["sha256"],
                "runnable_wav_path": str(wav_dir / fname),
                "expected_wav_sha256": mem["sha256"],
                "derivative": False,
            }
        )

    # 4. Zenodo 10696680 (Direct file download with publisher MD5 verification!)
    cello_rec = zenodo_record("10696680")
    cello_f = next(f for f in cello_rec["files"] if f["key"] == "sound_player.wav")
    cello_rm = next(f for f in cello_rec["files"] if f["key"] == "ReadMe_CelloSpringRecordings.txt")
    cello_bytes = http_get(cello_f["links"]["self"])
    rm_bytes = http_get(cello_rm["links"]["self"])
    assert f"md5:{md5_hex(cello_bytes)}" == cello_f["checksum"], "Zenodo 10696680 sound_player.wav MD5 mismatch"
    assert f"md5:{md5_hex(rm_bytes)}" == cello_rm["checksum"], "Zenodo 10696680 ReadMe MD5 mismatch"
    cello_sha = sha256_hex(cello_bytes)
    assert cello_sha == "7148e1883105b782e3c311bd5c4987b4d46860df865645ba8fd966bf3a9e177a"
    cello_fname = "zenodo10696680_cello_sound_player.wav"
    (raw_dir / cello_fname).write_bytes(cello_bytes)
    (raw_dir / "ReadMe_CelloSpringRecordings.txt").write_bytes(rm_bytes)
    shutil.copy2(raw_dir / cello_fname, wav_dir / cello_fname)
    if args.update_references:
        (refs_dir / "Zenodo10696680_ReadMe_CelloSpringRecordings.txt").write_bytes(rm_bytes)
    ledger.append(
        {
            "case_id": "real_pamies_vila_cello_human_player",
            "env_var": "SPECTRACRAFT_PAMIES_CELLO_WAV",
            "dataset": "Zenodo 10696680 (Cello Bow Kinematics Human Reference)",
            "release_id": "doi:10.5281/zenodo.10696680",
            "publisher_checksum": cello_f["checksum"],
            "publisher_checksum_verified": True,
            "upstream_original_sha256": cello_sha,
            "runnable_wav_path": str(wav_dir / cello_fname),
            "expected_wav_sha256": cello_sha,
            "derivative": False,
        }
    )

    # 5. Medley-solos-DB: extract retained UUID fixtures from Zenodo 1344103 (v1.0 ZIP)
    # and cross-verify metadata against corrected release Zenodo 3464194 (v1.2).
    ms10_rec = zenodo_record("1344103")
    ms12_rec = zenodo_record("3464194")
    ms10_csv_f = next(f for f in ms10_rec["files"] if f["key"] == "Medley-solos-DB_metadata.csv")
    ms12_csv_f = next(f for f in ms12_rec["files"] if f["key"] == "Medley-solos-DB_metadata.csv")
    ms10_zip_f = next(f for f in ms10_rec["files"] if f["key"] == "Medley-solos-DB.zip")
    ms10_csv_bytes = http_get(ms10_csv_f["links"]["self"])
    ms12_csv_bytes = http_get(ms12_csv_f["links"]["self"])
    assert f"md5:{md5_hex(ms10_csv_bytes)}" == ms10_csv_f["checksum"], "Medley v1.0 CSV MD5 mismatch"
    assert f"md5:{md5_hex(ms12_csv_bytes)}" == ms12_csv_f["checksum"], "Medley v1.2 CSV MD5 mismatch"

    rows10 = {r["uuid4"]: r for r in csv.DictReader(io.StringIO(ms10_csv_bytes.decode("utf-8")))}
    rows12 = {r["uuid4"]: r for r in csv.DictReader(io.StringIO(ms12_csv_bytes.decode("utf-8")))}

    ms_mems = extract_remote_zip_members(
        ms10_zip_f["links"]["self"],
        ms10_zip_f["size"],
        {
            "violin": "5d0d926c-8cc8-56f2-fd59-e0517e3d5dee",
            "flute": "751cd5b3-4047-5f3d-fa77-0fff7bf32440",
            "clarinet": "a8bfed6b-3005-5059-f46d-4f4c5e672850",
        },
    )
    ms_specs = [
        ("violin", "5d0d926c-8cc8-56f2-fd59-e0517e3d5dee", "real_medley_solos_violin_track190", "SPECTRACRAFT_MEDLEY_VIOLIN190_WAV", "b94da0ff741fe462f5381d9ccb14a8f1e161c292d590e238db46ad51522c91d2"),
        ("flute", "751cd5b3-4047-5f3d-fa77-0fff7bf32440", "real_medley_solos_flute_track161", "SPECTRACRAFT_MEDLEY_FLUTE161_WAV", "545c4006a24bab4ac7a9d292c038f693ce60b058772081f1a938a5db3be6aa32"),
        ("clarinet", "a8bfed6b-3005-5059-f46d-4f4c5e672850", "real_medley_solos_clarinet_track200", "SPECTRACRAFT_MEDLEY_CLARINET200_WAV", "f90e1474c8b36ec0b8122ee18d09012b8f7776c53167e27485dfa8ef849dc455"),
    ]
    ms_comparison = {}
    for key, uid, case_id, env_var, exp_sha in ms_specs:
        mem = ms_mems[key]
        assert mem["sha256"] == exp_sha, f"SHA-256 mismatch on Medley {uid}"
        fname = pathlib.Path(mem["archive_member"]).name
        (raw_dir / fname).write_bytes(mem["bytes"])
        shutil.copy2(raw_dir / fname, wav_dir / fname)
        ms_comparison[uid] = {
            "zenodo_1344103_v1_0_row": rows10[uid],
            "zenodo_3464194_v1_2_row": rows12[uid],
            "member_zip_crc32": mem["zip_crc32_hex"],
            "sha256": mem["sha256"],
        }
        ledger.append(
            {
                "case_id": case_id,
                "env_var": env_var,
                "dataset": "Medley-solos-DB",
                "release_id": "doi:10.5281/zenodo.1344103 (v1.0 ZIP member; metadata verified present in corrected doi:10.5281/zenodo.3464194 v1.2)",
                "parent_archive_publisher_checksum": ms10_zip_f["checksum"],
                "metadata_v1_0_publisher_checksum": ms10_csv_f["checksum"],
                "metadata_v1_2_publisher_checksum": ms12_csv_f["checksum"],
                "member_zip_crc32": mem["zip_crc32_hex"],
                "upstream_original_sha256": mem["sha256"],
                "runnable_wav_path": str(wav_dir / fname),
                "expected_wav_sha256": mem["sha256"],
                "derivative": False,
            }
        )

    if args.update_references:
        (refs_dir / "Medley-solos-DB_selected_rows_v1.0_vs_v1.2.json").write_text(
            json.dumps(ms_comparison, indent=2) + "\n"
        )

    # Write archive manifest for solo_instrument_verification -- --ignored
    monniaux_meta = {
        "title": "Slow solo (2011-01-08) — Channel-0 Mono Derivative",
        "asset_identifier": "File:Slow_solo_20110108.ogg",
        "source_url": "https://commons.wikimedia.org/wiki/File:Slow_solo_20110108.ogg",
        "attribution": "David Monniaux (2011-01-08)",
        "license": "CC BY-SA 3.0 / GFDL",
        "publisher_sha1": wm_ii["sha1"],
        "upstream_original_sha256": ogg_sha256,
        "conversion_lineage": "ffmpeg -bitexact -i Slow_solo_20110108.ogg -af 'pan=mono|c0=c0' -map_metadata -1 -c:a pcm_s16le Slow_solo_20110108_ch0_mono.wav",
        "expected_wav_sha256": monniaux_wav_sha,
    }
    (out_dir / "monniaux-archive-manifest.json").write_text(json.dumps(monniaux_meta, indent=2) + "\n")
    (out_dir / "provenance-ledger.json").write_text(json.dumps(ledger, indent=2) + "\n")

    env_lines = [f'export {item["env_var"]}="{item["runnable_wav_path"]}"' for item in ledger]
    env_lines.append(f'export SPECTRACRAFT_ARCHIVE_WAV="{monniaux_wav}"')
    env_lines.append(f'export SPECTRACRAFT_ARCHIVE_MANIFEST="{out_dir / "monniaux-archive-manifest.json"}"')
    (out_dir / "env-exports.sh").write_text("\n".join(env_lines) + "\n")

    print(f"Verified and populated {len(ledger)} real-recording fixtures in {out_dir}")


if __name__ == "__main__":
    main()
