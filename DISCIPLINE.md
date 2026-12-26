# SpectraCraft — Creator Discipline Cartridge (`storytold-pure-rust-artcraft`)

This file holds **SpectraCraft's pluggable creator discipline cartridge** loaded by **CraftRig** (`craft-rig/`), keeping `craft-rig/DOCTRINE.md` `100%` universal and portable across all languages and domains while giving SpectraCraft's specific engineering philosophy hard mechanical enforcement.

## 1. Lineage & Architectural Convictions

1. **`storytold/craft-libs` & `storytold/artcraft` Spine-vs-Shell Separation**: Centralize reusable headless behaviors (`craft-atomic`, `craft-docpath`, `craft-naming`, `craft-settings`, `craft-sniff`, `vc-codec`) inside deterministic pure-Rust crates; keep `apps/spectracraft-gpui` strictly as a lock-free three-pane dark workstation shell (`Left` Navigator, `Center` Canvas & Audition Strip, `Right` Context Inspector) with zero DSP math embedded in UI layout code.
2. **100% Safe Cross-Platform Rust & Zero Language Drift**: Enforce `#![forbid(unsafe_code)]`, zero non-test `.unwrap()` or `.expect()` calls, and zero Python (`.py`, `.ipynb`) or `CLAUDE.md` artifacts anywhere in the repository.
3. **Dual-Tier Clean-Room Licensing**: Open-foundation `crates/vc-codec` and `craft-rig` carry `SPDX-License-Identifier: MIT OR Apache-2.0` with zero dependencies on `LicenseRef-MITNC-1.0` studio crates, while studio, physical-modeling, QA, and workstation crates remain governed by `MITNC-1.0`.
4. **Embodied Sensory Reality & Human Ear Sign-Off (`v18_human_listening`)**: Algebraic energy/passivity unit tests are necessary yet never sufficient for musical truth. Every DSP change must preserve real-instrument acoustic behavior, and `v18_human_listening` remains strictly human-signed—no AI model may ever mark `v18_human_listening` as `PASS`.
5. **Explicit Noun Clarity**: Maintain explicit noun references with zero standalone neuter singular pronouns across newly authored specifications, comments, and reports so human and multi-model context stays unambiguous.

## 2. Compiled Mechanical Predicates (`craft-rig.json`)

- **`forbidden_file_suffixes`**: `[".py", ".ipynb", "CLAUDE.md"]`
- **`banned_prod_patterns`**: `[".unwrap(", ".expect("]` (verified on comment- and string-stripped non-test production Rust; `apps/spectracraft-gpui` and `research/spectracraft-causal-lab` enforced directly)
- **`forbidden_layer_imports`**: `crates/vc-codec/ -> spectracraft_mono`, `crates/vc-codec/ -> gpui`, `crates/sc-core/ -> gpui`, `crates/sc-reperform/ -> gpui::`, `crates/sc-instruments/ -> gpui`
- **`human_sensory_gates`**: `["v18_human_listening"]`
