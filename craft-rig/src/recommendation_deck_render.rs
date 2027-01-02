// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `CraftRig v1.6.0` Recommendation Deck Renderers (`Markdown`, `JSON`, `Session Report` appendix,
//! zero-JS `CLOUD_BUILD_SCOREBOARD.html` cards, and terminal stdout printer, `<= 24 KiB`).

use crate::autopilot_gearbox::escape_json;
use crate::recommendation_deck::{
    RECOMMENDATIONS_JSON_REL, RECOMMENDATIONS_MD_REL, RecommendationDeck,
};
use crate::sandbox_scoreboard::html_escape;
use std::fs;
use std::path::Path;

/// Renders the standalone Markdown ledger persisted at `craft-rig/RECOMMENDATIONS.md`.
pub fn render_recommendations_markdown(deck: &RecommendationDeck) -> String {
    let mut md = String::with_capacity(8192);
    md.push_str(&format!(
        "# CraftRig Live Recommendations & All Stage Choices (`{}`)\n\n",
        deck.project_name
    ));
    md.push_str(&format!(
        "- **Master Progress**: `{}` (`{}/{}` verified units) | **Remaining Debt**: `{}` | **Est. 1-Hour Shifts Left**: `{}`\n",
        deck.progress_display,
        deck.completed_units,
        deck.total_units,
        deck.remaining_debt,
        deck.shifts_remaining
    ));
    md.push_str(&format!(
        "- **Primary Recommendation**: **`[Slot {}]` ({}) {}**\n",
        deck.recommended_slot, deck.recommended_badge, deck.recommended_headline
    ));
    md.push_str(&format!(
        "- **Rationale**: {}\n\n",
        deck.recommended_rationale
    ));

    md.push_str("## All Stage Choices (`[Slot 1]` .. `[Slot 7]`)\n\n");
    for ch in &deck.choices {
        let star = if ch.is_recommended {
            " ★ RECOMMENDED"
        } else {
            ""
        };
        md.push_str(&format!(
            "### `[Slot {}]`{star} — {} ({})\n\n```text\n{}\n```\n\n",
            ch.slot, ch.headline, ch.badge, ch.copy_paste_prompt
        ));
    }

    md.push_str("## Recommendations Across Every CraftRig Run\n\n");
    for (idx, grp) in deck.run_groups.iter().enumerate() {
        md.push_str(&format!(
            "### {}. `{}` ({})\n\n",
            idx + 1,
            grp.run_name,
            grp.scope_label
        ));
        for item in &grp.items {
            md.push_str(&format!(
                "- **{}**: {} (`{}`)\n",
                item.title, item.detail, item.command
            ));
        }
        md.push('\n');
    }
    md
}

/// Renders the compact appendix appended to `craft-rig/SESSION_REPORT.md` so the session report
/// always displays the Recommended Next Stage, all 7 stage choices, and per-run recommendations.
pub fn render_session_report_recommendations_appendix(deck: &RecommendationDeck) -> String {
    let mut md = String::with_capacity(4096);
    md.push_str("\n## Recommended Next Stage & All 7 Stage Choices\n\n");
    md.push_str(&format!(
        "- **★ Recommended Next**: `[Slot {}]` ({}) {}\n",
        deck.recommended_slot, deck.recommended_badge, deck.recommended_headline
    ));
    md.push_str(&format!("- **Why**: {}\n", deck.recommended_rationale));
    md.push_str(&format!(
        "- **Full Ledger**: `{RECOMMENDATIONS_MD_REL}` & `{RECOMMENDATIONS_JSON_REL}`\n\n"
    ));
    for ch in &deck.choices {
        let tag = if ch.is_recommended {
            " ★ RECOMMENDED"
        } else {
            ""
        };
        md.push_str(&format!(
            "- **`[Slot {}]`{tag}** (`{}`): {}\n",
            ch.slot, ch.badge, ch.headline
        ));
    }
    md.push_str("\n## Per-Run CraftRig Recommendations\n\n");
    for grp in &deck.run_groups {
        md.push_str(&format!("### `{}` — {}\n\n", grp.run_name, grp.scope_label));
        for item in &grp.items {
            md.push_str(&format!(
                "- **{}**: {} (`{}`)\n",
                item.title, item.detail, item.command
            ));
        }
        md.push('\n');
    }
    md
}

/// Renders machine-readable JSON persisted at `craft-rig/state/RECOMMENDATIONS.json`.
pub fn render_recommendations_json(deck: &RecommendationDeck) -> String {
    let choices_json: Vec<String> = deck
        .choices
        .iter()
        .map(|c| {
            format!(
                "    {{\"slot\": {}, \"recommended\": {}, \"badge\": \"{}\", \"headline\": \"{}\", \"copy_paste_prompt\": \"{}\"}}",
                c.slot,
                c.is_recommended,
                escape_json(&c.badge),
                escape_json(&c.headline),
                escape_json(&c.copy_paste_prompt)
            )
        })
        .collect();
    let groups_json: Vec<String> = deck
        .run_groups
        .iter()
        .map(|g| {
            let items_json: Vec<String> = g
                .items
                .iter()
                .map(|it| {
                    format!(
                        "        {{\"title\": \"{}\", \"detail\": \"{}\", \"command\": \"{}\"}}",
                        escape_json(&it.title),
                        escape_json(&it.detail),
                        escape_json(&it.command)
                    )
                })
                .collect();
            format!(
                "    {{\n      \"run_name\": \"{}\",\n      \"scope_label\": \"{}\",\n      \"items\": [\n{}\n      ]\n    }}",
                escape_json(&g.run_name),
                escape_json(&g.scope_label),
                items_json.join(",\n")
            )
        })
        .collect();
    format!(
        "{{\n  \"schema_version\": \"craftrig.recommendations_deck.v1\",\n  \"project_name\": \"{}\",\n  \"progress_display\": \"{}\",\n  \"completed_units\": {},\n  \"total_units\": {},\n  \"remaining_debt\": {},\n  \"shifts_remaining\": {},\n  \"recommended_slot\": {},\n  \"recommended_badge\": \"{}\",\n  \"recommended_headline\": \"{}\",\n  \"recommended_rationale\": \"{}\",\n  \"choices\": [\n{}\n  ],\n  \"run_groups\": [\n{}\n  ]\n}}\n",
        escape_json(&deck.project_name),
        escape_json(&deck.progress_display),
        deck.completed_units,
        deck.total_units,
        deck.remaining_debt,
        deck.shifts_remaining,
        deck.recommended_slot,
        escape_json(&deck.recommended_badge),
        escape_json(&deck.recommended_headline),
        escape_json(&deck.recommended_rationale),
        choices_json.join(",\n"),
        groups_json.join(",\n")
    )
}

/// Renders zero-JS WCAG-AAA HTML cards embedding ALL 7 stage choices and all 6 per-run
/// recommendation groups directly inside `craft-rig/CLOUD_BUILD_SCOREBOARD.html`.
pub fn render_recommendation_deck_html_section(deck: &RecommendationDeck) -> String {
    let mut out = String::with_capacity(6144);
    out.push_str(
        r#"    <section class="deck-wrap" aria-label="All CraftRig Stage Choices and Recommendations">
      <h2 class="deck-h2">All Stage Choices (<code>[Slot 1]</code> &ndash; <code>[Slot 7]</code>)</h2>
      <div class="choice-list">
"#,
    );
    for ch in &deck.choices {
        let cls = if ch.is_recommended {
            "choice-card choice-rec"
        } else {
            "choice-card"
        };
        let badge_pill = if ch.is_recommended {
            r#"<span class="pill" style="background:#0369a1;color:#f0f9ff">&#9733; RECOMMENDED</span> "#
        } else {
            ""
        };
        out.push_str(&format!(
            r#"        <div class="{cls}">
          <div class="choice-head">
            <span>{badge_pill}<code>[Slot {slot}]</code> <strong>{head}</strong></span>
            <span class="choice-badge">{badge}</span>
          </div>
          <details class="choice-prompt">
            <summary>Show copy-paste prompt for Slot {slot}</summary>
            <pre><code>{prompt}</code></pre>
          </details>
        </div>
"#,
            cls = cls,
            badge_pill = badge_pill,
            slot = ch.slot,
            head = html_escape(&ch.headline),
            badge = html_escape(&ch.badge),
            prompt = html_escape(&ch.copy_paste_prompt),
        ));
    }
    out.push_str(
        r#"      </div>
      <h2 class="deck-h2">Live Recommendations Across Every CraftRig Run</h2>
      <div class="run-grid">
"#,
    );
    for grp in &deck.run_groups {
        out.push_str(&format!(
            r#"        <article class="run-card">
          <div class="run-title"><code>{run}</code></div>
          <div class="run-scope">{scope}</div>
          <ul class="run-ul">
"#,
            run = html_escape(&grp.run_name),
            scope = html_escape(&grp.scope_label),
        ));
        for item in &grp.items {
            out.push_str(&format!(
                r#"            <li><strong>{title}:</strong> {detail}<div class="run-cmd"><code>{cmd}</code></div></li>
"#,
                title = html_escape(&item.title),
                detail = html_escape(&item.detail),
                cmd = html_escape(&item.command),
            ));
        }
        out.push_str("          </ul>\n        </article>\n");
    }
    out.push_str("      </div>\n    </section>\n");
    out
}

/// Persists `craft-rig/RECOMMENDATIONS.md` and `craft-rig/state/RECOMMENDATIONS.json` on disk.
pub fn sync_recommendation_deck_artifacts(
    repo_root: &Path,
    deck: &RecommendationDeck,
) -> Result<(), String> {
    let md_path = repo_root.join(RECOMMENDATIONS_MD_REL);
    if let Some(parent) = md_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&md_path, render_recommendations_markdown(deck).as_bytes())
        .map_err(|e| e.to_string())?;

    let json_path = repo_root.join(RECOMMENDATIONS_JSON_REL);
    if let Some(parent) = json_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&json_path, render_recommendations_json(deck).as_bytes())
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Prints the full multi-run recommendation deck and all 7 choices to terminal stdout.
pub fn print_full_recommendation_deck(deck: &RecommendationDeck) {
    println!("========================================================================");
    println!(
        "CRAFT-RIG ALWAYS-ON RECOMMENDATION DECK & ALL 7 CHOICES (`{}`)",
        deck.project_name
    );
    println!(
        "  PROGRESS         : {} ({}/{} units | remaining_debt={} | est_shifts={})",
        deck.progress_display,
        deck.completed_units,
        deck.total_units,
        deck.remaining_debt,
        deck.shifts_remaining
    );
    println!(
        "  ★ RECOMMENDED    : [Slot {}] ({}) {}",
        deck.recommended_slot, deck.recommended_badge, deck.recommended_headline
    );
    println!("  WHY THIS NEXT    : {}", deck.recommended_rationale);
    println!(
        "  PROJECT LEDGERS  : `{RECOMMENDATIONS_MD_REL}` + `{RECOMMENDATIONS_JSON_REL}` + `craft-rig/CLOUD_BUILD_SCOREBOARD.html`"
    );
    println!("------------------------------------------------------------------------");
    println!("ALL STAGE CHOICES ([Slot 1]..[Slot 7]):");
    for ch in &deck.choices {
        let star = if ch.is_recommended {
            " * RECOMMENDED"
        } else {
            ""
        };
        println!("  [{}]{star} ({}) {}", ch.slot, ch.badge, ch.headline);
    }
    println!("------------------------------------------------------------------------");
    println!("RECOMMENDATIONS FOR EVERY CRAFT-RIG RUN:");
    for (idx, grp) in deck.run_groups.iter().enumerate() {
        println!("  {}. `{}` — {}", idx + 1, grp.run_name, grp.scope_label);
        for item in &grp.items {
            println!("     - {}: {}", item.title, item.detail);
            println!("       cmd: {}", item.command);
        }
    }
    println!("========================================================================");
}
