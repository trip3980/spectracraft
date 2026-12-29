#![forbid(unsafe_code)]
//! CraftRig (`craft-rig` `v0.9.0`): Continuous 1-Hour (`< 4 GiB` RAM) Convergence Engine,
//! Master Completion Thermometer, Mandatory Hourly Session Reporter, Locked-Oracle False-Green
//! Referee, Rotating Multi-File Shopkeeper Planner, & Native `egui 0.36` GUI Gate.

pub mod autopilot_gearbox;
pub mod autopilot_runner;
pub mod brand_migrator;
pub mod config_and_json;
pub mod container_diet;
pub mod cruncher_and_scheduler;
pub mod discipline_compiler;
pub mod lexer_and_tidy;
pub mod master_completion_ledger;
pub mod sandbox_scoreboard;
pub mod sha256;
pub mod shopkeeper_and_clipboard;
pub mod ui_contract_referee;

#[cfg(test)]
mod tests_v01_v05;
#[cfg(test)]
mod tests_v06;
#[cfg(test)]
mod tests_v07_v08;
#[cfg(test)]
mod tests_v09;
