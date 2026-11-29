//! Playback transport controller for the native GPUI desktop workstation.
//!
//! Owns the authoritative playback clock via `spectracraft_mono::platform::AudioPlayback`
//! (`rodio` / `cpal`) rather than advancing the playhead with UI timers.
//! Handles unavailable OS audio output devices honestly without panicking so headless
//! environments and CI runs remain deterministic.

use spectracraft_mono::app_session::{ArtifactId, AudioArtifact};
use spectracraft_mono::platform::AudioPlayback;
use std::sync::Arc;

/// Resolve ordered, duration-safe playback bounds `[start_s, end_opt]` without panicking
/// even when a previous selection exceeds a shorter active artifact's duration (Audit R15).
pub fn resolve_playback_window(
    duration: f64,
    cursor_secs: f64,
    selection: Option<[f64; 2]>,
) -> (f64, Option<f64>) {
    let safe_dur = if duration.is_finite() && duration > 0.0 {
        duration
    } else {
        0.0
    };
    if let Some([a, b]) = selection {
        if a.is_finite() && b.is_finite() {
            let lo = a.min(b).clamp(0.0, safe_dur);
            let hi = a.max(b).clamp(lo, safe_dur);
            if hi > lo + 0.01 {
                return (lo, Some(hi));
            }
        }
    }
    let s = if !cursor_secs.is_finite() || cursor_secs >= (safe_dur - 0.02).max(0.0) {
        0.0
    } else {
        cursor_secs.clamp(0.0, safe_dur)
    };
    (s, None)
}

/// Authoritative transport state for the GPUI workstation.
#[derive(Default)]
pub struct TransportController {
    active: Option<AudioPlayback>,
    active_artifact_id: Option<ArtifactId>,
    cursor_secs: f64,
}

impl TransportController {
    pub fn is_playing(&self) -> bool {
        self.active
            .as_ref()
            .map(|p| !p.is_finished())
            .unwrap_or(false)
    }

    /// Immutable artifact ID currently loaded into the audio output stream, if playing.
    pub fn active_artifact_id(&self) -> Option<ArtifactId> {
        if self.is_playing() {
            self.active_artifact_id
        } else {
            None
        }
    }

    /// Reconcile active playback when the displayed/accepted revision changes (e.g. Undo,
    /// Stage 1/2 completion, or source swap) so audible and displayed revisions never diverge (R15).
    pub fn reconcile_displayed_artifact(&mut self, displayed_id: Option<ArtifactId>) -> bool {
        if self.is_playing() && self.active_artifact_id != displayed_id {
            let _ = self.stop();
            return true;
        }
        false
    }

    /// Authoritative playhead position in seconds (derived from audio device clock while playing).
    pub fn position_secs(&mut self, duration_secs: f64) -> f64 {
        let safe_dur = if duration_secs.is_finite() && duration_secs > 0.0 {
            duration_secs
        } else {
            0.0
        };
        if let Some(play) = &self.active {
            if play.is_finished() {
                if let Some(done) = self.active.take() {
                    let final_pos = done.stop(safe_dur);
                    self.cursor_secs = if final_pos.is_finite() {
                        final_pos.clamp(0.0, safe_dur)
                    } else {
                        safe_dur
                    };
                }
                self.active_artifact_id = None;
            } else {
                let pos = play.position_secs();
                if pos.is_finite() {
                    self.cursor_secs = pos.clamp(0.0, safe_dur);
                }
            }
        }
        self.cursor_secs
    }

    /// Set cursor position explicitly (stops active stream if playing; restarts if desired by caller).
    pub fn seek(&mut self, secs: f64, duration_secs: f64) {
        let safe_dur = if duration_secs.is_finite() && duration_secs > 0.0 {
            duration_secs
        } else {
            0.0
        };
        let clamped = if secs.is_finite() {
            secs.clamp(0.0, safe_dur)
        } else {
            0.0
        };
        if let Some(play) = self.active.take() {
            let _ = play.stop(clamped);
        }
        self.active_artifact_id = None;
        self.cursor_secs = clamped;
    }

    /// Stop active audio playback and retain the authoritative stop position.
    pub fn stop(&mut self) -> f64 {
        if let Some(play) = self.active.take() {
            let pos = play.stop(self.cursor_secs);
            self.cursor_secs = pos;
        }
        self.active_artifact_id = None;
        self.cursor_secs
    }

    /// Start playback of `artifact` from the current cursor position (or `range` if provided).
    /// Returns `Ok(())` when the native OS audio stream started, or an honest error message when
    /// no audio output device is available.
    pub fn play_artifact(
        &mut self,
        artifact: &Arc<AudioArtifact>,
        selection: Option<[f64; 2]>,
    ) -> Result<(), String> {
        self.stop();
        let rate = artifact.sample_rate;
        let duration = artifact.duration_s();
        let (start_s, end_opt) = resolve_playback_window(duration, self.cursor_secs, selection);
        let start_sample = ((start_s * f64::from(rate)).round() as usize).min(artifact.frames);
        let end_sample =
            end_opt.map(|e| ((e * f64::from(rate)).round() as usize).min(artifact.frames));

        match AudioPlayback::play_mono_slice(
            rate,
            &artifact.samples,
            start_sample,
            end_sample,
            start_s,
        ) {
            Ok(playback) => {
                self.cursor_secs = start_s;
                self.active = Some(playback);
                self.active_artifact_id = Some(artifact.id);
                Ok(())
            }
            Err(err) => Err(format!("Audio output unavailable ({err})")),
        }
    }

    /// Toggle play/pause on the currently displayed artifact.
    pub fn toggle(
        &mut self,
        artifact: Option<&Arc<AudioArtifact>>,
        selection: Option<[f64; 2]>,
    ) -> Result<bool, String> {
        if self.is_playing() {
            self.stop();
            return Ok(false);
        }
        let Some(art) = artifact else {
            return Err("No audio artifact loaded for the selected take".to_owned());
        };
        self.play_artifact(art, selection)?;
        Ok(true)
    }
}

impl Drop for TransportController {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_beyond_artifact_duration_clamps_without_panic() {
        // Audit R15 reproduction: 1.0 s clip with selection [1.2, 1.5] must not panic.
        let (start, end) = resolve_playback_window(1.0, 0.25, Some([1.2, 1.5]));
        assert!((start - 0.25).abs() < 1e-9);
        assert!(end.is_none());

        // Overlapping selection [0.6, 1.5] clamps cleanly to [0.6, 1.0].
        let (start2, end2) = resolve_playback_window(1.0, 0.0, Some([0.6, 1.5]));
        assert!((start2 - 0.6).abs() < 1e-9);
        assert_eq!(end2, Some(1.0));

        // Reversed selection [0.8, 0.2] normalizes to [0.2, 0.8].
        let (start3, end3) = resolve_playback_window(1.0, 0.0, Some([0.8, 0.2]));
        assert!((start3 - 0.2).abs() < 1e-9);
        assert_eq!(end3, Some(0.8));
    }
}
