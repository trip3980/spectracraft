// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Bounded, cancellable background job runner shared across VectraCraft native frontends.
//!
//! Keeps all heavy DSP, FFT, WAV decoding, hashing, and visualization work off UI callbacks
//! and audio render threads. All worker errors are owned `Send + Sync` values (`JobError`),
//! in-flight work is bounded by explicit thread and queue limits, preview jobs coalesce on
//! superseding requests, and every worker thread is cleanly joined on shutdown / drop.

use crate::app_session::{
    load_validated_wav_artifact_with_inspection, ArtifactId, AudioArtifact, CompletionGuard,
    DryJobSpec, ImportInspectionSummary, PostDryJobSpec, RegionEditJobSpec,
};
use crate::metrics::{self, ArtifactMeasurement};
use crate::pipeline::{self, PipelineRenderOutput};
use crate::region_edit::{self, RegionEditOutput};
use crate::reperform::{self, Performance};
use crate::visualization::{self, SpectrogramTile, SpectrogramTileKey, Visual};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

pub use vc_core::CancellationToken;

/// Owned, `Send + Sync` error returned from background VectraCraft jobs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobError {
    pub stage: &'static str,
    pub message: String,
    pub cancelled: bool,
}

impl std::fmt::Display for JobError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.cancelled {
            write!(f, "{} cancelled: {}", self.stage, self.message)
        } else {
            write!(f, "{} failed: {}", self.stage, self.message)
        }
    }
}

impl std::error::Error for JobError {}

fn overview_max_hz_milli(max_hz: f32) -> u32 {
    if !max_hz.is_finite() || max_hz <= 0.0 {
        0
    } else {
        (max_hz.min(1_000_000.0) * 1000.0).round() as u32
    }
}

fn sanitize_overview_max_hz(max_hz: f32, sample_rate: u32) -> f32 {
    if max_hz.is_finite() && max_hz > 0.0 {
        max_hz.clamp(150.0, 192_000.0)
    } else {
        (sample_rate as f32 * 0.5).clamp(150.0, 192_000.0)
    }
}

/// Coalescing key so rapidly repeated slider/zoom previews supersede queued stale previews
/// without cancelling unrelated artifacts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CoalesceLane {
    None,
    CandidatePreview,
    PostDry,
    VectorStems,
    OverviewVisual(ArtifactId, u32),
}

/// Background job request submitted to `JobRunner`.
pub enum JobRequest {
    LoadWav {
        guard: Option<CompletionGuard>,
        path: PathBuf,
        artifact_id: ArtifactId,
        cancel: CancellationToken,
    },
    DryRegen {
        spec: DryJobSpec,
        cancel: CancellationToken,
    },
    CandidateDryPreview {
        spec: DryJobSpec,
        cancel: CancellationToken,
    },
    RegionEdit {
        spec: RegionEditJobSpec,
        cancel: CancellationToken,
    },
    PostDry {
        spec: PostDryJobSpec,
        cancel: CancellationToken,
    },
    PrewarmVectorStems {
        basis_artifact: Arc<AudioArtifact>,
        prior_id: String,
        controls: crate::book_priors::HdrSolidGradingControls,
        cancel: CancellationToken,
    },
    OverviewVisual {
        artifact: Arc<AudioArtifact>,
        max_hz: f32,
        cancel: CancellationToken,
    },
    SpectrogramTile {
        artifact: Arc<AudioArtifact>,
        key: SpectrogramTileKey,
        cancel: CancellationToken,
    },
    ComputeMeasurement {
        artifact: Arc<AudioArtifact>,
        cancel: CancellationToken,
    },
}

impl JobRequest {
    fn coalesce_lane(&self) -> CoalesceLane {
        match self {
            Self::CandidateDryPreview { .. } => CoalesceLane::CandidatePreview,
            Self::PostDry { .. } => CoalesceLane::PostDry,
            Self::PrewarmVectorStems { .. } => CoalesceLane::VectorStems,
            Self::OverviewVisual {
                artifact, max_hz, ..
            } => CoalesceLane::OverviewVisual(artifact.id, overview_max_hz_milli(*max_hz)),
            _ => CoalesceLane::None,
        }
    }

    fn cancel_token(&self) -> &CancellationToken {
        match self {
            Self::LoadWav { cancel, .. }
            | Self::DryRegen { cancel, .. }
            | Self::CandidateDryPreview { cancel, .. }
            | Self::RegionEdit { cancel, .. }
            | Self::PostDry { cancel, .. }
            | Self::PrewarmVectorStems { cancel, .. }
            | Self::OverviewVisual { cancel, .. }
            | Self::SpectrogramTile { cancel, .. }
            | Self::ComputeMeasurement { cancel, .. } => cancel,
        }
    }

    fn completion_guard(&self) -> Option<CompletionGuard> {
        match self {
            Self::LoadWav { guard, .. } => guard.clone(),
            Self::DryRegen { spec, .. } | Self::CandidateDryPreview { spec, .. } => {
                Some(spec.guard.clone())
            }
            Self::RegionEdit { spec, .. } => Some(spec.guard.clone()),
            Self::PostDry { spec, .. } => Some(spec.guard.clone()),
            Self::PrewarmVectorStems { .. }
            | Self::OverviewVisual { .. }
            | Self::SpectrogramTile { .. }
            | Self::ComputeMeasurement { .. } => None,
        }
    }
}

fn cancelled_outcome_for_queued(job: JobRequest) -> Option<JobOutcome> {
    match job {
        JobRequest::SpectrogramTile { key, .. } => {
            Some(JobOutcome::SpectrogramTileCancelled { key })
        }
        JobRequest::OverviewVisual { artifact, .. } => Some(JobOutcome::OverviewVisualCancelled {
            artifact_id: artifact.id,
        }),
        JobRequest::PrewarmVectorStems { basis_artifact, .. } => {
            Some(JobOutcome::VectorStemsCancelled {
                basis_artifact_id: basis_artifact.id,
            })
        }
        JobRequest::ComputeMeasurement { artifact, .. } => Some(JobOutcome::MeasurementCancelled {
            artifact_id: artifact.id,
            artifact_sha256: artifact.sha256.clone(),
        }),
        JobRequest::LoadWav { guard, .. } => Some(JobOutcome::Failed {
            guard,
            error: JobError {
                stage: "load_wav",
                message: "Cancelled while queued".to_owned(),
                cancelled: true,
            },
        }),
        JobRequest::DryRegen { spec, .. } | JobRequest::CandidateDryPreview { spec, .. } => {
            Some(JobOutcome::Failed {
                guard: Some(spec.guard),
                error: JobError {
                    stage: "dry_regen",
                    message: "Cancelled while queued".to_owned(),
                    cancelled: true,
                },
            })
        }
        JobRequest::RegionEdit { spec, .. } => Some(JobOutcome::Failed {
            guard: Some(spec.guard),
            error: JobError {
                stage: "region_edit",
                message: "Cancelled while queued".to_owned(),
                cancelled: true,
            },
        }),
        JobRequest::PostDry { .. } => None,
    }
}

/// Completed background job payload delivered back to the session owner.
pub enum JobOutcome {
    WavLoaded {
        guard: Option<CompletionGuard>,
        path: PathBuf,
        name: String,
        artifact: AudioArtifact,
        inspection: Box<ImportInspectionSummary>,
    },
    DryReady {
        guard: CompletionGuard,
        performance: Performance,
        render_instructions: Option<Arc<reperform::DryRenderInstructions>>,
        samples: Vec<f32>,
    },
    CandidatePreviewReady {
        guard: CompletionGuard,
        performance: Performance,
        render_instructions: Option<Arc<reperform::DryRenderInstructions>>,
        samples: Vec<f32>,
    },
    RegionEditReady {
        guard: CompletionGuard,
        output: RegionEditOutput,
    },
    PostDryReady {
        guard: CompletionGuard,
        output: PipelineRenderOutput,
    },
    VectorStemsReady {
        basis_artifact_id: ArtifactId,
        basis_sha256: String,
        stems: Arc<crate::book_priors::CachedHdrVectorStems>,
    },
    VectorStemsCancelled {
        basis_artifact_id: ArtifactId,
    },
    OverviewVisualReady {
        artifact_id: ArtifactId,
        max_hz: f32,
        visual: Visual,
    },
    OverviewVisualCancelled {
        artifact_id: ArtifactId,
    },
    SpectrogramTileReady {
        tile: Arc<SpectrogramTile>,
    },
    SpectrogramTileCancelled {
        key: SpectrogramTileKey,
    },
    MeasurementReady {
        artifact_id: ArtifactId,
        artifact_sha256: String,
        measurement: Arc<ArtifactMeasurement>,
    },
    MeasurementCancelled {
        artifact_id: ArtifactId,
        artifact_sha256: String,
    },
    Failed {
        guard: Option<CompletionGuard>,
        error: JobError,
    },
}

struct QueueState {
    pending: VecDeque<JobRequest>,
    shutdown: bool,
    max_pending: usize,
    active_worker_cancels: Vec<Option<CancellationToken>>,
    latest_candidate_preview_cancel: Option<CancellationToken>,
    latest_post_dry_cancel: Option<CancellationToken>,
    latest_vector_stems_cancel: Option<CancellationToken>,
    latest_visual_cancels: HashMap<(ArtifactId, u32), (u64, CancellationToken)>,
    next_visual_gen: u64,
}

/// Bounded multi-worker job runner with explicit shutdown ownership and preview coalescing.
pub struct JobRunner {
    shared: Arc<(Mutex<QueueState>, Condvar)>,
    tx: mpsc::Sender<JobOutcome>,
    rx: Mutex<mpsc::Receiver<JobOutcome>>,
    on_outcome: Option<Arc<dyn Fn() + Send + Sync>>,
    in_flight: Arc<AtomicUsize>,
    total_submitted: Arc<AtomicUsize>,
    total_coalesced: Arc<AtomicUsize>,
    workers: Vec<JoinHandle<()>>,
    worker_count: usize,
    max_pending: usize,
}

impl JobRunner {
    /// Spawn a bounded worker pool (`worker_count` clamped to `1..=4`, `max_pending` clamped to `2..=64`).
    /// `on_outcome` is invoked from the worker thread after pushing each completion so a GUI
    /// event loop (such as the GPUI async wakeup channel) wakes without busy polling.
    pub fn new(
        worker_count: usize,
        max_pending: usize,
        on_outcome: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Self {
        let worker_count = worker_count.clamp(1, 4);
        let max_pending = max_pending.clamp(2, 64);
        let (tx, rx) = mpsc::channel::<JobOutcome>();
        let shared = Arc::new((
            Mutex::new(QueueState {
                pending: VecDeque::with_capacity(max_pending),
                shutdown: false,
                max_pending,
                active_worker_cancels: vec![None; worker_count],
                latest_candidate_preview_cancel: None,
                latest_post_dry_cancel: None,
                latest_vector_stems_cancel: None,
                latest_visual_cancels: HashMap::new(),
                next_visual_gen: 0,
            }),
            Condvar::new(),
        ));
        let in_flight = Arc::new(AtomicUsize::new(0));
        let mut workers = Vec::with_capacity(worker_count);

        for idx in 0..worker_count {
            let shared_w = shared.clone();
            let tx_w = tx.clone();
            let in_flight_w = in_flight.clone();
            let wake_w = on_outcome.clone();
            if let Ok(handle) = thread::Builder::new()
                .name(format!("vectracraft-worker-{idx}"))
                .spawn(move || {
                    worker_loop(idx, shared_w, tx_w, in_flight_w, wake_w);
                })
            {
                workers.push(handle);
            }
        }
        let actual_workers = workers.len();
        if actual_workers != worker_count {
            if let Ok(mut guard) = shared.0.lock() {
                guard.active_worker_cancels.truncate(actual_workers);
            }
        }

        Self {
            shared,
            tx,
            rx: Mutex::new(rx),
            on_outcome,
            in_flight,
            total_submitted: Arc::new(AtomicUsize::new(0)),
            total_coalesced: Arc::new(AtomicUsize::new(0)),
            workers,
            worker_count: actual_workers,
            max_pending,
        }
    }

    pub fn worker_count(&self) -> usize {
        self.worker_count
    }

    pub fn max_pending(&self) -> usize {
        self.max_pending
    }

    pub fn in_flight_count(&self) -> usize {
        self.in_flight.load(Ordering::SeqCst)
    }

    pub fn queued_count(&self) -> usize {
        self.shared.0.lock().map(|q| q.pending.len()).unwrap_or(0)
    }

    pub fn total_submitted(&self) -> usize {
        self.total_submitted.load(Ordering::SeqCst)
    }

    pub fn total_coalesced(&self) -> usize {
        self.total_coalesced.load(Ordering::SeqCst)
    }

    /// Submit a job to the bounded queue. Preview jobs (`PostDry`, `OverviewVisual`) coalesce by
    /// cancelling and dropping any older queued job in the same lane. Every dropped or evicted
    /// `OverviewVisual` / `SpectrogramTile` receives an explicit terminal cancellation outcome.
    pub fn submit(&self, req: JobRequest) -> Result<(), JobError> {
        let mut cancelled_outcomes: Vec<JobOutcome> = Vec::new();
        {
            let (lock, cvar) = &*self.shared;
            let mut guard = lock.lock().map_err(|_| JobError {
                stage: "runner",
                message: "Worker queue lock poisoned".to_owned(),
                cancelled: false,
            })?;
            if self.worker_count == 0 {
                return Err(JobError {
                    stage: "runner",
                    message: "No background worker threads available".to_owned(),
                    cancelled: false,
                });
            }
            if guard.shutdown {
                return Err(JobError {
                    stage: "runner",
                    message: "JobRunner is shutting down".to_owned(),
                    cancelled: true,
                });
            }

            let lane = req.coalesce_lane();
            if lane != CoalesceLane::None {
                match lane {
                    CoalesceLane::CandidatePreview => {
                        if let Some(prev) = guard
                            .latest_candidate_preview_cancel
                            .replace(req.cancel_token().clone())
                        {
                            prev.cancel();
                        }
                    }
                    CoalesceLane::PostDry => {
                        if let Some(prev) = guard
                            .latest_post_dry_cancel
                            .replace(req.cancel_token().clone())
                        {
                            prev.cancel();
                        }
                    }
                    CoalesceLane::VectorStems => {
                        if let Some(prev) = guard
                            .latest_vector_stems_cancel
                            .replace(req.cancel_token().clone())
                        {
                            prev.cancel();
                        }
                    }
                    CoalesceLane::OverviewVisual(art_id, hz_milli) => {
                        guard.next_visual_gen = guard.next_visual_gen.wrapping_add(1);
                        let gen_id = guard.next_visual_gen;
                        if let Some((_, prev)) = guard
                            .latest_visual_cancels
                            .insert((art_id, hz_milli), (gen_id, req.cancel_token().clone()))
                        {
                            prev.cancel();
                        }
                    }
                    CoalesceLane::None => {}
                }
                let mut kept = VecDeque::with_capacity(guard.pending.len());
                let mut removed = 0_usize;
                while let Some(queued) = guard.pending.pop_front() {
                    if queued.coalesce_lane() == lane {
                        queued.cancel_token().cancel();
                        match queued {
                            JobRequest::OverviewVisual { artifact, .. } => {
                                cancelled_outcomes.push(JobOutcome::OverviewVisualCancelled {
                                    artifact_id: artifact.id,
                                });
                            }
                            JobRequest::PrewarmVectorStems { basis_artifact, .. } => {
                                cancelled_outcomes.push(JobOutcome::VectorStemsCancelled {
                                    basis_artifact_id: basis_artifact.id,
                                });
                            }
                            _ => {}
                        }
                        removed += 1;
                    } else {
                        kept.push_back(queued);
                    }
                }
                guard.pending = kept;
                if removed > 0 {
                    self.total_coalesced.fetch_add(removed, Ordering::SeqCst);
                }
            }

            if guard.pending.len() >= guard.max_pending {
                // Drop oldest coalescable tile/visual preview if full; emit explicit cancel
                // outcomes so caller in-flight sets never retain permanent stale markers.
                if let Some(pos) = guard.pending.iter().position(|r| {
                    matches!(
                        r,
                        JobRequest::SpectrogramTile { .. }
                            | JobRequest::OverviewVisual { .. }
                            | JobRequest::PrewarmVectorStems { .. }
                            | JobRequest::ComputeMeasurement { .. }
                    )
                }) {
                    if let Some(dropped) = guard.pending.remove(pos) {
                        dropped.cancel_token().cancel();
                        match dropped {
                            JobRequest::SpectrogramTile { key, .. } => {
                                cancelled_outcomes
                                    .push(JobOutcome::SpectrogramTileCancelled { key });
                            }
                            JobRequest::OverviewVisual {
                                artifact, max_hz, ..
                            } => {
                                guard
                                    .latest_visual_cancels
                                    .remove(&(artifact.id, overview_max_hz_milli(max_hz)));
                                cancelled_outcomes.push(JobOutcome::OverviewVisualCancelled {
                                    artifact_id: artifact.id,
                                });
                            }
                            JobRequest::PrewarmVectorStems { basis_artifact, .. } => {
                                guard.latest_vector_stems_cancel = None;
                                cancelled_outcomes.push(JobOutcome::VectorStemsCancelled {
                                    basis_artifact_id: basis_artifact.id,
                                });
                            }
                            JobRequest::ComputeMeasurement { artifact, .. } => {
                                cancelled_outcomes.push(JobOutcome::MeasurementCancelled {
                                    artifact_id: artifact.id,
                                    artifact_sha256: artifact.sha256.clone(),
                                });
                            }
                            _ => {}
                        }
                        self.total_coalesced.fetch_add(1, Ordering::SeqCst);
                    }
                } else {
                    return Err(JobError {
                        stage: "runner",
                        message: format!("Bounded job queue full ({} pending)", guard.max_pending),
                        cancelled: false,
                    });
                }
            }

            guard.pending.push_back(req);
            self.total_submitted.fetch_add(1, Ordering::SeqCst);
            cvar.notify_one();
        }
        if !cancelled_outcomes.is_empty() {
            for item in cancelled_outcomes {
                let _ = self.tx.send(item);
            }
            if let Some(wake) = &self.on_outcome {
                wake();
            }
        }
        Ok(())
    }

    /// Cancel all queued and tracked preview jobs immediately (e.g., on source swap or window close).
    pub fn cancel_all_pending(&self) {
        let mut cancelled_outcomes = Vec::new();
        {
            let (lock, _) = &*self.shared;
            if let Ok(mut guard) = lock.lock() {
                for slot in &mut guard.active_worker_cancels {
                    if let Some(tok) = slot.take() {
                        tok.cancel();
                    }
                }
                if let Some(tok) = guard.latest_candidate_preview_cancel.take() {
                    tok.cancel();
                }
                if let Some(tok) = guard.latest_post_dry_cancel.take() {
                    tok.cancel();
                }
                if let Some(tok) = guard.latest_vector_stems_cancel.take() {
                    tok.cancel();
                }
                for (_, (_, tok)) in guard.latest_visual_cancels.drain() {
                    tok.cancel();
                }
                while let Some(job) = guard.pending.pop_front() {
                    job.cancel_token().cancel();
                    if let Some(outcome) = cancelled_outcome_for_queued(job) {
                        cancelled_outcomes.push(outcome);
                    }
                }
            }
        }
        if !cancelled_outcomes.is_empty() {
            for item in cancelled_outcomes {
                let _ = self.tx.send(item);
            }
            if let Some(wake) = &self.on_outcome {
                wake();
            }
        }
    }

    /// Non-blocking drain of all ready job outcomes.
    pub fn drain_outcomes(&self) -> Vec<JobOutcome> {
        let mut out = Vec::new();
        if let Ok(rx) = self.rx.lock() {
            while let Ok(item) = rx.try_recv() {
                out.push(item);
            }
        }
        out
    }

    /// Blocking receive with timeout (useful for deterministic headless integration tests).
    pub fn recv_timeout(&self, timeout: std::time::Duration) -> Option<JobOutcome> {
        self.rx.lock().ok()?.recv_timeout(timeout).ok()
    }

    /// Stop accepting new work, cancel all queued and tracked preview jobs, and wake workers
    /// without blocking to join them yet (safe to call from UI shutdown callbacks).
    pub fn begin_shutdown(&self) {
        let mut cancelled_outcomes = Vec::new();
        {
            let (lock, cvar) = &*self.shared;
            if let Ok(mut guard) = lock.lock() {
                guard.shutdown = true;
                for slot in &mut guard.active_worker_cancels {
                    if let Some(tok) = slot.take() {
                        tok.cancel();
                    }
                }
                if let Some(tok) = guard.latest_candidate_preview_cancel.take() {
                    tok.cancel();
                }
                if let Some(tok) = guard.latest_post_dry_cancel.take() {
                    tok.cancel();
                }
                if let Some(tok) = guard.latest_vector_stems_cancel.take() {
                    tok.cancel();
                }
                for (_, (_, tok)) in guard.latest_visual_cancels.drain() {
                    tok.cancel();
                }
                while let Some(job) = guard.pending.pop_front() {
                    job.cancel_token().cancel();
                    if let Some(outcome) = cancelled_outcome_for_queued(job) {
                        cancelled_outcomes.push(outcome);
                    }
                }
            }
            cvar.notify_all();
        }
        if !cancelled_outcomes.is_empty() {
            for item in cancelled_outcomes {
                let _ = self.tx.send(item);
            }
            if let Some(wake) = &self.on_outcome {
                wake();
            }
        }
    }

    /// Cancel pending work, wake all workers, and join every worker thread cleanly.
    pub fn shutdown(&mut self) {
        self.begin_shutdown();
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

impl Drop for JobRunner {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct InFlightGuard<'a>(&'a AtomicUsize);

impl<'a> InFlightGuard<'a> {
    fn new(counter: &'a AtomicUsize) -> Self {
        counter.fetch_add(1, Ordering::SeqCst);
        Self(counter)
    }
}

impl Drop for InFlightGuard<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

struct ActiveCancelSlotGuard<'a> {
    lock: &'a Mutex<QueueState>,
    worker_idx: usize,
    visual_key_gen: Option<((ArtifactId, u32), u64)>,
}

impl Drop for ActiveCancelSlotGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.lock.lock() {
            if let Some(slot) = guard.active_worker_cancels.get_mut(self.worker_idx) {
                *slot = None;
            }
            if let Some((key, gen_id)) = self.visual_key_gen {
                if guard
                    .latest_visual_cancels
                    .get(&key)
                    .is_some_and(|(stored_gen, _)| *stored_gen == gen_id)
                {
                    guard.latest_visual_cancels.remove(&key);
                }
            }
        }
    }
}

fn worker_loop(
    worker_idx: usize,
    shared: Arc<(Mutex<QueueState>, Condvar)>,
    tx: mpsc::Sender<JobOutcome>,
    in_flight: Arc<AtomicUsize>,
    on_outcome: Option<Arc<dyn Fn() + Send + Sync>>,
) {
    let (lock, cvar) = &*shared;
    loop {
        let (req, visual_key_gen) = {
            let mut guard = match lock.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            while guard.pending.is_empty() && !guard.shutdown {
                guard = match cvar.wait(guard) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
            if guard.shutdown && guard.pending.is_empty() {
                return;
            }
            match guard.pending.pop_front() {
                Some(job) => {
                    if let Some(slot) = guard.active_worker_cancels.get_mut(worker_idx) {
                        *slot = Some(job.cancel_token().clone());
                    }
                    let vkg = match job.coalesce_lane() {
                        CoalesceLane::OverviewVisual(art_id, hz_milli) => {
                            let key = (art_id, hz_milli);
                            guard
                                .latest_visual_cancels
                                .get(&key)
                                .map(|(g, _)| (key, *g))
                        }
                        _ => None,
                    };
                    (job, vkg)
                }
                None => continue,
            }
        };

        let panic_guard = req.completion_guard();
        let outcome = {
            let _in_flight_guard = InFlightGuard::new(&in_flight);
            let _active_cancel_guard = ActiveCancelSlotGuard {
                lock,
                worker_idx,
                visual_key_gen,
            };
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| execute_job(req))) {
                Ok(res) => res,
                Err(_) => Some(JobOutcome::Failed {
                    guard: panic_guard,
                    error: JobError {
                        stage: "worker",
                        message: "Background worker recovered from an unexpected panic".to_owned(),
                        cancelled: false,
                    },
                }),
            }
        };

        if let Some(outcome) = outcome {
            let _ = tx.send(outcome);
            if let Some(wake) = &on_outcome {
                wake();
            }
        }
    }
}

/// Execute a single job synchronously (also callable directly in deterministic unit tests).
pub fn execute_job(req: JobRequest) -> Option<JobOutcome> {
    match req {
        JobRequest::LoadWav {
            guard,
            path,
            artifact_id,
            cancel,
        } => {
            if cancel.is_cancelled() {
                return Some(JobOutcome::Failed {
                    guard,
                    error: JobError {
                        stage: "load_wav",
                        message: "Cancelled before decode".to_owned(),
                        cancelled: true,
                    },
                });
            }
            match load_validated_wav_artifact_with_inspection(&path, artifact_id) {
                Ok((artifact, name, inspection)) => {
                    if cancel.is_cancelled() {
                        return Some(JobOutcome::Failed {
                            guard,
                            error: JobError {
                                stage: "load_wav",
                                message: "Cancelled after decode".to_owned(),
                                cancelled: true,
                            },
                        });
                    }
                    Some(JobOutcome::WavLoaded {
                        guard,
                        path,
                        name,
                        artifact,
                        inspection: Box::new(inspection),
                    })
                }
                Err(message) => Some(JobOutcome::Failed {
                    guard,
                    error: JobError {
                        stage: "load_wav",
                        message,
                        cancelled: false,
                    },
                }),
            }
        }
        JobRequest::DryRegen { spec, cancel } => execute_dry_job(spec, cancel, false),
        JobRequest::CandidateDryPreview { spec, cancel } => execute_dry_job(spec, cancel, true),
        JobRequest::RegionEdit { spec, cancel } => {
            if cancel.is_cancelled() {
                return Some(JobOutcome::Failed {
                    guard: Some(spec.guard),
                    error: JobError {
                        stage: "region_edit",
                        message: "Cancelled before Stage 2 edit".to_owned(),
                        cancelled: true,
                    },
                });
            }
            let eff_action =
                region_edit::resolve_effective_action(spec.edit.action, &spec.edit.note)
                    .unwrap_or(spec.edit.action);
            let edit_res = if eff_action.is_anchor_locked_touchup() {
                let anchor_slice: &[f32] = spec
                    .anchor_dry_samples
                    .as_deref()
                    .unwrap_or(&spec.dry_samples);
                region_edit::apply_anchor_locked_vector_touchup(
                    anchor_slice,
                    &spec.dry_samples,
                    spec.performance.rate(),
                    &spec.edit,
                )
            } else {
                region_edit::apply_dry_region_edit(
                    &spec.dry_samples,
                    &*spec.performance,
                    &spec.source_entry,
                    &spec.voicing,
                    &spec.edit,
                )
            };
            match edit_res {
                Ok(output) => {
                    // Audit R06: re-check cancellation AFTER expensive Stage 2 DSP finishes.
                    if cancel.is_cancelled() {
                        return Some(JobOutcome::Failed {
                            guard: Some(spec.guard),
                            error: JobError {
                                stage: "region_edit",
                                message: "Cancelled after Stage 2 edit".to_owned(),
                                cancelled: true,
                            },
                        });
                    }
                    Some(JobOutcome::RegionEditReady {
                        guard: spec.guard,
                        output,
                    })
                }
                Err(e) => Some(JobOutcome::Failed {
                    guard: Some(spec.guard),
                    error: JobError {
                        stage: "region_edit",
                        message: format!("Stage 2 region edit failed: {e}"),
                        cancelled: false,
                    },
                }),
            }
        }
        JobRequest::PostDry { spec, cancel } => {
            if cancel.is_cancelled() {
                return None;
            }
            let (effective_dry, hdr_telemetry): (
                std::borrow::Cow<'_, [f32]>,
                Option<crate::book_priors::HdrSolidTelemetry>,
            ) = if let Some((ref prior_id, ref hdr_controls)) = spec.hdr_solid {
                let Some(prior) = crate::book_priors::lookup_book_prior(prior_id) else {
                    return Some(JobOutcome::Failed {
                        guard: Some(spec.guard),
                        error: JobError {
                            stage: "post_dry",
                            message: format!("Unknown book prior catalog ID: '{prior_id}'"),
                            cancelled: false,
                        },
                    });
                };
                let (solid_dry, _trash_dry, telemetry) =
                    crate::book_priors::AcousticHdrSolidPipeline::solidify_and_grade_mono(
                        &spec.dry_samples,
                        spec.sample_rate,
                        prior,
                        &[],
                        hdr_controls,
                    );
                if cancel.is_cancelled() {
                    return None;
                }
                (std::borrow::Cow::Owned(solid_dry), Some(telemetry))
            } else {
                (std::borrow::Cow::Borrowed(&spec.dry_samples), None)
            };
            let mut output = pipeline::run_post_dry_pipeline(
                &effective_dry,
                spec.sample_rate,
                &spec.config,
                &spec.sources,
                &spec.mics,
                &spec.surfaces,
            );
            if hdr_telemetry.is_some() {
                output.summary.dry_sha256 = crate::app_session::sha256_f32_slice(&spec.dry_samples);
                output.summary.bit_identical_to_dry =
                    output.samples.as_slice() == spec.dry_samples.as_ref();
                output.hdr_telemetry = hdr_telemetry;
            }
            if cancel.is_cancelled() {
                return None;
            }
            Some(JobOutcome::PostDryReady {
                guard: spec.guard,
                output,
            })
        }
        JobRequest::PrewarmVectorStems {
            basis_artifact,
            prior_id,
            mut controls,
            cancel,
        } => {
            if cancel.is_cancelled() {
                return Some(JobOutcome::VectorStemsCancelled {
                    basis_artifact_id: basis_artifact.id,
                });
            }
            let Some(prior) = crate::book_priors::lookup_book_prior(&prior_id) else {
                return Some(JobOutcome::Failed {
                    guard: None,
                    error: JobError {
                        stage: "vector_stems",
                        message: format!("Unknown book prior catalog ID: '{prior_id}'"),
                        cancelled: false,
                    },
                });
            };
            controls.max_waves_per_slice = controls.max_waves_per_slice.clamp(16, 400);
            let stems =
                crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
                    &basis_artifact.samples,
                    basis_artifact.sample_rate,
                    prior,
                    &[],
                    &controls,
                );
            if cancel.is_cancelled() {
                return Some(JobOutcome::VectorStemsCancelled {
                    basis_artifact_id: basis_artifact.id,
                });
            }
            Some(JobOutcome::VectorStemsReady {
                basis_artifact_id: basis_artifact.id,
                basis_sha256: basis_artifact.sha256.clone(),
                stems: Arc::new(stems),
            })
        }
        JobRequest::OverviewVisual {
            artifact,
            max_hz,
            cancel,
        } => {
            if cancel.is_cancelled() {
                return Some(JobOutcome::OverviewVisualCancelled {
                    artifact_id: artifact.id,
                });
            }
            let safe_max_hz = sanitize_overview_max_hz(max_hz, artifact.sample_rate);
            let visual =
                Visual::measure_range(&artifact.samples, artifact.sample_rate, safe_max_hz);
            if cancel.is_cancelled() {
                return Some(JobOutcome::OverviewVisualCancelled {
                    artifact_id: artifact.id,
                });
            }
            Some(JobOutcome::OverviewVisualReady {
                artifact_id: artifact.id,
                max_hz: safe_max_hz,
                visual,
            })
        }
        JobRequest::SpectrogramTile {
            artifact,
            key,
            cancel,
        } => {
            if cancel.is_cancelled() {
                return Some(JobOutcome::SpectrogramTileCancelled { key });
            }
            let tile = Arc::new(visualization::compute_spectrogram_tile(
                &artifact.samples,
                key,
            ));
            if cancel.is_cancelled() {
                return Some(JobOutcome::SpectrogramTileCancelled { key });
            }
            Some(JobOutcome::SpectrogramTileReady { tile })
        }
        JobRequest::ComputeMeasurement { artifact, cancel } => {
            if cancel.is_cancelled() {
                return Some(JobOutcome::MeasurementCancelled {
                    artifact_id: artifact.id,
                    artifact_sha256: artifact.sha256.clone(),
                });
            }
            match metrics::compute_artifact_measurement(
                artifact.id,
                artifact.sha256.clone(),
                &artifact.samples,
                artifact.channels,
                artifact.sample_rate,
            ) {
                Ok(m) => {
                    if cancel.is_cancelled() {
                        return Some(JobOutcome::MeasurementCancelled {
                            artifact_id: artifact.id,
                            artifact_sha256: artifact.sha256.clone(),
                        });
                    }
                    Some(JobOutcome::MeasurementReady {
                        artifact_id: artifact.id,
                        artifact_sha256: artifact.sha256.clone(),
                        measurement: Arc::new(m),
                    })
                }
                Err(e) => Some(JobOutcome::Failed {
                    guard: None,
                    error: JobError {
                        stage: "measurement",
                        message: format!("Artifact measurement failed: {e}"),
                        cancelled: false,
                    },
                }),
            }
        }
    }
}

fn execute_dry_job(
    spec: DryJobSpec,
    cancel: CancellationToken,
    is_candidate_preview: bool,
) -> Option<JobOutcome> {
    let stage = if is_candidate_preview {
        "candidate_preview"
    } else {
        "dry_regen"
    };
    if cancel.is_cancelled() {
        return Some(JobOutcome::Failed {
            guard: Some(spec.guard),
            error: JobError {
                stage,
                message: "Cancelled before Stage 1 synthesis".to_owned(),
                cancelled: true,
            },
        });
    }
    let perf = if let Some(existing) = spec.existing_evidence {
        if let Err(e) = existing.validate_source_free_packet() {
            return Some(JobOutcome::Failed {
                guard: Some(spec.guard),
                error: JobError {
                    stage,
                    message: format!("Existing evidence packet validation failed: {e}"),
                    cancelled: false,
                },
            });
        }
        (*existing).clone()
    } else {
        let [s0, s1] = spec.excerpt_span;
        let end = s1.min(spec.source_samples.len());
        let start = s0.min(end);
        let excerpt = &spec.source_samples[start..end];
        match reperform::analyze_for_source_cancellable(
            excerpt,
            spec.sample_rate,
            &spec.source_entry,
            Some(&cancel),
        ) {
            Ok((p, _analyzer_label)) => p,
            Err(e) => {
                let was_cancelled = cancel.is_cancelled();
                return Some(JobOutcome::Failed {
                    guard: Some(spec.guard),
                    error: JobError {
                        stage,
                        message: format!("Stage 1 cue analysis failed: {e}"),
                        cancelled: was_cancelled,
                    },
                });
            }
        }
    };
    if cancel.is_cancelled() {
        return Some(JobOutcome::Failed {
            guard: Some(spec.guard),
            error: JobError {
                stage,
                message: "Cancelled after cue analysis".to_owned(),
                cancelled: true,
            },
        });
    }
    match perf.synthesize_dry_with_instructions(
        &spec.source_entry,
        &spec.voicing,
        spec.render_instructions.as_deref(),
        Some(&cancel),
    ) {
        Ok(samples) => {
            if cancel.is_cancelled() {
                return Some(JobOutcome::Failed {
                    guard: Some(spec.guard),
                    error: JobError {
                        stage,
                        message: "Cancelled after synthesis".to_owned(),
                        cancelled: true,
                    },
                });
            }
            if is_candidate_preview {
                Some(JobOutcome::CandidatePreviewReady {
                    guard: spec.guard,
                    performance: perf,
                    render_instructions: spec.render_instructions,
                    samples,
                })
            } else {
                Some(JobOutcome::DryReady {
                    guard: spec.guard,
                    performance: perf,
                    render_instructions: spec.render_instructions,
                    samples,
                })
            }
        }
        Err(e) => {
            let was_cancelled = cancel.is_cancelled();
            Some(JobOutcome::Failed {
                guard: Some(spec.guard),
                error: JobError {
                    stage,
                    message: format!("Stage 1 synthesis failed: {e}"),
                    cancelled: was_cancelled,
                },
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_session::AudioOrigin;
    use crate::visualization::FrequencyScale;

    #[test]
    fn cancel_all_pending_emits_tile_cancelled_outcomes() {
        let woke = Arc::new(AtomicUsize::new(0));
        let woke_cb = woke.clone();
        let runner = JobRunner::new(
            1,
            8,
            Some(Arc::new(move || {
                woke_cb.fetch_add(1, Ordering::SeqCst);
            })),
        );
        let art = Arc::new(
            AudioArtifact::new_mono(
                1,
                AudioOrigin::OriginalSource,
                48_000,
                vec![0.0_f32; 4800],
                None,
                "cfg".into(),
            )
            .unwrap(),
        );
        let key = SpectrogramTileKey {
            artifact_id: 1,
            sample_rate: 48_000,
            channel: 0,
            frame_start: 0,
            frame_end: 4800,
            fft_size: 1024,
            width: 64,
            height: 32,
            max_hz_milli: 8_000_000,
            scale: FrequencyScale::Linear,
            floor_db_deci: -900,
            color_map: visualization::SpectrogramColorMap::SpectraDark,
            resolution: visualization::SpectrogramResolution::Balanced,
        };
        // Pre-cancel so even if worker dequeues it immediately, it returns SpectrogramTileCancelled.
        let tok = CancellationToken::new();
        tok.cancel();
        runner
            .submit(JobRequest::SpectrogramTile {
                artifact: art,
                key,
                cancel: tok,
            })
            .unwrap();
        runner.cancel_all_pending();
        let mut outcomes = runner.drain_outcomes();
        if outcomes.is_empty() {
            if let Some(item) = runner.recv_timeout(std::time::Duration::from_secs(2)) {
                outcomes.push(item);
            }
        }
        assert!(
            outcomes
                .iter()
                .any(|o| matches!(o, JobOutcome::SpectrogramTileCancelled { key: k } if *k == key)),
            "cancelled SpectrogramTile must emit SpectrogramTileCancelled"
        );
        assert!(woke.load(Ordering::SeqCst) >= 1);
    }

    #[test]
    fn overview_visual_per_artifact_coalescing_and_terminal_cancellation_outcomes() {
        let runner = JobRunner::new(1, 2, None);
        let art_a = Arc::new(
            AudioArtifact::new_mono(
                10,
                AudioOrigin::OriginalSource,
                48_000,
                vec![0.1_f32; 4800],
                None,
                "cfg-a".into(),
            )
            .unwrap(),
        );
        let art_b = Arc::new(
            AudioArtifact::new_mono(
                20,
                AudioOrigin::Stage1Dry,
                48_000,
                vec![0.2_f32; 4800],
                None,
                "cfg-b".into(),
            )
            .unwrap(),
        );
        // Submit A then B: different artifacts must NOT cancel each other.
        let tok_a = CancellationToken::new();
        let tok_b = CancellationToken::new();
        runner
            .submit(JobRequest::OverviewVisual {
                artifact: art_a.clone(),
                max_hz: 8000.0,
                cancel: tok_a.clone(),
            })
            .unwrap();
        runner
            .submit(JobRequest::OverviewVisual {
                artifact: art_b.clone(),
                max_hz: 8000.0,
                cancel: tok_b.clone(),
            })
            .unwrap();
        assert!(
            !tok_a.is_cancelled(),
            "submitting artifact B must not cancel artifact A"
        );

        let mut ready_ids = std::collections::HashSet::new();
        for _ in 0..2 {
            let item = runner
                .recv_timeout(std::time::Duration::from_secs(3))
                .expect("expected terminal outcome for overview visual");
            match item {
                JobOutcome::OverviewVisualReady { artifact_id, .. } => {
                    ready_ids.insert(artifact_id);
                }
                other => panic!("unexpected outcome: {:?}", std::mem::discriminant(&other)),
            }
        }
        assert!(ready_ids.contains(&10));
        assert!(ready_ids.contains(&20));

        // Pre-cancelled overview must still emit OverviewVisualCancelled terminal outcome.
        let cancelled = CancellationToken::new();
        cancelled.cancel();
        let outcome = execute_job(JobRequest::OverviewVisual {
            artifact: art_a,
            max_hz: 8000.0,
            cancel: cancelled,
        });
        assert!(matches!(
            outcome,
            Some(JobOutcome::OverviewVisualCancelled { artifact_id: 10 })
        ));
    }
}

#[cfg(test)]
#[path = "app_jobs_tests.rs"]
mod app_jobs_tests;
