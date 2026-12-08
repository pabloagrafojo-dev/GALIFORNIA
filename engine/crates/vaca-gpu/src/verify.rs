//! Exact looks at uploaded textures picked by index (`VACA_VERIFY`, on
//! unless `0`).
//!
//! A slot uploaded whole is looked at again by the texture pass, which
//! reads three windows of 16 KiB of its memory (`crate::texture::fingerprint`)
//! and compares them with what they held just after the upload. Two things
//! get past that for good: bytes that change between the windows (the
//! largest level is three quarters of a texture and has two windows), and
//! bytes that arrive between the read that filled the staging buffer and the
//! read of the windows, which are then taken for what was uploaded. The slot
//! shows what its memory held before, another texture's picture as often as
//! not, until the title writes its view again. Where the pass does look at
//! every byte (the sources of a decoration bake, `State::bring_bake_sources`)
//! it finds one host copy in six filled from other bytes than its memory
//! holds (run 151828: 120 of 722).
//!
//! Here every byte is read, on a thread of its own: of each texture the pass
//! uploaded, [`watch`] keeps where its memory is and the digest of the bytes
//! its host copy was filled from (`crate::texture::held_span`: the very read
//! that filled it). The thread reads that memory again and again, the young
//! uploads often and the old ones seldom, those no shader samples
//! (`crate::sampled`) hardly at all, within a count of megabytes a second
//! (`VACA_VERIFY_MBPS`, 300). A texture whose memory holds other bytes is
//! told to the next texture pass (`crate::descriptor::host::exact_changed`),
//! which uploads it as it does one whose memory was written.
//!
//! The thread touches nothing of the heaps or the queue: title memory, read
//! as the pass reads it, and its own table.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use crate::object::This;
use crate::texture::Digest;

/// Frames from an upload to its first exact look, and the least between two.
const FIRST: u64 = 16;
/// Frames between two looks at most (a texture shaders sample).
const MOST_WAIT: u64 = 900;
/// Frames until a texture no shader sampled lately is asked about again.
const UNSEEN_WAIT: u64 = 600;
/// Frames after which a texture found changed, and not uploaded again, is
/// forgotten: nothing shows it.
const FLAGGED_FOR: u64 = 600;
/// Frames until one found changed is read again if nothing uploaded it.
const FLAGGED_WAIT: u64 = 64;
/// Textures larger than this are left to the pass's looks.
const MOST_BYTES: usize = 128 << 20;
const MOST_ENTRIES: usize = 200_000;

struct Entry {
    size: usize,
    held: Digest,
    /// A slot that shows it (the last the pass told of).
    index: u32,
    /// Format, width, height: for the log.
    what: [u32; 3],
    /// The bytes the pass's looks read windows of, and what they hold as
    /// long as those looks find nothing (`crate::texture::fingerprint`), if
    /// known of this copy: whether those looks could have found a change.
    span: Option<(u64, u64)>,
    /// The frame of the upload, and of the next look.
    uploaded: u64,
    next: u64,
    /// The frame it was first found changed in (0: it was not).
    flagged: u64,
    /// Times in a row an upload of it was found changed again.
    strikes: u8,
}

/// By where the texture's memory starts.
static TABLE: Mutex<Option<HashMap<usize, Entry>>> = Mutex::new(None);
static STARTED: AtomicBool = AtomicBool::new(false);

/// Since the start: looks, their bytes, textures found changed, looks left
/// out as no shader sampled the slot, textures whose memory went, textures
/// told of by the pass, and of those found changed the ones whose windows
/// held what they held at the upload (the pass's looks never find those).
static COUNTS: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];
const LOOKS: usize = 0;
const BYTES: usize = 1;
const CHANGED: usize = 2;
const UNSEEN: usize = 3;
const GONE: usize = 4;
const FED: usize = 5;
const WINDOWS_SAME: usize = 6;

/// Slots shaders sample whose texture waits for its memory
/// ([`waiting`]): looks that found one so, and the textures logged.
static WAITING: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static WAITING_SAID: Mutex<Option<HashSet<u64>>> = Mutex::new(None);

pub(crate) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VACA_VERIFY").is_none_or(|v| v != "0"))
}

/// When the pass was last asked to tell of a texture nothing is kept of
/// ([`missing`]), by where its memory starts.
static ASKED: Mutex<Option<HashMap<usize, u64>>> = Mutex::new(None);
/// Frames until it is asked again: a texture whose host copy has no digest
/// (read through tables, made small) has none at the next look either.
const ASK_AGAIN: u64 = 120;

/// A look of the pass found the windows of the `len` bytes at `memory` as
/// they were at the upload (`print`). Whether nothing is kept of that
/// texture and the pass was not asked of it lately: it tells of it now
/// ([`watch`]).
pub(crate) fn looked(memory: u64, len: u64, print: u64, frame: u64) -> bool {
    if !on() {
        return false;
    }
    let memory = memory as usize;
    if let Some(e) = TABLE.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|map| map.get_mut(&memory)) {
        if e.span.is_none() {
            e.span = Some((len, print));
        }
        return false;
    }
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    let asked = asked.get_or_insert_with(HashMap::new);
    if asked.len() > MOST_ENTRIES {
        asked.clear();
    }
    match asked.get(&memory) {
        Some(&at) if frame < at + ASK_AGAIN => false,
        _ => {
            asked.insert(memory, frame);
            true
        }
    }
}

/// The pass uploaded the placed texture `resource` whole, or found its host
/// copy filled from the bytes its memory holds: slot `index` shows it from
/// level `first`. `what`: its format, width and height; `span`: the bytes
/// the pass's looks read windows of, and what those hold now.
pub(crate) fn watch(index: u32, resource: This, first: u32, what: [u32; 3], span: Option<(u64, u64)>, frame: u64) {
    if !on() {
        return;
    }
    let Some((memory, size, held)) = crate::texture::held_span(resource, first) else {
        return;
    };
    if size == 0 || size > MOST_BYTES {
        return;
    }
    start();
    let mut table = TABLE.lock().unwrap_or_else(|e| e.into_inner());
    let map = table.get_or_insert_with(HashMap::new);
    if let Some(e) = map.get_mut(&memory) {
        if e.held == held && e.size == size {
            // The copy it knows: its looks go on as they were.
            e.index = index;
            e.what = what;
            e.span = span.or(e.span);
        } else {
            // Uploaded again: looked at soon, later each time that found it
            // changed once more (a texture the title paints all the time).
            let strikes = e.strikes;
            let wait = FIRST << strikes.min(4);
            *e = Entry { size, held, index, what, span, uploaded: frame, next: frame + wait, flagged: 0, strikes };
        }
    } else if map.len() < MOST_ENTRIES {
        COUNTS[FED].fetch_add(1, Relaxed);
        map.insert(memory, Entry { size, held, index, what, span, uploaded: frame, next: frame + FIRST, flagged: 0, strikes: 0 });
    }
}

/// The host copy of the texture whose memory starts at `memory` holds the
/// bytes of `held` now, `size` of them (`Staging::note_held`: the upload
/// has run): what is kept of it is of that copy from here on.
pub(crate) fn held(memory: usize, size: usize, held: Digest) {
    if !STARTED.load(Relaxed) {
        return;
    }
    let frame = crate::frame::current();
    let mut table = TABLE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(e) = table.as_mut().and_then(|map| map.get_mut(&memory))
        && (e.held != held || e.size != size)
    {
        e.held = held;
        e.size = size;
        // (The windows' print the pass keeps is of this upload: told at its
        // next look, `looked`.)
        e.span = None;
        e.uploaded = frame;
        e.flagged = 0;
        e.next = frame + (FIRST << e.strikes.min(4));
    }
}

/// The pass recorded an upload of the texture whose memory starts at
/// `memory`: its host copy is not what it will be until that has run, and
/// is not looked at before.
pub(crate) fn uploading(memory: u64) {
    if !STARTED.load(Relaxed) {
        return;
    }
    let frame = crate::frame::current();
    let mut table = TABLE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(e) = table.as_mut().and_then(|map| map.get_mut(&(memory as usize))) {
        e.next = e.next.max(frame + 2 * FIRST);
    }
}

/// The pass found the memory of the texture slot `index` shows not there
/// (`mapped` of `len` bytes at `address`): counted, and said once a
/// texture, if shaders sampled the slot lately. Such a slot shows a
/// stand-in for as long as that lasts.
pub(crate) fn waiting(index: u32, address: u64, len: u64, mapped: u64, resource: &[u32; 14], view: &[u32; 16]) {
    if !on() || crate::sampled::sampled_lately(index, 90) != Some(true) {
        return;
    }
    WAITING[0].fetch_add(1, Relaxed);
    let new = WAITING_SAID.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new).insert(address);
    if new && WAITING[1].fetch_add(1, Relaxed) < 200 {
        tracing::warn!(
            slot = index,
            address = format_args!("{address:#x}"),
            bytes = len,
            mapped,
            format = resource[8],
            view_format = view[0],
            width = resource[4],
            height = resource[6],
            levels = resource[7] >> 16,
            first_level = crate::resource::first_mip(view),
            frame = crate::frame::current(),
            "a slot shaders sample shows a stand-in: its texture's memory is not there"
        );
    }
}

fn start() {
    if STARTED.swap(true, Relaxed) {
        return;
    }
    let made = std::thread::Builder::new().name("exact looks".into()).spawn(run);
    if let Err(error) = made {
        tracing::warn!(%error, "the thread of the exact looks at textures could not be made (VACA_VERIFY)");
    }
}

fn run() {
    crate::cores::keep_off_the_frames_cores("exact looks");
    let mbps = std::env::var("VACA_VERIFY_MBPS").ok().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(300).clamp(16, 8000);
    let a_second = (mbps << 20) as f64;
    tracing::info!(mbps, "textures picked by index are read whole again after their upload, on a thread of its own (VACA_VERIFY=0: not)");
    let (mut last, mut said) = (Instant::now(), Instant::now());
    let mut allowance = 0f64;
    let mut due: Vec<(u64, usize, usize, Digest, u32)> = Vec::new();
    let mut before = [0u64; 7];
    let mut behind = 0usize;
    loop {
        std::thread::sleep(Duration::from_millis(20));
        let now = Instant::now();
        allowance = (allowance + a_second * now.duration_since(last).as_secs_f64()).min(a_second / 4.0);
        last = now;
        let frame = crate::frame::current();
        due.clear();
        let entries = {
            let table = TABLE.lock().unwrap_or_else(|e| e.into_inner());
            let Some(map) = table.as_ref() else { continue };
            due.extend(map.iter().filter(|(_, e)| e.next <= frame).map(|(&memory, e)| (e.next, memory, e.size, e.held, e.index)));
            map.len()
        };
        // The one that waited longest first.
        due.sort_unstable_by_key(|d| d.0);
        let mut looked = 0;
        for &(_, memory, size, held, index) in &due {
            if allowance <= 0.0 {
                break;
            }
            looked += 1;
            let seen = crate::sampled::sampled_lately(index, 120) != Some(false);
            let holds = if seen {
                allowance -= size as f64;
                COUNTS[LOOKS].fetch_add(1, Relaxed);
                COUNTS[BYTES].fetch_add(size as u64, Relaxed);
                crate::texture::span_holds(memory, size, held)
            } else {
                COUNTS[UNSEEN].fetch_add(1, Relaxed);
                Some(true)
            };
            let frame = crate::frame::current();
            let mut tell = None;
            {
                let mut table = TABLE.lock().unwrap_or_else(|e| e.into_inner());
                let Some(map) = table.as_mut() else { continue };
                let Some(e) = map.get_mut(&memory) else { continue };
                // (Uploaded again meanwhile: that copy's look comes.)
                if e.held != held || e.size != size {
                    continue;
                }
                match holds {
                    None => {
                        COUNTS[GONE].fetch_add(1, Relaxed);
                        map.remove(&memory);
                    }
                    Some(true) if !seen => e.next = frame + UNSEEN_WAIT,
                    Some(true) => {
                        e.strikes = 0;
                        e.flagged = 0;
                        e.next = frame + (frame.saturating_sub(e.uploaded) / 2).clamp(FIRST, MOST_WAIT);
                    }
                    Some(false) if e.flagged != 0 && frame.saturating_sub(e.flagged) > FLAGGED_FOR => {
                        map.remove(&memory);
                    }
                    Some(false) => {
                        if e.flagged == 0 {
                            e.flagged = frame;
                            e.strikes = e.strikes.saturating_add(1);
                            tell = Some((e.index, e.what, frame.saturating_sub(e.uploaded), e.strikes, e.span, true));
                        } else {
                            tell = Some((e.index, e.what, frame.saturating_sub(e.uploaded), e.strikes, e.span, false));
                        }
                        e.next = frame + FLAGGED_WAIT;
                    }
                }
            }
            if let Some((index, what, after, strikes, span, first)) = tell {
                crate::descriptor::host::exact_changed(memory as u64);
                if first {
                    // Whether the pass's next look would have found it: its
                    // windows hold other bytes than at the upload.
                    let windows_same = span.map(|(len, print)| crate::texture::fingerprint(memory as u64, len) == print);
                    COUNTS[WINDOWS_SAME].fetch_add(u64::from(windows_same == Some(true)), Relaxed);
                    let n = COUNTS[CHANGED].fetch_add(1, Relaxed) + 1;
                    if n <= 400 || n.is_multiple_of(500) {
                        tracing::warn!(
                            slot = index,
                            address = format_args!("{memory:#x}"),
                            bytes = size,
                            format = what[0],
                            width = what[1],
                            height = what[2],
                            frames_after_upload = after,
                            windows_same = ?windows_same,
                            in_a_row = strikes,
                            frame,
                            changed = n,
                            "a texture picked by index holds other bytes than its host copy was filled from, and the pass's looks had not found it: told to the pass"
                        );
                    }
                }
            }
        }
        behind = behind.max(due.len() - looked);
        if said.elapsed() >= Duration::from_secs(5) {
            said = Instant::now();
            let counts: [u64; 7] = std::array::from_fn(|i| COUNTS[i].load(Relaxed));
            let since: [u64; 7] = std::array::from_fn(|i| counts[i] - before[i]);
            before = counts;
            tracing::info!(
                "exact looks at textures picked by index (VACA_VERIFY, {mbps} MB a second at most), in the last 5 seconds: {} textures read whole ({} MB), \
                 {} found holding other bytes than their host copy with the pass's looks saying nothing ({} since the start, {} of them with the \
                 windows the pass reads as they were at the upload: never found by it; {} slots made due by them), \
                 {} looks left out as no shader sampled the slot, {} textures whose memory went; {entries} textures kept ({} told of by the pass in these seconds), \
                 at most {behind} due and waiting for their turn; slots shaders sample that show a stand-in for want of their texture's memory: \
                 {} looks so far, {} textures",
                since[LOOKS],
                since[BYTES] >> 20,
                since[CHANGED],
                counts[CHANGED],
                counts[WINDOWS_SAME],
                crate::descriptor::host::EXACT_DUE.load(Relaxed),
                since[UNSEEN],
                since[GONE],
                since[FED],
                WAITING[0].load(Relaxed),
                WAITING[1].load(Relaxed),
            );
            behind = 0;
        }
    }
}
