# CraftRig v1.0 Four-Station Factory & Master Completion Report

- **Primary Objective**: Reach 100.0% Zero-Debt Convergence across all Rust crates and native `egui 0.36` desktop targets under `< 4 GiB` RAM.
- **Master Progress**: `[################--------]` **69.5%** (`765` / `766` verified work units complete)
- **Five-Gate Bayesian Readiness**: `G0_Struct=85.8% (0 >46KB cliffs) | G1_Rooms=100.0% (787 clean, 0 dirty, 0 unwalked / 787) | G2_Tickets=100.0% | G3_HardStress=33.3% (1/3) | G4_HumanSignOff=0.0% (cap 76.3%)`
- **Bayesian Multi-Pass Ticket & Rescan Scope**: `0 visible open + ~0.0 unseen Pass-1 + ~0.0 multi-pass rework = ~0.0 expected tickets & ~0 room scans to zero-ticket clean sweep`
- **Estimated Time to 100% Clean**: **`1` one-hour shift(s)** remaining (`~55-60 min` each under `< 4 GiB` RAM)
- **Session Clock & Memory Budget**: `23m 35s` elapsed / `55m` target | RAM Used `~1440 MiB` (Available `2656 / 4096 MiB`, `< 4,096 MiB` discipline: `WITHIN_4GIB_CAP`)
- **True Build Seal Status**: `PARTIAL HEADLESS SEAL ONLY (NATIVE GUI SKIPPED — DO NOT REPORT FULL GREEN)`

## What Is Completed So Far

- **Crates Hardened & Test-Verified at HEAD**: `16` / `16`
- **Structurally Sound Rust Files**: `478` verified files (including `5` certified test/stateless/shored modules in `craft-rig/SHORED_ROOMS.json`)
- **Synchronized Twin-File Mirrors**: `10` / `10` pairs byte-aligned
- **Ticket & Patrol Accounting**: `261` closed `FLEET_BATON.json` tickets + `406` archived historical patrol receipts in `docs/patrol_checkpoints/` (reconciled & sealed; `0` active open tickets)

## Exact Remaining Backlog To Reach 100.0% Clean

- **Next Continuous Machine Assignment**: `Run full native compile & test seal (workspace seal Merkle dfecde4b0bbd differs from last verified compile seal cc0bb963bd14)`
- **Discipline / UI Violations**: `0` | **Unread 400L Rooms**: `0` | **Dead-Code Candidates**: `0`
- **Out-of-Sync Twin Mirrors (Station 4 Carbon-Only)**: `0` pair(s)
- **Red-Tagged True Stateful Monoliths (Station 4 Carbon-Only)**: `0` file(s) remaining

## Recommended Next Stage & All 7 Stage Choices

- **★ Recommended Next**: `[Slot 4]` (STAGE 4B: CARBON CAUSAL-THREAD BUNDLE DEEP LOGIC FALSIFICATION (LAW 23/24)) SELECT MODEL IN GOOGLE AI STUDIO: Gemini Carbon — Falsify Causal-Thread Bundle `apps/vectracraft-native/src/app_io_and_outcomes.rs` + `apps/vectracraft-native/src/app_menus_and_strips.rs` (DIRECT_CALLER), `apps/vectracraft-native/src/inspector.rs` (DIRECT_CALLER), `apps/vectracraft-native/src/inspector_pro_spokes.rs` (DIRECT_CALLER) (8/316 Prod Modules Verified; 308 Pending)
- **Why**: SELECT MODEL IN GOOGLE AI STUDIO: Gemini Carbon. Primary target `apps/vectracraft-native/src/app_io_and_outcomes.rs` with attached peers [`apps/vectracraft-native/src/app_menus_and_strips.rs` (DIRECT_CALLER), `apps/vectracraft-native/src/inspector.rs` (DIRECT_CALLER), `apps/vectracraft-native/src/inspector_pro_spokes.rs` (DIRECT_CALLER)] (308 of 316 production modules still await Law-23/24 Four-Vector Falsification via `craft-rig next-deep-audit` -> `record-deep-audit`; routine source edits advance straight to the next Causal-Thread Bundle instead of looping on a 20-minute full-workspace compile seal).
- **Full Ledger**: `craft-rig/RECOMMENDATIONS.md` & `craft-rig/state/RECOMMENDATIONS.json`

- **`[Slot 1]`** (`STAGE 1: FULL COMPILE & CI SEAL REQUIRED`): Resume Time-Sliced Compile & Scoreboard Seal Receipt (workspace seal Merkle dfecde4b0bbd differs from last verified compile seal cc0bb963bd14)
- **`[Slot 2]`** (`STAGE 2: ON-DEMAND CLIPBOARD WALK (MODEL-AGNOSTIC TICKET SCOUT)`): Full Pass Already Completed (787/783 400L rooms walked) — Manual Re-Audit Only (Do NOT Auto-Loop When Green)
- **`[Slot 3]`** (`STAGE 3: SHOPKEEPER UPKEEP (ROTATING MULTI-SPOKE 1-HOUR SHIFT)`): Continuous 1-Hour Shopkeeper Shift (0 stateful monolith peels pending | Easy<=0 | Tidy<=0)
- **`[Slot 4]` ★ RECOMMENDED** (`STAGE 4: DEEP SINGLE-CRATE HARDENING`): Single-File Deep Logic Falsification & Hardening on `apps/vectracraft-native/src/app_io_and_outcomes.rs` (16/16 crates, Law-23 Four-Vector Proof)
- **`[Slot 5]`** (`STAGE 5: FULL WORKSPACE VERIFICATION & SCOREBOARD SEAL`): Run Full Native Rust + egui 0.36 Compile, Test & Scoreboard Seal
- **`[Slot 6]`** (`STAGE 6: NEW R&D FEATURE OR DISCIPLINE RULE`): Bookmark Schedule & Complete One New R&D Feature End-to-End + Chain Next Bite
- **`[Slot 7]`** (`STAGE 7: END-OF-SHIFT FRICTION & BUG-PATTERN REPORT (READ-ONLY STAGE-1 R&D)`): Cluster 12 Logged Friction Receipt(s) (11 Pattern(s), 2856s Drag) Into `craft-rig/RIG_REFINEMENT_REPORT.md` (Zero Source Edits)

## Per-Run CraftRig Recommendations

### `next-bite & help` — 7-Slot Dispatcher & Five-Gate Readiness

- **Seal Updated Workspace Merkle First ([Slot 1])**: Compile seal is pending (workspace seal Merkle dfecde4b0bbd differs from last verified compile seal cc0bb963bd14); run time-sliced verification until exit code 0 prints `CRAFT_RIG_CONVERGED_GREEN` and refresh `SESSION_REPORT.md`. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- verify-green`)
- **Advance Five-Gate Readiness (G3 Hard-Stress 1/3)**: Live gates: G0_Struct=85.8% (0 >46KB cliffs) | G1_Rooms=100.0% (787 clean, 0 dirty, 0 unwalked / 787) | G2_Tickets=100.0% | G3_HardStress=33.3% (1/3) | G4_HumanSignOff=0.0% (cap 76.3%). Run remaining hard-stress test targets under `CARGO_BUILD_JOBS=1` with Zero-DWARF profiles to raise `G3_HardStress`. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- next-bite`)
- **Keep Automated Pass-1 Scan Idle & Reserve G4 For Human Sign-Off**: Active open tickets=0 | unread rooms=0 | archived receipts=406 sealed. Avoid cosmetic re-walks and reserve sensory/human sign-off gates for human review. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- help`)

### `continuity` — Law-22 Zero-Amnesia Continuity Baton

- **Follow Active Phase `FINAL_COMPILE_AND_CLIPPY_SEAL` (1 Full Scan(s) Recorded)**: Current leg: Seal Leg (deferred_gui=["apps/vectracraft-native/Cargo.toml"]) | Next assignment: Run `fmt-workspace --check` + `verify-green` until exit 0. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- continuity`)
- **Cap Each Frontier Leg at ~16..22 Minutes Pre-Compaction**: Finish one bounded Causal-Thread Bundle (<= 4 files) or one <= 560 KiB scan leg and write `CONTINUITY_BATON.json` before ~25m context compaction. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- leg-checkpoint --summary '<completed_and_next>'`)
- **Shield Disk-Backed `/var/tmp` Toolchain & Skip Browser Automation**: Keep `RUSTUP_HOME=/var/tmp/rustup` and `cargo/git/db` intact for multi-lockfile `git+` builds, and obey `PURE_NATIVE_RUST_EGUI_NO_BROWSER_VERIFICATION` on static scoreboard HTML. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`)

### `next-deep-audit` — Law-23 Risk Queue & Law-24 Causal-Thread Bundles

- **Audit Primary Causal Bundle `apps/vectracraft-native/src/app_io_and_outcomes.rs` (risk_score=1130)**: 969 lines (40597 B; `&mut self`=38, `.clamp/cast/sat`=0, `match =>`=73) with peers: `apps/vectracraft-native/src/app_menus_and_strips.rs` (DIRECT_CALLER), `apps/vectracraft-native/src/inspector.rs` (DIRECT_CALLER), `apps/vectracraft-native/src/inspector_pro_spokes.rs` (DIRECT_CALLER). Verify symmetry, tail draining, numeric bounds, and add a boundary `#[test]`. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- next-deep-audit`)
- **Queue Next Leg Targets (8/316 Prod Modules Verified, 308 Pending)**: Next in risk order: `vectracraft-mono/src/plugin_host.rs` (907L, risk=1010) -> `vectracraft-mono/src/app_session.rs` (1191L, risk=951) -> `crates/vx-stage-player/src/sync_and_ltc.rs` (1189L, risk=950). Preserve doc comments under the 1,200L + 120L executable-code repair cushion. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- record-deep-audit --file apps/vectracraft-native/src/app_io_and_outcomes.rs --symmetry '<checked>' --tail-drain '<checked>' --bounds '<checked>' --proof <test_fn>`)
- **Track Cross-Crate Signature Twins (41 Total, 33 Undeclared)**: Sync attached signature twins in lockstep during every bug fix, and declare intentional mirrors in `craft-rig.json` or deduplicate shared helpers to prevent silent drift. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- next-deep-audit`)

### `onboard & RND_REPO_SNAPSHOT` — Law-20 Workspace Diet & 46 KiB Cliff Watch

- **Peel Near-Cliff Modules (24 Files in 42..46 KiB Band)**: 24 module(s) sit in the 42..46 KiB band; peel 200..400-line leaf spokes before adding features to: `vectracraft-mono/src/app_session/jobs_and_refinements.rs` (45639 B, 441 B headroom), `crates/vx-codec/src/sampler_bridge_clean_room.rs` (45102 B, 978 B headroom), `vectracraft-mono/src/session_ledger.rs` (45101 B, 979 B headroom), `crates/vx-reperform/src/equal_depth_canvas.rs` (44825 B, 1255 B headroom). (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- onboard`)
- **Route New Logic Into <= 24 KiB Leaf Modules (10 Twin Pair(s) Watched)**: Keep paired modules and high-byte hubs below 46,080 B by landing new algorithms or test suites in dedicated <= 24 KiB submodules. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- pre-ingest`)
- **Refresh `.aiexclude` & `RND_REPO_SNAPSHOT.json` After Asset Changes**: .aiexclude shields 26 non-code blob(s) (17.76 MiB) from prompt bloat while keeping `rustc` disk access untouched; Zero-DWARF missing on 0 manifest(s). (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- onboard --apply`)

### `friction-report` — RIG_REFINEMENT_REPORT (12 Receipts, 2856s Drag)

- **Eliminate #1 Drag Cluster `WRAPPER_ANCHOR_OR_READ_STALL` (677s across 1 receipt(s))**: Primary hotspot: `vectracraft-mono/src/app_session/jobs_and_refinements.rs` (total logged drag=2856s across 11 cluster(s)). Apply `BOUNDED_LINE_WINDOW_READ` or extract a leaf spoke to drop high-byte anchor misses. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- friction-report`)
- **Route Formatting Through `craft-rig fmt-workspace`**: Avoid edition mismatch and missing `cargo-fmt` friction by using `fmt-workspace`, which resolves workspace Rust edition and formatter binaries automatically. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- fmt-workspace`)
- **Use Law-21 Auto-Healing For Torn Registry & Linker Spikes**: Invoke `session-start` before builds so torn `.cargo-ok` registry extracts are healed and single-job Zero-DWARF caps prevent low-RAM linker aborts. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start`)

### `shopkeeper-plan, audit-tidy, compact-patrol & audit-ignition` — Structural Upkeep & Boot-Card Governance

- **Hold Line-Count Churn (0 Files > 1,200L | 0 Dead Candidate(s))**: Shopkeeper shift: 0 stateful monolith peels pending | Easy<=0 | Tidy<=0. Run `ratchet-budget --file <PATH>` and `reseal-hashes` immediately after any cohesive leaf-spoke extraction. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- shopkeeper-plan`)
- **Keep Patrol Receipts Folded (406 Sealed Receipts)**: Run `compact-patrol` after closing batches of deep-audit or baton tickets to fold loose checkpoints into `COMPACTED_PATROL_LEDGER.json`. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- compact-patrol`)
- **Enforce Law-18 Ignition Cards (CLEAN (cards=3, total=7298 B, each <= 4096 B, lighter_models=OUTER_RIM_QUARANTINED))**: Keep root boot cards `<= 4,096 B` (`GEMINI.md <= 12` lines) so model context remains reserved for production Rust code. (`cargo run --quiet --manifest-path craft-rig/Cargo.toml -- audit-ignition --enforce`)

