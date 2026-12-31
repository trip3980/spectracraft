// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Playback transport controller for the native egui 0.36 desktop workstation.
//!
//! Owns the authoritative playback clock via `vectracraft_mono::platform::AudioPlayback`
//! (`rodio` / `cpal`) rather than advancing the playhead with UI timers.
//! Handles unavailable OS audio output devices honestly without panicking so headless
//! environments and CI runs remain deterministic.

#![forbid(unsafe_code)]

use std::sync::Arc;
use vectracraft_mono::app_session::{
    ArtifactId, AudioArtifact, ChannelDomain, ChannelEditTarget, StereoMonitorRoute,
};
use vectracraft_mono::book_priors::CachedHdrVectorStems;
#[cfg(not(feature = "os-audio-dialogs"))]
use vectracraft_mono::platform::AtomicRealtimeSliderBus;
#[cfg(feature = "os-audio-dialogs")]
use vectracraft_mono::platform::{AtomicRealtimeSliderBus, AudioPlayback};

#[cfg(not(feature = "os-audio-dialogs"))]
struct AudioPlayback;

#[cfg(not(feature = "os-audio-dialogs"))]
impl AudioPlayback {
    fn is_finished(&self) -> bool {
        true
    }
    fn position_secs(&self) -> f64 {
        0.0
    }
    fn stop(self, fallback: f64) -> f64 {
        fallback
    }
    fn play_mono_slice(
        _sample_rate: u32,
        _samples: &[f32],
        _start_sample: usize,
        _end_sample: Option<usize>,
        _started_at: f64,
    ) -> Result<Self, String> {
        Err("OS audio hardware disabled in headless container build".to_owned())
    }
    #[allow(clippy::too_many_arguments)]
    fn play_routed_stereo_slice(
        _sample_rate: u32,
        _left_samples: &[f32],
        _right_samples: Option<&[f32]>,
        _start_sample: usize,
        _end_sample: Option<usize>,
        _started_at: f64,
        _domain: ChannelDomain,
        _target: ChannelEditTarget,
        _route: StereoMonitorRoute,
        _band_hz: Option<[f64; 2]>,
    ) -> Result<Self, String> {
        Err("OS audio hardware disabled in headless container build".to_owned())
    }
    fn play_live_vector_stems_slice(
        _stems: Arc<CachedHdrVectorStems>,
        _bus: Arc<AtomicRealtimeSliderBus>,
        _start_sample: usize,
        _end_sample: Option<usize>,
        _started_at: f64,
    ) -> Result<Self, String> {
        Err("OS audio hardware disabled in headless container build".to_owned())
    }
}

/// Tuple carrying `(basis_artifact_id, pre_split_vector_stems, lock_free_slider_bus)` for live streaming.
pub type LiveStemStreamBundle = (
    ArtifactId,
    Arc<CachedHdrVectorStems>,
    Arc<AtomicRealtimeSliderBus>,
);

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

/// Pure reconciliation decision for whether an active transport stream remains valid
/// when the displayed artifact or live vector-stem basis changes.
pub fn should_keep_active_stream(
    active_artifact_id: Option<ArtifactId>,
    active_live_basis_id: Option<ArtifactId>,
    displayed_id: Option<ArtifactId>,
    live_basis_id: Option<ArtifactId>,
) -> bool {
    if displayed_id.is_some()
        && active_live_basis_id.is_some()
        && active_live_basis_id == live_basis_id
    {
        return true;
    }
    active_artifact_id == displayed_id
}

/// Authoritative transport state for the GPUI workstation.
#[derive(Default)]
pub struct TransportController {
    active: Option<AudioPlayback>,
    active_artifact_id: Option<ArtifactId>,
    active_live_stem_basis_id: Option<ArtifactId>,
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
        self.reconcile_displayed_or_live_basis(displayed_id, None)
    }

    /// Reconcile active playback while allowing gapless live vector-stem streaming across
    /// real-time slider scrubs as long as `live_basis_id` matches the active stream's stem basis.
    pub fn reconcile_displayed_or_live_basis(
        &mut self,
        displayed_id: Option<ArtifactId>,
        live_basis_id: Option<ArtifactId>,
    ) -> bool {
        if !self.is_playing() {
            return false;
        }
        if should_keep_active_stream(
            self.active_artifact_id,
            self.active_live_stem_basis_id,
            displayed_id,
            live_basis_id,
        ) {
            self.active_artifact_id = displayed_id;
            return false;
        }
        let _ = self.stop();
        true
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
                        self.cursor_secs = if saved.is_finite() {
                            saved.clamp(0.0, safe_dur)
                        } else {
                            0.0
                        };
                    } else {
                        self.cursor_secs = if final_pos.is_finite() {
                            final_pos.clamp(0.0, safe_dur)
                        } else {
                            safe_dur
                        };
                    }
                }
                self.active_artifact_id = None;
                self.active_live_stem_basis_id = None;
            } else {
                let pos = play.position_secs();
                if pos.is_finite() {
                    self.cursor_secs = pos.clamp(0.0, safe_dur);
                }
            }
        } else {
            self.cursor_secs = if self.cursor_secs.is_finite() {
                self.cursor_secs.clamp(0.0, safe_dur)
            } else {
                0.0
            };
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
        self.active_live_stem_basis_id = None;
        self.cursor_secs = clamped;
    }

    /// Stop active audio playback and retain the authoritative stop position
    /// (or restore the full-take cursor if stopping a bounded note/region audition).
    pub fn stop(&mut self) -> f64 {
        let sanitize = |v: f64| {
            if v.is_finite() && v >= 0.0 { v } else { 0.0 }
        };
        let fallback = sanitize(self.cursor_secs);
        if let Some(play) = self.active.take() {
            let pos = play.stop(fallback);
            if let Some(saved) = self.saved_full_take_cursor_secs.take() {
                self.cursor_secs = sanitize(saved);
            } else {
                self.cursor_secs = sanitize(pos);
            }
        } else if let Some(saved) = self.saved_full_take_cursor_secs.take() {
            self.cursor_secs = sanitize(saved);
        } else {
            self.cursor_secs = fallback;
        }
        self.active_artifact_id = None;
        self.active_live_stem_basis_id = None;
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

    fn start_live_stems_guarded(
        stems: Arc<CachedHdrVectorStems>,
        bus: Arc<AtomicRealtimeSliderBus>,
        start_sample: usize,
        end_sample: Option<usize>,
        start_s: f64,
    ) -> Result<AudioPlayback, String> {
        #[cfg(all(test, target_os = "windows"))]
        {
            let _ = (stems, bus, start_sample, end_sample, start_s);
            Err("Audio output skipped in headless Windows unit tests".to_owned())
        }
        #[cfg(not(all(test, target_os = "windows")))]
        {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                AudioPlayback::play_live_vector_stems_slice(
                    stems,
                    bus,
                    start_sample,
                    end_sample,
                    start_s,
                )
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
        let rate = artifact.sample_rate.clamp(8_000, 384_000);
        let duration = artifact.duration_s();
        let (start_s, end_opt) = resolve_playback_window(duration, self.cursor_secs, selection);
        let avail_frames = artifact.frames.min(artifact.samples.len());
        let start_sample = ((start_s * f64::from(rate)).round() as usize).min(avail_frames);
        let end_sample = end_opt.map(|e| {
            let raw = ((e * f64::from(rate)).round() as usize).min(avail_frames);
            if start_sample < avail_frames {
                raw.max(start_sample + 1).min(avail_frames)
            } else {
                raw
            }
        });

        let playback = if artifact.is_true_stereo() {
            Self::start_routed_stereo_guarded(
                rate,
                &artifact.samples,
                artifact.right_samples.as_deref(),
                start_sample,
                end_sample,
                start_s,
                ChannelDomain::LeftRight,
                ChannelEditTarget::StereoLinked,
                StereoMonitorRoute::TrueStereo,
                None,
            )?
        } else {
            Self::start_stream_guarded(rate, &artifact.samples, start_sample, end_sample, start_s)?
        };
        self.cursor_secs = start_s;
        self.active = Some(playback);
        self.active_artifact_id = Some(artifact.id);
        self.active_live_stem_basis_id = None;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn start_routed_stereo_guarded(
        rate: u32,
        left_samples: &[f32],
        right_samples: Option<&[f32]>,
        start_sample: usize,
        end_sample: Option<usize>,
        start_s: f64,
        domain: ChannelDomain,
        target: ChannelEditTarget,
        route: StereoMonitorRoute,
        band_hz: Option<[f64; 2]>,
    ) -> Result<AudioPlayback, String> {
        #[cfg(all(test, target_os = "windows"))]
        {
            let _ = (
                rate,
                left_samples,
                right_samples,
                start_sample,
                end_sample,
                start_s,
                domain,
                target,
                route,
                band_hz,
            );
            Err("Audio output skipped in headless Windows unit tests".to_owned())
        }
        #[cfg(not(all(test, target_os = "windows")))]
        {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                AudioPlayback::play_routed_stereo_slice(
                    rate,
                    left_samples,
                    right_samples,
                    start_sample,
                    end_sample,
                    start_s,
                    domain,
                    target,
                    route,
                    band_hz,
                )
            })) {
                Ok(Ok(playback)) => Ok(playback),
                Ok(Err(err)) => Err(format!("Audio output unavailable ({err})")),
                Err(_) => Err("Audio output driver panicked during initialization".to_owned()),
            }
        }
    }

    /// Play `artifact` through the stereo/solo/mono-check monitor router (`TrueStereo`, `Center Solo`, `Mono Check`).
    pub fn play_routed_stereo_artifact(
        &mut self,
        artifact: &Arc<AudioArtifact>,
        selection: Option<[f64; 2]>,
        domain: ChannelDomain,
        target: ChannelEditTarget,
        route: StereoMonitorRoute,
    ) -> Result<(), String> {
        self.saved_full_take_cursor_secs = None;
        self.stop();
        let rate = artifact.sample_rate.clamp(8_000, 384_000);
        let duration = artifact.duration_s();
        let (start_s, end_opt) = resolve_playback_window(duration, self.cursor_secs, selection);
        let avail_frames = artifact.frames.min(artifact.samples.len());
        let start_sample = ((start_s * f64::from(rate)).round() as usize).min(avail_frames);
        let end_sample = end_opt.map(|e| {
            let raw = ((e * f64::from(rate)).round() as usize).min(avail_frames);
            if start_sample < avail_frames {
                raw.max(start_sample + 1).min(avail_frames)
            } else {
                raw
            }
        });
        let playback = Self::start_routed_stereo_guarded(
            rate,
            &artifact.samples,
            artifact.right_samples.as_deref(),
            start_sample,
            end_sample,
            start_s,
            domain,
            target,
            route,
            None,
        )?;
        self.cursor_secs = start_s;
        self.active = Some(playback);
        self.active_artifact_id = Some(artifact.id);
        self.active_live_stem_basis_id = None;
        Ok(())
    }

    /// Audition a 2-D `[t0..t1] × [f0..f1]` box through the stereo/center-solo router while preserving cursor.
    pub fn audition_routed_stereo_span(
        &mut self,
        artifact: &Arc<AudioArtifact>,
        span_s: [f64; 2],
        domain: ChannelDomain,
        target: ChannelEditTarget,
        route: StereoMonitorRoute,
        band_hz: Option<[f64; 2]>,
    ) -> Result<(), String> {
        let duration = artifact.duration_s();
        let safe_dur = if duration.is_finite() && duration > 0.0 {
            duration
        } else {
            0.0
        };
        let raw_prior = self.saved_full_take_cursor_secs.unwrap_or(self.cursor_secs);
        let prior_cursor = if raw_prior.is_finite() {
            raw_prior.clamp(0.0, safe_dur)
        } else {
            0.0
        };
        if let Some(play) = self.active.take() {
            let _ = play.stop(prior_cursor);
        }
        self.active_artifact_id = None;
        self.active_live_stem_basis_id = None;
        if !span_s[0].is_finite() || !span_s[1].is_finite() || safe_dur <= 0.0 {
            self.cursor_secs = prior_cursor;
            return Err("Invalid audition time span".to_owned());
        }
        let lo = span_s[0].min(span_s[1]).clamp(0.0, safe_dur);
        let hi = span_s[0].max(span_s[1]).clamp(lo, safe_dur);
        if hi <= lo + 0.005 {
            self.cursor_secs = prior_cursor;
            return Err("Audition span is shorter than 5 ms or outside take bounds".to_owned());
        }
        self.last_audition_request = Some((artifact.id, [lo, hi]));
        self.saved_full_take_cursor_secs = Some(prior_cursor);

        let rate = artifact.sample_rate.clamp(8_000, 384_000);
        let avail_frames = artifact.frames.min(artifact.samples.len());
        let start_sample = ((lo * f64::from(rate)).round() as usize).min(avail_frames);
        let end_sample = Some(
            ((hi * f64::from(rate)).round() as usize)
                .clamp((start_sample + 1).min(avail_frames), avail_frames),
        );
        match Self::start_routed_stereo_guarded(
            rate,
            &artifact.samples,
            artifact.right_samples.as_deref(),
            start_sample,
            end_sample,
            lo,
            domain,
            target,
            route,
            band_hz,
        ) {
            Ok(playback) => {
                self.cursor_secs = lo;
                self.active = Some(playback);
                self.active_artifact_id = Some(artifact.id);
                Ok(())
            }
            Err(err) => {
                let _ = self.saved_full_take_cursor_secs.take();
                self.cursor_secs = prior_cursor;
                Err(err)
            }
        }
    }

    /// Start gapless live playback backed directly by `CachedHdrVectorStems` and
    /// `AtomicRealtimeSliderBus` so real-time slider scrubs mix in `< 5.4 ms` at 48 kHz
    /// without restarting the OS audio stream.
    pub fn play_live_vector_stems(
        &mut self,
        artifact: &Arc<AudioArtifact>,
        basis_artifact_id: ArtifactId,
        stems: Arc<CachedHdrVectorStems>,
        bus: Arc<AtomicRealtimeSliderBus>,
        selection: Option<[f64; 2]>,
    ) -> Result<(), String> {
        if stems.sample_rate != artifact.sample_rate || stems.len() != artifact.frames {
            return self.play_artifact(artifact, selection);
        }
        self.saved_full_take_cursor_secs = None;
        self.stop();
        let rate = artifact.sample_rate.clamp(8_000, 384_000);
        let duration = artifact.duration_s();
        let (start_s, end_opt) = resolve_playback_window(duration, self.cursor_secs, selection);
        let avail_frames = artifact.frames.min(artifact.samples.len()).min(stems.len());
        let start_sample = ((start_s * f64::from(rate)).round() as usize).min(avail_frames);
        let end_sample = end_opt.map(|e| {
            let raw = ((e * f64::from(rate)).round() as usize).min(avail_frames);
            if start_sample < avail_frames {
                raw.max(start_sample + 1).min(avail_frames)
            } else {
                raw
            }
        });

        let playback =
            Self::start_live_stems_guarded(stems, bus, start_sample, end_sample, start_s)?;
        self.cursor_secs = start_s;
        self.active = Some(playback);
        self.active_artifact_id = Some(artifact.id);
        self.active_live_stem_basis_id = Some(basis_artifact_id);
        Ok(())
    }

    /// Audition a bounded `[start_s, end_s]` note or region span on `artifact` while preserving
    /// the engineer's full-take cursor position on completion, stop, or headless audio unavailability.
    pub fn audition_span(
        &mut self,
        artifact: &Arc<AudioArtifact>,
        span_s: [f64; 2],
    ) -> Result<(), String> {
        let duration = artifact.duration_s();
        let safe_dur = if duration.is_finite() && duration > 0.0 {
            duration
        } else {
            0.0
        };
        let raw_prior = self.saved_full_take_cursor_secs.unwrap_or(self.cursor_secs);
        let prior_cursor = if raw_prior.is_finite() {
            raw_prior.clamp(0.0, safe_dur)
        } else {
            0.0
        };
        if let Some(play) = self.active.take() {
            let _ = play.stop(prior_cursor);
        }
        self.active_artifact_id = None;
        self.active_live_stem_basis_id = None;

        if !span_s[0].is_finite() || !span_s[1].is_finite() || safe_dur <= 0.0 {
            self.cursor_secs = prior_cursor;
            return Err("Invalid audition time span".to_owned());
        }
        let lo = span_s[0].min(span_s[1]).clamp(0.0, safe_dur);
        let hi = span_s[0].max(span_s[1]).clamp(lo, safe_dur);
        if hi <= lo + 0.005 {
            self.cursor_secs = prior_cursor;
            return Err("Audition span is shorter than 5 ms or outside take bounds".to_owned());
        }
        self.last_audition_request = Some((artifact.id, [lo, hi]));
        self.saved_full_take_cursor_secs = Some(prior_cursor);

        let rate = artifact.sample_rate.clamp(8_000, 384_000);
        let avail_frames = artifact.frames.min(artifact.samples.len());
        let start_sample = ((lo * f64::from(rate)).round() as usize).min(avail_frames);
        let end_sample = ((hi * f64::from(rate)).round() as usize)
            .max(start_sample.saturating_add(1))
            .min(avail_frames);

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
    #[cfg(test)]
    pub fn toggle(
        &mut self,
        artifact: Option<&Arc<AudioArtifact>>,
        selection: Option<[f64; 2]>,
    ) -> Result<bool, String> {
        self.toggle_with_live_stems(artifact, None, selection)
    }

    /// Toggle play/pause, preferring gapless `LiveVectorStemSource` streaming when `live_stems`
    /// is available for the active dry take.
    pub fn toggle_with_live_stems(
        &mut self,
        artifact: Option<&Arc<AudioArtifact>>,
        live_stems: Option<LiveStemStreamBundle>,
        selection: Option<[f64; 2]>,
    ) -> Result<bool, String> {
        if self.is_playing() {
            self.stop();
            return Ok(false);
        }
        let Some(art) = artifact else {
            return Err("No audio artifact loaded for the selected take".to_owned());
        };
        if let Some((basis_id, stems, bus)) = live_stems {
            self.play_live_vector_stems(art, basis_id, stems, bus, selection)?;
        } else {
            self.play_artifact(art, selection)?;
        }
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
    use vectracraft_mono::app_session::AudioOrigin;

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
    fn live_stem_basis_reconciliation_keeps_stream_alive_across_slider_revisions() {
        // While live stems from basis 10 are streaming, slider scrubs produce new mixed
        // artifact IDs (11, 12, ...) with the same basis 10 — stream must stay alive!
        assert!(should_keep_active_stream(
            Some(10),
            Some(10),
            Some(11),
            Some(10)
        ));
        assert!(should_keep_active_stream(
            Some(11),
            Some(10),
            Some(12),
            Some(10)
        ));

        // Switching to Wet take (`live_basis_id = None`) or a new Stage-1 Dry basis (`Some(20)`)
        // must stop the stale stream.
        assert!(!should_keep_active_stream(
            Some(12),
            Some(10),
            Some(99),
            None
        ));
        assert!(!should_keep_active_stream(
            Some(12),
            Some(10),
            Some(20),
            Some(20)
        ));
        assert!(!should_keep_active_stream(
            Some(12),
            Some(10),
            None,
            Some(10)
        ));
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

    #[test]
    fn seam09_transport_handles_8k_to_384k_micro_buffers_nan_poison_and_reconcile() {
        // Non-finite durations, cursors, and selections resolve deterministically without NaN.
        let (s_nan, e_nan) =
            resolve_playback_window(f64::NAN, f64::INFINITY, Some([f64::NAN, 1.0]));
        assert_eq!((s_nan, e_nan), (0.0, None));
        let (s_inf, e_inf) = resolve_playback_window(f64::INFINITY, -5.0, Some([-2.0, 10.0]));
        assert_eq!((s_inf, e_inf), (0.0, None));

        let mut tc = TransportController::default();
        tc.seek(f64::NAN, f64::INFINITY);
        assert_eq!(tc.cursor_secs(), 0.0);

        // Seeking on a longer take then querying position_secs on a shorter take or micro-buffer clamps cursor.
        tc.seek(42.0, 60.0);
        assert!((tc.position_secs(2.5) - 2.5).abs() < 1.0e-12);
        assert!((tc.cursor_secs() - 2.5).abs() < 1.0e-12);

        // Poisoned internal cursor heals cleanly across stop(), position_secs(), and failed audition_span().
        tc.cursor_secs = f64::NAN;
        assert_eq!(tc.stop(), 0.0);
        assert_eq!(tc.cursor_secs(), 0.0);

        for rate in [8_000_u32, 48_000, 96_000, 384_000] {
            for len in [1_usize, 7, 255] {
                let id = u64::from(rate) + len as u64;
                let art = Arc::new(if rate <= 96_000 {
                    AudioArtifact::new_mono(
                        id,
                        AudioOrigin::Stage1Dry,
                        rate,
                        vec![0.02_f32; len],
                        None,
                        "micro".into(),
                    )
                    .unwrap()
                } else {
                    AudioArtifact {
                        id,
                        origin: AudioOrigin::Stage1Dry,
                        sample_rate: rate,
                        channels: 1,
                        frames: len,
                        sha256: "micro-384k".into(),
                        parent_id: None,
                        config_digest: "micro".into(),
                        samples: Arc::from(vec![0.02_f32; len]),
                        right_samples: None,
                    }
                });
                tc.cursor_secs = f64::NAN;
                assert!(tc.audition_span(&art, [f64::NAN, 0.5]).is_err());
                assert!(tc.cursor_secs().is_finite() && tc.cursor_secs() == 0.0);

                let _ = tc.toggle(Some(&art), Some([0.0, art.duration_s()]));
                let pos = tc.position_secs(art.duration_s());
                assert!(pos.is_finite() && (0.0..=art.duration_s()).contains(&pos));
                let stopped = tc.stop();
                assert!(stopped.is_finite() && stopped >= 0.0);
                assert!(!tc.reconcile_displayed_artifact(Some(art.id)));
            }
        }

        // Truncated AudioArtifact (frames > samples.len()) must clamp cleanly without slice panics.
        let truncated = Arc::new(AudioArtifact {
            id: 999_999,
            origin: AudioOrigin::Stage1Dry,
            sample_rate: 48_000,
            channels: 1,
            frames: 48_000,
            sha256: "truncated-test".into(),
            parent_id: None,
            config_digest: "truncated".into(),
            samples: Arc::from(vec![0.1_f32; 64]),
            right_samples: None,
        });
        let _ = tc.play_artifact(&truncated, Some([0.0, 1.0]));
        let _ = tc.audition_span(&truncated, [0.0, 0.5]);
        assert!(tc.stop().is_finite());
    }
}
