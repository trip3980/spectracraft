// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Background worker & bounded spectrogram tile cache bridge for the egui 0.36 native studio frontend.
//!
//! Wraps `vectracraft_mono::app_jobs::JobRunner` and `SpectrogramTileCache` so all DSP,
//! WAV decoding, hashing, and spectrogram tile FFTs execute strictly off the UI thread.
//! Supports an explicit wakeup counter/condvar so GPUI async tasks wake on completions
//! without busy-polling timers and shut down cleanly via weak entity handles.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet, VecDeque};
#[cfg(test)]
use std::future::Future;
use std::path::PathBuf;
#[cfg(test)]
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::task::Waker;
#[cfg(test)]
use std::task::{Context, Poll};
use vectracraft_mono::app_jobs::{CancellationToken, JobError, JobOutcome, JobRequest, JobRunner};
use vectracraft_mono::app_session::{
    ArtifactId, AudioArtifact, CompletionGuard, DryJobSpec, ExportReceiptInfo, LoadedNativeProject,
    PostDryJobSpec, RegionEditJobSpec, SessionPresetFile,
};
use vectracraft_mono::daw_bridge::InterchangeReceipt;
use vectracraft_mono::metrics::ArtifactMeasurement;
use vectracraft_mono::technical_report::ExportReceipt;
use vectracraft_mono::update_manager::UpdateCheckReport;
use vectracraft_mono::visualization::{
    FrequencyScale, SpectrogramColorMap, SpectrogramResolution, SpectrogramTile,
    SpectrogramTileCache, SpectrogramTileKey, Visual,
};

/// Default GPUI tile cache budget: 64 tiles / 32 MiB.
pub const MAX_CACHED_TILES: usize = 64;
pub const MAX_CACHED_TILE_BYTES: usize = 32 * 1024 * 1024;
/// Bounded overview visual cache capacity (Audit R22).
pub const MAX_CACHED_VISUALS: usize = 16;
/// Bounded observational measurement cache capacity (P2, `SC-LIB-012`).
pub const MAX_CACHED_MEASUREMENTS: usize = 16;
/// Bounded utility file-I/O queue capacity (`A14`: prevents unbounded memory growth from queued project/WAV/DAW payloads).
pub const MAX_QUEUED_UTILITY_JOBS: usize = 8;

/// Sanitize a requested spectrogram ceiling in Hz against `sample_rate` (`8 kHz..=384 kHz`,
/// Nyquist up to `192 kHz`) so `NaN`/`±Inf` display ceilings never overflow `max_hz_milli`.
pub fn sanitize_tile_max_hz(sample_rate: u32, max_hz: f32) -> f32 {
    let safe_rate = sample_rate.clamp(8_000, 384_000);
    let nyquist_hz = (safe_rate as f32 * 0.5).clamp(150.0, 192_000.0);
    if max_hz.is_finite() {
        max_hz.clamp(150.0, 192_000.0)
    } else {
        nyquist_hz.clamp(150.0, 12_000.0)
    }
}

/// Off-thread export/report/preset/project outcomes (Audit M05: zero synchronous UI-thread disk/DSP work).
pub enum UtilityOutcome {
    WavExported {
        path: PathBuf,
        target_label: String,
        result: Result<ExportReceiptInfo, String>,
    },
    ReportExported {
        dir: PathBuf,
        result: Result<ExportReceipt, String>,
    },
    DawBundleExported {
        dir: PathBuf,
        target_name: String,
        result: Result<InterchangeReceipt, String>,
    },
    PresetSaved {
        path: PathBuf,
        result: Result<(), String>,
    },
    PresetLoaded {
        path: PathBuf,
        session_epoch: u64,
        request_seq: u64,
        result: Result<Box<SessionPresetFile>, String>,
    },
    ProjectSaved {
        dir: PathBuf,
        session_epoch: u64,
        result: Result<PathBuf, String>,
    },
    ProjectLoaded {
        dir: PathBuf,
        session_epoch: u64,
        request_seq: u64,
        result: Result<Box<LoadedNativeProject>, String>,
    },
    UpdateChecked {
        report: Box<UpdateCheckReport>,
    },
    UpdateStaged {
        result: Result<String, String>,
    },
    BatchRowCompleted {
        session_epoch: u64,
        row: Box<crate::app::BatchStemJobRow>,
    },
    BedroomCompleted {
        session_epoch: u64,
        profile: Box<vectracraft_mono::translation_layer::BedroomProfile>,
        note_count: usize,
    },
    TriangulationCompleted {
        session_epoch: u64,
        summary: Box<crate::app::TriangulationAuditSummary>,
    },
}

/// Owned worker handles extracted by `GpuiJobBridge::begin_shutdown` so the caller can
/// wait for every worker thread to exit outside the UI event callback without detaching writers.
pub struct BridgeShutdownHandle {
    runner: Option<JobRunner>,
    utility_handle: Option<std::thread::JoinHandle<()>>,
}

impl BridgeShutdownHandle {
    pub fn join(mut self) {
        self.join_inner();
    }

    fn join_inner(&mut self) {
        if let Some(mut runner) = self.runner.take() {
            runner.shutdown();
        }
        if let Some(h) = self.utility_handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for BridgeShutdownHandle {
    fn drop(&mut self) {
        self.join_inner();
    }
}

type UtilityTask = Box<dyn FnOnce() -> UtilityOutcome + Send + 'static>;

#[derive(Default)]
struct WakeState {
    seq: u64,
    closed: bool,
    #[cfg(test)]
    next_waiter_id: u64,
    wakers: Vec<(u64, Waker)>,
}

/// Non-blocking async wakeup signal fired by worker threads when a `JobOutcome` is ready.
/// Uses `std::task::Waker` so neither GPUI's live executor nor `TestBackgroundExecutor` blocks.
#[derive(Default)]
pub struct WorkerWakeup {
    state: Mutex<WakeState>,
}

impl WorkerWakeup {
    pub fn notify(&self) {
        let wakers = if let Ok(mut guard) = self.state.lock() {
            guard.seq = guard.seq.wrapping_add(1);
            std::mem::take(&mut guard.wakers)
        } else {
            Vec::new()
        };
        for (_, w) in wakers {
            w.wake();
        }
    }

    pub fn close(&self) {
        let wakers = if let Ok(mut guard) = self.state.lock() {
            guard.closed = true;
            std::mem::take(&mut guard.wakers)
        } else {
            Vec::new()
        };
        for (_, w) in wakers {
            w.wake();
        }
    }

    /// Asynchronously wait until `seq` advances beyond `last_seq` or the bridge closes.
    #[cfg(test)]
    pub fn wait_next_async(self: &Arc<Self>, last_seq: u64) -> WaitNextFuture {
        WaitNextFuture {
            wakeup: Arc::clone(self),
            last_seq,
            waiter_id: None,
        }
    }
}

#[cfg(test)]
pub struct WaitNextFuture {
    wakeup: Arc<WorkerWakeup>,
    last_seq: u64,
    waiter_id: Option<u64>,
}

#[cfg(test)]
impl Future for WaitNextFuture {
    type Output = Option<u64>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        let Ok(mut guard) = this.wakeup.state.lock() else {
            return Poll::Ready(None);
        };
        if guard.closed {
            return Poll::Ready(None);
        }
        if guard.seq != this.last_seq {
            if let Some(id) = this.waiter_id.take() {
                guard.wakers.retain(|(wid, _)| *wid != id);
            }
            return Poll::Ready(Some(guard.seq));
        }
        let id = match this.waiter_id {
            Some(existing) => existing,
            None => {
                let allocated = guard.next_waiter_id;
                guard.next_waiter_id = guard.next_waiter_id.wrapping_add(1);
                this.waiter_id = Some(allocated);
                allocated
            }
        };
        if let Some((_, slot)) = guard.wakers.iter_mut().find(|(wid, _)| *wid == id) {
            slot.clone_from(cx.waker());
        } else {
            guard.wakers.push((id, cx.waker().clone()));
        }
        Poll::Pending
    }
}

#[cfg(test)]
impl Drop for WaitNextFuture {
    fn drop(&mut self) {
        if let Some(id) = self.waiter_id.take()
            && let Ok(mut guard) = self.wakeup.state.lock()
        {
            guard.wakers.retain(|(wid, _)| *wid != id);
        }
    }
}

/// Viewport parameters describing a requested spectrogram tile.
#[derive(Clone, Copy, Debug)]
pub struct TileViewportRequest {
    pub frame_start: usize,
    pub frame_end: usize,
    pub width: u32,
    pub height: u32,
    pub max_hz: f32,
    pub scale: FrequencyScale,
    pub floor_db: f32,
    pub color_map: SpectrogramColorMap,
    pub resolution: SpectrogramResolution,
}

/// Bridges `JobRunner`, bounded `SpectrogramTileCache`, overview `Visual` cache, and an
/// off-thread utility I/O worker for GPUI (Audit M05, M06, F10, F11).
pub struct GpuiJobBridge {
    runner: Option<JobRunner>,
    wakeup: Arc<WorkerWakeup>,
    tile_cache: SpectrogramTileCache,
    in_flight_tiles: HashSet<SpectrogramTileKey>,
    visuals: HashMap<ArtifactId, Visual>,
    visual_order: VecDeque<ArtifactId>,
    in_flight_visuals: HashMap<ArtifactId, usize>,
    measurements: HashMap<(ArtifactId, String), Arc<ArtifactMeasurement>>,
    measurement_order: VecDeque<(ArtifactId, String)>,
    in_flight_measurements: HashSet<(ArtifactId, String)>,
    active_cancel: Option<CancellationToken>,
    utility_tx: Option<mpsc::SyncSender<UtilityTask>>,
    utility_outcomes: Arc<Mutex<VecDeque<UtilityOutcome>>>,
    utility_in_flight: Arc<AtomicUsize>,
    utility_closed: Arc<AtomicBool>,
    utility_handle: Option<std::thread::JoinHandle<()>>,
}

impl GpuiJobBridge {
    pub fn new() -> Self {
        let wakeup = Arc::new(WorkerWakeup::default());
        let wakeup_cb = wakeup.clone();
        let runner = JobRunner::new(
            2,
            16,
            Some(Arc::new(move || {
                wakeup_cb.notify();
            })),
        );

        let (utility_tx, utility_rx) = mpsc::sync_channel::<UtilityTask>(MAX_QUEUED_UTILITY_JOBS);
        let utility_outcomes = Arc::new(Mutex::new(VecDeque::new()));
        let utility_in_flight = Arc::new(AtomicUsize::new(0));
        let utility_closed = Arc::new(AtomicBool::new(false));
        let u_outcomes = Arc::clone(&utility_outcomes);
        let u_in_flight = Arc::clone(&utility_in_flight);
        let u_closed = Arc::clone(&utility_closed);
        let u_wakeup = Arc::clone(&wakeup);
        let utility_handle = std::thread::Builder::new()
            .name("vectracraft-native-utility".into())
            .spawn(move || {
                while let Ok(task) = utility_rx.recv() {
                    if u_closed.load(Ordering::Acquire) {
                        u_in_flight.fetch_sub(1, Ordering::AcqRel);
                        continue;
                    }
                    let outcome = task();
                    if !u_closed.load(Ordering::Acquire) {
                        if let Ok(mut q) = u_outcomes.lock() {
                            q.push_back(outcome);
                        }
                        u_wakeup.notify();
                    }
                    u_in_flight.fetch_sub(1, Ordering::AcqRel);
                }
            })
            .ok();

        Self {
            runner: Some(runner),
            wakeup,
            tile_cache: SpectrogramTileCache::new(MAX_CACHED_TILES, MAX_CACHED_TILE_BYTES),
            in_flight_tiles: HashSet::new(),
            visuals: HashMap::new(),
            visual_order: VecDeque::new(),
            in_flight_visuals: HashMap::new(),
            measurements: HashMap::new(),
            measurement_order: VecDeque::new(),
            in_flight_measurements: HashSet::new(),
            active_cancel: None,
            utility_tx: Some(utility_tx),
            utility_outcomes,
            utility_in_flight,
            utility_closed,
            utility_handle,
        }
    }

    #[cfg(test)]
    pub fn wakeup(&self) -> Arc<WorkerWakeup> {
        self.wakeup.clone()
    }

    pub fn in_flight_count(&self) -> usize {
        self.runner.as_ref().map_or(0, JobRunner::in_flight_count)
            + self.utility_in_flight.load(Ordering::Acquire)
    }

    pub fn queued_count(&self) -> usize {
        self.runner.as_ref().map_or(0, JobRunner::queued_count)
    }

    pub fn tile_cache(&self) -> &SpectrogramTileCache {
        &self.tile_cache
    }

    /// Look up an overview visual in the bounded LRU cache; on cache miss (e.g. after undo/redo
    /// back to an evicted revision), re-request computation off-thread once per artifact (Audit M06, F11).
    pub fn get_or_request_overview_visual(
        &mut self,
        artifact: &Arc<AudioArtifact>,
        max_hz: f32,
    ) -> Option<&Visual> {
        let id = artifact.id;
        if self.visuals.contains_key(&id) {
            self.visual_order.retain(|v| *v != id);
            self.visual_order.push_back(id);
            return self.visuals.get(&id);
        }
        if !self.in_flight_visuals.contains_key(&id) {
            let _ = self.submit_overview_visual(Arc::clone(artifact), max_hz);
        }
        None
    }

    /// Look up a revision-bound observational measurement in the bounded LRU cache without
    /// blocking the UI thread (`SC-LIB-012`). On cache miss, enqueues an off-thread
    /// `JobRequest::ComputeMeasurement` once per `(artifact_id, sha256)` pair.
    pub fn get_or_request_measurement(
        &mut self,
        artifact: &Arc<AudioArtifact>,
    ) -> Option<Arc<ArtifactMeasurement>> {
        let key = (artifact.id, artifact.sha256.clone());
        if let Some(hit) = self.measurements.get(&key).cloned() {
            self.measurement_order.retain(|k| k != &key);
            self.measurement_order.push_back(key);
            return Some(hit);
        }
        if !self.in_flight_measurements.contains(&key)
            && let Ok(runner) = self.runner_ref()
            && runner
                .submit(JobRequest::ComputeMeasurement {
                    artifact: Arc::clone(artifact),
                    cancel: CancellationToken::new(),
                })
                .is_ok()
        {
            self.in_flight_measurements.insert(key);
        }
        None
    }

    pub fn has_pending_work(&self) -> bool {
        !self.in_flight_tiles.is_empty()
            || !self.in_flight_visuals.is_empty()
            || !self.in_flight_measurements.is_empty()
            || self.utility_in_flight.load(Ordering::Acquire) > 0
    }

    pub fn clear_visuals(&mut self) {
        self.visuals.clear();
        self.visual_order.clear();
        self.in_flight_visuals.clear();
        self.tile_cache.clear();
        self.in_flight_tiles.clear();
        self.measurements.clear();
        self.measurement_order.clear();
        self.in_flight_measurements.clear();
    }

    pub fn cancel_pending(&mut self) {
        if let Some(tok) = self.active_cancel.take() {
            tok.cancel();
        }
        if let Some(runner) = &self.runner {
            runner.cancel_all_pending();
        }
        self.in_flight_tiles.clear();
        self.in_flight_visuals.clear();
        self.in_flight_measurements.clear();
    }

    /// Enqueue an off-thread file export, report generation, DAW bundle export, or preset I/O job (Audit M05, F10).
    pub fn submit_utility_job<F>(&self, job: F) -> Result<(), String>
    where
        F: FnOnce() -> UtilityOutcome + Send + 'static,
    {
        if self.utility_closed.load(Ordering::Acquire) {
            return Err("Background utility worker is shut down".to_owned());
        }
        let Some(tx) = &self.utility_tx else {
            return Err("Background utility worker is shut down".to_owned());
        };
        self.utility_in_flight.fetch_add(1, Ordering::AcqRel);
        match tx.try_send(Box::new(job)) {
            Ok(()) => Ok(()),
            Err(mpsc::TrySendError::Full(_)) => {
                self.utility_in_flight.fetch_sub(1, Ordering::AcqRel);
                Err(format!(
                    "Background export/project worker queue is busy (max {MAX_QUEUED_UTILITY_JOBS} pending tasks); wait for active file I/O to finish."
                ))
            }
            Err(mpsc::TrySendError::Disconnected(_)) => {
                self.utility_in_flight.fetch_sub(1, Ordering::AcqRel);
                Err("Background utility worker is shut down".to_owned())
            }
        }
    }

    pub fn drain_utility_outcomes(&self) -> Vec<UtilityOutcome> {
        let Ok(mut q) = self.utility_outcomes.lock() else {
            return Vec::new();
        };
        q.drain(..).collect()
    }

    fn runner_ref(&self) -> Result<&JobRunner, JobError> {
        self.runner.as_ref().ok_or_else(|| JobError {
            stage: "runner",
            message: "JobRunner is shutting down".to_owned(),
            cancelled: true,
        })
    }

    pub fn submit_load_wav(
        &mut self,
        guard: CompletionGuard,
        path: PathBuf,
        artifact_id: ArtifactId,
    ) -> Result<(), JobError> {
        self.cancel_pending();
        let cancel = CancellationToken::new();
        self.active_cancel = Some(cancel.clone());
        self.runner_ref()?.submit(JobRequest::LoadWav {
            guard: Some(guard),
            path,
            artifact_id,
            cancel,
        })
    }

    pub fn submit_dry_regen(&mut self, spec: DryJobSpec) -> Result<(), JobError> {
        let cancel = CancellationToken::new();
        self.active_cancel = Some(cancel.clone());
        self.runner_ref()?
            .submit(JobRequest::DryRegen { spec, cancel })
    }

    pub fn submit_candidate_preview(&mut self, spec: DryJobSpec) -> Result<(), JobError> {
        let cancel = CancellationToken::new();
        self.active_cancel = Some(cancel.clone());
        self.runner_ref()?
            .submit(JobRequest::CandidateDryPreview { spec, cancel })
    }

    pub fn submit_region_edit(&mut self, spec: RegionEditJobSpec) -> Result<(), JobError> {
        let cancel = CancellationToken::new();
        self.active_cancel = Some(cancel.clone());
        self.runner_ref()?
            .submit(JobRequest::RegionEdit { spec, cancel })
    }

    pub fn submit_post_dry(&mut self, spec: PostDryJobSpec) -> Result<(), JobError> {
        let cancel = CancellationToken::new();
        self.runner_ref()?
            .submit(JobRequest::PostDry { spec, cancel })
    }

    pub fn submit_prewarm_vector_stems(
        &mut self,
        basis_artifact: Arc<AudioArtifact>,
        prior_id: String,
        controls: vectracraft_mono::book_priors::HdrSolidGradingControls,
    ) -> Result<(), JobError> {
        let cancel = CancellationToken::new();
        self.runner_ref()?.submit(JobRequest::PrewarmVectorStems {
            basis_artifact,
            prior_id,
            controls,
            cancel,
        })
    }

    pub fn submit_overview_visual(
        &mut self,
        artifact: Arc<AudioArtifact>,
        max_hz: f32,
    ) -> Result<(), JobError> {
        let id = artifact.id;
        let safe_max_hz = sanitize_tile_max_hz(artifact.sample_rate, max_hz);
        let cancel = CancellationToken::new();
        let res = self.runner_ref()?.submit(JobRequest::OverviewVisual {
            artifact,
            max_hz: safe_max_hz,
            cancel,
        });
        if res.is_ok() {
            *self.in_flight_visuals.entry(id).or_insert(0) += 1;
        }
        res
    }

    /// Look up a spectrogram tile in the bounded LRU cache without blocking the UI thread.
    /// On cache miss, enqueues an asynchronous tile computation job once per key.
    pub fn get_or_request_tile(
        &mut self,
        artifact: &Arc<AudioArtifact>,
        req: TileViewportRequest,
    ) -> Option<Arc<SpectrogramTile>> {
        self.get_or_request_tile_for_channel(artifact, 0, req)
    }

    /// Channel-plane-aware spectrogram tile lookup (`0 = L/Mono`, `1 = R`, `2 = Mid`, `3 = Side`).
    pub fn get_or_request_tile_for_channel(
        &mut self,
        artifact: &Arc<AudioArtifact>,
        channel: u16,
        req: TileViewportRequest,
    ) -> Option<Arc<SpectrogramTile>> {
        let safe_rate = artifact.sample_rate.clamp(8_000, 384_000);
        let safe_max_hz = sanitize_tile_max_hz(safe_rate, req.max_hz);
        let avail_frames = artifact.frames.min(artifact.samples.len());
        let clamped_start = req.frame_start.min(avail_frames);
        let clamped_end = req.frame_end.clamp(clamped_start, avail_frames);
        let key = SpectrogramTileKey {
            artifact_id: artifact.id,
            sample_rate: safe_rate,
            channel,
            frame_start: clamped_start,
            frame_end: clamped_end,
            fft_size: req.resolution.fft_size_for(safe_rate),
            width: req.width.clamp(64, 512),
            height: req.height.clamp(48, 192),
            max_hz_milli: (safe_max_hz * 1000.0).round() as u32,
            scale: req.scale,
            floor_db_deci: SpectrogramTileKey::floor_db_to_deci(req.floor_db),
            color_map: req.color_map,
            resolution: req.resolution,
        };
        if let Some(hit) = self.tile_cache.get(&key) {
            return Some(hit);
        }
        if !self.in_flight_tiles.contains(&key)
            && let Ok(runner) = self.runner_ref()
            && runner
                .submit(JobRequest::SpectrogramTile {
                    artifact: artifact.clone(),
                    key,
                    cancel: CancellationToken::new(),
                })
                .is_ok()
        {
            self.in_flight_tiles.insert(key);
        }
        None
    }

    fn decrement_in_flight_visual(&mut self, artifact_id: ArtifactId) {
        if let Some(count) = self.in_flight_visuals.get_mut(&artifact_id) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                self.in_flight_visuals.remove(&artifact_id);
            }
        }
    }

    /// Drain completed outcomes, caching any visualization or spectrogram tiles internally
    /// and returning session-level completions for publication through `AppSession`.
    pub fn drain_outcomes(&mut self) -> Vec<JobOutcome> {
        let Some(runner) = &self.runner else {
            return Vec::new();
        };
        let raw = runner.drain_outcomes();
        let mut session_outcomes = Vec::new();
        for outcome in raw {
            match outcome {
                JobOutcome::OverviewVisualReady {
                    artifact_id,
                    visual,
                    ..
                } => {
                    self.decrement_in_flight_visual(artifact_id);
                    self.visuals.insert(artifact_id, visual);
                    self.visual_order.retain(|id| *id != artifact_id);
                    self.visual_order.push_back(artifact_id);
                    while self.visual_order.len() > MAX_CACHED_VISUALS {
                        if let Some(evicted) = self.visual_order.pop_front() {
                            self.visuals.remove(&evicted);
                        }
                    }
                }
                JobOutcome::OverviewVisualCancelled { artifact_id } => {
                    self.decrement_in_flight_visual(artifact_id);
                }
                JobOutcome::SpectrogramTileReady { tile } => {
                    self.in_flight_tiles.remove(&tile.key);
                    self.tile_cache.insert_computed(tile);
                }
                JobOutcome::SpectrogramTileCancelled { key } => {
                    self.in_flight_tiles.remove(&key);
                }
                JobOutcome::MeasurementReady {
                    artifact_id,
                    artifact_sha256,
                    measurement,
                } => {
                    let key = (artifact_id, artifact_sha256);
                    self.in_flight_measurements.remove(&key);
                    self.measurements.insert(key.clone(), measurement);
                    self.measurement_order.retain(|k| k != &key);
                    self.measurement_order.push_back(key);
                    while self.measurement_order.len() > MAX_CACHED_MEASUREMENTS {
                        if let Some(evicted) = self.measurement_order.pop_front() {
                            self.measurements.remove(&evicted);
                        }
                    }
                }
                JobOutcome::MeasurementCancelled {
                    artifact_id,
                    artifact_sha256,
                } => {
                    self.in_flight_measurements
                        .remove(&(artifact_id, artifact_sha256));
                }
                JobOutcome::VectorStemsCancelled { .. } => {}
                JobOutcome::Failed { guard, error } => {
                    if error.stage == "overview_visual" {
                        self.in_flight_visuals.clear();
                    } else if error.stage == "measurement" {
                        self.in_flight_measurements.clear();
                    } else if error.stage == "spectrogram_tile" {
                        self.in_flight_tiles.clear();
                    }
                    session_outcomes.push(JobOutcome::Failed { guard, error });
                }
                other => session_outcomes.push(other),
            }
        }
        session_outcomes
    }

    /// Stop accepting new work, cancel queued jobs, and extract worker handles without blocking
    /// the UI event callback. Caller must join the returned `BridgeShutdownHandle` outside the UI
    /// loop (the associated `Drop` also joins so active writers are never detached).
    pub fn begin_shutdown(&mut self) -> BridgeShutdownHandle {
        self.utility_closed.store(true, Ordering::Release);
        self.cancel_pending();
        self.utility_tx.take();
        self.wakeup.close();
        if let Some(runner) = &self.runner {
            runner.begin_shutdown();
        }
        BridgeShutdownHandle {
            runner: self.runner.take(),
            utility_handle: self.utility_handle.take(),
        }
    }

    pub fn shutdown(&mut self) {
        self.begin_shutdown().join();
    }
}

impl Default for GpuiJobBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for GpuiJobBridge {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};
    use vectracraft_mono::app_session::AudioOrigin;

    #[test]
    fn f11_overview_visual_a_b_a_never_sticks_in_flight_after_cancel_or_switch() {
        let mut bridge = GpuiJobBridge::new();
        let art_a = Arc::new(
            AudioArtifact::new_mono(
                101,
                AudioOrigin::OriginalSource,
                48_000,
                vec![0.1_f32; 4800],
                None,
                "a".into(),
            )
            .unwrap(),
        );
        let art_b = Arc::new(
            AudioArtifact::new_mono(
                202,
                AudioOrigin::Stage1Dry,
                48_000,
                vec![0.2_f32; 4800],
                None,
                "b".into(),
            )
            .unwrap(),
        );

        assert!(
            bridge
                .get_or_request_overview_visual(&art_a, 8000.0)
                .is_none()
        );
        assert!(
            bridge
                .get_or_request_overview_visual(&art_b, 8000.0)
                .is_none()
        );
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            let _ = bridge.drain_outcomes();
            if bridge.visuals.contains_key(&101) && bridge.visuals.contains_key(&202) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            bridge
                .get_or_request_overview_visual(&art_a, 8000.0)
                .is_some(),
            "artifact A overview must complete without being cancelled by B"
        );
        assert!(
            bridge
                .get_or_request_overview_visual(&art_b, 8000.0)
                .is_some(),
            "artifact B overview must complete"
        );
        assert!(bridge.in_flight_visuals.is_empty());

        // Clear cache, submit A, immediately cancel, drain, then revisit A: must re-request and finish.
        bridge.clear_visuals();
        assert!(
            bridge
                .get_or_request_overview_visual(&art_a, 8000.0)
                .is_none()
        );
        bridge.cancel_pending();
        let _ = bridge.drain_outcomes();
        assert!(
            !bridge.in_flight_visuals.contains_key(&101),
            "cancelled overview marker must be cleared"
        );
        assert!(
            bridge
                .get_or_request_overview_visual(&art_a, 8000.0)
                .is_none()
        );
        let deadline2 = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline2 {
            let _ = bridge.drain_outcomes();
            if bridge.visuals.contains_key(&101) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            bridge
                .get_or_request_overview_visual(&art_a, 8000.0)
                .is_some()
        );
    }

    #[test]
    fn f10_begin_shutdown_stops_admission_skips_queued_utility_and_joins_cleanly() {
        let mut bridge = GpuiJobBridge::new();
        let (started_tx, started_rx) = mpsc::channel::<()>();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let queued_ran = Arc::new(AtomicBool::new(false));
        let queued_ran_clone = Arc::clone(&queued_ran);

        bridge
            .submit_utility_job(move || {
                let _ = started_tx.send(());
                let _ = release_rx.recv_timeout(Duration::from_secs(3));
                UtilityOutcome::PresetSaved {
                    path: PathBuf::from("first.json"),
                    result: Ok(()),
                }
            })
            .unwrap();
        started_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("first utility task should start");

        bridge
            .submit_utility_job(move || {
                queued_ran_clone.store(true, Ordering::SeqCst);
                UtilityOutcome::PresetSaved {
                    path: PathBuf::from("second.json"),
                    result: Ok(()),
                }
            })
            .unwrap();

        // begin_shutdown must return immediately without blocking on the active writer.
        let handle = bridge.begin_shutdown();
        assert!(
            bridge
                .submit_utility_job(|| UtilityOutcome::PresetSaved {
                    path: PathBuf::from("rejected.json"),
                    result: Ok(()),
                })
                .is_err(),
            "new utility submissions must be rejected after begin_shutdown"
        );

        // Release active task and wait via owned shutdown handle.
        let _ = release_tx.send(());
        handle.join();

        assert!(
            !queued_ran.load(Ordering::SeqCst),
            "queued utility task must be skipped once shutdown begins"
        );
        assert!(
            bridge.drain_utility_outcomes().is_empty(),
            "late utility outcome after shutdown must not publish"
        );
    }

    #[test]
    fn p2_measurement_cache_completes_off_thread_and_recovers_after_cancel() {
        let mut bridge = GpuiJobBridge::new();
        let rate = 48_000_u32;
        let samples: Vec<f32> = (0..rate as usize)
            .map(|i| {
                (0.2 * (std::f64::consts::TAU * 1000.0 * i as f64 / f64::from(rate)).sin()) as f32
            })
            .collect();
        let art = Arc::new(
            AudioArtifact::new_mono(
                505,
                AudioOrigin::Stage1Dry,
                rate,
                samples,
                None,
                "sine".into(),
            )
            .unwrap(),
        );
        let key = (art.id, art.sha256.clone());

        assert!(bridge.get_or_request_measurement(&art).is_none());
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            let _ = bridge.drain_outcomes();
            if bridge.measurements.contains_key(&key) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let m = bridge
            .get_or_request_measurement(&art)
            .expect("measurement must complete off-thread and cache");
        assert_eq!(m.artifact_id, art.id);
        assert_eq!(m.artifact_sha256, art.sha256);
        assert!(m.loudness.available, "GPUI enables narrow loudness feature");
        assert!(m.loudness.integrated_lufs.is_some());
        assert!(bridge.in_flight_measurements.is_empty());

        bridge.clear_visuals();
        assert!(bridge.get_or_request_measurement(&art).is_none());
        bridge.cancel_pending();
        let _ = bridge.drain_outcomes();
        assert!(!bridge.in_flight_measurements.contains(&key));
    }

    #[test]
    fn a14_bounded_utility_queue_rejects_overflow_and_finishes_active_save_on_shutdown() {
        let mut bridge = GpuiJobBridge::new();
        let (started_tx, started_rx) = mpsc::channel::<()>();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let active_save_completed = Arc::new(AtomicBool::new(false));
        let active_save_done_clone = Arc::clone(&active_save_completed);

        // 1st task starts running on the utility thread immediately.
        bridge
            .submit_utility_job(move || {
                let _ = started_tx.send(());
                let _ = release_rx.recv_timeout(Duration::from_secs(3));
                active_save_done_clone.store(true, Ordering::SeqCst);
                UtilityOutcome::ProjectSaved {
                    dir: PathBuf::from("active.scproj"),
                    session_epoch: 1,
                    result: Ok(PathBuf::from("active.scproj/project.json")),
                }
            })
            .unwrap();
        started_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("active save task must start");

        // Fill bounded queue up to MAX_QUEUED_UTILITY_JOBS.
        for i in 0..MAX_QUEUED_UTILITY_JOBS {
            bridge
                .submit_utility_job(move || UtilityOutcome::PresetSaved {
                    path: PathBuf::from(format!("queued_{i}.json")),
                    result: Ok(()),
                })
                .expect("bounded utility queue slot must accept up to MAX_QUEUED_UTILITY_JOBS");
        }

        // Next submission must fail nonblockingly with busy error rather than growing unboundedly.
        let overflow_err = bridge
            .submit_utility_job(|| UtilityOutcome::PresetSaved {
                path: PathBuf::from("overflow.json"),
                result: Ok(()),
            })
            .expect_err("overflow utility submission must fail nonblockingly");
        assert!(
            overflow_err.contains("busy"),
            "expected busy backpressure error, got: {overflow_err}"
        );

        // Shutdown while active save is running: rejects new work immediately, skips queued tasks,
        // and waits for the already-accepted active save to complete cleanly.
        let shutdown_handle = bridge.begin_shutdown();
        let _ = release_tx.send(());
        shutdown_handle.join();
        assert!(
            active_save_completed.load(Ordering::SeqCst),
            "already-accepted active project save must finish cleanly before join returns"
        );
    }

    #[test]
    fn seam09_bridge_handles_8k_to_384k_micro_buffers_nan_max_hz_and_tile_cancel_recovery() {
        assert_eq!(sanitize_tile_max_hz(48_000, f32::NAN), 12_000.0);
        assert_eq!(sanitize_tile_max_hz(48_000, f32::INFINITY), 12_000.0);
        assert_eq!(sanitize_tile_max_hz(8_000, f32::NEG_INFINITY), 4_000.0);
        assert_eq!(sanitize_tile_max_hz(384_000, 250_000.0), 192_000.0);
        assert_eq!(sanitize_tile_max_hz(384_000, 192_000.0), 192_000.0);

        // Waker slot deduplication under repeated pending polls + Drop cleanup
        let wakeup = Arc::new(WorkerWakeup::default());
        let waker = std::task::Waker::noop();
        let mut cx = Context::from_waker(waker);
        {
            let mut dropped_fut = std::pin::pin!(wakeup.wait_next_async(0));
            assert_eq!(dropped_fut.as_mut().poll(&mut cx), Poll::Pending);
            assert_eq!(wakeup.state.lock().unwrap().wakers.len(), 1);
        }
        assert_eq!(wakeup.state.lock().unwrap().wakers.len(), 0);
        let mut fut = std::pin::pin!(wakeup.wait_next_async(0));
        assert_eq!(fut.as_mut().poll(&mut cx), Poll::Pending);
        assert_eq!(fut.as_mut().poll(&mut cx), Poll::Pending);
        assert_eq!(wakeup.state.lock().unwrap().wakers.len(), 1);
        wakeup.notify();
        assert_eq!(fut.as_mut().poll(&mut cx), Poll::Ready(Some(1)));

        let mut bridge = GpuiJobBridge::new();
        for (idx, rate) in [8_000_u32, 96_000, 384_000].into_iter().enumerate() {
            let art = Arc::new(if rate <= 96_000 {
                AudioArtifact::new_mono(
                    900 + idx as u64,
                    AudioOrigin::Stage1Dry,
                    rate,
                    vec![0.0; 1], // 1-sample silence micro-buffer
                    None,
                    "micro-tile".into(),
                )
                .unwrap()
            } else {
                AudioArtifact {
                    id: 900 + idx as u64,
                    origin: AudioOrigin::Stage1Dry,
                    sample_rate: rate,
                    channels: 1,
                    frames: 1,
                    sha256: "micro-384k".into(),
                    parent_id: None,
                    config_digest: "micro-tile".into(),
                    samples: Arc::from(vec![0.0_f32; 1]),
                    right_samples: None,
                }
            });
            let req = TileViewportRequest {
                frame_start: 999,
                frame_end: 5, // inverted & beyond artifact.frames
                width: 8,
                height: 8,
                max_hz: f32::INFINITY,
                scale: FrequencyScale::Log,
                floor_db: f32::NAN,
                color_map: SpectrogramColorMap::SpectraDark,
                resolution: SpectrogramResolution::Balanced,
            };
            assert!(bridge.get_or_request_tile(&art, req).is_none());
            assert_eq!(bridge.in_flight_tiles.len(), 1);
            let key = *bridge.in_flight_tiles.iter().next().unwrap();
            assert_eq!(key.frame_start, 1);
            assert_eq!(key.frame_end, 1);
            assert!(key.max_hz_milli <= 192_000_000);

            let deadline = Instant::now() + Duration::from_secs(3);
            let mut tile_opt = None;
            while Instant::now() < deadline {
                let _ = bridge.drain_outcomes();
                if let Some(hit) = bridge.get_or_request_tile(&art, req) {
                    tile_opt = Some(hit);
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let tile = tile_opt.expect("micro-buffer spectrogram tile must complete and cache");
            assert_eq!(
                tile.rgba.len(),
                (tile.key.width as usize) * (tile.key.height as usize) * 4
            );
        }
        bridge.shutdown();
    }
}
