// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.2.0` Staged Anti-Panic R&D Intake Cartridge & Phased `D4` Bloat-Reduction Sweeper.
//!
//! Solves AI model panic when integrating rewritten R&D symbols and prevents leftover R&D bloat:
//! 1. **Staged Bite-by-Bite R&D Intake (`craft-rig/intake_cartridges/<id>/MANIFEST.json`)**:
//!    Breaks an R&D source drop into ordered `<= max_cartridge_bytes` single-symbol or single-cluster
//!    bites (`bite_00.rs`, `bite_01.rs`, ...). Automatically compares each symbol name against the
//!    target destination file to tag `SupersedesSymbol` (intentional rewrite of an existing symbol)
//!    versus `NewSymbol`.
//! 2. **One-Bite-at-a-Time Anti-Panic Prompting (`build_next_pending_bite_prompt`)**:
//!    Feeds the coding model *only* the single next `Pending` bite—hiding all previously `Absorbed`
//!    bites and all untouched future bites—and prepends an explicit replacement authorization on
//!    `SupersedesSymbol` bites so the model overwrites the older definition cleanly without freezing.
//! 3. **Midstream Exhaustion Seal (`ExhaustedVerifiedForSweep`) + Phased `D4` Sweep**:
//!    Marks each verified bite `Absorbed` with the destination `executable_code_sha256` and seals
//!    the cartridge `ExhaustedVerifiedForSweep` when `0` pending bites remain (`0` midstream file
//!    deletions). Later, during the Dead-Code & Bloat-Reduction Pass, `sweep_exhausted_cartridges_on_tidy_pass`
//!    verifies every absorbed symbol is live in the permanent tree with zero staging back-references,
//!    deletes the spent staging directory, and logs a tombstone in `RETIRED_CARTRIDGES_LEDGER.json`.

use crate::code_token_lock::executable_code_sha256;
use crate::config_and_json::extract_json_string;
use crate::lexer_and_tidy::scan_rust_source_balanced;
use crate::pre_ingest_cartridge::{json_escape_clean, slugify_token};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const INTAKE_CARTRIDGES_DIR_REL: &str = "craft-rig/intake_cartridges";
pub const RETIRED_CARTRIDGES_LEDGER_REL: &str = "craft-rig/RETIRED_CARTRIDGES_LEDGER.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntakeBiteDisposition {
    /// R&D bite intentionally rewrites and replaces an existing same-name symbol in destination.
    SupersedesSymbol,
    /// R&D bite introduces a brand-new symbol not previously declared in destination.
    NewSymbol,
}

impl IntakeBiteDisposition {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SupersedesSymbol => "SUPERSEDES_SYMBOL",
            Self::NewSymbol => "NEW_SYMBOL",
        }
    }

    pub fn from_tag(raw: &str) -> Self {
        if raw.trim().eq_ignore_ascii_case("SUPERSEDES_SYMBOL") {
            Self::SupersedesSymbol
        } else {
            Self::NewSymbol
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntakeBiteState {
    Pending,
    Absorbed { verified_dest_exec_sha256: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntakeLifecycleState {
    ActiveStaged,
    ExhaustedVerifiedForSweep,
}

impl IntakeLifecycleState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ActiveStaged => "ACTIVE_STAGED",
            Self::ExhaustedVerifiedForSweep => "EXHAUSTED_VERIFIED_FOR_SWEEP",
        }
    }

    pub fn from_tag(raw: &str) -> Self {
        if raw
            .trim()
            .eq_ignore_ascii_case("EXHAUSTED_VERIFIED_FOR_SWEEP")
        {
            Self::ExhaustedVerifiedForSweep
        } else {
            Self::ActiveStaged
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntakeCartridgeBite {
    pub bite_id: String,
    pub payload_file: String,
    pub target_dest_file: String,
    pub primary_symbol: String,
    pub disposition: IntakeBiteDisposition,
    pub prior_dest_exec_sha256: String,
    pub state: IntakeBiteState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntakeCartridgeManifest {
    pub cartridge_id: String,
    pub lifecycle_state: IntakeLifecycleState,
    pub bites: Vec<IntakeCartridgeBite>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetiredCartridgeReceipt {
    pub cartridge_id: String,
    pub absorbed_bites_count: usize,
    pub destination_files: Vec<String>,
    pub final_dest_sha256_summary: String,
}

fn extract_top_level_symbol_name(chunk: &str) -> Option<String> {
    for line in chunk.lines() {
        let t = line.trim();
        if t.starts_with("//") {
            continue;
        }
        for kw in [
            "pub const fn ",
            "pub fn ",
            "fn ",
            "pub struct ",
            "struct ",
            "pub enum ",
            "enum ",
            "pub trait ",
            "trait ",
            "pub const ",
            "const ",
        ] {
            if let Some(rest) = t.strip_prefix(kw) {
                let ident: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !ident.is_empty() {
                    return Some(ident);
                }
            }
        }
    }
    None
}

/// Splits an arbitrary R&D Rust source string into brace-balanced top-level item chunks (`<= max_bytes`).
pub fn split_rnd_rust_into_symbol_bites(
    rnd_source: &str,
    max_bytes: usize,
) -> Vec<(String, String)> {
    let cap = max_bytes.max(2_048);
    let mut raw_items: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut brace_depth = 0_i32;

    for line in rnd_source.split_inclusive('\n') {
        let trimmed = line.trim();
        let starts_new_item = brace_depth == 0
            && !current.trim().is_empty()
            && (trimmed.starts_with("///")
                || trimmed.starts_with("#[")
                || trimmed.starts_with("pub fn ")
                || trimmed.starts_with("pub const fn ")
                || trimmed.starts_with("fn ")
                || trimmed.starts_with("pub struct ")
                || trimmed.starts_with("pub enum ")
                || trimmed.starts_with("pub trait ")
                || trimmed.starts_with("pub const "));

        if starts_new_item
            && current.lines().any(|l| {
                !l.trim().starts_with("//") && !l.trim().starts_with("#[") && !l.trim().is_empty()
            })
        {
            raw_items.push(std::mem::take(&mut current));
        }

        current.push_str(line);
        if !trimmed.starts_with("//") {
            for b in trimmed.bytes() {
                if b == b'{' {
                    brace_depth += 1;
                } else if b == b'}' {
                    brace_depth = (brace_depth - 1).max(0);
                }
            }
        }
    }
    if !current.trim().is_empty() {
        raw_items.push(current);
    }

    let mut out = Vec::new();
    for (idx, chunk) in raw_items.into_iter().enumerate() {
        let sym = extract_top_level_symbol_name(&chunk)
            .unwrap_or_else(|| format!("rnd_cluster_{idx:02}"));
        let bounded = if chunk.len() > cap {
            chunk[..cap].to_string()
        } else {
            chunk
        };
        out.push((sym, bounded));
    }
    out
}

pub fn save_intake_cartridge_manifest(
    cartridge_dir: &Path,
    manifest: &IntakeCartridgeManifest,
) -> Result<(), String> {
    fs::create_dir_all(cartridge_dir).map_err(|e| e.to_string())?;
    let mut json = String::with_capacity(2048);
    json.push_str("{\n");
    json.push_str("  \"schema\": \"craft-rig.rnd-intake-cartridge.v1.2\",\n");
    json.push_str(&format!(
        "  \"cartridge_id\": \"{}\",\n  \"lifecycle_state\": \"{}\",\n  \"bites\": [\n",
        json_escape_clean(&manifest.cartridge_id),
        manifest.lifecycle_state.as_str()
    ));
    for (idx, bite) in manifest.bites.iter().enumerate() {
        let comma = if idx + 1 < manifest.bites.len() {
            ","
        } else {
            ""
        };
        let (state_tag, verified_sha) = match &bite.state {
            IntakeBiteState::Pending => ("PENDING", ""),
            IntakeBiteState::Absorbed {
                verified_dest_exec_sha256,
            } => ("ABSORBED", verified_dest_exec_sha256.as_str()),
        };
        json.push_str(&format!(
            "    {{\"bite_id\": \"{}\", \"payload_file\": \"{}\", \"target_dest_file\": \"{}\", \"primary_symbol\": \"{}\", \"disposition\": \"{}\", \"prior_dest_exec_sha256\": \"{}\", \"state\": \"{}\", \"verified_dest_exec_sha256\": \"{}\"}}{comma}\n",
            json_escape_clean(&bite.bite_id),
            json_escape_clean(&bite.payload_file),
            json_escape_clean(&bite.target_dest_file),
            json_escape_clean(&bite.primary_symbol),
            bite.disposition.as_str(),
            json_escape_clean(&bite.prior_dest_exec_sha256),
            state_tag,
            json_escape_clean(verified_sha),
        ));
    }
    json.push_str("  ]\n}\n");
    fs::write(cartridge_dir.join("MANIFEST.json"), json.as_bytes()).map_err(|e| e.to_string())
}

pub fn load_intake_cartridge_manifest(
    cartridge_dir: &Path,
) -> Result<IntakeCartridgeManifest, String> {
    let raw = fs::read_to_string(cartridge_dir.join("MANIFEST.json")).map_err(|e| {
        format!(
            "failed reading MANIFEST.json in {}: {e}",
            cartridge_dir.display()
        )
    })?;
    let cartridge_id =
        extract_json_string(&raw, "cartridge_id").unwrap_or_else(|| "intake".to_string());
    let lifecycle_state = extract_json_string(&raw, "lifecycle_state")
        .map(|s| IntakeLifecycleState::from_tag(&s))
        .unwrap_or(IntakeLifecycleState::ActiveStaged);

    let mut bites = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("{\"bite_id\":") {
            continue;
        }
        let bite_id = extract_json_string(trimmed, "bite_id").unwrap_or_default();
        let payload_file = extract_json_string(trimmed, "payload_file").unwrap_or_default();
        let target_dest_file = extract_json_string(trimmed, "target_dest_file").unwrap_or_default();
        let primary_symbol = extract_json_string(trimmed, "primary_symbol").unwrap_or_default();
        let disposition = extract_json_string(trimmed, "disposition")
            .map(|d| IntakeBiteDisposition::from_tag(&d))
            .unwrap_or(IntakeBiteDisposition::NewSymbol);
        let prior_dest_exec_sha256 =
            extract_json_string(trimmed, "prior_dest_exec_sha256").unwrap_or_default();
        let state_str = extract_json_string(trimmed, "state").unwrap_or_default();
        let verified_sha =
            extract_json_string(trimmed, "verified_dest_exec_sha256").unwrap_or_default();
        let state = if state_str.eq_ignore_ascii_case("ABSORBED") {
            IntakeBiteState::Absorbed {
                verified_dest_exec_sha256: verified_sha,
            }
        } else {
            IntakeBiteState::Pending
        };
        if !bite_id.is_empty() {
            bites.push(IntakeCartridgeBite {
                bite_id,
                payload_file,
                target_dest_file,
                primary_symbol,
                disposition,
                prior_dest_exec_sha256,
                state,
            });
        }
    }

    Ok(IntakeCartridgeManifest {
        cartridge_id,
        lifecycle_state,
        bites,
    })
}

/// Stages an incoming R&D `.rs` payload into `craft-rig/intake_cartridges/<cartridge_id>/` with
/// automatic duplicate/rewrite symbol detection against `target_dest_file`.
pub fn stage_rnd_source_into_intake_cartridge(
    repo_root: &Path,
    cartridge_name: &str,
    rnd_source: &str,
    target_dest_file: &str,
    max_cartridge_bytes: usize,
) -> Result<IntakeCartridgeManifest, String> {
    let cid = {
        let s = slugify_token(cartridge_name);
        if s.is_empty() {
            "rnd_intake".to_string()
        } else {
            s
        }
    };
    let cart_dir = repo_root.join(INTAKE_CARTRIDGES_DIR_REL).join(&cid);
    if cart_dir.exists() {
        let _ = fs::remove_dir_all(&cart_dir);
    }
    fs::create_dir_all(&cart_dir).map_err(|e| e.to_string())?;

    let dest_raw = fs::read_to_string(repo_root.join(target_dest_file)).unwrap_or_default();
    let dest_scanned = scan_rust_source_balanced(&dest_raw);
    let prior_exec_sha = if dest_raw.is_empty() {
        String::new()
    } else {
        executable_code_sha256(&dest_raw)
    };

    let raw_bites = split_rnd_rust_into_symbol_bites(rnd_source, max_cartridge_bytes);
    let mut bites = Vec::with_capacity(raw_bites.len());

    for (idx, (sym, code_slice)) in raw_bites.into_iter().enumerate() {
        let bite_id = format!("bite_{idx:02}");
        let payload_file = format!("bite_{idx:02}_{}.rs", slugify_token(&sym));
        fs::write(cart_dir.join(&payload_file), code_slice.as_bytes())
            .map_err(|e| e.to_string())?;

        let already_declared_in_dest = dest_scanned.declared_pub_symbols.contains(&sym)
            || dest_scanned.declared_internal_fns.contains(&sym)
            || dest_scanned.prod_identifiers.contains(&sym);
        let disposition = if already_declared_in_dest {
            IntakeBiteDisposition::SupersedesSymbol
        } else {
            IntakeBiteDisposition::NewSymbol
        };

        bites.push(IntakeCartridgeBite {
            bite_id,
            payload_file,
            target_dest_file: target_dest_file.to_string(),
            primary_symbol: sym,
            disposition,
            prior_dest_exec_sha256: prior_exec_sha.clone(),
            state: IntakeBiteState::Pending,
        });
    }

    let manifest = IntakeCartridgeManifest {
        cartridge_id: cid,
        lifecycle_state: IntakeLifecycleState::ActiveStaged,
        bites,
    };
    save_intake_cartridge_manifest(&cart_dir, &manifest)?;
    Ok(manifest)
}

/// Builds a calm, single-bite integration prompt exposing ONLY the next `Pending` bite (hiding all
/// `Absorbed` and future bites) with an explicit Anti-Panic Replacement Directive on rewrites.
pub fn build_next_pending_bite_prompt(
    repo_root: &Path,
    cartridge_id: &str,
) -> Result<Option<(IntakeCartridgeBite, String)>, String> {
    let cart_dir = repo_root.join(INTAKE_CARTRIDGES_DIR_REL).join(cartridge_id);
    let manifest = load_intake_cartridge_manifest(&cart_dir)?;
    if manifest.lifecycle_state == IntakeLifecycleState::ExhaustedVerifiedForSweep {
        return Ok(None);
    }
    let total = manifest.bites.len();
    let absorbed_cnt = manifest
        .bites
        .iter()
        .filter(|b| matches!(b.state, IntakeBiteState::Absorbed { .. }))
        .count();
    let Some((idx, next_bite)) = manifest
        .bites
        .iter()
        .enumerate()
        .find(|(_, b)| b.state == IntakeBiteState::Pending)
    else {
        return Ok(None);
    };

    let payload = fs::read_to_string(cart_dir.join(&next_bite.payload_file))
        .map_err(|e| format!("missing bite payload `{}`: {e}", next_bite.payload_file))?;

    let mut prompt = String::with_capacity(payload.len() + 1024);
    prompt.push_str(&format!(
        "[STAGED R&D INTAKE CARTRIDGE `{}` — BITE {} OF {} ({absorbed_cnt} PRIOR BITES ALREADY ABSORBED & HIDDEN)]\n",
        manifest.cartridge_id,
        idx + 1,
        total
    ));
    prompt.push_str(&format!(
        "Target Destination Module: `{}`\nPrimary Symbol: `{}`\nDisposition: `{}`\n\n",
        next_bite.target_dest_file,
        next_bite.primary_symbol,
        next_bite.disposition.as_str()
    ));
    match next_bite.disposition {
        IntakeBiteDisposition::SupersedesSymbol => {
            prompt.push_str(&format!(
                "ANTI-PANIC REWRITE DIRECTIVE: Symbol `{}` in this staged R&D bite INTENTIONALLY SUPERSEDES the older `{}` definition inside `{}`. Replace the older `{}` definition cleanly with this upgraded implementation—do NOT keep duplicate copies, do NOT rename, and do NOT halt when seeing matching symbol names.\n\n",
                next_bite.primary_symbol,
                next_bite.primary_symbol,
                next_bite.target_dest_file,
                next_bite.primary_symbol
            ));
        }
        IntakeBiteDisposition::NewSymbol => {
            prompt.push_str(&format!(
                "SINGLE-BITE ADDITION DIRECTIVE: Integrate ONLY symbol `{}` below into `{}` while keeping production byte weight under the Attention-Page budget. Ignore any remaining unscheduled R&D items.\n\n",
                next_bite.primary_symbol, next_bite.target_dest_file
            ));
        }
    }
    prompt.push_str("=== STAGED R&D BITE PAYLOAD ===\n```rust\n");
    prompt.push_str(&payload);
    if !payload.ends_with('\n') {
        prompt.push('\n');
    }
    prompt.push_str("```\n");
    Ok(Some((next_bite.clone(), prompt)))
}

/// Verifies `bite_id`'s `primary_symbol` is now present in `target_dest_file`, marks that single
/// bite `Absorbed`, and seals the cartridge `ExhaustedVerifiedForSweep` once all bites complete
/// (performing `0` midstream deletions).
pub fn mark_bite_absorbed_and_seal_when_exhausted(
    repo_root: &Path,
    cartridge_id: &str,
    bite_id: &str,
) -> Result<IntakeCartridgeManifest, String> {
    let cart_dir = repo_root.join(INTAKE_CARTRIDGES_DIR_REL).join(cartridge_id);
    let mut manifest = load_intake_cartridge_manifest(&cart_dir)?;
    let bite_pos = manifest
        .bites
        .iter()
        .position(|b| b.bite_id == bite_id)
        .ok_or_else(|| format!("bite `{bite_id}` not found in cartridge `{cartridge_id}`"))?;

    let dest_rel = manifest.bites[bite_pos].target_dest_file.clone();
    let sym = manifest.bites[bite_pos].primary_symbol.clone();
    let dest_raw = fs::read_to_string(repo_root.join(&dest_rel))
        .map_err(|e| format!("destination `{dest_rel}` unreadable: {e}"))?;
    let scanned = scan_rust_source_balanced(&dest_raw);
    let symbol_live = scanned.declared_pub_symbols.contains(&sym)
        || scanned.declared_internal_fns.contains(&sym)
        || scanned.prod_identifiers.contains(&sym);
    if !symbol_live {
        return Err(format!(
            "cannot mark `{bite_id}` absorbed: symbol `{sym}` not found in production code of `{dest_rel}`"
        ));
    }

    let exec_sha = executable_code_sha256(&dest_raw);
    manifest.bites[bite_pos].state = IntakeBiteState::Absorbed {
        verified_dest_exec_sha256: exec_sha,
    };

    if manifest
        .bites
        .iter()
        .all(|b| matches!(b.state, IntakeBiteState::Absorbed { .. }))
    {
        manifest.lifecycle_state = IntakeLifecycleState::ExhaustedVerifiedForSweep;
    }

    save_intake_cartridge_manifest(&cart_dir, &manifest)?;
    Ok(manifest)
}

/// Phased `D4ExhaustedIntakeCartridge` Dead-Code & Bloat-Reduction Sweeper:
/// Deletes ONLY cartridges already sealed `ExhaustedVerifiedForSweep` after verifying every bite's
/// symbol remains live in the permanent workspace and zero production files reference the staging dir.
pub fn sweep_exhausted_cartridges_on_tidy_pass(
    repo_root: &Path,
    live_workspace_sources: &BTreeMap<String, String>,
) -> Result<Vec<RetiredCartridgeReceipt>, String> {
    let intake_root = repo_root.join(INTAKE_CARTRIDGES_DIR_REL);
    if !intake_root.exists() {
        return Ok(Vec::new());
    }

    let mut retired = Vec::new();
    for entry in fs::read_dir(&intake_root)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let path = entry.path();
        if !path.is_dir() || !path.join("MANIFEST.json").exists() {
            continue;
        }
        let manifest = load_intake_cartridge_manifest(&path)?;
        // Never touch an active midstream cartridge!
        if manifest.lifecycle_state != IntakeLifecycleState::ExhaustedVerifiedForSweep {
            continue;
        }
        if manifest.bites.is_empty()
            || manifest
                .bites
                .iter()
                .any(|b| !matches!(b.state, IntakeBiteState::Absorbed { .. }))
        {
            continue;
        }

        // Proof 1: Zero live workspace files reference this staging directory path
        let staging_needle = format!("{INTAKE_CARTRIDGES_DIR_REL}/{}", manifest.cartridge_id);
        if live_workspace_sources
            .values()
            .any(|src| src.contains(&staging_needle))
        {
            continue;
        }

        // Proof 2: Every absorbed symbol is verified live in the destination file on disk
        let mut all_symbols_live = true;
        let mut dest_files = Vec::new();
        let mut last_sha = String::new();
        for bite in &manifest.bites {
            let dest_raw = live_workspace_sources
                .get(&bite.target_dest_file)
                .cloned()
                .or_else(|| fs::read_to_string(repo_root.join(&bite.target_dest_file)).ok())
                .unwrap_or_default();
            let scanned = scan_rust_source_balanced(&dest_raw);
            let present = scanned.declared_pub_symbols.contains(&bite.primary_symbol)
                || scanned.declared_internal_fns.contains(&bite.primary_symbol)
                || scanned.prod_identifiers.contains(&bite.primary_symbol);
            if !present {
                all_symbols_live = false;
                break;
            }
            if !dest_files.contains(&bite.target_dest_file) {
                dest_files.push(bite.target_dest_file.clone());
            }
            if let IntakeBiteState::Absorbed {
                verified_dest_exec_sha256,
            } = &bite.state
            {
                last_sha = verified_dest_exec_sha256.clone();
            }
        }
        if !all_symbols_live {
            continue;
        }

        fs::remove_dir_all(&path).map_err(|e| e.to_string())?;
        retired.push(RetiredCartridgeReceipt {
            cartridge_id: manifest.cartridge_id,
            absorbed_bites_count: manifest.bites.len(),
            destination_files: dest_files,
            final_dest_sha256_summary: last_sha,
        });
    }

    if !retired.is_empty() {
        append_retired_cartridges_ledger(repo_root, &retired)?;
    }
    Ok(retired)
}

fn append_retired_cartridges_ledger(
    repo_root: &Path,
    newly_retired: &[RetiredCartridgeReceipt],
) -> Result<(), String> {
    let ledger_path = repo_root.join(RETIRED_CARTRIDGES_LEDGER_REL);
    let mut existing_entries = Vec::new();
    if let Ok(prev) = fs::read_to_string(&ledger_path) {
        for line in prev.lines() {
            let t = line.trim().trim_end_matches(',');
            if t.starts_with("{\"cartridge_id\":") {
                existing_entries.push(t.to_string());
            }
        }
    }
    for rec in newly_retired {
        let dests = rec
            .destination_files
            .iter()
            .map(|d| format!("\"{}\"", json_escape_clean(d)))
            .collect::<Vec<_>>()
            .join(", ");
        existing_entries.push(format!(
            "{{\"cartridge_id\": \"{}\", \"absorbed_bites\": {}, \"destinations\": [{}], \"final_exec_sha256\": \"{}\"}}",
            json_escape_clean(&rec.cartridge_id),
            rec.absorbed_bites_count,
            dests,
            json_escape_clean(&rec.final_dest_sha256_summary),
        ));
    }
    let mut out =
        String::from("{\n  \"schema\": \"craft-rig.retired-cartridges.v1.2\",\n  \"retired\": [\n");
    for (idx, row) in existing_entries.iter().enumerate() {
        let comma = if idx + 1 < existing_entries.len() {
            ","
        } else {
            ""
        };
        out.push_str(&format!("    {row}{comma}\n"));
    }
    out.push_str("  ]\n}\n");
    if let Some(parent) = ledger_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&ledger_path, out.as_bytes()).map_err(|e| e.to_string())
}
