//! Background worker & bounded spectrogram tile cache bridge for the GPUI frontend.
//!
//! Wraps `spectracraft_mono::app_jobs::JobRunner` and `SpectrogramTileCache` so all DSP,
//! WAV decoding, hashing, and spectrogram tile FFTs execute strictly off the UI thread.
//! Supports an explicit wakeup counter/condvar so GPUI async tasks wake on completions
//! without busy-polling timers and shut down cleanly via weak entity handles.

use spectracraft_mono::app_jobs::{CancellationToken, JobError, JobOutcome, JobRequest, JobRunner};
use spectracraft_mono::app_session::{
    ArtifactId, AudioArtifact, CompletionGuard, DryJobSpec, ExportReceiptInfo, PostDryJobSpec,
    RegionEditJobSpec, SessionPresetFile,
};
use spectracraft_mono::daw_bridge::InterchangeReceipt;
use spectracraft_mono::technical_report::ExportReceipt;
use spectracraft_mono::visualization::{
    FrequencyScale, SpectrogramTile, SpectrogramTileCache, SpectrogramTileKey, Visual,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

/// Default GPUI tile cache budget: 64 tiles / 32 MiB.
pub const MAX_CACHED_TILES: usize = 64;
pub const MAX_CACHED_TILE_BYTES: usize = 32 * 1024 * 1024;
/// Bounded overview visual cache capacity (Audit R22).
pub const MAX_CACHED_VISUALS: usize = 16;

/// Off-thread export/report/preset outcomes (Audit M05: zero synchronous UI-thread disk/DSP work).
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
        result: Result<SessionPresetFile, String>,
    },
}

type UtilityTask = Box<dyn FnOnce() -> UtilityOutcome + Send + 'static>;

#[derive(Default)]
struct WakeState {
    seq: u64,
    closed: bool,
    wakers: Vec<Waker>,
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
        for w in wakers {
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
        for w in wakers {
            w.wake();
        }
    }

    /// Asynchronously wait until `seq` advances beyond `last_seq` or the bridge closes.
    pub fn wait_next_async(self: &Arc<Self>, last_seq: u64) -> WaitNextFuture {
        WaitNextFuture {
            wakeup: Arc::clone(self),
            last_seq,
        }
    }
}

pub struct WaitNextFuture {
    wakeup: Arc<WorkerWakeup>,
    last_seq: u64,
}

impl Future for WaitNextFuture {
    type Output = Option<u64>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let Ok(mut guard) = self.wakeup.state.lock() else {
            return Poll::Ready(None);
        };
        if guard.closed {
            return Poll::Ready(None);
        }
        if guard.seq != self.last_seq {
            return Poll::Ready(Some(guard.seq));
        }
        guard.wakers.push(cx.waker().clone());
        Poll::Pending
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
}

/// Bridges `JobRunner`, bounded `SpectrogramTileCache`, overview `Visual` cache, and an
/// off-thread utility I/O worker for GPUI (Audit M05, M06).
pub struct GpuiJobBridge {
    runner: JobRunner,
    wakeup: Arc<WorkerWakeup>,
    tile_cache: SpectrogramTileCache,
    in_flight_tiles: HashSet<SpectrogramTileKey>,
    visuals: HashMap<ArtifactId, Visual>,
    visual_order: VecDeque<ArtifactId>,
    in_flight_visuals: HashSet<ArtifactId>,
    active_cancel: Option<CancellationToken>,
    utility_tx: Option<mpsc::Sender<UtilityTask>>,
    utility_outcomes: Arc<Mutex<VecDeque<UtilityOutcome>>>,
    utility_in_flight: Arc<AtomicUsize>,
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

        let (utility_tx, utility_rx) = mpsc::channel::<UtilityTask>();
        let utility_outcomes = Arc::new(Mutex::new(VecDeque::new()));
        let utility_in_flight = Arc::new(AtomicUsize::new(0));
        let u_outcomes = Arc::clone(&utility_outcomes);
        let u_in_flight = Arc::clone(&utility_in_flight);
        let u_wakeup = Arc::clone(&wakeup);
        let utility_handle = std::thread::Builder::new()
            .name("spectracraft-gpui-utility".into())
            .spawn(move || {
                while let Ok(task) = utility_rx.recv() {
                    let outcome = task();
                    if let Ok(mut q) = u_outcomes.lock() {
                        q.push_back(outcome);
                    }
                    u_in_flight.fetch_sub(1, Ordering::AcqRel);
                    u_wakeup.notify();
                }
            })
            .ok();

        Self {
            runner,
            wakeup,
            tile_cache: SpectrogramTileCache::new(MAX_CACHED_TILES, MAX_CACHED_TILE_BYTES),
            in_flight_tiles: HashSet::new(),
            visuals: HashMap::new(),
            visual_order: VecDeque::new(),
            in_flight_visuals: HashSet::new(),
            active_cancel: None,
            utility_tx: Some(utility_tx),
            utility_outcomes,
            utility_in_flight,
            utility_handle,
        }
    }

    pub fn wakeup(&self) -> Arc<WorkerWakeup> {
        self.wakeup.clone()
    }

    pub fn in_flight_count(&self) -> usize {
        self.runner.in_flight_count() + self.utility_in_flight.load(Ordering::Acquire)
    }

    pub fn queued_count(&self) -> usize {
        self.runner.queued_count()
    }

    pub fn tile_cache(&self) -> &SpectrogramTileCache {
        &self.tile_cache
    }

    pub fn visual_for(&self, artifact_id: ArtifactId) -> Option<&Visual> {
        self.visuals.get(&artifact_id)
    }

    /// Look up an overview visual in the bounded LRU cache; on cache miss (e.g. after undo/redo
    /// back to an evicted revision), re-request computation off-thread once per artifact (Audit M06).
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
        if !self.in_flight_visuals.contains(&id)
            && self
                .submit_overview_visual(Arc::clone(artifact), max_hz)
                .is_ok()
        {
            self.in_flight_visuals.insert(id);
        }
        None
    }

    pub fn clear_visuals(&mut self) {
        self.visuals.clear();
        self.visual_order.clear();
        self.in_flight_visuals.clear();
        self.tile_cache.clear();
        self.in_flight_tiles.clear();
    }

    pub fn cancel_pending(&mut self) {
        if let Some(tok) = self.active_cancel.take() {
            tok.cancel();
        }
        self.runner.cancel_all_pending();
        self.in_flight_tiles.clear();
        self.in_flight_visuals.clear();
    }

    /// Enqueue an off-thread file export, report generation, DAW bundle export, or preset I/O job (Audit M05).
    pub fn submit_utility_job<F>(&self, job: F) -> Result<(), String>
    where
        F: FnOnce() -> UtilityOutcome + Send + 'static,
    {
        let Some(tx) = &self.utility_tx else {
            return Err("Background utility worker is shut down".to_owned());
        };
        self.utility_in_flight.fetch_add(1, Ordering::AcqRel);
        if tx.send(Box::new(job)).is_err() {
            self.utility_in_flight.fetch_sub(1, Ordering::AcqRel);
            return Err("Failed to enqueue background utility job".to_owned());
        }
        Ok(())
    }

    pub fn drain_utility_outcomes(&self) -> Vec<UtilityOutcome> {
        let Ok(mut q) = self.utility_outcomes.lock() else {
            return Vec::new();
        };
        q.drain(..).collect()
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
        self.runner.submit(JobRequest::LoadWav {
            guard: Some(guard),
            path,
            artifact_id,
            cancel,
        })
    }

    pub fn submit_dry_regen(&mut self, spec: DryJobSpec) -> Result<(), JobError> {
        let cancel = CancellationToken::new();
        self.active_cancel = Some(cancel.clone());
        self.runner.submit(JobRequest::DryRegen { spec, cancel })
    }

    pub fn submit_region_edit(&mut self, spec: RegionEditJobSpec) -> Result<(), JobError> {
        let cancel = CancellationToken::new();
        self.active_cancel = Some(cancel.clone());
        self.runner.submit(JobRequest::RegionEdit { spec, cancel })
    }

    pub fn submit_post_dry(&mut self, spec: PostDryJobSpec) -> Result<(), JobError> {
        let cancel = CancellationToken::new();
        self.runner.submit(JobRequest::PostDry { spec, cancel })
    }

    pub fn submit_overview_visual(
        &mut self,
        artifact: Arc<AudioArtifact>,
        max_hz: f32,
    ) -> Result<(), JobError> {
        let id = artifact.id;
        let cancel = CancellationToken::new();
        let res = self.runner.submit(JobRequest::OverviewVisual {
            artifact,
            max_hz,
            cancel,
        });
        if res.is_ok() {
            self.in_flight_visuals.insert(id);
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
        let key = SpectrogramTileKey {
            artifact_id: artifact.id,
            sample_rate: artifact.sample_rate,
            channel: 0,
            frame_start: req.frame_start,
            frame_end: req.frame_end,
            fft_size: SpectrogramTileKey::recommended_fft_size(artifact.sample_rate),
            width: req.width.clamp(64, 512),
            height: req.height.clamp(48, 192),
            max_hz_milli: (req.max_hz.max(500.0) * 1000.0).round() as u32,
            scale: req.scale,
        };
        if let Some(hit) = self.tile_cache.get(&key) {
            return Some(hit);
        }
        if !self.in_flight_tiles.contains(&key)
            && self
                .runner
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

    /// Drain completed outcomes, caching any visualization or spectrogram tiles internally
    /// and returning session-level completions for publication through `AppSession`.
    pub fn drain_outcomes(&mut self) -> Vec<JobOutcome> {
        let raw = self.runner.drain_outcomes();
        let mut session_outcomes = Vec::new();
        for outcome in raw {
            match outcome {
                JobOutcome::OverviewVisualReady {
                    artifact_id,
                    visual,
                    ..
                } => {
                    self.in_flight_visuals.remove(&artifact_id);
                    self.visuals.insert(artifact_id, visual);
                    self.visual_order.retain(|id| *id != artifact_id);
                    self.visual_order.push_back(artifact_id);
                    while self.visual_order.len() > MAX_CACHED_VISUALS {
                        if let Some(evicted) = self.visual_order.pop_front() {
                            self.visuals.remove(&evicted);
                        }
                    }
                }
                JobOutcome::SpectrogramTileReady { tile } => {
                    self.in_flight_tiles.remove(&tile.key);
                    self.tile_cache.insert_computed(tile);
                }
                JobOutcome::SpectrogramTileCancelled { key } => {
                    self.in_flight_tiles.remove(&key);
                }
                JobOutcome::Failed { label, error } => {
                    if label.to_ascii_lowercase().contains("overview") {
                        self.in_flight_visuals.clear();
                    }
                    session_outcomes.push(JobOutcome::Failed { label, error });
                }
                other => session_outcomes.push(other),
            }
        }
        session_outcomes
    }

    pub fn shutdown(&mut self) {
        self.cancel_pending();
        self.utility_tx.take();
        self.wakeup.close();
        self.runner.shutdown();
        if let Some(h) = self.utility_handle.take() {
            let _ = h.join();
        }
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
