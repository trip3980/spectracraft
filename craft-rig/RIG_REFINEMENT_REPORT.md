# CraftRig Stage-1 Read-Only Friction & Self-Refinement Report

- **Project**: `vectracraft-vx` | **Generated Epoch**: `1798852455` | **Read-Only `.rs` Merkle Lock**: `0a393f93e6934b8ab0a8028e`
- **Logged Shift Friction Receipts**: `12` across `11` distinct bug/interaction cluster(s) | **Total Engineering Drag**: `2856s` (`~47m 36s`)
- **Workspace Viewer Byte-Cliff Geometry**: `0` file(s) `> 46080 B` (`RED` viewer truncation cliff) | `111` file(s) `32001..=46080 B` (`YELLOW` near-cliff hazard)

## Layer 1 — Plain-English Executive Laundry List (What Happened & Why)

### 1. `WRAPPER_ANCHOR_OR_READ_STALL` — Drag `677s` (1 occurrence(s), 0 container reset(s), max strike depth 1)

The outer editor spent turns attempting search-and-replace or file reads without advancing compiled Rust tokens on disk, typically caused by stale anchor lines or partial window reads on a dense file. Affected ticket(s): `UNASSIGNED_SHIFT_WORK`. Target file(s): `vectracraft-mono/src/app_session/jobs_and_refinements.rs`. Candidate Stage-2 mechanical defense: `BOUNDED_LINE_WINDOW_READ`.

### 2. `WRAPPER_ANCHOR_OR_READ_STALL` — Drag `630s` (1 occurrence(s), 0 container reset(s), max strike depth 1)

The outer editor spent turns attempting search-and-replace or file reads without advancing compiled Rust tokens on disk, typically caused by stale anchor lines or partial window reads on a dense file. Affected ticket(s): `UNASSIGNED_SHIFT_WORK`. Target file(s): `vectracraft-mono/src/app_session/jobs_and_refinements.rs`. Candidate Stage-2 mechanical defense: `BOUNDED_LINE_WINDOW_READ`.

### 3. `WRAPPER_ANCHOR_OR_READ_STALL` — Drag `504s` (1 occurrence(s), 0 container reset(s), max strike depth 1)

The outer editor spent turns attempting search-and-replace or file reads without advancing compiled Rust tokens on disk, typically caused by stale anchor lines or partial window reads on a dense file. Affected ticket(s): `UNASSIGNED_SHIFT_WORK`. Target file(s): `vectracraft-mono/src/app_session/jobs_and_refinements.rs`. Candidate Stage-2 mechanical defense: `BOUNDED_LINE_WINDOW_READ`.

### 4. `WRAPPER_ANCHOR_OR_READ_STALL` — Drag `303s` (1 occurrence(s), 0 container reset(s), max strike depth 1)

The outer editor spent turns attempting search-and-replace or file reads without advancing compiled Rust tokens on disk, typically caused by stale anchor lines or partial window reads on a dense file. Affected ticket(s): `UNASSIGNED_SHIFT_WORK`. Target file(s): `vectracraft-mono/src/app_session/jobs_and_refinements.rs`. Candidate Stage-2 mechanical defense: `BOUNDED_LINE_WINDOW_READ`.

### 5. `WRAPPER_ANCHOR_OR_READ_STALL` — Drag `299s` (1 occurrence(s), 0 container reset(s), max strike depth 1)

The outer editor spent turns attempting search-and-replace or file reads without advancing compiled Rust tokens on disk, typically caused by stale anchor lines or partial window reads on a dense file. Affected ticket(s): `UNASSIGNED_SHIFT_WORK`. Target file(s): `vectracraft-mono/src/app_session/jobs_and_refinements.rs`. Candidate Stage-2 mechanical defense: `BOUNDED_LINE_WINDOW_READ`.

### 6. `SEMANTIC_STASIS` — Drag `122s` (1 occurrence(s), 0 container reset(s), max strike depth 1)

Raw file bytes changed (comments or whitespace tweaks) while compiled Rust code tokens stayed identical across consecutive failed checks, signaling a stalled edit loop. Affected ticket(s): `UNASSIGNED_SHIFT_WORK`. Target file(s): `/var/tmp/rustup/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/winnow-1.0.5/src/lib.rs`. Candidate Stage-2 mechanical defense: `PER_TICKET_CIRCUIT_BREAKER_WATCH`.

### 7. `SEMANTIC_STASIS` — Drag `68s` (2 occurrence(s), 0 container reset(s), max strike depth 1)

Raw file bytes changed (comments or whitespace tweaks) while compiled Rust code tokens stayed identical across consecutive failed checks, signaling a stalled edit loop. Affected ticket(s): `UNASSIGNED_SHIFT_WORK`. Target file(s): `vectracraft-mono/src/app_session/jobs_and_refinements.rs`. Candidate Stage-2 mechanical defense: `TIER1_ATOMIC_LEAF_PEEL`.

### 8. `SEMANTIC_STASIS` — Drag `64s` (1 occurrence(s), 0 container reset(s), max strike depth 1)

Raw file bytes changed (comments or whitespace tweaks) while compiled Rust code tokens stayed identical across consecutive failed checks, signaling a stalled edit loop. Affected ticket(s): `UNASSIGNED_SHIFT_WORK`. Target file(s): `/app/applet/crates/vx-instruments/src/studio_catalog/rig_and_room.rs`. Candidate Stage-2 mechanical defense: `TIER1_ATOMIC_LEAF_PEEL`.

### 9. `SEMANTIC_STASIS` — Drag `64s` (1 occurrence(s), 0 container reset(s), max strike depth 1)

Raw file bytes changed (comments or whitespace tweaks) while compiled Rust code tokens stayed identical across consecutive failed checks, signaling a stalled edit loop. Affected ticket(s): `UNASSIGNED_SHIFT_WORK`. Target file(s): `vectracraft-mono/src/app_session/jobs_and_refinements.rs`. Candidate Stage-2 mechanical defense: `TIER1_ATOMIC_LEAF_PEEL`.

### 10. `SEMANTIC_STASIS` — Drag `63s` (1 occurrence(s), 0 container reset(s), max strike depth 1)

Raw file bytes changed (comments or whitespace tweaks) while compiled Rust code tokens stayed identical across consecutive failed checks, signaling a stalled edit loop. Affected ticket(s): `UNASSIGNED_SHIFT_WORK`. Target file(s): `vectracraft-mono/src/app_session/jobs_and_refinements.rs`. Candidate Stage-2 mechanical defense: `TIER1_ATOMIC_LEAF_PEEL`.

### 11. `VIEWER_BYTE_CLIFF_SUSPECT` — Drag `62s` (1 occurrence(s), 0 container reset(s), max strike depth 1)

Target module size reached 45639 bytes (`YELLOW_HAZARD_32KB_TO_46080B`), straddling or exceeding the 46,080-byte file-viewer ceiling where unpaged file reads chop off bottom-of-file helpers, `#[path]` attributes, and unit tests. Affected ticket(s): `UNASSIGNED_SHIFT_WORK`. Target file(s): `vectracraft-mono/src/app_session/jobs_and_refinements.rs`. Candidate Stage-2 mechanical defense: `TIER1_ATOMIC_LEAF_PEEL`.

### Repeat-Offender Single-Ticket Hotspots (Rock-Pile Coupling Candidates)

- **Ticket `UNASSIGNED_SHIFT_WORK`**: `12` friction receipt(s), peak non-progress strike depth `1` (candidate for Stage-2 per-ticket retry circuit breaker or pre-flight Tier-1 leaf peel).

### Proactive File-Geometry Byte-Cliff Watchlist (Top Candidates for Tier-1 Leaf Peels)

- **`vectracraft-mono/src/app_session/jobs_and_refinements.rs`** (`YELLOW_HAZARD_32KB_TO_46080B`): `45639 B` across `1138 lines` (`use` fan-out `1`).
- **`crates/vx-codec/src/sampler_bridge_clean_room.rs`** (`YELLOW_HAZARD_32KB_TO_46080B`): `45102 B` across `1175 lines` (`use` fan-out `3`).
- **`vectracraft-mono/src/session_ledger.rs`** (`YELLOW_HAZARD_32KB_TO_46080B`): `45101 B` across `1130 lines` (`use` fan-out `5`).
- **`crates/vx-reperform/src/equal_depth_canvas.rs`** (`YELLOW_HAZARD_32KB_TO_46080B`): `44825 B` across `1148 lines` (`use` fan-out `4`).
- **`research/vectracraft-causal-lab/src/equal_depth_canvas.rs`** (`YELLOW_HAZARD_32KB_TO_46080B`): `44825 B` across `1148 lines` (`use` fan-out `4`).

## Layer 2 — Structured Technical Evidence & Stage-2 Chat R&D Handoff

| Rank | Coarse FNV-1a | Strict Sample FNV-1a | Kind | Drag (s) | Count | Resets | Max Strikes | Defense Class |
| ---: | :--- | :--- | :--- | ---: | ---: | ---: | ---: | :--- |
| 1 | `8027193655ffd26d` | `c562580170b69feb` | `WRAPPER_ANCHOR_OR_READ_STALL` | 677 | 1 | 0 | 1 | `BOUNDED_LINE_WINDOW_READ` |
| 2 | `df26f9b87f076188` | `8ed0b15dac4bc31c` | `WRAPPER_ANCHOR_OR_READ_STALL` | 630 | 1 | 0 | 1 | `BOUNDED_LINE_WINDOW_READ` |
| 3 | `e817f5cf663d3697` | `c356a19f6340ce91` | `WRAPPER_ANCHOR_OR_READ_STALL` | 504 | 1 | 0 | 1 | `BOUNDED_LINE_WINDOW_READ` |
| 4 | `5ade4863614ddef4` | `8441e525e72d7e90` | `WRAPPER_ANCHOR_OR_READ_STALL` | 303 | 1 | 0 | 1 | `BOUNDED_LINE_WINDOW_READ` |
| 5 | `856f63b567fd2b59` | `e348c99329f85a2f` | `WRAPPER_ANCHOR_OR_READ_STALL` | 299 | 1 | 0 | 1 | `BOUNDED_LINE_WINDOW_READ` |
| 6 | `663791b1e3706cec` | `663791b1e3706cec` | `SEMANTIC_STASIS` | 122 | 1 | 0 | 1 | `PER_TICKET_CIRCUIT_BREAKER_WATCH` |
| 7 | `7bcb1e63f786c517` | `7bcb1e63f786c517` | `SEMANTIC_STASIS` | 68 | 2 | 0 | 1 | `TIER1_ATOMIC_LEAF_PEEL` |
| 8 | `3f87adb42455a0d8` | `3f87adb42455a0d8` | `SEMANTIC_STASIS` | 64 | 1 | 0 | 1 | `TIER1_ATOMIC_LEAF_PEEL` |
| 9 | `b4580292b3f53d69` | `b4580292b3f53d69` | `SEMANTIC_STASIS` | 64 | 1 | 0 | 1 | `TIER1_ATOMIC_LEAF_PEEL` |
| 10 | `b082aa216aba0a21` | `b082aa216aba0a21` | `SEMANTIC_STASIS` | 63 | 1 | 0 | 1 | `TIER1_ATOMIC_LEAF_PEEL` |
| 11 | `455786c70b1926fb` | `455786c70b1926fb` | `VIEWER_BYTE_CLIFF_SUSPECT` | 62 | 1 | 0 | 1 | `TIER1_ATOMIC_LEAF_PEEL` |

- **Cluster 1 Normalized Signature**: `WRAPPER_ANCHOR_OR_READ_STALL: 615s elapsed on `<TYPE>` with zero compiled-token delta` | **Sample Command**: `passive-inter-call-disk-observer` | **Sample Diagnostic**: `WRAPPER_ANCHOR_OR_READ_STALL: 615s elapsed on `UNASSIGNED_SHIFT_WORK` with zero compiled-token delta` | **Known Pattern**: `KP_03_WRAPPER_SEARCH_ANCHOR_STALL` | **Unlock Tuple**: `tok=f6109c5b758e9160::lock=9a593e681316::rig=v1.5.0`
- **Cluster 2 Normalized Signature**: `WRAPPER_ANCHOR_OR_READ_STALL: 568s elapsed on `<TYPE>` with zero compiled-token delta` | **Sample Command**: `passive-inter-call-disk-observer` | **Sample Diagnostic**: `WRAPPER_ANCHOR_OR_READ_STALL: 568s elapsed on `UNASSIGNED_SHIFT_WORK` with zero compiled-token delta` | **Known Pattern**: `KP_03_WRAPPER_SEARCH_ANCHOR_STALL` | **Unlock Tuple**: `tok=235d0aee80ef4e8e::lock=9a593e681316::rig=v1.5.0`
- **Cluster 3 Normalized Signature**: `WRAPPER_ANCHOR_OR_READ_STALL: 442s elapsed on `<TYPE>` with zero compiled-token delta` | **Sample Command**: `passive-inter-call-disk-observer` | **Sample Diagnostic**: `WRAPPER_ANCHOR_OR_READ_STALL: 442s elapsed on `UNASSIGNED_SHIFT_WORK` with zero compiled-token delta` | **Known Pattern**: `KP_03_WRAPPER_SEARCH_ANCHOR_STALL` | **Unlock Tuple**: `tok=235d0aee80ef4e8e::lock=9a593e681316::rig=v1.5.0`
- **Cluster 4 Normalized Signature**: `WRAPPER_ANCHOR_OR_READ_STALL: 241s elapsed on `<TYPE>` with zero compiled-token delta` | **Sample Command**: `passive-inter-call-disk-observer` | **Sample Diagnostic**: `WRAPPER_ANCHOR_OR_READ_STALL: 241s elapsed on `UNASSIGNED_SHIFT_WORK` with zero compiled-token delta` | **Known Pattern**: `KP_03_WRAPPER_SEARCH_ANCHOR_STALL` | **Unlock Tuple**: `tok=235d0aee80ef4e8e::lock=9a593e681316::rig=v1.5.0`
- **Cluster 5 Normalized Signature**: `WRAPPER_ANCHOR_OR_READ_STALL: 237s elapsed on `<TYPE>` with zero compiled-token delta` | **Sample Command**: `passive-inter-call-disk-observer` | **Sample Diagnostic**: `WRAPPER_ANCHOR_OR_READ_STALL: 237s elapsed on `UNASSIGNED_SHIFT_WORK` with zero compiled-token delta` | **Known Pattern**: `KP_03_WRAPPER_SEARCH_ANCHOR_STALL` | **Unlock Tuple**: `tok=b953e8cc26deab43::lock=9a593e681316::rig=v1.5.0`
- **Cluster 6 Normalized Signature**: `error: couldn't read `/var/tmp/rustup/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/winnow-1.0.5/src/../examples/css/parser.rs`: No such file or directory (os error 2)` | **Sample Command**: `cargo test --locked --manifest-path apps/vectracraft-native/Cargo.toml --no-default-features --no-run` | **Sample Diagnostic**: `error: couldn't read `/var/tmp/rustup/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/winnow-1.0.5/src/../examples/css/parser.rs`: No such file or directory (os error 2)` | **Known Pattern**: `UNCATALOGED` | **Unlock Tuple**: `tok=b5bb3573f7900863::lock=9a593e681316::rig=v1.5.0`
- **Cluster 7 Normalized Signature**: `cargo-fmt (Cargo.toml check=true) exited status=exit status: <N>` | **Sample Command**: `cargo fmt --manifest-path Cargo.toml --all -- --check` | **Sample Diagnostic**: `cargo-fmt (Cargo.toml, check=true) exited status=exit status: 1` | **Known Pattern**: `UNCATALOGED` | **Unlock Tuple**: `tok=6d8cdd56ac7889e3::lock=9a593e681316::rig=v1.5.0`
- **Cluster 8 Normalized Signature**: `error: let chains are only allowed in Rust <N> or later` | **Sample Command**: `cargo fmt --manifest-path Cargo.toml --all` | **Sample Diagnostic**: `error: let chains are only allowed in Rust 2024 or later` | **Known Pattern**: `UNCATALOGED` | **Unlock Tuple**: `tok=914c7f6902b4754f::lock=aa0cbc721790::rig=v1.5.0`
- **Cluster 9 Normalized Signature**: `rustfmt (Cargo.toml) exited status=exit status: <N>` | **Sample Command**: `cargo fmt --manifest-path Cargo.toml --all -- --check` | **Sample Diagnostic**: `rustfmt (Cargo.toml) exited status=exit status: 1` | **Known Pattern**: `UNCATALOGED` | **Unlock Tuple**: `tok=b953e8cc26deab43::lock=9a593e681316::rig=v1.5.0`
- **Cluster 10 Normalized Signature**: `error: linking with `<LOCAL>` failed: exit status: <N>` | **Sample Command**: `cargo test --locked --manifest-path apps/vectracraft-native/Cargo.toml --no-default-features --no-run` | **Sample Diagnostic**: `error: linking with `cc` failed: exit status: 1` | **Known Pattern**: `UNCATALOGED` | **Unlock Tuple**: `tok=b5bb3573f7900863::lock=9a593e681316::rig=v1.5.0`
- **Cluster 11 Normalized Signature**: `error: 'cargo-fmt' is not installed for the toolchain 'stable-x86_64-unknown-linux-gnu'.` | **Sample Command**: `cargo fmt --manifest-path craft-rig/Cargo.toml --all -- --check` | **Sample Diagnostic**: `error: 'cargo-fmt' is not installed for the toolchain 'stable-x86_64-unknown-linux-gnu'.` | **Known Pattern**: `KP_02_VIEWER_46KB_BYTE_CLIFF` | **Unlock Tuple**: `tok=6d8cdd56ac7889e3::lock=9a593e681316::rig=v1.5.0`

### Copy-Paste Stage-2 Chat R&D Prompt

```text
Stage-1 CraftRig Friction Report Summary (rs_merkle=0a393f93e6934b8a, receipts=12, clusters=11, total_drag=2856s, red_cliff_files=0, yellow_cliff_files=111):
  1. kind=WRAPPER_ANCHOR_OR_READ_STALL drag=677s count=1 resets=0 strikes=1 fp_coarse=8027193655ffd26d files=["vectracraft-mono/src/app_session/jobs_and_refinements.rs"] tickets=["UNASSIGNED_SHIFT_WORK"] defense=BOUNDED_LINE_WINDOW_READ
  2. kind=WRAPPER_ANCHOR_OR_READ_STALL drag=630s count=1 resets=0 strikes=1 fp_coarse=df26f9b87f076188 files=["vectracraft-mono/src/app_session/jobs_and_refinements.rs"] tickets=["UNASSIGNED_SHIFT_WORK"] defense=BOUNDED_LINE_WINDOW_READ
  3. kind=WRAPPER_ANCHOR_OR_READ_STALL drag=504s count=1 resets=0 strikes=1 fp_coarse=e817f5cf663d3697 files=["vectracraft-mono/src/app_session/jobs_and_refinements.rs"] tickets=["UNASSIGNED_SHIFT_WORK"] defense=BOUNDED_LINE_WINDOW_READ
  4. kind=WRAPPER_ANCHOR_OR_READ_STALL drag=303s count=1 resets=0 strikes=1 fp_coarse=5ade4863614ddef4 files=["vectracraft-mono/src/app_session/jobs_and_refinements.rs"] tickets=["UNASSIGNED_SHIFT_WORK"] defense=BOUNDED_LINE_WINDOW_READ
  5. kind=WRAPPER_ANCHOR_OR_READ_STALL drag=299s count=1 resets=0 strikes=1 fp_coarse=856f63b567fd2b59 files=["vectracraft-mono/src/app_session/jobs_and_refinements.rs"] tickets=["UNASSIGNED_SHIFT_WORK"] defense=BOUNDED_LINE_WINDOW_READ
  6. kind=SEMANTIC_STASIS drag=122s count=1 resets=0 strikes=1 fp_coarse=663791b1e3706cec files=["/var/tmp/rustup/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/winnow-1.0.5/src/lib.rs"] tickets=["UNASSIGNED_SHIFT_WORK"] defense=PER_TICKET_CIRCUIT_BREAKER_WATCH
Let us do Stage-2 R&D on the top friction clusters above before writing mechanical CraftRig guards.
```
