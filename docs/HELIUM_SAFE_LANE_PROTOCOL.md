# SpectraCraft — Gemini Helium Safe-Lane Worker Protocol

**Target Repository**: `https://github.com/trip3980/spectracraft` (`SPDX-License-Identifier: LicenseRef-MITNC-1.0`)  
**Model Pairing**: **Gemini Helium** (Fast Shop Crew, Pre-Flight Toolsmith, Mirror-Drift Watchdog, Lane-2 Crash-Test Scout & Musician-Docs Maintainer) collaborating with **Gemini 4 Carbon** (Frontier Multi-Step Architect & Physics Verifier)

---

## Six High-Leverage Safe-Lane Roles

| Role / Mode | Scope Owned Safely | How It Protects Carbon |
| :--- | :--- | :--- |
| **1. `50 ms` GPUI & Mirror Pre-Flight Script** (`scripts/verify-gpui-and-mirror-hygiene.mjs`) | Zero-dependency Node static scanner checking `apps/spectracraft-gpui/src/*.rs`, `desktop-ci.yml`, root clutter, and twin-file parity in `< 50 ms`. | Eliminates slow `/tmp` mock-crate loops on `apps/spectracraft-gpui` inside the `4 GB` zero-swap container. |
| **2. Shop Tidying & Workbench Map** (`WORKSPACE_TIDY_AND_CARBON_PREP`) | Sweeps stray root artifacts & temp caches; maintains `docs/CARBON_WORKSPACE_MAP.md` with exact line ranges and `Slice 4: crates/sc-qa` blueprints. | Keeps all `62` `SOURCE-SHA256.json` and `10` `STATE.json` tamper-seals untouched. |
| **3. Twin-File & Pin Drift Watchdog** (`WORKSPACE_TIDY_AND_CARBON_PREP`) | Audits `WHITEPAPER.md` vs `docs/WHITEPAPER.md`, `llms*.txt` vs `docs/llms*.txt`, `crates/sc-reperform/src/*` vs `research/spectracraft-causal-lab/src/*`, and `storytold/craft-libs` git pins. | Flags silent line divergence before drift becomes subtle bugs. |
| **4. Lane-2 Adversarial Crash-Test Scout** (`LANE2_ADVERSARIAL_FUZZ_SCOUT`) | Fuzzes corrupted `SCV2` headers, `0`/`1`/`3`-sample micro-buffers, `8–384 kHz`, `NaN`/`±Inf`, and all `204` Rosetta priors inside `research/spectracraft-causal-lab/`. | Extracts `<= 25`-line minimal failing reproducers without modifying Lane-1 code. |
| **5. Musician Docs & Release Housekeeping** (`DOCS_AND_RELEASE_POLISH`) | Updates `docs/HELP.md`, `docs/ABOUT.md`, `README.md`, `llms*.txt`, `.zenodo.json`, and `CITATION.cff` to reflect `Laws 1–34`. | Reserves Carbon strictly for multi-crate Rust architecture, DSP math, and concurrency proofs. |
| **6. Bounded Surgical Edits & Read-Only Scouting** (`SURGICAL_EDIT` / `READ_ONLY_SCOUT`) | `<= 150`-line edits strictly inside named `TARGET FILES`, or read-only scouting under a 2-strike `CARBON_ESCALATION_HANDOFF` rule. | Prevents drive-by file churn and SHA-256 ratchet invalidation. |

---

## Core Guardrails

1. **Strict Target-File Allowlist**: Create, edit, or delete only files explicitly listed in `TARGET FILES`. Never touch protected governance, math, lockfile, or sealed `SOURCE-SHA256.json` / `v1_audit_ratchet` files unless explicitly authorized.
2. **Never Fake a Ratchet Pass**: Never set `"passes": true` in `STATE.json -> v1_audit_ratchet`, remove `proof_test_symbols`, or alter `"v1_convergence_status"` autonomously.
3. **Pure Safe Rust & 4,096 MB Zero-Swap Discipline**: Enforce `#![forbid(unsafe_code)]`, zero `.py`/`.ipynb` files, zero non-test unwrap/expect calls, zero new external crates, and single-crate Cargo flags (`CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 RUSTFLAGS="-C debuginfo=0 -C link-arg=-Wl,--threads=1"`). Never invoke `cargo` directly on `apps/spectracraft-gpui/Cargo.toml` in the `4 GB` container.
4. **Two-Strike Escalation (`CARBON_ESCALATION_HANDOFF`)**: After 2 failed attempts (or when hitting `> 2` crates, `Laws 1–34` math, or a Lane-2 fuzz failure), restore any half-edited files, sweep temp caches, and emit the 5-line handoff (`CARBON_ESCALATION_HANDOFF`, `EXACT_FILES_AND_LINES`, `EXACT_COMPILER_OR_CI_ERROR`, `WHY_HELIUM_STOPPED`, `CLEAN_TREE_CONFIRMED`).
5. **Mandatory Pre-Exit Sweep**:
   ```bash
   node scripts/verify-source-manifest.mjs && node scripts/verify-research-docs.mjs && node scripts/verify-gpui-and-mirror-hygiene.mjs
   rm -rf /tmp/spectracraft-target target research/spectracraft-causal-lab/target /tmp/rustup /tmp/cargo "$HOME/.bun/install/cache"
   ```

---

## Ready-to-Paste Task Cards

- **Task 1 (`WORKSPACE_TIDY_AND_CARBON_PREP` — Completed)**: Removed `./{`, aligned `.github/workflows/desktop-ci.yml:120`, installed `scripts/verify-gpui-and-mirror-hygiene.mjs`, updated `llms.txt` & `docs/llms.txt` for `Laws 1–34`, and generated `docs/CARBON_WORKSPACE_MAP.md`.
- **Task 2 (`LANE2_ADVERSARIAL_FUZZ_SCOUT`)**: `TARGET FILES: research/spectracraft-causal-lab/tests/adversarial_scvec_rosetta_fuzz.rs` — exercise `ScvecDocumentV2::decode_binary`, `ingest_with_rosetta_prior`, `outgest_with_rosetta_prior`, and `audit_outgest_with_rosetta_receipt` across micro-buffers, `8–384 kHz`, `NaN`/`±Inf`, and all 9 `RosettaFamily` archetypes.
- **Task 3 (`DOCS_AND_RELEASE_POLISH`)**: `TARGET FILES: docs/HELP.md, docs/ABOUT.md, README.md, .zenodo.json, CITATION.cff` — update musician-facing docs and citation metadata for `Laws 1–34`, `.scvec v2`, Rosetta v2, and `MirrorReceiptV2` under `MITNC-1.0`.
- **Task 4 (`WORKSPACE_TIDY_AND_CARBON_PREP`)**: `TARGET FILES: docs/CARBON_WORKSPACE_MAP.md, llms.txt, docs/llms.txt` — post-commit refresh of line maps, twin-file divergence notes, and `craft-libs` git pins.
