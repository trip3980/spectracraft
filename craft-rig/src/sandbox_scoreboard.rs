#![forbid(unsafe_code)]
//! Zero-RAM Static Read-Only Cloud Build Scoreboard Generator (`v0.9`).
//!
//! Renders a pure static HTML5 telemetry page (`0` JavaScript bundles, `0` external network
//! requests, `0` npm dependencies, WCAG AAA contrast) displaying live Rust verification metrics,
//! the `v0.9` Master Completion Thermometer (`0.0% .. 100.0%`, completed vs. total units,
//! estimated 1-hour `< 4 GiB` shifts remaining, reconciled 227 historical patrol receipts,
//! oversized `> 1,200L` file count, twin-mirror drift), and honest native `egui 0.36` seal badges.

use crate::master_completion_ledger::MasterCompletionReport;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreboardCrateRow {
    pub crate_dir: String,
    pub hardened_at_head: bool,
    pub merkle_short: String,
    pub is_next_target: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SandboxScoreboardSnapshot {
    pub project_name: String,
    pub discipline_profile_id: String,
    pub rust_files_count: usize,
    pub total_rust_lines: usize,
    pub seal_verified_at_head: bool,
    pub verification_tier: String,
    pub seal_status_detail: String,
    pub seal_merkle_short: String,
    pub tree_merkle_short: String,
    pub completed_gate_steps: usize,
    pub headless_clutch_manifests: Vec<String>,
    pub deferred_gui_manifests: Vec<String>,
    pub hardened_done: usize,
    pub hardened_total: usize,
    pub next_unhardened_crate: String,
    pub crate_rows: Vec<ScoreboardCrateRow>,
    pub unread_400l_rooms: usize,
    pub open_easy: usize,
    pub open_medium: usize,
    pub open_hard: usize,
    pub discipline_violations: usize,
    pub ui_contract_violations: usize,
    pub doorknobs_wired: usize,
    pub doorknobs_total: usize,
    pub mem_avail_mib: usize,
    pub mem_total_mib: usize,
    pub shmem_mib: usize,
}

/// Optional `v0.8` telemetry card data keeping `SandboxScoreboardSnapshot` 100% struct-compatible.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SandboxScoreboardExtrasV08 {
    pub clipboard_walk_active: bool,
    pub clipboard_scope: String,
    pub clipboard_cursor: usize,
    pub clipboard_total_rooms: usize,
    pub clipboard_tickets_logged: usize,
    pub shopkeeper_next_aisle_summary: String,
    pub recommended_slot: u8,
    pub recommended_headline: String,
    pub recommended_rationale: String,
}

impl Default for SandboxScoreboardExtrasV08 {
    fn default() -> Self {
        Self {
            clipboard_walk_active: false,
            clipboard_scope: "ALL".to_string(),
            clipboard_cursor: 0,
            clipboard_total_rooms: 0,
            clipboard_tickets_logged: 0,
            shopkeeper_next_aisle_summary: "Ready (run `craft-rig shopkeeper-plan`)".to_string(),
            recommended_slot: 4,
            recommended_headline: "Run `craft-rig status` to compute live Recommended Next Stage"
                .to_string(),
            recommended_rationale:
                "CraftRig computes the next continuous 1-hour shift assignment after every pass."
                    .to_string(),
        }
    }
}

pub fn html_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn render_cloud_build_scoreboard_html(snap: &SandboxScoreboardSnapshot) -> String {
    render_cloud_build_scoreboard_html_v08(snap, &SandboxScoreboardExtrasV08::default())
}

pub fn render_cloud_build_scoreboard_html_v08(
    snap: &SandboxScoreboardSnapshot,
    extras: &SandboxScoreboardExtrasV08,
) -> String {
    render_cloud_build_scoreboard_html_v09(snap, extras, None)
}

/// Renders the self-contained `v0.9` static HTML5 scoreboard including the Master Completion Thermometer.
pub fn render_cloud_build_scoreboard_html_v09(
    snap: &SandboxScoreboardSnapshot,
    extras: &SandboxScoreboardExtrasV08,
    master_opt: Option<&MasterCompletionReport>,
) -> String {
    render_cloud_build_scoreboard_html_v16(snap, extras, master_opt, None)
}

/// Renders the self-contained `v1.6` static HTML5 scoreboard embedding the live Recommendation Deck
/// (all 7 stage choices and per-run CraftRig recommendations) when provided.
pub fn render_cloud_build_scoreboard_html_v16(
    snap: &SandboxScoreboardSnapshot,
    extras: &SandboxScoreboardExtrasV08,
    master_opt: Option<&MasterCompletionReport>,
    deck_html_opt: Option<&str>,
) -> String {
    let truly_full_native_green =
        snap.seal_verified_at_head && snap.deferred_gui_manifests.is_empty();
    let (seal_badge_bg, seal_badge_border, seal_badge_label) = if truly_full_native_green {
        (
            "#065f46",
            "#10b981",
            "SEAL VERIFIED AT HEAD (100% NATIVE COMPILED)",
        )
    } else if snap.seal_verified_at_head {
        (
            "#78350f",
            "#f59e0b",
            "PARTIAL HEADLESS SEAL (NATIVE GUI DEFERRED — NOT FULL GREEN)",
        )
    } else {
        ("#78350f", "#f59e0b", "PENDING FULL SEAL")
    };
    let open_tickets_total = snap.open_easy + snap.open_medium + snap.open_hard;
    let contracts_ok = snap.discipline_violations == 0 && snap.ui_contract_violations == 0;
    let contract_color = if contracts_ok { "#34d399" } else { "#f87171" };

    let mut rows_html = String::new();
    for row in &snap.crate_rows {
        let (status_pill, pill_bg, pill_fg) = if row.hardened_at_head {
            ("HARDENED AT HEAD", "#064e3b", "#6ee7b7")
        } else if row.is_next_target {
            ("QUEUED NEXT", "#1e3a8a", "#93c5fd")
        } else {
            ("PENDING AUDIT", "#1e293b", "#cbd5e1")
        };
        rows_html.push_str(&format!(
            "<tr><td><code>{}</code></td><td><span class=\"pill\" style=\"background:{};color:{}\">{}</span></td><td><code>{}</code></td></tr>\n",
            html_escape(&row.crate_dir),
            pill_bg,
            pill_fg,
            status_pill,
            html_escape(&row.merkle_short)
        ));
    }

    let clutch_summary = if snap.headless_clutch_manifests.is_empty() {
        "none (full native)".to_string()
    } else {
        snap.headless_clutch_manifests.join(", ")
    };
    let deferred_summary = if snap.deferred_gui_manifests.is_empty() {
        "none (full native)".to_string()
    } else {
        snap.deferred_gui_manifests.join(", ")
    };

    let clipboard_headline = if extras.clipboard_walk_active {
        format!(
            "WALK ACTIVE ({} / {} rooms)",
            extras.clipboard_cursor, extras.clipboard_total_rooms
        )
    } else if extras.clipboard_total_rooms > 0
        && extras.clipboard_cursor >= extras.clipboard_total_rooms
    {
        format!("WALK COMPLETE ({} rooms)", extras.clipboard_total_rooms)
    } else {
        "ON-DEMAND READY".to_string()
    };

    let thermometer_html = if let Some(m) = master_opt {
        let pct_str = m.completion_percent_display();
        let pct_css = format!(
            "{}.{}",
            m.completion_percent_tenths / 10,
            m.completion_percent_tenths % 10
        );
        format!(
            r#"<section class="thermo-box" aria-label="Master Progress to 100 Percent Clean">
      <div class="thermo-head">
        <span><strong>Master Progress to 100% Zero-Debt Clean:</strong> {pct} ({done} / {tot} verified units)</span>
        <span><strong>Est. 1-Hour (&lt;4 GiB) Shifts Remaining:</strong> <code>{shifts} shift(s)</code></span>
      </div>
      <div class="thermo-track"><div class="thermo-fill" style="width:{pct_css}%"></div></div>
      <div class="thermo-sub">
        Remaining Backlog: <code>{rem}</code> total items (<code>{over}</code> files &gt;1200L, <code>{twins}</code> twin-drift pairs, <code>{open_t}</code> open tickets) &bull;
        Historical <code>docs/patrol_checkpoints/</code> receipts reconciled: <code>{arch} sealed</code> &bull;
        Next Continuous Assignment: <code>{next_p}</code>
      </div>
    </section>"#,
            pct = html_escape(&pct_str),
            done = m.completed_work_units,
            tot = m.total_work_units,
            shifts = m.estimated_one_hour_shifts_remaining,
            pct_css = pct_css,
            rem = m.remaining_action_items_total,
            over = m.oversized_files.len(),
            twins = m.twin_divergences.len(),
            open_t = m.active_open_tickets,
            arch = m.archived_patrol_receipt_count,
            next_p = html_escape(&m.next_continuous_phase.short_label()),
        )
    } else {
        String::new()
    };

    format!(
        r#"<!doctype html>
{no_browser_banner}
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{project} — CraftRig v1.3 Cloud Build Scoreboard</title>
  <style>
    :root {{
      color-scheme: dark;
      --bg: #0b1120;
      --panel: #111827;
      --border: #1f2937;
      --text: #f8fafc;
      --muted: #94a3b8;
      --accent: #38bdf8;
    }}
    * {{ box-sizing: border-box; }}
    body {{
      margin: 0;
      padding: 28px 24px 40px;
      background: var(--bg);
      color: var(--text);
      font-family: ui-sans-serif, system-ui, -apple-system, Segoe UI, Roboto, sans-serif;
      line-height: 1.5;
    }}
    .wrap {{ max-width: 980px; margin: 0 auto; }}
    .eyebrow {{
      display: inline-block;
      padding: 4px 10px;
      border-radius: 999px;
      font-size: 12px;
      font-weight: 700;
      letter-spacing: 0.06em;
      background: #1e293b;
      color: var(--accent);
      border: 1px solid #334155;
    }}
    h1 {{ margin: 12px 0 6px; font-size: 26px; letter-spacing: -0.01em; }}
    .honest-note {{
      margin: 12px 0 18px;
      padding: 12px 16px;
      background: #172554;
      border-left: 4px solid var(--accent);
      border-radius: 6px;
      color: #e2e8f0;
      font-size: 14px;
    }}
    .thermo-box {{
      background: #0f172a;
      border: 1px solid #38bdf8;
      border-radius: 8px;
      padding: 14px 18px;
      margin-bottom: 18px;
    }}
    .thermo-head {{
      display: flex;
      flex-wrap: wrap;
      justify-content: space-between;
      gap: 10px;
      font-size: 14px;
      margin-bottom: 8px;
    }}
    .thermo-track {{
      width: 100%;
      height: 12px;
      background: #1e293b;
      border-radius: 999px;
      overflow: hidden;
      margin-bottom: 8px;
    }}
    .thermo-fill {{
      height: 100%;
      background: linear-gradient(90deg, #0284c7, #10b981);
    }}
    .thermo-sub {{ font-size: 12.5px; color: #cbd5e1; }}
    .seal-banner {{
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      justify-content: space-between;
      gap: 12px;
      padding: 14px 18px;
      border-radius: 8px;
      background: {seal_bg};
      border: 1px solid {seal_border};
      margin-bottom: 18px;
    }}
    .seal-title {{ font-weight: 700; font-size: 15px; }}
    .seal-sub {{ font-size: 13px; color: #e2e8f0; }}
    .grid {{
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
      gap: 14px;
      margin-bottom: 18px;
    }}
    .rec-banner {{
      background: #172554;
      border: 1px solid #38bdf8;
      border-radius: 8px;
      padding: 13px 16px;
      margin-bottom: 14px;
    }}
    .rec-title {{ font-size: 14px; font-weight: 700; color: #f0f9ff; }}
    .rec-why {{ margin-top: 4px; font-size: 13px; color: #bae6fd; }}
    .upkeep-strip {{
      background: #0f172a;
      border: 1px solid #334155;
      border-radius: 8px;
      padding: 12px 16px;
      margin-bottom: 22px;
      font-size: 13px;
      color: #e2e8f0;
    }}
    .card {{
      background: var(--panel);
      border: 1px solid var(--border);
      border-radius: 8px;
      padding: 14px 16px;
    }}
    .card-label {{ font-size: 12px; text-transform: uppercase; letter-spacing: 0.05em; color: var(--muted); }}
    .card-val {{ font-size: 24px; font-weight: 700; margin: 4px 0; }}
    .card-sub {{ font-size: 12px; color: var(--muted); }}
    table {{
      width: 100%;
      border-collapse: collapse;
      background: var(--panel);
      border: 1px solid var(--border);
      border-radius: 8px;
      overflow: hidden;
    }}
    th, td {{
      text-align: left;
      padding: 10px 14px;
      border-bottom: 1px solid var(--border);
      font-size: 13px;
    }}
    th {{ background: #0f172a; color: var(--muted); font-weight: 600; text-transform: uppercase; font-size: 11px; letter-spacing: 0.05em; }}
    tr:last-child td {{ border-bottom: none; }}
    code {{ font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 12px; }}
    .pill {{
      display: inline-block;
      padding: 2px 8px;
      border-radius: 999px;
      font-size: 11px;
      font-weight: 700;
      letter-spacing: 0.04em;
    }}
    .deck-wrap {{ margin: 22px 0; }}
    .deck-h2 {{ margin: 18px 0 10px; font-size: 16px; letter-spacing: -0.01em; color: #f8fafc; }}
    .choice-list {{ display: flex; flex-direction: column; gap: 10px; margin-bottom: 18px; }}
    .choice-card {{
      background: var(--panel);
      border: 1px solid var(--border);
      border-radius: 8px;
      padding: 11px 14px;
    }}
    .choice-rec {{
      background: #0f2544;
      border: 1px solid #38bdf8;
    }}
    .choice-head {{
      display: flex;
      flex-wrap: wrap;
      justify-content: space-between;
      align-items: center;
      gap: 8px;
      font-size: 13.5px;
    }}
    .choice-badge {{ font-size: 11px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.04em; }}
    .choice-prompt {{ margin-top: 8px; font-size: 12px; color: #cbd5e1; }}
    .choice-prompt summary {{ cursor: pointer; color: #7dd3fc; font-weight: 600; }}
    .choice-prompt pre {{
      margin: 8px 0 0;
      padding: 10px;
      background: #020617;
      border: 1px solid #1e293b;
      border-radius: 6px;
      white-space: pre-wrap;
      word-break: break-word;
      overflow-x: auto;
    }}
    .run-grid {{
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(290px, 1fr));
      gap: 14px;
    }}
    .run-card {{
      background: var(--panel);
      border: 1px solid var(--border);
      border-radius: 8px;
      padding: 14px 16px;
    }}
    .run-title {{ font-size: 14px; font-weight: 700; color: #38bdf8; }}
    .run-scope {{ font-size: 12px; color: var(--muted); margin: 2px 0 10px; }}
    .run-ul {{ margin: 0; padding-left: 18px; display: flex; flex-direction: column; gap: 9px; font-size: 12.5px; color: #e2e8f0; }}
    .run-cmd {{ margin-top: 4px; color: #7dd3fc; word-break: break-word; }}
    .footer-meta {{ margin-top: 18px; font-size: 12px; color: var(--muted); }}
  </style>
</head>
<body>
  <main class="wrap">
    <span class="eyebrow">CLOUD BUILD SCOREBOARD &bull; CONTINUOUS 1-HOUR (&lt;4 GiB) MACHINE TELEMETRY</span>
    <h1>{project} &mdash; CraftRig v1.3 Convergence &amp; Four-Station Factory Monitor</h1>
    <div class="honest-note">
      <strong>Sandbox Telemetry Notice:</strong> This static read-only scoreboard displays live verification metrics from <code>{project}</code> pure-Rust crates and native <code>egui 0.36</code> desktop targets, compiled and headless-click-tested via <code>egui_kittest</code> under a <code>&lt; 4 GiB</code> RAM budget. This HTML page does <strong>not</strong> emulate or replace the shipping native desktop binary.
    </div>

    {thermo}

    <section class="seal-banner">
      <div>
        <div class="seal-title">{seal_label} &bull; Tier: <code>{tier}</code></div>
        <div class="seal-sub">{seal_detail}</div>
      </div>
      <div>
        <code>seal={seal_sha}</code> &bull; <code>tree={tree_sha}</code>
      </div>
    </section>

    <section class="grid">
      <div class="card">
        <div class="card-label">Crates Hardened at HEAD</div>
        <div class="card-val">{h_done} / {h_total}</div>
        <div class="card-sub">Next queued: <code>{next_crate}</code></div>
      </div>
      <div class="card">
        <div class="card-label">Patrol &amp; Defect Queues</div>
        <div class="card-val">{open_tickets} open</div>
        <div class="card-sub">Unread 400L rooms: {unread} (E={easy}, M={med}, H={hard})</div>
      </div>
      <div class="card">
        <div class="card-label">Discipline &amp; UI Contracts</div>
        <div class="card-val" style="color:{contract_color}">{disc_v} / {ui_v}</div>
        <div class="card-sub">Doorknobs wired: {dk_ok}/{dk_tot} &bull; Steps sealed: {steps}</div>
      </div>
      <div class="card">
        <div class="card-label">Rust Source &amp; Sandbox RAM</div>
        <div class="card-val">{rs_files} files</div>
        <div class="card-sub">{rs_lines} lines &bull; RAM {mem_av}/{mem_tot} MiB (Shmem {shmem} MiB)</div>
      </div>
    </section>

    <section class="rec-banner" aria-label="Recommended Next Stage">
      <div class="rec-title">&#9733; Recommended Next Stage: <code>[Slot {rec_slot}]</code> &mdash; {rec_head}</div>
      <div class="rec-why"><strong>Why:</strong> {rec_why}</div>
    </section>

    <section class="upkeep-strip">
      <strong>Clipboard Walk [Slot 2]:</strong> <code>{clip_head}</code> (scope=<code>{clip_scope}</code>, logged={clip_tickets}) &nbsp;&bull;&nbsp;
      <strong>Shopkeeper One-Aisle Shift [Slot 3]:</strong> <code>{shopkeeper}</code>
    </section>

{deck_html}
    <table>
      <thead>
        <tr>
          <th>Target Crate / Sub-Workspace</th>
          <th>Hardening Ledger Status</th>
          <th>Live Crate Merkle SHA-256</th>
        </tr>
      </thead>
      <tbody>
{rows}      </tbody>
    </table>

    <div class="footer-meta">
      Discipline Cartridge: <code>{profile}</code> &bull; Headless Clutch: <code>{clutch}</code> &bull; Sandbox Deferred Native Link: <code>{deferred}</code>
    </div>
  </main>
</body>
</html>
"#,
        no_browser_banner =
            crate::causal_bundle_and_repair_guards::PURE_NATIVE_NO_BROWSER_HTML_COMMENT,
        project = html_escape(&snap.project_name),
        thermo = thermometer_html,
        seal_bg = seal_badge_bg,
        seal_border = seal_badge_border,
        seal_label = seal_badge_label,
        tier = html_escape(&snap.verification_tier),
        seal_detail = html_escape(&snap.seal_status_detail),
        seal_sha = html_escape(&snap.seal_merkle_short),
        tree_sha = html_escape(&snap.tree_merkle_short),
        h_done = snap.hardened_done,
        h_total = snap.hardened_total,
        next_crate = html_escape(&snap.next_unhardened_crate),
        open_tickets = open_tickets_total,
        unread = snap.unread_400l_rooms,
        easy = snap.open_easy,
        med = snap.open_medium,
        hard = snap.open_hard,
        contract_color = contract_color,
        disc_v = snap.discipline_violations,
        ui_v = snap.ui_contract_violations,
        dk_ok = snap.doorknobs_wired,
        dk_tot = snap.doorknobs_total,
        steps = snap.completed_gate_steps,
        rs_files = snap.rust_files_count,
        rs_lines = snap.total_rust_lines,
        mem_av = snap.mem_avail_mib,
        mem_tot = snap.mem_total_mib,
        shmem = snap.shmem_mib,
        rec_slot = extras.recommended_slot,
        rec_head = html_escape(&extras.recommended_headline),
        rec_why = html_escape(&extras.recommended_rationale),
        clip_head = html_escape(&clipboard_headline),
        clip_scope = html_escape(&extras.clipboard_scope),
        clip_tickets = extras.clipboard_tickets_logged,
        shopkeeper = html_escape(&extras.shopkeeper_next_aisle_summary),
        deck_html = deck_html_opt.unwrap_or(""),
        rows = rows_html,
        profile = html_escape(&snap.discipline_profile_id),
        clutch = html_escape(&clutch_summary),
        deferred = html_escape(&deferred_summary),
    )
}

pub fn discover_preview_html_targets(repo_root: &Path) -> Vec<PathBuf> {
    let mut targets = vec![repo_root.join("craft-rig/CLOUD_BUILD_SCOREBOARD.html")];
    for candidate in [
        "index.html",
        "public/index.html",
        "dist/index.html",
        "web/index.html",
        "applet/index.html",
    ] {
        let p = repo_root.join(candidate);
        if p.is_file() && !targets.contains(&p) {
            targets.push(p);
        }
    }
    targets
}

pub fn sync_sandbox_cloud_scoreboard(
    repo_root: &Path,
    snap: &SandboxScoreboardSnapshot,
) -> Result<Vec<PathBuf>, String> {
    sync_sandbox_cloud_scoreboard_v08(repo_root, snap, &SandboxScoreboardExtrasV08::default())
}

pub fn sync_sandbox_cloud_scoreboard_v08(
    repo_root: &Path,
    snap: &SandboxScoreboardSnapshot,
    extras: &SandboxScoreboardExtrasV08,
) -> Result<Vec<PathBuf>, String> {
    sync_sandbox_cloud_scoreboard_v09(repo_root, snap, extras, None)
}

pub fn sync_sandbox_cloud_scoreboard_v09(
    repo_root: &Path,
    snap: &SandboxScoreboardSnapshot,
    extras: &SandboxScoreboardExtrasV08,
    master_opt: Option<&MasterCompletionReport>,
) -> Result<Vec<PathBuf>, String> {
    sync_sandbox_cloud_scoreboard_v16(repo_root, snap, extras, master_opt, None)
}

pub fn sync_sandbox_cloud_scoreboard_v16(
    repo_root: &Path,
    snap: &SandboxScoreboardSnapshot,
    extras: &SandboxScoreboardExtrasV08,
    master_opt: Option<&MasterCompletionReport>,
    deck_html_opt: Option<&str>,
) -> Result<Vec<PathBuf>, String> {
    let html = render_cloud_build_scoreboard_html_v16(snap, extras, master_opt, deck_html_opt);
    let targets = discover_preview_html_targets(repo_root);
    let mut written = Vec::with_capacity(targets.len());
    for target in targets {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&target, html.as_bytes()).map_err(|e| e.to_string())?;
        written.push(target);
    }
    Ok(written)
}
