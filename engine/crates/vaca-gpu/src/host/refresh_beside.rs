//! A submission's last refreshes, made by a thread of ours while the
//! submitting thread goes on with the rest of its preparing
//! (`VACA_REFRESH_BESIDE=1`; off by default, and only with the submission's
//! one asking, `crate::watch::once`).
//!
//! Why: bringing host copies up to date is the frame line's "refreshes", 9.7 to
//! 20.5 ms of the submitting thread a frame in the quality-card run of
//! 2026-12-01 (55 flushes of 5,222 ranges a frame, 4,239 of them known to copy
//! nothing), made after the submission's last step and before its lists go to
//! the card; the card stood idle behind that thread for 24.6 to 57.3 ms a frame
//! in the same run. See `PLAN_RELAY_GPU.md`, "Carril crítico", 1.
//!
//! What the submitting thread does between the hand-over and the wait — the
//! snapshots of the ranges shaders may write, the copies in the card's memory,
//! the heaps' records and the slots that wait for them — reads title memory and
//! the journal, not the host copies the refreshes write; the copies in the
//! card's memory do read them (`Host::card_before`, `Host::card_take`), and are
//! what the wait stands in front of.
//!
//! What would go wrong without that wait: a copy in the card's memory read
//! while its host copy is being refreshed, and lists reading a copy that was
//! not brought up to date. The ranges still pending when lists go are counted
//! ([`csv::STALE`]), and are 0 unless the wait is left out on purpose
//! (`VACA_REFRESH_BESIDE_NOWAIT=1`, which exists to show the count moving).
//!
//! What the job does not do: ask the write watch. The journal's asking is the
//! submitting thread's, made when its submission starts and ended with it, so
//! the job is given `kept = true` ([`super::refresh_all`]): it sifts and copies
//! against the `ahead` ranges as they were at the hand-over, and asks nothing.
//!
//! Measured on 2026-12-01 (`bench-beside-20261201-010130.csv`): the submitting
//! thread's refreshes 8.0 ms -> 4.6 ms a frame, but it stands 11.4 ms at the
//! fence, and the frame does not change (74.6 against 75.3 ms). Left off by
//! default: what the refresh overlaps with, between the last step and the
//! lists going, is only the snapshots (0.0 ms measured) and nothing else; the
//! expensive refreshes are the 62 flushes among the steps, each before its own
//! title write, which no thread can take. It also costs the batch's vectors
//! their capacity (a `Vec` of some 5,000 ranges per submission).

use std::sync::Condvar;
use std::sync::atomic::AtomicU64;

use super::*;

/// One submission's pending refreshes, and the write watch's asking they are
/// sifted against.
struct Job {
    refreshes: Vec<(std::sync::Arc<crate::shadow::Shadow>, usize, usize)>,
    ahead: Vec<(usize, usize)>,
}

struct Beside {
    jobs: Mutex<std::sync::mpsc::Sender<Job>>,
    /// Jobs handed over: the value the wait is for.
    given: AtomicU64,
}

/// A submission's refreshes handed over, and how many ranges they are.
pub(super) struct Handoff {
    value: u64,
    ranges: usize,
}

/// Jobs made.
static MADE: Mutex<u64> = Mutex::new(0);
/// The wait for [`MADE`] to reach a job's value.
static MADE_WOKE: Condvar = Condvar::new();

/// Jobs, ranges, microseconds made, and microseconds stood at the fence (the
/// submitting threads').
static STATS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// Whether the last refreshes of a submission are made by a thread of ours.
fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::asked_for!("VACA_REFRESH_BESIDE") && crate::watch::once())
}

/// Whether the wait is left out, to see the count of what it holds back.
fn nowait() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::asked_for!("VACA_REFRESH_BESIDE_NOWAIT"))
}

fn get() -> Option<&'static Beside> {
    static BESIDE: OnceLock<Option<Beside>> = OnceLock::new();
    BESIDE
        .get_or_init(|| {
            let (jobs, receiver) = std::sync::mpsc::channel::<Job>();
            let spawned = std::thread::Builder::new().name("vaca-refresh".into()).spawn(move || {
                crate::cores::keep_on_fast_cores("vaca-refresh");
                for job in receiver {
                    // (A refresh that panics would leave the submitting thread
                    // standing at the fence for ever: say so and abort, as any
                    // other fatal host failure.)
                    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| made(job))).is_err() {
                        fail(format_args!(
                            "a submission's last refreshes panicked: the fence before its lists would never be signalled"
                        ));
                    }
                }
            });
            if let Err(e) = spawned {
                tracing::warn!(
                    error = %e,
                    "no thread for the last refreshes of a submission: they are made by the thread that sends (VACA_REFRESH_BESIDE=1)"
                );
                return None;
            }
            tracing::info!(
                "the last refreshes of a submission are made by a thread of its own, beside the submitting thread (VACA_REFRESH_BESIDE=1)"
            );
            Some(Beside { jobs: Mutex::new(jobs), given: AtomicU64::new(0) })
        })
        .as_ref()
}

/// Hands the submission's pending refreshes over: what [`wait`] is for.
pub(super) fn take(batch: &mut super::Batch) -> Option<Handoff> {
    if batch.refreshes.is_empty() || !on() {
        return None;
    }
    let beside = get()?;
    let mut ahead = Vec::new();
    crate::watch::ahead_snapshot_into(&mut ahead);
    let ranges = batch.refreshes.len();
    let job = Job { refreshes: std::mem::take(&mut batch.refreshes), ahead };
    let value = beside.given.fetch_add(1, Ordering::Relaxed) + 1;
    STATS[1].fetch_add(ranges as u64, Ordering::Relaxed);
    let jobs = beside.jobs.lock().unwrap_or_else(|e| e.into_inner());
    if jobs.send(job).is_err() {
        fail(format_args!("the thread that makes a submission's last refreshes is gone"));
    }
    drop(jobs);
    Some(Handoff { value, ranges })
}

fn made(job: Job) {
    let started = std::time::Instant::now();
    let Job { mut refreshes, mut ahead } = job;
    // (The submission's one asking stands: the job asks nothing of the
    // journal, whose asking is the submitting thread's.)
    refresh_all(&mut refreshes, &mut ahead, true);
    let us = started.elapsed().as_micros() as u64;
    STATS[0].fetch_add(us, Ordering::Relaxed);
    STATS[2].fetch_add(1, Ordering::Relaxed);
    {
        let mut done = MADE.lock().unwrap_or_else(|e| e.into_inner());
        *done += 1;
    }
    MADE_WOKE.notify_all();
    let jobs = STATS[2].load(Ordering::Relaxed);
    if jobs.is_power_of_two() || jobs.is_multiple_of(1000) {
        tracing::info!(
            jobs,
            ranges = STATS[1].load(Ordering::Relaxed),
            made_ms = STATS[0].load(Ordering::Relaxed) / 1000,
            last_ms = us / 1000,
            stood_ms = STATS[3].load(Ordering::Relaxed) / 1000,
            "the last refreshes of submissions made beside them"
        );
    }
}

/// The fence: the lists of the submission that handed `handoff` over do not go
/// to the card before its refreshes are made. Without the wait the ranges are
/// counted as stale ([`csv::STALE`]), which is what the wait keeps at 0.
pub(super) fn wait(handoff: Option<Handoff>) {
    let Some(Handoff { value, ranges }) = handoff else { return };
    if nowait() {
        CSV_STATS[csv::STALE].fetch_add(ranges as u64, Ordering::Relaxed);
        return;
    }
    let started = std::time::Instant::now();
    {
        let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
        while *made < value {
            made = MADE_WOKE.wait(made).unwrap_or_else(|e| e.into_inner());
        }
    }
    let us = started.elapsed().as_micros() as u64;
    STATS[3].fetch_add(us, Ordering::Relaxed);
    CSV_STATS[csv::FENCE].fetch_add(us, Ordering::Relaxed);
}
