#![forbid(unsafe_code)]
//! Unattended Gemini 4 (`gemini-4-hydrogen` / `gemini-4-neon` / `gemini-4-carbon`) API Gearbox,
//! Daily Micro-Dollar Budget Shield & Write-Path Sandbox (`v0.9`).
//!
//! Exclusively rotates across the user-approved Gemini 4 coding trio (zero Flash models):
//! 1. Gear 1 (`overdrive_economy`): `gemini-4-hydrogen` ($1.50 / $7.50 per 1M tokens) for fast
//!    everyday tickets and Shopkeeper spoke peels.
//! 2. Gear 2 (`standard_cruise`): `gemini-4-neon` ($3.00 / $15.00 per 1M tokens) when attempt 1
//!    hits a Rust compiler, Clippy, or test rejection.
//! 3. Gear 3 (`frontier_heavy`): `gemini-4-carbon` ($4.00 / $20.00 per 1M tokens) when attempt 2
//!    needs deep multi-error root-cause reasoning.
//! 4. Quota Side-Shift: whenever any of the three models returns HTTP `429` or `503` quota limits,
//!    that model enters shift cooldown without burning an attempt and execution shifts immediately
//!    to whichever of the remaining approved Gemini 4 gears still has open quota.

use crate::config_and_json::{extract_json_string, extract_json_usize};
use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_OVERDRIVE_ECONOMY_MODEL: &str = "gemini-4-hydrogen";
pub const DEFAULT_STANDARD_CRUISE_MODEL: &str = "gemini-4-neon";
pub const DEFAULT_FRONTIER_HEAVY_MODEL: &str = "gemini-4-carbon";
pub const DEFAULT_DAILY_BUDGET_USD_MICROS: u64 = 2_500_000; // $2.50 / UTC day
pub const DEFAULT_MAX_SHIFT_MINUTES: u64 = 45;
pub const DEFAULT_MAX_SLICES_PER_SHIFT: usize = 4;
pub const MAX_ATTEMPTS_PER_SLICE: usize = 3;
pub const AUTOPILOT_BUDGET_LEDGER_REL: &str = "craft-rig/AUTOPILOT_BUDGET_LEDGER.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutopilotModelLadder {
    pub overdrive_economy: String,
    pub standard_cruise: String,
    pub frontier_heavy: String,
    pub discovered_catalog: Vec<String>,
}

impl Default for AutopilotModelLadder {
    fn default() -> Self {
        Self {
            overdrive_economy: DEFAULT_OVERDRIVE_ECONOMY_MODEL.to_string(),
            standard_cruise: DEFAULT_STANDARD_CRUISE_MODEL.to_string(),
            frontier_heavy: DEFAULT_FRONTIER_HEAVY_MODEL.to_string(),
            discovered_catalog: vec![
                DEFAULT_OVERDRIVE_ECONOMY_MODEL.to_string(),
                DEFAULT_STANDARD_CRUISE_MODEL.to_string(),
                DEFAULT_FRONTIER_HEAVY_MODEL.to_string(),
            ],
        }
    }
}

impl AutopilotModelLadder {
    pub fn ordered_unique_gears(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(self.discovered_catalog.len().max(3));
        for candidate in [
            &self.overdrive_economy,
            &self.standard_cruise,
            &self.frontier_heavy,
        ] {
            if !candidate.is_empty() && !out.contains(candidate) {
                out.push(candidate.clone());
            }
        }
        for extra in &self.discovered_catalog {
            if !extra.is_empty() && !out.contains(extra) {
                out.push(extra.clone());
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ApiTokenUsage {
    pub prompt_tokens: u64,
    pub output_tokens: u64,
    pub thought_tokens: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiCallOutcome {
    Success {
        model_used: String,
        text: String,
        usage: ApiTokenUsage,
    },
    QuotaOrRateLimited {
        model_used: String,
        http_status: u16,
        detail: String,
    },
    HardError {
        model_used: String,
        http_status: u16,
        detail: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutopilotBudgetLedger {
    pub utc_date_ymd: String,
    pub daily_cap_usd_micros: u64,
    pub spent_usd_micros_today: u64,
    pub api_calls_today: usize,
    pub slices_sealed_today: usize,
    pub last_model_used: String,
}

impl AutopilotBudgetLedger {
    pub fn new_for_date(utc_date_ymd: &str, daily_cap_usd_micros: u64) -> Self {
        Self {
            utc_date_ymd: utc_date_ymd.to_string(),
            daily_cap_usd_micros,
            spent_usd_micros_today: 0,
            api_calls_today: 0,
            slices_sealed_today: 0,
            last_model_used: "none".to_string(),
        }
    }

    pub fn load_or_rollover(repo_root: &Path, today_ymd: &str, daily_cap_usd_micros: u64) -> Self {
        let p = repo_root.join(AUTOPILOT_BUDGET_LEDGER_REL);
        let Ok(raw) = fs::read_to_string(&p) else {
            return Self::new_for_date(today_ymd, daily_cap_usd_micros);
        };
        let stored_date = extract_json_string(&raw, "utc_date_ymd").unwrap_or_default();
        if stored_date != today_ymd {
            return Self::new_for_date(today_ymd, daily_cap_usd_micros);
        }
        Self {
            utc_date_ymd: today_ymd.to_string(),
            daily_cap_usd_micros,
            spent_usd_micros_today: extract_json_usize(&raw, "spent_usd_micros_today").unwrap_or(0)
                as u64,
            api_calls_today: extract_json_usize(&raw, "api_calls_today").unwrap_or(0),
            slices_sealed_today: extract_json_usize(&raw, "slices_sealed_today").unwrap_or(0),
            last_model_used: extract_json_string(&raw, "last_model_used")
                .unwrap_or_else(|| "none".to_string()),
        }
    }

    pub fn has_budget_remaining(&self) -> bool {
        self.spent_usd_micros_today < self.daily_cap_usd_micros
    }

    pub fn record_call_spend(
        &mut self,
        model_id: &str,
        usage: ApiTokenUsage,
        ladder: &AutopilotModelLadder,
    ) {
        let cost_micros = estimate_call_cost_usd_micros(model_id, usage, ladder);
        self.spent_usd_micros_today = self.spent_usd_micros_today.saturating_add(cost_micros);
        self.api_calls_today = self.api_calls_today.saturating_add(1);
        self.last_model_used = model_id.to_string();
    }

    pub fn save(&self, repo_root: &Path) -> Result<(), String> {
        let dir = repo_root.join("craft-rig");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let json = format!(
            "{{\n  \"utc_date_ymd\": \"{}\",\n  \"daily_cap_usd_micros\": {},\n  \"spent_usd_micros_today\": {},\n  \"api_calls_today\": {},\n  \"slices_sealed_today\": {},\n  \"last_model_used\": \"{}\"\n}}\n",
            escape_json(&self.utc_date_ymd),
            self.daily_cap_usd_micros,
            self.spent_usd_micros_today,
            self.api_calls_today,
            self.slices_sealed_today,
            escape_json(&self.last_model_used),
        );
        fs::write(repo_root.join(AUTOPILOT_BUDGET_LEDGER_REL), json.as_bytes())
            .map_err(|e| e.to_string())
    }
}

struct EphemeralHeaderFile {
    path: PathBuf,
}

impl EphemeralHeaderFile {
    fn create_api_key_header(api_key: &str) -> Result<Self, String> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let pid = std::process::id();
        let path = env::temp_dir().join(format!(".craftrig_hdr_{pid}_{nanos}"));
        let body = format!(
            "x-goog-api-key: {}\nContent-Type: application/json\n",
            api_key.trim()
        );
        fs::write(&path, body.as_bytes()).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
        Ok(Self { path })
    }
}

impl Drop for EphemeralHeaderFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub(crate) fn escape_json(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 16);
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Pure-std civil UTC date (`YYYY-MM-DD`) from Unix epoch seconds (Howard Hinnant algorithm).
pub fn utc_ymd_from_unix_secs(unix_secs: u64) -> String {
    let z = (unix_secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

pub(crate) fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Official Gemini 4 micro-dollar cost estimator per API call:
/// - `gemini-helium`:     $0.15 / $0.60 per 1M input / output+thinking tokens
/// - `gemini-4-hydrogen`: $1.50 / $7.50 per 1M input / output+thinking tokens
/// - `gemini-4-neon`:     $3.00 / $15.00 per 1M input / output+thinking tokens
/// - `gemini-4-carbon`:   $4.00 / $20.00 per 1M input / output+thinking tokens
pub fn estimate_call_cost_usd_micros(
    model_id: &str,
    usage: ApiTokenUsage,
    ladder: &AutopilotModelLadder,
) -> u64 {
    let lower = model_id.to_ascii_lowercase();
    let (in_rate_per_m, out_rate_per_m): (u64, u64) = if lower.contains("helium") {
        (150_000, 600_000)
    } else if lower.contains("hydrogen") || model_id == ladder.overdrive_economy {
        (1_500_000, 7_500_000)
    } else if lower.contains("carbon") || model_id == ladder.frontier_heavy {
        (4_000_000, 20_000_000)
    } else {
        (3_000_000, 15_000_000)
    };
    let billed_out = usage.output_tokens.saturating_add(usage.thought_tokens);
    let in_micros = usage.prompt_tokens.saturating_mul(in_rate_per_m) / 1_000_000;
    let out_micros = billed_out.saturating_mul(out_rate_per_m) / 1_000_000;
    in_micros.saturating_add(out_micros).max(500)
}

/// Strictly permits only `gemini-4-hydrogen`, `gemini-4-neon`, and `gemini-4-carbon`
/// (rejecting all Flash, Flash-Lite, Argon, Helium, TTS, image, audio, and legacy 2.x/3.x models).
fn is_permitted_gemini4_trio_model(id: &str) -> bool {
    let lower = id.trim().trim_start_matches("models/").to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "gemini-4-hydrogen" | "gemini-4-neon" | "gemini-4-carbon"
    )
}

fn model_capability_tier_score(id: &str) -> i32 {
    let lower = id.to_ascii_lowercase();
    if lower.contains("helium") {
        5
    } else if lower.contains("hydrogen") {
        10
    } else if lower.contains("neon") {
        50
    } else if lower.contains("carbon") {
        95
    } else {
        50
    }
}

/// Parses `GET /v1beta/models` JSON response and filters strictly to the approved
/// `gemini-4-hydrogen` -> `gemini-4-neon` -> `gemini-4-carbon` trio (zero Flash fallback).
pub fn parse_and_rank_models_catalog(catalog_json: &str) -> AutopilotModelLadder {
    let mut candidates: Vec<String> = Vec::new();
    let mut cursor = 0_usize;
    while let Some(rel) = catalog_json[cursor..].find("\"models/") {
        let start = cursor + rel + "\"models/".len();
        let Some(end_rel) = catalog_json[start..].find('"') else {
            break;
        };
        let model_id = &catalog_json[start..start + end_rel];
        cursor = start + end_rel + 1;
        let window_end = (cursor + 900).min(catalog_json.len());
        let nearby = &catalog_json[cursor..window_end];
        if !nearby.contains("generateContent") || !is_permitted_gemini4_trio_model(model_id) {
            continue;
        };
        let clean = model_id.trim().to_string();
        if !clean.is_empty() && !candidates.contains(&clean) {
            candidates.push(clean);
        }
    }
    if candidates.is_empty() {
        return AutopilotModelLadder::default();
    }
    candidates.sort_by(|a, b| {
        model_capability_tier_score(a)
            .cmp(&model_capability_tier_score(b))
            .then_with(|| a.cmp(b))
    });
    let overdrive_economy = candidates
        .first()
        .cloned()
        .unwrap_or_else(|| DEFAULT_OVERDRIVE_ECONOMY_MODEL.to_string());
    let frontier_heavy = candidates
        .last()
        .cloned()
        .unwrap_or_else(|| DEFAULT_FRONTIER_HEAVY_MODEL.to_string());
    let standard_cruise = candidates
        .iter()
        .find(|m| m.contains("neon"))
        .cloned()
        .or_else(|| candidates.get(candidates.len() / 2).cloned())
        .unwrap_or_else(|| overdrive_economy.clone());
    AutopilotModelLadder {
        overdrive_economy,
        standard_cruise,
        frontier_heavy,
        discovered_catalog: candidates,
    }
}

pub fn parse_override_model_ladder(spec: &str) -> Option<AutopilotModelLadder> {
    let trimmed = spec.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
        return None;
    }
    let items: Vec<String> = trimmed
        .split(',')
        .map(|s| s.trim().trim_start_matches("models/").to_string())
        .filter(|s| !s.is_empty() && !s.to_ascii_lowercase().contains("flash"))
        .collect();
    if items.is_empty() {
        return None;
    }
    let overdrive_economy = items
        .iter()
        .find(|m| m.to_ascii_lowercase().contains("hydrogen"))
        .cloned()
        .unwrap_or_else(|| items[0].clone());
    let standard_cruise = items
        .iter()
        .find(|m| m.to_ascii_lowercase().contains("neon"))
        .cloned()
        .or_else(|| items.get(items.len() / 2).cloned())
        .unwrap_or_else(|| items[0].clone());
    let frontier_heavy = items
        .iter()
        .rfind(|m| m.to_ascii_lowercase().contains("carbon"))
        .cloned()
        .or_else(|| items.last().cloned())
        .unwrap_or_else(|| standard_cruise.clone());
    Some(AutopilotModelLadder {
        overdrive_economy,
        standard_cruise,
        frontier_heavy,
        discovered_catalog: items,
    })
}

pub fn discover_or_resolve_model_ladder(
    api_key: &str,
    override_spec: &str,
) -> AutopilotModelLadder {
    if let Some(explicit) = parse_override_model_ladder(override_spec) {
        return explicit;
    }
    let Ok(hdr) = EphemeralHeaderFile::create_api_key_header(api_key) else {
        return AutopilotModelLadder::default();
    };
    let hdr_arg = format!("@{}", hdr.path.to_string_lossy());
    let out = Command::new("curl")
        .args([
            "-sS",
            "--max-time",
            "20",
            "-H",
            &hdr_arg,
            "https://generativelanguage.googleapis.com/v1beta/models?pageSize=100",
        ])
        .output();
    match out {
        Ok(res) if res.status.success() => {
            let body = String::from_utf8_lossy(&res.stdout);
            parse_and_rank_models_catalog(&body)
        }
        _ => AutopilotModelLadder::default(),
    }
}

/// Selects the active Gemini 4 gear for an attempt (`1..=3`):
/// - Attempt 1: `gemini-4-hydrogen` (shifts to `gemini-4-neon` then `gemini-4-carbon` on `429`)
/// - Attempt 2: `gemini-4-neon`     (shifts to `gemini-4-carbon` then `gemini-4-hydrogen` on `429`)
/// - Attempt 3: `gemini-4-carbon`   (shifts to `gemini-4-neon` then `gemini-4-hydrogen` on `429`)
pub fn choose_model_for_attempt(
    attempt_1based: usize,
    ladder: &AutopilotModelLadder,
    cooled_down_models: &BTreeSet<String>,
) -> Option<String> {
    let preferred_order: Vec<&String> = match attempt_1based {
        1 => vec![
            &ladder.overdrive_economy,
            &ladder.standard_cruise,
            &ladder.frontier_heavy,
        ],
        2 => vec![
            &ladder.standard_cruise,
            &ladder.frontier_heavy,
            &ladder.overdrive_economy,
        ],
        _ => vec![
            &ladder.frontier_heavy,
            &ladder.standard_cruise,
            &ladder.overdrive_economy,
        ],
    };
    for m in preferred_order {
        if !m.is_empty() && !cooled_down_models.contains(m) {
            return Some(m.clone());
        }
    }
    for m in &ladder.discovered_catalog {
        if !m.is_empty() && !cooled_down_models.contains(m) {
            return Some(m.clone());
        }
    }
    None
}

fn unescape_json_string_literal(escaped: &str) -> String {
    let mut out = String::with_capacity(escaped.len());
    let chars: Vec<char> = escaped.chars().collect();
    let mut idx = 0_usize;
    while idx < chars.len() {
        if chars[idx] == '\\' && idx + 1 < chars.len() {
            idx += 1;
            match chars[idx] {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'u' if idx + 4 < chars.len() => {
                    let hex: String = chars[idx + 1..=idx + 4].iter().collect();
                    if let Ok(code) = u32::from_str_radix(&hex, 16)
                        && let Some(ch) = char::from_u32(code)
                    {
                        out.push(ch);
                    }
                    idx += 4;
                }
                other => out.push(other),
            }
        } else {
            out.push(chars[idx]);
        }
        idx += 1;
    }
    out
}

fn extract_first_candidate_text(body: &str) -> Option<String> {
    let candidates_pos = body.find("\"candidates\"")?;
    let mut cursor = candidates_pos;
    let mut combined = String::new();
    while let Some(t_rel) = body[cursor..].find("\"text\"") {
        let after_key = cursor + t_rel + "\"text\"".len();
        if body[cursor..after_key].contains("\"usageMetadata\"") {
            break;
        }
        let rest = body[after_key..].trim_start();
        let Some(after_colon) = rest.strip_prefix(':') else {
            cursor = after_key;
            continue;
        };
        let after_colon = after_colon.trim_start();
        let Some(after_quote) = after_colon.strip_prefix('"') else {
            cursor = after_key;
            continue;
        };
        let bytes = after_quote.as_bytes();
        let mut end = 0_usize;
        let mut escaped = false;
        while end < bytes.len() {
            if escaped {
                escaped = false;
            } else if bytes[end] == b'\\' {
                escaped = true;
            } else if bytes[end] == b'"' {
                break;
            }
            end += 1;
        }
        if end <= after_quote.len() {
            let part_prefix_start = (cursor + t_rel).saturating_sub(80);
            let part_prefix = &body[part_prefix_start..cursor + t_rel];
            if !part_prefix.contains("\"thought\": true")
                && !part_prefix.contains("\"thought\":true")
            {
                combined.push_str(&unescape_json_string_literal(&after_quote[..end]));
            }
        }
        let consumed_offset = body.len() - after_quote.len() + end + 1;
        cursor = consumed_offset.min(body.len());
    }
    if combined.trim().is_empty() {
        None
    } else {
        Some(combined)
    }
}

pub fn classify_http_status_and_body(
    model_used: &str,
    http_status: u16,
    raw_body: &str,
) -> ApiCallOutcome {
    if http_status == 429
        || http_status == 503
        || raw_body.contains("RESOURCE_EXHAUSTED")
        || raw_body.contains("rateLimitExceeded")
        || raw_body.contains("quota")
    {
        return ApiCallOutcome::QuotaOrRateLimited {
            model_used: model_used.to_string(),
            http_status,
            detail: "Model rate or quota bucket reached; shifting sideways to next Gemini 4 gear"
                .to_string(),
        };
    }
    if !(200..300).contains(&http_status) {
        let msg = extract_json_string(raw_body, "message")
            .unwrap_or_else(|| format!("HTTP status {http_status}"));
        return ApiCallOutcome::HardError {
            model_used: model_used.to_string(),
            http_status,
            detail: msg,
        };
    }
    let usage = ApiTokenUsage {
        prompt_tokens: extract_json_usize(raw_body, "promptTokenCount").unwrap_or(0) as u64,
        output_tokens: extract_json_usize(raw_body, "candidatesTokenCount").unwrap_or(0) as u64,
        thought_tokens: extract_json_usize(raw_body, "thoughtsTokenCount").unwrap_or(0) as u64,
    };
    match extract_first_candidate_text(raw_body) {
        Some(text) => ApiCallOutcome::Success {
            model_used: model_used.to_string(),
            text,
            usage,
        },
        None => ApiCallOutcome::HardError {
            model_used: model_used.to_string(),
            http_status,
            detail: "Response carried zero candidate code blocks".to_string(),
        },
    }
}

pub fn call_gemini_generate_content(
    api_key: &str,
    model_id: &str,
    prompt_text: &str,
) -> ApiCallOutcome {
    let Ok(hdr) = EphemeralHeaderFile::create_api_key_header(api_key) else {
        return ApiCallOutcome::HardError {
            model_used: model_id.to_string(),
            http_status: 0,
            detail: "Unable to stage ephemeral header file".to_string(),
        };
    };
    let req_path = env::temp_dir().join(format!(
        ".craftrig_req_{}_{}.json",
        std::process::id(),
        now_unix_secs()
    ));
    let resp_path = env::temp_dir().join(format!(
        ".craftrig_resp_{}_{}.json",
        std::process::id(),
        now_unix_secs()
    ));
    let payload = format!(
        "{{\"contents\":[{{\"role\":\"user\",\"parts\":[{{\"text\":\"{}\"}}]}}],\"generationConfig\":{{\"temperature\":0.1}}}}",
        escape_json(prompt_text)
    );
    if let Err(e) = fs::write(&req_path, payload.as_bytes()) {
        return ApiCallOutcome::HardError {
            model_used: model_id.to_string(),
            http_status: 0,
            detail: e.to_string(),
        };
    }
    let hdr_arg = format!("@{}", hdr.path.to_string_lossy());
    let data_arg = format!("@{}", req_path.to_string_lossy());
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
        model_id.trim_start_matches("models/")
    );
    let out = Command::new("curl")
        .args([
            "-sS",
            "--max-time",
            "240",
            "-o",
            &resp_path.to_string_lossy(),
            "-w",
            "%{http_code}",
            "-H",
            &hdr_arg,
            "-X",
            "POST",
            "--data-binary",
            &data_arg,
            &url,
        ])
        .output();
    let _ = fs::remove_file(&req_path);
    let (status_code, body_raw) = match out {
        Ok(res) => {
            let code = String::from_utf8_lossy(&res.stdout)
                .trim()
                .parse::<u16>()
                .unwrap_or(0);
            let body = fs::read_to_string(&resp_path).unwrap_or_default();
            (code, body)
        }
        Err(e) => {
            let _ = fs::remove_file(&resp_path);
            return ApiCallOutcome::HardError {
                model_used: model_id.to_string(),
                http_status: 0,
                detail: e.to_string(),
            };
        }
    };
    let _ = fs::remove_file(&resp_path);
    classify_http_status_and_body(model_id, status_code, &body_raw)
}

/// Enforces strict target-directory confinement: only the target `.rs` file or one sibling `.rs`
/// module inside the exact same parent directory may be written during an unattended slice.
pub fn is_permitted_autopilot_write_path(target_file: &str, candidate_rel: &str) -> bool {
    let clean = candidate_rel.trim().replace('\\', "/");
    if clean.is_empty() || clean.starts_with('/') || clean.contains("..") || !clean.ends_with(".rs")
    {
        return false;
    }
    for forbidden_prefix in [
        ".github/",
        "craft-rig/",
        "scripts/",
        "docs/",
        "public/",
        "node_modules/",
    ] {
        if clean.starts_with(forbidden_prefix) {
            return false;
        }
    }
    if clean == target_file {
        return true;
    }
    let target_parent = Path::new(target_file).parent();
    let cand_parent = Path::new(&clean).parent();
    target_parent.is_some() && target_parent == cand_parent
}

/// Extracts complete Rust file payloads formatted with `=== FILE: path/to/module.rs ===` headers.
pub fn extract_fenced_rust_files(response_text: &str) -> Vec<(String, String)> {
    let mut results: Vec<(String, String)> = Vec::new();
    let lines: Vec<&str> = response_text.lines().collect();
    let mut idx = 0_usize;
    let mut pending_path: Option<String> = None;

    while idx < lines.len() {
        let trimmed = lines[idx].trim();
        if let Some(rest) = trimmed.strip_prefix("=== FILE:")
            && let Some(path_part) = rest.strip_suffix("===")
        {
            let p = path_part.trim().trim_matches('`').to_string();
            if !p.is_empty() {
                pending_path = Some(p);
            }
            idx += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("### `")
            && let Some(end_tick) = rest.find('`')
        {
            let p = rest[..end_tick].trim().to_string();
            if p.ends_with(".rs") {
                pending_path = Some(p);
            }
        }
        if trimmed.starts_with("```rust") {
            if let Some(inline_p) = trimmed.strip_prefix("```rust") {
                let inline_p = inline_p
                    .trim()
                    .trim_start_matches("path=")
                    .trim_matches('`');
                if inline_p.ends_with(".rs") {
                    pending_path = Some(inline_p.to_string());
                }
            }
            idx += 1;
            let mut buf = String::new();
            while idx < lines.len() && !lines[idx].trim().starts_with("```") {
                buf.push_str(lines[idx]);
                buf.push('\n');
                idx += 1;
            }
            if let Some(rel_p) = pending_path.take()
                && !buf.trim().is_empty()
            {
                if let Some(existing) = results.iter_mut().find(|(p, _)| p == &rel_p) {
                    existing.1 = buf;
                } else {
                    results.push((rel_p, buf));
                }
            }
        }
        idx += 1;
    }
    results
}
