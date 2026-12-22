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
    if let Some([a, b]) = selection
        && a.is_finite()
        && b.is_finite()
    {
        let lo = a.min(b).clamp(0.0, safe_dur);
        let hi = a.max(b).clamp(lo, safe_dur);
        if hi > lo + 0.01 {
            return (lo, Some(hi));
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
    saved_full_take_cursor_secs: Option<f64>,
    last_audition_request: Option<(ArtifactId, [f64; 2])>,
}

impl TransportController {
    pub fn is_playing(&self) -> bool {
        self.active.as_ref().is_some_and(|p| !p.is_finished())
    }

    pub fn cursor_secs(&self) -> f64 {
        self.cursor_secs
    }

    pub fn last_audition_request(&self) -> Option<(ArtifactId, [f64; 2])> {
        self.last_audition_request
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
                    if let Some(saved) = self.saved_full_take_cursor_secs.take() {
                        self.cursor_secs = saved.clamp(0.0, safe_dur);
                    } else {
                        self.cursor_secs = if final_pos.is_finite() {
                            final_pos.clamp(0.0, safe_dur)
                        } else {
                            safe_dur
                        };
                    }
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

    /// Set cursor position explicitly (stops active stream if playing; clears any saved audition cursor).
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
        self.saved_full_take_cursor_secs = None;
        if let Some(play) = self.active.take() {
            let _ = play.stop(clamped);
        }
        self.active_artifact_id = None;
        self.cursor_secs = clamped;
    }

    /// Stop active audio playback and retain the authoritative stop position
    /// (or restore the full-take cursor if stopping a bounded note/region audition).
    pub fn stop(&mut self) -> f64 {
        if let Some(play) = self.active.take() {
            let pos = play.stop(self.cursor_secs);
            if let Some(saved) = self.saved_full_take_cursor_secs.take() {
                self.cursor_secs = saved;
            } else {
                self.cursor_secs = pos;
            }
        } else if let Some(saved) = self.saved_full_take_cursor_secs.take() {
            self.cursor_secs = saved;
        }
        self.active_artifact_id = None;
        self.cursor_secs
    }

    fn start_stream_guarded(
        rate: u32,
        samples: &[f32],
        start_sample: usize,
        end_sample: Option<usize>,
        start_s: f64,
    ) -> Result<AudioPlayback, String> {
        #[cfg(all(test, target_os = "windows"))]
        {
            let _ = (rate, samples, start_sample, end_sample, start_s);
            Err("Audio output skipped in headless Windows unit tests".to_owned())
        }
        #[cfg(not(all(test, target_os = "windows")))]
        {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                AudioPlayback::play_mono_slice(rate, samples, start_sample, end_sample, start_s)
            })) {
                Ok(Ok(playback)) => Ok(playback),
                Ok(Err(err)) => Err(format!("Audio output unavailable ({err})")),
                Err(_) => Err("Audio output driver panicked during initialization".to_owned()),
            }
        }
    }

    /// Start playback of `artifact` from the current cursor position (or `selection` if provided).
    /// Returns `Ok(())` when the native OS audio stream started, or an honest error message when
    /// no audio output device is available.
    pub fn play_artifact(
        &mut self,
        artifact: &Arc<AudioArtifact>,
        selection: Option<[f64; 2]>,
    ) -> Result<(), String> {
        self.saved_full_take_cursor_secs = None;
        self.stop();
        let rate = artifact.sample_rate;
        let duration = artifact.duration_s();
        let (start_s, end_opt) = resolve_playback_window(duration, self.cursor_secs, selection);
        let start_sample = ((start_s * f64::from(rate)).round() as usize).min(artifact.frames);
        let end_sample =
            end_opt.map(|e| ((e * f64::from(rate)).round() as usize).min(artifact.frames));

        let playback =
            Self::start_stream_guarded(rate, &artifact.samples, start_sample, end_sample, start_s)?;
        self.cursor_secs = start_s;
        self.active = Some(playback);
        self.active_artifact_id = Some(artifact.id);
        Ok(())
    }

    /// Audition a bounded `[start_s, end_s]` note or region span on `artifact` while preserving
    /// the engineer's full-take cursor position on completion, stop, or headless audio unavailability.
    pub fn audition_span(
        &mut self,
        artifact: &Arc<AudioArtifact>,
        span_s: [f64; 2],
    ) -> Result<(), String> {
        let prior_cursor = self.saved_full_take_cursor_secs.unwrap_or(self.cursor_secs);
        if let Some(play) = self.active.take() {
            let _ = play.stop(prior_cursor);
        }
        self.active_artifact_id = None;

        let duration = artifact.duration_s();
        if !span_s[0].is_finite() || !span_s[1].is_finite() || duration <= 0.0 {
            self.cursor_secs = prior_cursor;
            return Err("Invalid audition time span".to_owned());
        }
        let lo = span_s[0].min(span_s[1]).clamp(0.0, duration);
        let hi = span_s[0].max(span_s[1]).clamp(lo, duration);
        if hi <= lo + 0.005 {
            self.cursor_secs = prior_cursor;
            return Err("Audition span is shorter than 5 ms or outside take bounds".to_owned());
        }
        self.last_audition_request = Some((artifact.id, [lo, hi]));
        self.saved_full_take_cursor_secs = Some(prior_cursor);

        let rate = artifact.sample_rate;
        let start_sample = ((lo * f64::from(rate)).round() as usize).min(artifact.frames);
        let end_sample = ((hi * f64::from(rate)).round() as usize).min(artifact.frames);

        match Self::start_stream_guarded(
            rate,
            &artifact.samples,
            start_sample,
            Some(end_sample),
            lo,
        ) {
            Ok(playback) => {
                self.cursor_secs = lo;
                self.active = Some(playback);
                self.active_artifact_id = Some(artifact.id);
                Ok(())
            }
            Err(err) => {
                self.saved_full_take_cursor_secs = None;
                self.cursor_secs = prior_cursor;
                Err(err)
            }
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
    use spectracraft_mono::app_session::AudioOrigin;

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

    #[test]
    fn note_and_region_audition_preserves_full_take_cursor() {
        let mut tc = TransportController::default();
        let art = Arc::new(
            AudioArtifact::new_mono(
                77,
                AudioOrigin::Stage1Dry,
                48_000,
                vec![0.05_f32; 96_000],
                None,
                "cfg".into(),
            )
            .unwrap(),
        );
        tc.seek(1.37, art.duration_s());
        assert!((tc.cursor_secs() - 1.37).abs() < 1e-9);

        let res = tc.audition_span(&art, [0.25, 0.65]);
        assert_eq!(tc.last_audition_request(), Some((77, [0.25, 0.65])));
        if res.is_ok() {
            let restored = tc.stop();
            assert!((restored - 1.37).abs() < 1e-9);
        } else {
            assert!((tc.cursor_secs() - 1.37).abs() < 1e-9);
        }
    }
}
