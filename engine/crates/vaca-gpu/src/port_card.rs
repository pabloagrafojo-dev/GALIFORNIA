//! Renderer port 1 on the card (`VACA_PORT_CARD=1`, off by default; with
//! `VACA_PORT_CONSTANTS`): the title's 32-bit graphics heap held in the
//! card's memory, each byte moved only where it is needed.
//!
//! What the port in place costs: the card reads and writes the heap in the
//! PC's memory, over PCIe. The heap is 185 MB in five parts: 38 MB the card
//! only reads (the title's descriptors at its start, then constants), 147 MB
//! the card writes (the skinning passes write through one view of the
//! title's 174 MB buffer, which also holds 27 MB of the constants). With the
//! heap in place the card read about 3.3 GB/s more over PCIe (Nsight, 2 Dec
//! 2026); NVML saw 5.7-6.1 GB/s from the PC and 1.6 GB/s to it, the card busy
//! 90 % of the time at 38 % of its power (run 162242).
//!
//! What is done here:
//! - the heap has a twin in the card's memory (a heap of ours); the title's
//!   buffers in it are placed in the twin, at the same offsets;
//! - a title buffer placed there is tracked by the write watch
//!   (`crate::watch::track`: guards on every view of its pages, the same
//!   journal the host copies use) from that moment, then copied whole into the
//!   twin. Before each submission a list of ours copies what was written since
//!   the last one out of the PC's side (the title's own pages, opened as a
//!   heap: the card's copy engine reads them, the CPU copies nothing). On the
//!   card's timeline: what is copied is what the title's CPU wrote by the time
//!   the card runs it, as the port in place read it;
//! - what the card writes stays in the card's memory. Only the 64 KiB blocks
//!   our CPU reads constants out of (fills) and the CPU never wrote are copied
//!   back to the PC's side, once a frame: run 164455 saw 24 % of the fills
//!   (1.5 MB a frame) read bytes outside GPU-read-only memory.
//!
//! What it assumes: the title's view of the heap stays as it is mapped (a remap
//! forgets the region: [`forget`], and the twin is not brought up to date any
//! more).

use std::sync::atomic::{AtomicU64, Ordering::*};
use std::sync::{Mutex, MutexGuard, OnceLock};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::core::Interface;

const K64: u64 = 64 << 10;
/// The most blocks noted: 512 MiB (`crate::port`'s most bytes of a region).
const BLOCKS: usize = 8192;
const WORDS: usize = BLOCKS / 64;

/// The title address of the region on the card (0: none, or forgotten), and
/// its blocks of 64 KiB.
static START: AtomicU64 = AtomicU64::new(0);
static COUNT: AtomicU64 = AtomicU64::new(0);
/// Blocks the CPU was found to write, and blocks our fills read: a bit each.
static CPU: [AtomicU64; WORDS] = [const { AtomicU64::new(0) }; WORDS];
static HOT: [AtomicU64; WORDS] = [const { AtomicU64::new(0) }; WORDS];
/// Since the last line: rounds, bytes copied up, runs copied up, frames
/// copied back, blocks copied back, lists of ours that could not be sent.
static STATS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

/// The first writes the write watch's guards took in the twin's buffers, by
/// the instruction that made them (open addressing on its address, no lock:
/// [`trap`] runs in the fault handler). What tells which of the title's
/// routines write the heap, to be read with a disassembler (REA's way).
const SITES: usize = 512;
static SITE: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];
static SITE_N: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];
/// Since the last line: traps, their nanoseconds in the handler; since the
/// start: traps whose instruction found no room in the table; lines.
static TRAPS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// What copies between the two sides.
struct Card {
    /// A buffer over all of the twin, and one over all of the PC's side.
    whole: ID3D12Resource,
    source: ID3D12Resource,
    /// Our view of the section, which the PC's side was opened on: after it.
    _view: std::sync::Arc<crate::inplace::SectionView>,
    /// The title's buffers placed in the twin: their title addresses and
    /// what the write watch tells of them.
    tracked: Vec<(usize, usize, crate::watch::Tracked)>,
    pools: Vec<Pool>,
    /// The frame (presents) of the last copy back.
    frame: u64,
}

// SAFETY: D3D12 objects are free-threaded; the view is our own mapping.
unsafe impl Send for Card {}

/// Lists of ours for one kind of queue, each used again once the card ran it.
struct Pool {
    kind: D3D12_COMMAND_LIST_TYPE,
    fence: ID3D12Fence,
    value: u64,
    lists: Vec<(ID3D12CommandAllocator, ID3D12GraphicsCommandList, u64)>,
}

static CARD: Mutex<Option<Card>> = Mutex::new(None);

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the port's heap lives in the card's memory (`VACA_PORT_CARD=1`,
/// read once; needs the port).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::port::on() && std::env::var_os("VACA_PORT_CARD").is_some_and(|v| v == "1"))
}

/// The twin in the card's memory of the region `[start, start + bytes)`, whose
/// PC side is `ram` (opened on `view`): `None` leaves the region in place as
/// before. One region at most. Nothing is copied yet: each title buffer
/// placed in it is ([`place_title`]).
pub(crate) fn open(
    device: &ID3D12Device,
    ram: &ID3D12Heap,
    view: &std::sync::Arc<crate::inplace::SectionView>,
    start: u64,
    bytes: u64,
) -> Option<ID3D12Heap> {
    if !on() || START.load(Acquire) != 0 {
        return None;
    }
    if bytes == 0 || !bytes.is_multiple_of(K64) || bytes / K64 > BLOCKS as u64 {
        tracing::warn!(bytes, "renderer port 1 on the card: a region of that size is not taken; in place as before");
        return None;
    }
    match make(device, ram, view, start, bytes) {
        Ok(twin) => Some(twin),
        Err(why) => {
            tracing::warn!(why, "renderer port 1 on the card: not made; in place as before");
            None
        }
    }
}

fn make(
    device: &ID3D12Device,
    ram: &ID3D12Heap,
    view: &std::sync::Arc<crate::inplace::SectionView>,
    start: u64,
    bytes: u64,
) -> Result<ID3D12Heap, String> {
    let desc = D3D12_HEAP_DESC {
        SizeInBytes: bytes,
        Properties: D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
        Alignment: 0,
        Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS | crate::host::not_resident(),
    };
    let mut made: Option<ID3D12Heap> = None;
    // SAFETY: plain heap creation.
    unsafe { device.CreateHeap(&desc, &mut made) }.map_err(|e| format!("no heap of {bytes:#x} bytes on the card ({e})"))?;
    let twin = made.ok_or("no heap on the card")?;
    crate::host::resident(device, &twin)
        .and_then(|()| crate::host::mapped(device))
        .map_err(|e| format!("the twin did not become the card's ({e})"))?;
    crate::host::name(&twin, || format!("renderer port 1 on the card ({} MiB)", bytes >> 20));
    let whole = place(device, &twin, 0, bytes).map_err(|e| format!("no buffer over the twin ({e})"))?;
    let source = crate::inplace::place(device, ram, 0, bytes).map_err(|e| format!("no buffer over the PC's side ({e})"))?;
    *held(&CARD) = Some(Card { whole, source, _view: view.clone(), tracked: Vec::new(), pools: Vec::new(), frame: 0 });
    COUNT.store(bytes / K64, Release);
    START.store(start, Release);
    tracing::info!(
        start = format_args!("{start:#x}"),
        bytes,
        "renderer port 1 on the card: the heap's twin made in the card's memory (VACA_PORT_CARD=1)"
    );
    Ok(twin)
}

/// A buffer of `size` bytes at `offset` of `heap`.
fn place(device: &ID3D12Device, heap: &ID3D12Heap, offset: u64, size: u64) -> windows::core::Result<ID3D12Resource> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Alignment: 0,
        Width: size,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_UNKNOWN,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
    };
    let mut placed: Option<ID3D12Resource> = None;
    // SAFETY: plain creation in a live heap.
    unsafe { device.CreatePlacedResource(heap, offset, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut placed)? };
    placed.ok_or_else(windows::core::Error::empty)
}

/// The title's buffer over `[at, end)` (64 KiB aligned) of the region that
/// begins at `region`, placed in its twin `twin`: tracked by the write watch
/// first, then its bytes copied from the PC's side, so a write after the
/// tracking began is copied at the next round and one before is in this copy.
pub(crate) fn place_title(device: &ID3D12Device, twin: &ID3D12Heap, region: u64, at: u64, end: u64) -> Result<ID3D12Resource, String> {
    let offset = at - region;
    let size = end - at;
    let buffer = place(device, twin, offset, size).map_err(|e| format!("not placed ({e})"))?;
    let tracked = crate::watch::track(at as usize, size as usize, true).ok_or("its memory is not one the write watch tracks")?;
    let mut card = held(&CARD);
    let Some(c) = card.as_mut() else { return Err("the twin is gone".to_owned()) };
    copy_range(device, &c.whole, &c.source, offset, size).map_err(|e| format!("its first copy failed ({e})"))?;
    c.tracked.push((at as usize, end as usize, tracked));
    tracing::info!(
        at = format_args!("{at:#x}"),
        size,
        "renderer port 1 on the card: a title buffer placed in the twin, tracked, and copied in"
    );
    Ok(buffer)
}

/// Copies `[offset, offset + size)` of the PC's side into the twin, and waits.
fn copy_range(device: &ID3D12Device, whole: &ID3D12Resource, source: &ID3D12Resource, offset: u64, size: u64) -> windows::core::Result<()> {
    // SAFETY: plain creation and recording; waited for before what it names goes.
    unsafe {
        let queue: ID3D12CommandQueue =
            device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_COPY, ..Default::default() })?;
        let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_COPY)?;
        let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_COPY, &allocator, None)?;
        list.CopyBufferRegion(whole, offset, source, offset, size);
        list.Close()?;
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
        crate::host::before_send(&queue);
        queue.ExecuteCommandLists(&[Some(list.cast::<ID3D12CommandList>()?)]);
        queue.Signal(&fence, 1)?;
        // (Without an event: this waits.)
        fence.SetEventOnCompletion(1, HANDLE::default())?;
    }
    Ok(())
}

/// Notes the blocks of `[from, to)` (title addresses) in `bits`.
fn note(bits: &[AtomicU64; WORDS], from: u64, to: u64) {
    let start = START.load(Relaxed);
    if start == 0 || to <= from {
        return;
    }
    let end = start + COUNT.load(Relaxed) * K64;
    if to <= start || from >= end {
        return;
    }
    let first = ((from.max(start) - start) / K64) as usize;
    let last = ((to.min(end) - 1 - start) / K64) as usize;
    for block in first..=last.min(BLOCKS - 1) {
        bits[block / 64].fetch_or(1 << (block % 64), Relaxed);
    }
}

/// The write watch's handler opened a guarded block for a write at `at` by the
/// instruction at `rip`, `ns` after it was entered: counted when it is in the
/// region on the card.
pub(crate) fn trap(at: usize, rip: usize, ns: u64) {
    let start = START.load(Relaxed);
    if start == 0 {
        return;
    }
    let end = start + COUNT.load(Relaxed) * K64;
    let at = at as u64;
    if at < start || at >= end {
        return;
    }
    TRAPS[0].fetch_add(1, Relaxed);
    TRAPS[1].fetch_add(ns, Relaxed);
    let rip = rip as u64;
    if rip == 0 {
        return;
    }
    let mut i = ((rip >> 2).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 55) as usize % SITES;
    for _ in 0..16 {
        match SITE[i].compare_exchange(0, rip, Relaxed, Relaxed) {
            Ok(_) => {
                SITE_N[i].fetch_add(1, Relaxed);
                return;
            }
            Err(seen) if seen == rip => {
                SITE_N[i].fetch_add(1, Relaxed);
                return;
            }
            Err(_) => i = (i + 1) % SITES,
        }
    }
    TRAPS[2].fetch_add(1, Relaxed);
}

/// The module holding `rip`: its base and file name.
fn module_of(rip: u64) -> Option<(u64, String)> {
    use windows_sys::Win32::System::LibraryLoader::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW,
    };
    let mut module: windows_sys::Win32::Foundation::HMODULE = std::ptr::null_mut();
    // SAFETY: an address and an out pointer; the module's count is not changed.
    let found = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            rip as usize as *const u16,
            &mut module,
        )
    } != 0;
    if !found || module.is_null() {
        return None;
    }
    let mut name = [0u16; 260];
    // SAFETY: a buffer of that many characters.
    let n = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) } as usize;
    let path = String::from_utf16_lossy(&name[..n.min(name.len())]);
    let file = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_owned();
    Some((module as u64, file))
}

/// The instructions that made the most traps since the start.
fn sites_line() {
    let mut all: Vec<(u64, u64)> = (0..SITES)
        .filter_map(|i| {
            let rip = SITE[i].load(Relaxed);
            (rip != 0).then(|| (rip, SITE_N[i].load(Relaxed)))
        })
        .collect();
    if all.is_empty() {
        return;
    }
    all.sort_unstable_by_key(|&(_, n)| std::cmp::Reverse(n));
    let total: u64 = all.iter().map(|&(_, n)| n).sum();
    let top: Vec<String> = all
        .iter()
        .take(16)
        .map(|&(rip, n)| match module_of(rip) {
            Some((base, file)) => format!("{rip:#x} (+{:#x} in {file}) x{n}", rip - base),
            None => format!("{rip:#x} x{n}"),
        })
        .collect();
    tracing::info!(
        "renderer port 1 on the card: the instructions whose writes the guards took in the twin's buffers, since the start: {} of them, \
         {total} traps ({} found no room): {}",
        all.len(),
        TRAPS[2].load(Relaxed),
        top.join(", ")
    );
}

/// A fill of ours read `[src, src + len)` on the CPU: the blocks are noted
/// read (copied back once a frame while the CPU never writes them).
pub(crate) fn read(src: usize, len: usize) {
    note(&HOT, src as u64, (src as u64).saturating_add(len as u64));
}

/// The runs of set bits in `bits` below `count`: first block, blocks.
fn runs(bits: &[u64], count: usize) -> Vec<(u64, u64)> {
    let mut out: Vec<(u64, u64)> = Vec::new();
    for block in 0..count {
        if bits[block / 64] >> (block % 64) & 1 == 0 {
            continue;
        }
        match out.last_mut() {
            Some((first, n)) if *first + *n == block as u64 => *n += 1,
            _ => out.push((block as u64, 1)),
        }
    }
    out
}

/// Before a submission's lists go to `queue`: what the title wrote of its
/// buffers in the twin since the last round (the write watch's journal) is
/// copied from the PC's side into the twin by a list of ours, sent first.
pub(crate) fn head(device: &ID3D12Device, queue: &ID3D12CommandQueue) {
    let start = START.load(Acquire);
    if start == 0 {
        return;
    }
    let mut card = held(&CARD);
    let Some(c) = card.as_mut() else { return };
    let mut up: Vec<(u64, u64)> = Vec::new();
    for (from, to, tracked) in &c.tracked {
        for (a, b) in tracked.take(*from, *to) {
            let (a, b) = (a as u64, b as u64);
            if a < start || b <= a {
                continue;
            }
            note(&CPU, a, b);
            up.push((a - start, b - a));
        }
    }
    STATS[0].fetch_add(1, Relaxed);
    if up.is_empty() {
        return;
    }
    STATS[1].fetch_add(up.iter().map(|&(_, n)| n).sum(), Relaxed);
    STATS[2].fetch_add(up.len() as u64, Relaxed);
    let (whole, source) = (c.whole.clone(), c.source.clone());
    c.send(device, queue, |list| {
        for &(offset, size) in &up {
            // SAFETY: two live buffers over the same bytes of the two sides.
            unsafe { list.CopyBufferRegion(&whole, offset, &source, offset, size) };
        }
    });
}

/// After a submission's lists went to `queue`, once a frame: the blocks our
/// fills read and the CPU never wrote are copied from the twin back to the
/// PC's side by a list of ours, where those fills find them.
pub(crate) fn tail(device: &ID3D12Device, queue: &ID3D12CommandQueue) {
    if START.load(Acquire) == 0 {
        return;
    }
    let count = (COUNT.load(Acquire) as usize).min(BLOCKS);
    let words = count.div_ceil(64);
    let frame = crate::queue::presented();
    let mut card = held(&CARD);
    let Some(c) = card.as_mut() else { return };
    if c.frame == frame {
        return;
    }
    c.frame = frame;
    let mut back = [0u64; WORDS];
    for (w, b) in back.iter_mut().enumerate().take(words) {
        *b = HOT[w].load(Relaxed) & !CPU[w].load(Relaxed);
    }
    let runs = runs(&back[..words], count);
    if runs.is_empty() {
        return;
    }
    STATS[3].fetch_add(1, Relaxed);
    STATS[4].fetch_add(runs.iter().map(|&(_, n)| n).sum(), Relaxed);
    let (whole, source) = (c.whole.clone(), c.source.clone());
    c.send(device, queue, |list| {
        for &(first, n) in &runs {
            // SAFETY: as in `head`, the other way.
            unsafe { list.CopyBufferRegion(&source, first * K64, &whole, first * K64, n * K64) };
        }
    });
}

impl Card {
    /// Records a list of ours with `record` and sends it to `queue` on its
    /// own (buffers decay to common after it, and what it wrote is seen by
    /// what comes after).
    fn send(&mut self, device: &ID3D12Device, queue: &ID3D12CommandQueue, record: impl FnOnce(&ID3D12GraphicsCommandList)) {
        if let Err(e) = self.try_send(device, queue, record)
            && STATS[5].fetch_add(1, Relaxed) == 0
        {
            tracing::warn!(error = %e, "renderer port 1 on the card: a list of ours could not be sent");
        }
    }

    fn try_send(
        &mut self,
        device: &ID3D12Device,
        queue: &ID3D12CommandQueue,
        record: impl FnOnce(&ID3D12GraphicsCommandList),
    ) -> windows::core::Result<()> {
        // SAFETY: plain calls on live objects of ours; a list is used again
        // only once the card ran it (its fence value).
        unsafe {
            let kind = queue.GetDesc().Type;
            let p = match self.pools.iter().position(|p| p.kind == kind) {
                Some(p) => p,
                None => {
                    let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
                    self.pools.push(Pool { kind, fence, value: 0, lists: Vec::new() });
                    self.pools.len() - 1
                }
            };
            let pool = &mut self.pools[p];
            let done = pool.fence.GetCompletedValue();
            let i = match pool.lists.iter().position(|l| l.2 <= done) {
                Some(i) => i,
                None => {
                    let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(kind)?;
                    let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, kind, &allocator, None)?;
                    list.Close()?;
                    pool.lists.push((allocator, list, 0));
                    pool.lists.len() - 1
                }
            };
            let (allocator, list, _) = &pool.lists[i];
            allocator.Reset()?;
            list.Reset(allocator, None)?;
            record(list);
            list.Close()?;
            crate::host::before_send(queue);
            queue.ExecuteCommandLists(&[Some(list.cast::<ID3D12CommandList>()?)]);
            pool.value += 1;
            queue.Signal(&pool.fence, pool.value)?;
            let value = pool.value;
            pool.lists[i].2 = value;
        }
        Ok(())
    }
}

/// The title mapped other pages over `[at, at + len)`: if that is the region
/// on the card, the twin is not brought up to date any more (what is placed
/// there stays, and so do our lists, which may still be on the card).
pub(crate) fn forget(at: u64, len: u64) {
    let start = START.load(Acquire);
    if start == 0 {
        return;
    }
    let end = start + COUNT.load(Acquire) * K64;
    if at.saturating_add(len) <= start || at >= end {
        return;
    }
    START.store(0, Release);
    tracing::warn!(
        at = format_args!("{at:#x}"),
        len,
        "renderer port 1 on the card: the title mapped other pages over the region; the twin is left as it is"
    );
}

/// For the frame-rate line.
pub(crate) fn line(frames: f64) {
    if !on() {
        return;
    }
    let count = (COUNT.load(Relaxed) as usize).min(BLOCKS);
    let s: Vec<f64> = STATS.iter().map(|s| s.swap(0, Relaxed) as f64 / frames.max(1e-9)).collect();
    let words = count.div_ceil(64);
    let hot: u32 = (0..words).map(|w| (HOT[w].load(Relaxed) & !CPU[w].load(Relaxed)).count_ones()).sum();
    let cpu: u32 = (0..words).map(|w| CPU[w].load(Relaxed).count_ones()).sum();
    let buffers = held(&CARD).as_ref().map_or(0, |c| c.tracked.len());
    let traps = TRAPS[0].swap(0, Relaxed) as f64 / frames.max(1e-9);
    let trap_ms = TRAPS[1].swap(0, Relaxed) as f64 / 1e6 / frames.max(1e-9);
    tracing::info!(
        "renderer port 1 on the card (VACA_PORT_CARD=1) per frame: {:.1} rounds, {:.2} MB copied up out of the PC's side in {:.0} runs \
         (by the card's copy engine); {traps:.0} first writes the guards took in it ({trap_ms:.2} ms in the handler, the title's threads); \
         {:.2} copies back of {:.1} blocks of 64 KiB ({:.2} MB); {buffers} title buffers in the twin; of its \
         {count} blocks {cpu} written by the CPU so far, {hot} read by our fills and written only by the card; {:.2} lists of ours not sent{}",
        s[0],
        s[1] / 1048576.0,
        s[2],
        s[3],
        s[4],
        s[4] * 64.0 / 1024.0,
        s[5],
        if START.load(Relaxed) == 0 { " (forgotten or not made)" } else { "" },
    );
    // Every sixty lines (a minute or so): which instructions trap.
    if TRAPS[3].fetch_add(1, Relaxed) % 60 == 59 {
        sites_line();
    }
}
