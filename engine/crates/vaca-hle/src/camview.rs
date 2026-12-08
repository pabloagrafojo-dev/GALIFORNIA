//! GALIFORNIA Ronda 30: the first-person camera put among the title's on-foot
//! camera distances.
//!
//! In this title holding D-pad down opens a small camera menu ("Cámara
//! cinematográfica" with Menu, "Marcadores" with LB/RB, "Cámara 1/2/3" with
//! X): X goes round three third-person distances, near to far. View opens
//! the map, and no button brings the first-person camera
//! (`camFirstPersonOrFreeCam`, which reads the look input when it is the
//! one active: [`crate::galifornia::camera_seen`]). Where the distance is kept is
//! not known for this build, so it is looked for:
//!
//! 1. Learning. At every release of X with D-pad down held, on foot (the
//!    player's, or GALIFORNIA's own presses: [`drive`]), 350 ms later the image's
//!    `.data` is copied. The bytes that held small numbers and changed since
//!    the last copy are followed; one that moves again within the next
//!    350 ms is dropped. The distance is a byte whose values go round a cycle
//!    of three, each value always followed by the same one. A press that
//!    could not be copied leaves a gap: no step is counted across it.
//! 2. Trying (with `pov=1`). On each such byte (at most [`MOST_TRIED`]) the
//!    values just past the three are written in turn, on foot, until the
//!    first-person camera reads the look input; after a miss what was there
//!    is put back.
//! 3. Known. The byte, its cycle and the first-person value go to
//!    `galifornia-camara.txt` beside GALIFORNIA's live file and are read from there in
//!    later runs (if the byte holds one of those values). With `pov=1` the
//!    first person takes the place GALIFORNIA's setting says
//!    (`VACA_GALIFORNIA_POV_SLOT`): `4` (the default) a fourth camera after the
//!    3, so X goes 1, 2, 3, first person, 1; or `1` to `3` in place of that
//!    one. The cameras are numbered in the order X goes round them, from
//!    the smallest value (taken as the 1). Turning `pov` on goes to the first person at once; off,
//!    back to the camera it stood for (or the 1).
//!
//! Ronda 31: run `185447` found the byte (`0x148834227`, 0 -> 1 -> 2, inside a
//! block the title hands out at run time) but neither 3 nor 4 there brought
//! the first person: trying is now only with `VACA_GALIFORNIA_CAM_TRY=1`. The
//! title makes its cameras from data, through its camera factory; the
//! first-person camera's creator (`0x143236360`, in the factory's table at
//! `0x1463db308`) is watched ([`install`]): when the title makes that camera,
//! the log says from where and with which data.
//!
//! Ronda 32: the runs of 06 and 07-dic showed the loop that kept camera 3 in
//! the third person. The title makes its first-person camera only when the
//! player switches to it, and this title has no button for that, so the pool
//! was never scanned (`first_person_made` never fired) and the log said
//! nothing. Now, with `VACA_GALIFORNIA_CAM_POOL=1` (what `pov=1` writes),
//! three things happen instead of waiting for a button: the pool is watched
//! from startup and says what it holds ([`watch_pool`]); the third camera's
//! creator is used to make a first-person camera of our own, with the
//! arguments the title gave it ([`third_person_made`], at most
//! [`INJECT_MOST`] times); and whichever way the camera appears, its object is
//! copied over the one the player's setting names ([`choice`]). Every path
//! logs, so a run tells why the camera did or did not change.
//!
//! Ronda 33: runs 1429 and 1452 (07-dic, 3 and 5 minutes, on foot and in and
//! out of three vehicles) had both hooks in and said nothing else: not one
//! "the title called the third-person camera's creator", not one "the pool as
//! it stands". So the function at `0x143236290` is not the creator of the
//! camera the player drives (it was never called while that camera read the
//! look input), which leaves the injection nowhere to run; and every scan
//! found no pool at `0x149A631F0` and kept quiet about it. Since then a scan
//! says why it found no pool, with the words it read ([`PoolMiss`]), and what
//! kinds of object a pool holds; one line names the link that keeps the
//! camera in the third person ([`Link`], "GALIFORNIA camera: verdict"), and
//! says it again every minute; the pool is read and written through the
//! kernel, so a pool that is not what the report says cannot fault a thread;
//! and the injection is off unless `VACA_GALIFORNIA_CAM_INJECT=1`: it calls
//! the title's creator with another camera's arguments, and as written on the
//! 07 it never gave the creator's return back (the title's thread would have
//! gone round the stub for ever, had the title ever called that creator).
//! Neither way in brings a first person while the title makes no first-person
//! camera of its own: what the chosen camera would need is its own distance
//! and height moved to the eyes, and where the title keeps those is not
//! known here.
//!
//! Ronda 34: it is known now. The pool does hold the camera the player
//! drives (the kind at `0x1465b60b0`), and the disassembly says where that
//! camera keeps its distance, its offset and its place ([`note_orbit`]). The
//! search for a byte in `.data` found another byte in every run and wrote
//! values on it: learning and trying are both off now unless
//! `VACA_GALIFORNIA_CAM_TRY=1`, which the launcher no longer writes.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, Once};
use std::time::{Duration, Instant};

/// `.data` of `game_scarlett_master.exe` 1.0.2.1, from the image's base.
const DATA_RVA: usize = 0x067e_2000;
const DATA_SIZE: usize = 0x043e_c398;
/// The largest value a distance may hold.
const SMALL: u8 = 8;
/// In a byte's values: a press that was not copied.
const GAP: u8 = 0xff;
/// From a press to the copy, and from the copy to the check that it stayed.
const SETTLE: Duration = Duration::from_millis(350);
/// Copies before the cycles are looked at (the first is only the start).
const SAMPLES_NEEDED: u32 = 5;
/// With nothing that cycles after this many copies, the search stops.
const MOST_SAMPLES: u32 = 24;
/// Bytes followed after the first comparison, at most.
const MOST_FOLLOWED: usize = 2 << 20;
/// Values kept per byte.
const SEEN_MOST: usize = 30;
/// Bytes that cycle taken to the trying, at most.
const MOST_TRIED: usize = 6;

const LEARNING: u8 = 0;
const READY: u8 = 1;
const TRYING: u8 = 2;
const KNOWN: u8 = 3;
const FAILED: u8 = 4;

static PHASE: AtomicU8 = AtomicU8::new(LEARNING);
/// A copy or the trying runs on its own thread: GALIFORNIA taps nothing meanwhile.
static BUSY: AtomicBool = AtomicBool::new(false);
/// A press of D-pad down was not copied: the next copy follows a gap.
static MISSED: AtomicBool = AtomicBool::new(false);
/// X as last read, and when D-pad down was last held (ms from the start).
static X_WAS: AtomicBool = AtomicBool::new(false);
static DOWN_AT: AtomicU64 = AtomicU64::new(0);
/// `pov` was just turned on: go to the first person once on foot.
static ARMED: AtomicBool = AtomicBool::new(false);

/// A byte followed: where in `.data`, and its values at each copy.
#[derive(Clone, Copy)]
struct Followed {
    at: u32,
    len: u8,
    seen: [u8; SEEN_MOST],
}

impl Followed {
    fn push(&mut self, value: u8) {
        if self.len as usize == SEEN_MOST {
            self.seen.copy_within(1.., 0);
            self.len -= 1;
        }
        self.seen[self.len as usize] = value;
        self.len += 1;
    }

    fn seen(&self) -> &[u8] {
        &self.seen[..self.len as usize]
    }

    fn last(&self) -> u8 {
        self.seen[self.len as usize - 1]
    }
}

#[derive(Clone, Copy, Debug)]
struct Cycle {
    /// Offset in `.data`.
    at: u32,
    /// The three values in the title's order: each one's next is the one after it.
    order: [u8; 3],
}

impl Cycle {
    fn next(&self, value: u8) -> u8 {
        let i = self.order.iter().position(|&v| v == value).unwrap_or(0);
        self.order[(i + 1) % 3]
    }

    fn sorted(&self) -> [u8; 3] {
        let mut values = self.order;
        values.sort_unstable();
        values
    }

    fn rva(&self) -> usize {
        DATA_RVA + self.at as usize
    }
}

#[derive(Clone, Copy, Debug)]
struct Known {
    cycle: Cycle,
    first: u8,
}

impl Known {
    /// Camera `n` (1 to 3) of the title's menu: X goes round them in the
    /// cycle's order, which starts at the smallest value (taken as the 1).
    fn camera(&self, n: usize) -> u8 {
        self.cycle.order[n.clamp(1, 3) - 1]
    }

    /// Where the first person goes: `(onto, from, out)`. The title moving
    /// onto `onto` (coming from `from`, when there is one) gets the first
    /// person instead; a press from the first person goes on to `out`.
    fn plan(&self) -> (u8, Option<u8>, u8) {
        self.plan_for(choice())
    }

    fn plan_for(&self, place: usize) -> (u8, Option<u8>, u8) {
        match place {
            4 => {
                let third = self.camera(3);
                let after = self.cycle.next(third);
                (after, Some(third), after)
            }
            n => {
                let instead = self.camera(n);
                (instead, None, self.cycle.next(instead))
            }
        }
    }
}

/// GALIFORNIA's setting (`VACA_GALIFORNIA_POV_SLOT`): 4 a fourth camera after the 3
/// (the default), 1 to 3 in place of that one.
fn choice() -> usize {
    std::env::var("VACA_GALIFORNIA_POV_SLOT").ok().and_then(|v| v.trim().parse::<usize>().ok()).filter(|n| (1..=4).contains(n)).unwrap_or(4)
}

fn since_start() -> u64 {
    static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
    START.elapsed().as_millis() as u64
}

struct Learn {
    prev: Option<Vec<u8>>,
    followed: Option<Vec<Followed>>,
    samples: u32,
    ready: Vec<Cycle>,
}

static LEARN: Mutex<Learn> = Mutex::new(Learn { prev: None, followed: None, samples: 0, ready: Vec::new() });
static KNOWN_NOW: Mutex<Option<Known>> = Mutex::new(None);
/// The value last seen or written while steering.
static LAST: Mutex<Option<u8>> = Mutex::new(None);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn base() -> Option<usize> {
    crate::mousehook::image_base()
}

/// The player is on foot, out of the map and the F1 menu.
fn on_foot() -> bool {
    !vaca_gpu::SETTINGS_MENU_OPEN.load(Relaxed)
        && !crate::mousehook::is_map_active()
        && crate::mousehook::vehicle_seat() == crate::mousehook::VehicleSeat::None
}

/// ... and drives the third-person camera.
fn on_foot_third() -> bool {
    on_foot() && crate::galifornia::camera_seen() == 1
}

/// ... and drove it in the last two seconds (the camera menu, open while
/// D-pad down is held, may hold the look input meanwhile).
fn on_foot_third_lately() -> bool {
    on_foot() && crate::galifornia::camera_seen_within(2000) == 1
}

fn read(base: usize, at: u32) -> u8 {
    // SAFETY: `at` lies in `.data` of the mapped title image (checked
    // readable when copied or loaded); the image stays while the title runs.
    unsafe { ((base + DATA_RVA + at as usize) as *const u8).read_volatile() }
}

fn write(base: usize, at: u32, value: u8) {
    if !writable(base + DATA_RVA + at as usize) {
        return;
    }
    // SAFETY: as `read`, and the page is committed and writable. One byte:
    // the title's threads see the old value or the new one.
    unsafe { ((base + DATA_RVA + at as usize) as *mut u8).write_volatile(value) }
}

fn query(addr: usize) -> Option<windows_sys::Win32::System::Memory::MEMORY_BASIC_INFORMATION> {
    use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
    // SAFETY: plain data, filled by the query.
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: a query of our own address space.
    (unsafe { VirtualQuery(addr as *const _, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) } != 0).then_some(info)
}

fn writable(addr: usize) -> bool {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_READWRITE, PAGE_WRITECOPY};
    query(addr).is_some_and(|info| {
        info.State == MEM_COMMIT
            && info.Protect & PAGE_GUARD == 0
            && info.Protect & (PAGE_READWRITE | PAGE_EXECUTE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_WRITECOPY) != 0
    })
}

fn readable(addr: usize) -> bool {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, PAGE_GUARD, PAGE_NOACCESS};
    query(addr).is_some_and(|info| info.State == MEM_COMMIT && info.Protect != 0 && info.Protect & (PAGE_GUARD | PAGE_NOACCESS) == 0)
}

/// `.data` as it is now; what cannot be read stays zero (and never changes).
fn copy_data(base: usize) -> Vec<u8> {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, PAGE_GUARD, PAGE_NOACCESS};
    let start = base + DATA_RVA;
    let end = start + DATA_SIZE;
    let mut out = vec![0u8; DATA_SIZE];
    let mut at = start;
    while at < end {
        let Some(info) = query(at) else {
            break;
        };
        let next = (info.BaseAddress as usize).saturating_add(info.RegionSize).min(end);
        if next <= at {
            break;
        }
        if info.State == MEM_COMMIT && info.Protect != 0 && info.Protect & (PAGE_GUARD | PAGE_NOACCESS) == 0 {
            // SAFETY: committed and readable, inside `.data` and `out`.
            unsafe { std::ptr::copy_nonoverlapping(at as *const u8, out.as_mut_ptr().add(at - start), next - at) };
        }
        at = next;
    }
    out
}

/// The cycle of three a byte's values go round, each value always followed
/// by the same one, with each step seen at least once.
fn cycle_of(seen: &[u8]) -> Option<[u8; 3]> {
    let mut next = [None::<u8>; SMALL as usize + 1];
    for pair in seen.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a == GAP || b == GAP || a == b {
            continue;
        }
        match next[a as usize] {
            None => next[a as usize] = Some(b),
            Some(n) if n == b => {}
            Some(_) => return None,
        }
    }
    let values: Vec<u8> = (0..=SMALL).filter(|&v| seen.contains(&v)).collect();
    if values.len() != 3 {
        return None;
    }
    let first = values[0];
    let second = next[first as usize]?;
    let third = next[second as usize]?;
    (next[third as usize]? == first && second != first && third != first && third != second).then_some([first, second, third])
}

/// Every read of the pads: whether D-pad down and X are held on the first
/// one. A release of X with D-pad down held (or let go less than 400 ms
/// before) is a press of the menu's "Cámara 1/2/3"; X alone is the title's
/// own (a jump), and is not followed.
pub fn pad(down: bool, x: bool) {
    let now = since_start();
    if down {
        DOWN_AT.store(now, Relaxed);
    }
    if crate::galifornia::wanted() == 1 {
        read_eyes();
    }
    let x_was = X_WAS.swap(x, Relaxed);
    if x || !x_was {
        return;
    }
    if !down && now.saturating_sub(DOWN_AT.load(Relaxed)) > 400 {
        return;
    }
    if crate::galifornia::wanted() == 1 {
        if let Some(base) = base() {
            record_press(base);
        }
    }
    // The old search copies all of `.data` at each press: only when asked for.
    if !try_on() || PHASE.load(Relaxed) != LEARNING {
        return;
    }
    let base = match base() {
        Some(base) if on_foot_third_lately() => base,
        _ => {
            // A press elsewhere (a vehicle has cameras of its own) may still
            // have moved the distance.
            MISSED.store(true, Relaxed);
            return;
        }
    };
    if BUSY.swap(true, Relaxed) {
        MISSED.store(true, Relaxed);
        return;
    }
    let spawned = std::thread::Builder::new().name("galifornia-camview".into()).spawn(move || {
        let _ = std::panic::catch_unwind(|| sample(base));
        BUSY.store(false, Relaxed);
    });
    if spawned.is_err() {
        BUSY.store(false, Relaxed);
        MISSED.store(true, Relaxed);
    }
}

fn sample(base: usize) {
    std::thread::sleep(SETTLE);
    let now = copy_data(base);
    let gap = MISSED.swap(false, Relaxed);
    {
        let mut learn = lock(&LEARN);
        let prev = learn.prev.take();
        let followed = learn.followed.take();
        learn.followed = match (prev, followed) {
            (Some(prev), None) if !gap => {
                let mut followed = Vec::new();
                let mut over = false;
                'chunks: for (chunk, (a, b)) in prev.chunks(8).zip(now.chunks(8)).enumerate() {
                    if a == b {
                        continue;
                    }
                    for (i, (&x, &y)) in a.iter().zip(b).enumerate() {
                        if x != y && x <= SMALL && y <= SMALL {
                            if followed.len() == MOST_FOLLOWED {
                                over = true;
                                break 'chunks;
                            }
                            let mut f = Followed { at: (chunk * 8 + i) as u32, len: 0, seen: [0; SEEN_MOST] };
                            f.push(x);
                            f.push(y);
                            followed.push(f);
                        }
                    }
                }
                if over {
                    tracing::warn!(most = MOST_FOLLOWED, "GALIFORNIA camera finder: too many bytes changed at once; following the first");
                }
                Some(followed)
            }
            (_, Some(mut followed)) => {
                followed.retain_mut(|f| {
                    let v = now[f.at as usize];
                    if v > SMALL {
                        return false;
                    }
                    if gap {
                        f.push(GAP);
                    }
                    f.push(v);
                    true
                });
                Some(followed)
            }
            (_, None) => None,
        };
        learn.prev = Some(now);
        learn.samples += 1;
    }
    // Whatever moves again by itself is not the distance.
    std::thread::sleep(SETTLE);
    let mut learn = lock(&LEARN);
    let samples = learn.samples;
    let Some(followed) = learn.followed.as_mut() else {
        tracing::info!(samples, gap, "GALIFORNIA camera finder: first copy of the title's data (on foot: hold D-pad down and press X, a few times)");
        return;
    };
    followed.retain(|f| read(base, f.at) == f.last());
    let cycling: Vec<Cycle> = followed.iter().filter_map(|f| cycle_of(f.seen()).map(|order| Cycle { at: f.at, order })).collect();
    tracing::info!(samples, gap, followed = followed.len(), cycling = cycling.len(), "GALIFORNIA camera finder: copy after a press of the camera menu's X");
    if followed.is_empty() {
        PHASE.store(FAILED, Relaxed);
        learn.prev = None;
        tracing::warn!("GALIFORNIA camera finder: nothing in the title's data follows the distance (it is kept elsewhere): the first-person camera stays unknown");
        return;
    }
    if samples < SAMPLES_NEEDED {
        return;
    }
    if !cycling.is_empty() && cycling.len() <= MOST_TRIED {
        for c in &cycling {
            tracing::info!(at = format_args!("{:#x}", 0x1_4000_0000usize + c.rva()), order = ?c.order, "GALIFORNIA camera finder: a byte goes round with the distance");
        }
        learn.ready = cycling;
        learn.prev = None;
        learn.followed = None;
        PHASE.store(READY, Relaxed);
        tracing::warn!("GALIFORNIA camera finder: the distance's candidates are found; with the first person on (pov=1), on foot, values past them are tried");
    } else if samples >= MOST_SAMPLES {
        PHASE.store(FAILED, Relaxed);
        learn.prev = None;
        learn.followed = None;
        tracing::warn!(cycling = cycling.len(), "GALIFORNIA camera finder: no single byte follows the distance: the first-person camera stays unknown");
    }
}

/// Waits until the player is on foot with the third-person camera.
fn wait_on_foot_third(most: Duration) -> bool {
    let until = Instant::now() + most;
    while Instant::now() < until {
        if on_foot_third() && crate::galifornia::wanted() == 1 {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

fn try_all(base: usize, cycles: Vec<Cycle>) {
    for cycle in cycles {
        let values = cycle.sorted();
        let mut trials = vec![values[2] + 1, values[2] + 2];
        if values[0] > 0 {
            trials.push(values[0] - 1);
        }
        for value in trials {
            if !wait_on_foot_third(Duration::from_secs(60)) {
                tracing::info!("GALIFORNIA camera finder: trying waits for the player on foot with the first person asked for");
                PHASE.store(READY, Relaxed);
                return;
            }
            if !writable(base + cycle.rva()) {
                tracing::warn!(at = format_args!("{:#x}", 0x1_4000_0000usize + cycle.rva()), "GALIFORNIA camera finder: that byte cannot be written; next");
                break;
            }
            let was = read(base, cycle.at);
            if !cycle.order.contains(&was) {
                tracing::info!(at = format_args!("{:#x}", 0x1_4000_0000usize + cycle.rva()), was, "GALIFORNIA camera finder: that byte left its cycle; next");
                break;
            }
            write(base, cycle.at, value);
            tracing::info!(at = format_args!("{:#x}", 0x1_4000_0000usize + cycle.rva()), value, was, "GALIFORNIA camera finder: trying");
            let until = Instant::now() + Duration::from_millis(1500);
            while Instant::now() < until {
                if crate::galifornia::camera_seen() == 2 {
                    let known = Known { cycle, first: value };
                    *lock(&KNOWN_NOW) = Some(known);
                    *lock(&LAST) = Some(value);
                    PHASE.store(KNOWN, Relaxed);
                    save(known);
                    tracing::warn!(
                        at = format_args!("{:#x}", 0x1_4000_0000usize + cycle.rva()),
                        order = ?cycle.order,
                        first = value,
                        place = choice(),
                        "GALIFORNIA camera finder: FOUND the first person: that value on the distance's byte"
                    );
                    return;
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            if read(base, cycle.at) == value {
                write(base, cycle.at, was);
            }
            std::thread::sleep(Duration::from_millis(1200));
        }
    }
    PHASE.store(FAILED, Relaxed);
    tracing::warn!("GALIFORNIA camera finder: no value tried on those bytes brings the first-person camera");
}

fn file() -> Option<std::path::PathBuf> {
    let live = std::path::PathBuf::from(std::env::var_os("VACA_GALIFORNIA_LIVE")?);
    Some(live.parent()?.join("galifornia-camara.txt"))
}

fn save(known: Known) {
    let Some(path) = file() else {
        return;
    };
    let o = known.cycle.order;
    let text = format!(
        "# GALIFORNIA: donde guarda el juego la distancia de la camara a pie (lo encontro el motor; borrar para que lo busque otra vez).\r\nrva={:#x}\r\nciclo={},{},{}\r\nprimera={}\r\n",
        known.cycle.rva(),
        o[0],
        o[1],
        o[2],
        known.first
    );
    match std::fs::write(&path, text) {
        Ok(()) => tracing::info!(path = %path.display(), "GALIFORNIA camera finder: written"),
        Err(e) => tracing::warn!(path = %path.display(), error = %e, "GALIFORNIA camera finder: could not write"),
    }
}

fn load(base: usize) {
    let Some(path) = file() else {
        return;
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let (mut rva, mut order, mut first) = (None, None, None);
    for line in text.lines() {
        match line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
            Some(("rva", v)) => rva = usize::from_str_radix(v.trim_start_matches("0x"), 16).ok(),
            Some(("ciclo", v)) => {
                let values: Vec<u8> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                order = <[u8; 3]>::try_from(values).ok();
            }
            Some(("primera", v)) => first = v.parse::<u8>().ok(),
            _ => {}
        }
    }
    let (Some(rva), Some(order), Some(first)) = (rva, order, first) else {
        tracing::warn!(path = %path.display(), "GALIFORNIA camera finder: the saved file is not understood; looking again");
        return;
    };
    if !(DATA_RVA..DATA_RVA + DATA_SIZE).contains(&rva) || !readable(base + rva) {
        tracing::warn!(rva = format_args!("{rva:#x}"), "GALIFORNIA camera finder: the saved place is not in the title's data; looking again");
        return;
    }
    let cycle = Cycle { at: (rva - DATA_RVA) as u32, order };
    let now = read(base, cycle.at);
    if !order.contains(&now) && now != first {
        tracing::warn!(rva = format_args!("{rva:#x}"), now, "GALIFORNIA camera finder: the saved place holds something else now; looking again");
        return;
    }
    let known = Known { cycle, first };
    *lock(&KNOWN_NOW) = Some(known);
    PHASE.store(KNOWN, Relaxed);
    tracing::info!(rva = format_args!("{:#x}", 0x1_4000_0000usize + rva), ?order, first, place = choice(), "GALIFORNIA camera: the distance's place, from galifornia-camara.txt");
}

/// `pov` was turned on or off (`crate::galifornia`'s live file).
pub fn asked(first_person: bool) {
    ARMED.store(first_person, Relaxed);
}

/// While learning from a press or trying values, GALIFORNIA taps nothing.
pub fn busy() -> bool {
    BUSY.load(Relaxed) || matches!(PHASE.load(Relaxed), READY | TRYING)
}

/// Every read of the input, from `crate::galifornia` (`wanted`: 0 leave the camera
/// to the player, 1 first person, 2 back to third person). `None` while the
/// distance's place is not known (GALIFORNIA taps as before); `Some(done)` when it
/// is: the camera is steered here, and `done` says a change back to third
/// person is over.
pub fn steer(wanted: u8) -> Option<bool> {
    let base = base()?;
    static LOADED: Once = Once::new();
    LOADED.call_once(|| load(base));
    match PHASE.load(Relaxed) {
        KNOWN => {}
        READY => {
            if !try_on() {
                PHASE.store(FAILED, Relaxed);
                tracing::info!("GALIFORNIA camera finder: trying values is off (VACA_GALIFORNIA_CAM_TRY=1 turns it on): the bytes found are only logged");
                return None;
            }
            if wanted == 1 && on_foot_third() && !BUSY.swap(true, Relaxed) {
                let cycles = lock(&LEARN).ready.clone();
                PHASE.store(TRYING, Relaxed);
                let spawned = std::thread::Builder::new().name("galifornia-camview".into()).spawn(move || {
                    if std::panic::catch_unwind(|| try_all(base, cycles)).is_err() {
                        PHASE.store(FAILED, Relaxed);
                    }
                    BUSY.store(false, Relaxed);
                });
                if spawned.is_err() {
                    PHASE.store(READY, Relaxed);
                    BUSY.store(false, Relaxed);
                }
            }
            return None;
        }
        _ => return None,
    }
    let known = (*lock(&KNOWN_NOW))?;
    let at = known.cycle.at;
    let (onto, from, out) = known.plan();
    let now = read(base, at);
    let mut last = lock(&LAST);
    match wanted {
        1 => {
            if ARMED.load(Relaxed) {
                if on_foot() {
                    ARMED.store(false, Relaxed);
                    if now != known.first {
                        write(base, at, known.first);
                        tracing::info!(was = now, first = known.first, "GALIFORNIA camera: first person");
                    }
                    *last = Some(known.first);
                }
                return Some(false);
            }
            match *last {
                Some(l) if l == now => {}
                // The title moved off the first person (a press of the menu's
                // X): on to the camera after it.
                Some(l) if l == known.first => {
                    if on_foot() {
                        if now != out {
                            write(base, at, out);
                        }
                        *last = Some(out);
                        tracing::info!(was = now, to = out, "GALIFORNIA camera: off the first person");
                    } else {
                        *last = Some(now);
                    }
                }
                prev => {
                    if now == onto && from.is_none_or(|f| prev == Some(f)) && on_foot() {
                        write(base, at, known.first);
                        *last = Some(known.first);
                        tracing::info!(camera = now, first = known.first, place = choice(), "GALIFORNIA camera: first person in its place");
                    } else {
                        *last = Some(now);
                    }
                }
            }
            Some(false)
        }
        2 => {
            ARMED.store(false, Relaxed);
            *last = None;
            if now != known.first {
                return Some(true);
            }
            if !on_foot() {
                return Some(false);
            }
            write(base, at, onto);
            tracing::info!(to = onto, "GALIFORNIA camera: back to third person");
            Some(true)
        }
        _ => {
            *last = None;
            Some(true)
        }
    }
}

/// Values are tried on the bytes found only with `VACA_GALIFORNIA_CAM_TRY=1`
/// (run 185447: 3 and 4 on all six did nothing).
fn try_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("VACA_GALIFORNIA_CAM_TRY").is_ok_and(|v| v.trim() == "1"))
}

/// The first-person camera's creator (build 1.0.2.1, from the preferred base
/// `0x140000000`): the camera factory calls it through its table
/// (`0x1463db308`) with the camera's data in `rdx`; it takes the camera
/// from a pool and builds it (`0x143220350`, which puts the table at
/// `0x1463d95c0` whose entry 23 is the `Update` the look input names).
const FIRST_PERSON_CREATE: usize = 0x0323_6360;
/// `push r14; push rsi; push rdi; push rbx; sub rsp, 0x28`.
const FIRST_PERSON_CREATE_PROLOGUE: [u8; 9] = [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x28];
/// `.text` of the title, from the image's base: return addresses on the stack.
const TEXT_RVA: usize = 0x1000;
const TEXT_SIZE: usize = 0x05f3_f966;

static WATCH_BASE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The title's camera pool: `[0x149A631F0]` is the pool, `[pool]` its first
/// object and `[pool+8]` the stride. The first-person and third-person
/// cameras are objects of the same pool (report 5.4). No run has confirmed
/// any of it: in runs 1429 and 1452 no scan found such a pool ([`PoolMiss`]).
const CAMERA_POOL_RVA: usize = 0x9A6_31F0;
const FP_VTABLE_RVA: usize = 0x63D_95C0;
const THIRD_VTABLE_RVA: usize = 0x63D_96D0;
const CAMERA_BYTES: usize = 0xC70;
/// The sizes an object of the pool may have (`[pool + 8]`).
const STRIDE_LEAST: usize = 0x100;
const STRIDE_MOST: usize = 0x10_0000;
/// Objects looked at in one scan, at most.
const OBJECTS_MOST: usize = 4096;
/// The pool's first words kept for the log when it is not the pool described:
/// they are what tells how it is really laid out.
const HEADER_WORDS: usize = 8;
/// Kinds of object (tables of functions) one scan tells apart, at most.
const KINDS_MOST: usize = 12;
/// The third-person camera's creator (report 5.4), same prologue and ABI as
/// the first-person one. Hooking its creation is what lets camera 3 BE the
/// first-person camera without waiting for a button the title does not have.
/// Runs 1429 and 1452: the title never called it, with the third-person
/// camera driven on foot and in vehicles. It is watched to say so.
const THIRD_PERSON_CREATE: usize = 0x0323_6290;
const THIRD_PERSON_CREATE_PROLOGUE: [u8; 9] = [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28];
static THIRD_MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Times the title made its first-person camera ([`first_person_made`]).
static FIRST_MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
thread_local! {
    /// Calls of the third camera's creator whose return this thread took
    /// ([`third_person_made`]): the real return address and the creator's
    /// four arguments.
    static THIRD_CALLS: RefCell<Vec<(u64, [u64; 4])>> = const { RefCell::new(Vec::new()) };
}
/// How many times the third camera's creator is used to make a first-person
/// camera: the title calls it for several cameras and only one of those calls
/// is the on-foot third one. After that, the watch is the only way in.
const INJECT_MOST: u32 = 3;
static INJECT_TRIES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Whether the first-person camera is already in place in the pool. Once it
/// is, nothing scans or copies any more.
static PATCHED: AtomicBool = AtomicBool::new(false);
/// How long the watch looks, and how often (see [`watch_pool`]).
const WATCH_MOST: u32 = 150;
const WATCH_EVERY: Duration = Duration::from_secs(2);
/// The verdict is said again after this many looks with nothing new (a
/// minute): a short run has it more than once, and a line with a late time
/// says the watch was still looking then.
const VERDICT_AGAIN: u32 = 30;
/// Verdict lines in one run, at most (a pool whose counts keep moving).
const VERDICTS_MOST: u32 = 40;

/// Whether the experimental pool redirect is on. The launcher writes it with
/// `pov=1`: the only way the first person is put in place without pressing a
/// button this title does not have.
fn pool_on() -> bool {
    std::env::var_os("VACA_GALIFORNIA_CAM_POOL").is_some_and(|v| v == "1")
}

/// Whether the pool is watched, for `crate::galifornia`'s log.
pub(crate) fn pool_watched() -> bool {
    pool_on()
}

/// Whether the third camera's creator is used to make a first-person camera
/// (`VACA_GALIFORNIA_CAM_INJECT=1`; the launcher does not write it, so it is
/// off unless asked for by hand). It calls a function of the title's with
/// another camera's arguments, and in runs 1429 and 1452 the title never
/// called the creator it waits on: a risk with nothing to show for it.
fn inject_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("VACA_GALIFORNIA_CAM_INJECT").is_ok_and(|v| v.trim() == "1"))
}

/// The title's memory read through the kernel: `false` where there is nothing
/// to read, instead of a fault on the thread that asked. A pool that is not
/// what the report says may point anywhere, and the title may free what a
/// query has just called readable.
fn peek_bytes(at: usize, into: &mut [u8]) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: the kernel copies `into.len()` bytes into `into`, and fails
    // where there is nothing to read.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, into.as_mut_ptr().cast(), into.len(), std::ptr::null_mut()) };
    ok != 0
}

/// One word of it.
fn peek(at: usize) -> Option<usize> {
    let mut word = [0u8; 8];
    peek_bytes(at, &mut word).then(|| u64::from_le_bytes(word) as usize)
}

/// The title's memory written through the kernel: `false` where it cannot
/// be, instead of a fault half way through a copy.
fn poke_bytes(at: usize, from: &[u8]) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: the kernel copies `from.len()` bytes out of `from`, and fails
    // where nothing can be written.
    let ok = unsafe { WriteProcessMemory(GetCurrentProcess(), at as *mut _, from.as_ptr().cast(), from.len(), std::ptr::null_mut()) };
    ok != 0
}

/// What one scan of the title's camera pool found.
struct PoolScan {
    /// The first-person camera's object, when the pool has one.
    fp: Option<usize>,
    /// The third-person cameras' objects, in the pool's order.
    thirds: Vec<usize>,
    /// How many objects the pool held.
    objects: usize,
    /// One object's size (`[pool + 8]`).
    stride: usize,
    /// The objects by kind: where in the image each kind's table of
    /// functions is, and how many objects have it ([`note_kind`]).
    kinds: Vec<(usize, u32)>,
}

/// Why a scan found no pool where the report puts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PoolMiss {
    /// The word at `0x149A631F0` is zero (or cannot be read): the title keeps
    /// no pool there, or has not made it.
    Empty,
    /// It is not a pointer, or what it points at cannot be read.
    NotAPool,
    /// The pool's first word is not a pointer to objects that can be read.
    NoObjects,
    /// Its second word is not an object's size: the pool is laid out some
    /// other way.
    NoStride,
}

/// A scan that found no pool: why, and the words that say so.
#[derive(Clone, Copy, Debug)]
struct NoPool {
    why: PoolMiss,
    /// The word at `0x149A631F0`.
    pool: usize,
    /// The pool's first words; zero where they could not be read.
    header: [usize; HEADER_WORDS],
}

/// A value the title could hold as a pointer: in user space, past the first
/// 64 KiB.
fn pointer_like(value: usize) -> bool {
    value >= 0x1_0000 && (value as u64) >> 47 == 0
}

/// Unpacks `[pool + 8]` into `(stride, limit)`: either a plain 64-bit stride
/// (high 32 bits zero, scanning up to [`OBJECTS_MOST`]) or RAGE's `fwBasePool`
/// packed pair `(u32 stride, u32 capacity)` observed in run 163142
/// (`0x1e00006f80` = 30 slots of `0x6f80` bytes, with `header[5]` right after
/// `storage + 30 * 0x6f80`).
fn pool_layout(word: usize) -> Option<(usize, usize)> {
    let stride = (word as u32) as usize;
    if !(STRIDE_LEAST..=STRIDE_MOST).contains(&stride) {
        return None;
    }
    let capacity = ((word as u64) >> 32) as usize;
    if capacity == 0 {
        Some((stride, OBJECTS_MOST))
    } else if capacity <= OBJECTS_MOST {
        Some((stride, capacity))
    } else {
        None
    }
}

/// Why the word at the pool's global and the pool's first two words (`None`
/// when they cannot be read) are not the pool the report describes: `[pool]`
/// the first object, `[pool + 8]` the stride (or packed `(u32 stride, u32 capacity)`).
/// `None` when they are.
fn header_miss(pool: usize, header: Option<[usize; 2]>) -> Option<PoolMiss> {
    if pool == 0 {
        return Some(PoolMiss::Empty);
    }
    let Some([list, stride]) = header.filter(|_| pointer_like(pool)) else {
        return Some(PoolMiss::NotAPool);
    };
    if !pointer_like(list) {
        return Some(PoolMiss::NoObjects);
    }
    pool_layout(stride).is_none().then_some(PoolMiss::NoStride)
}

/// Counts one more object of the kind whose table of functions is at `rva`
/// in the image. Past [`KINDS_MOST`] kinds, new ones are left out.
fn note_kind(kinds: &mut Vec<(usize, u32)>, rva: usize) {
    if let Some(at) = kinds.iter().position(|kind| kind.0 == rva) {
        kinds[at].1 += 1;
    } else if kinds.len() < KINDS_MOST {
        kinds.push((rva, 1));
    }
}

/// The kinds for the log, the most frequent first: how many objects, and
/// their table's address from the preferred base (what a disassembler shows).
fn kinds_text(kinds: &[(usize, u32)]) -> String {
    let mut kinds = kinds.to_vec();
    kinds.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let told: Vec<String> = kinds.iter().map(|&(rva, objects)| format!("{objects}@{:#x}", 0x1_4000_0000usize + rva)).collect();
    if told.is_empty() { "none".to_owned() } else { told.join(" ") }
}

/// Reads the pool once, through the kernel ([`peek`]): whatever the words
/// there turn out to be, nothing faults. `Err` while it is not what the
/// report describes (not made yet, laid out another way, or not there), with
/// the reason and the words read.
fn scan_pool(base: usize) -> Result<PoolScan, NoPool> {
    let mut no = NoPool { why: PoolMiss::Empty, pool: 0, header: [0; HEADER_WORDS] };
    // The title's own `.data` global; a pointer.
    let Some(pool) = peek(base + CAMERA_POOL_RVA) else {
        return Err(no);
    };
    no.pool = pool;
    let mut read = 0;
    if pointer_like(pool) {
        for (i, word) in no.header.iter_mut().enumerate() {
            let Some(value) = peek(pool + 8 * i) else {
                break;
            };
            *word = value;
            read = i + 1;
        }
    }
    if let Some(why) = header_miss(pool, (read >= 2).then_some([no.header[0], no.header[1]])) {
        no.why = why;
        return Err(no);
    }
    let list = no.header[0];
    let Some((stride, limit)) = pool_layout(no.header[1]) else {
        no.why = PoolMiss::NoStride;
        return Err(no);
    };
    if !readable(list) {
        no.why = PoolMiss::NoObjects;
        return Err(no);
    }
    let fp_vtable = base + FP_VTABLE_RVA;
    let third_vtable = base + THIRD_VTABLE_RVA;
    // The tables of functions lie between the title's code and its data.
    let tables = base + TEXT_RVA + TEXT_SIZE..base + DATA_RVA;
    let mut scan = PoolScan { fp: None, thirds: Vec::new(), objects: 0, stride, kinds: Vec::new() };
    for i in 0..limit {
        let object = list + i * stride;
        // The object's first word (its table) and its last one.
        let (Some(vtable), Some(_)) = (peek(object), peek(object + CAMERA_BYTES - 8)) else {
            break;
        };
        scan.objects += 1;
        if vtable == fp_vtable {
            scan.fp = Some(object);
        } else if vtable == third_vtable {
            scan.thirds.push(object);
        }
        if tables.contains(&vtable) {
            note_kind(&mut scan.kinds, vtable - base);
        }
    }
    Ok(scan)
}

/// The pool as it stands, for the log: the same words every time, so a run
/// says by itself what the pool held and why the camera did not change.
fn pool_state(scan: &PoolScan) -> String {
    format!("objects={} fp={} thirds={}", scan.objects, scan.fp.is_some(), scan.thirds.len())
}

/// The link of the chain that keeps the chosen camera in the third person
/// (`Copy`: none does). A run's log names it ("GALIFORNIA camera: verdict")
/// instead of leaving it to be worked out from the lines that are missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Link {
    /// There is no pool to look in.
    NoPool(PoolMiss),
    /// The pool has no first-person camera: the title made none.
    NoFirstPerson,
    /// It has one, but not the third-person camera the setting names.
    NoTarget,
    /// It has both, and the player does not ask for the first person.
    NotAsked,
    /// It has both and the player asks: the copy is made.
    Copy,
}

impl Link {
    fn says(self) -> &'static str {
        match self {
            Link::NoPool(PoolMiss::Empty) => "no pool: the word at 0x149A631F0 is zero (the title keeps no pool there, or has not made it)",
            Link::NoPool(PoolMiss::NotAPool) => "no pool: the word at 0x149A631F0 does not point at memory that can be read",
            Link::NoPool(PoolMiss::NoObjects) => "no pool: its first word does not point at objects that can be read (see header)",
            Link::NoPool(PoolMiss::NoStride) => "no pool: its second word is not an object's size, so it is laid out some other way (see header)",
            Link::NoFirstPerson => "the pool has no first-person camera: the title made none, so there is nothing to put in the chosen camera's place",
            Link::NoTarget => "the pool has a first-person camera but not the third-person camera the setting names",
            Link::NotAsked => "the pool has both cameras and the first person is not asked for (pov off): the camera is left to the player",
            Link::Copy => "the pool has both cameras: the first-person one is copied over the chosen one",
        }
    }
}

/// Which link holds the camera back, from one scan, the player's setting
/// ([`choice`]) and what they ask for (`crate::galifornia::wanted`).
fn failing_link(scan: &Result<PoolScan, NoPool>, slot: usize, wanted: u8) -> Link {
    let scan = match scan {
        Ok(scan) => scan,
        Err(no) => return Link::NoPool(no.why),
    };
    if scan.fp.is_none() {
        Link::NoFirstPerson
    } else if choose_target(&scan.thirds, slot).is_none() {
        Link::NoTarget
    } else if wanted != 1 {
        Link::NotAsked
    } else {
        Link::Copy
    }
}

/// Says the verdict of one look at the pool, with the words it was read from
/// and the counts of the other two ways in (the creators' hooks).
fn say_verdict(scan: &Result<PoolScan, NoPool>, link: Link, slot: usize) {
    let third_creator_calls = THIRD_MADE.load(Relaxed);
    let first_person_made = FIRST_MADE.load(Relaxed);
    let injections = INJECT_TRIES.load(Relaxed).min(INJECT_MOST);
    // Whether the camera the player drives right now is the third-person one.
    let third_person_driven = crate::galifornia::camera_seen_within(2000) == 1;
    match scan {
        Ok(scan) => tracing::info!(
            link = link.says(),
            state = %pool_state(scan),
            stride = format_args!("{:#x}", scan.stride),
            kinds = %kinds_text(&scan.kinds),
            slot,
            wanted = crate::galifornia::wanted(),
            third_person_driven,
            third_creator_calls,
            first_person_made,
            inject = inject_on(),
            injections,
            "GALIFORNIA camera: verdict"
        ),
        Err(no) => tracing::info!(
            link = link.says(),
            pool = format_args!("{:#x}", no.pool),
            header = ?no.header.map(|word| format!("{word:#x}")),
            slot,
            wanted = crate::galifornia::wanted(),
            third_person_driven,
            third_creator_calls,
            first_person_made,
            inject = inject_on(),
            injections,
            "GALIFORNIA camera: verdict"
        ),
    }
}

/// Which of the pool's third-person cameras becomes the first person: the one
/// at the player's setting ([`choice`], 1 to 3), or for `4` ("after the 3")
/// the last one the pool has. `None` when the pool has fewer cameras.
fn choose_target(thirds: &[usize], slot: usize) -> Option<usize> {
    match slot {
        1..=3 => thirds.get(slot - 1).copied(),
        _ => thirds.last().copied(),
    }
}

/// Whether the first-person camera's [`CAMERA_BYTES`] can go over another
/// object of a pool whose objects are `stride` long: the copy must end inside
/// that object, and must not run into the one it is read from.
fn copy_fits(fp: usize, third: usize, stride: usize) -> bool {
    stride >= CAMERA_BYTES && fp.abs_diff(third) >= CAMERA_BYTES
}

/// Copies the first-person camera object over the third on-foot camera object
/// in the title's camera pool: that camera then updates with the first-person
/// camera's vtable and the third-person rig is gone. No input is pressed and
/// no distance byte is touched. `false`, with nothing written, if the copy
/// does not fit an object of this pool ([`copy_fits`]), if either object went
/// away or if any of the target cannot be written.
fn copy_fp_over(fp: usize, third: usize, stride: usize, slot: usize, how: &str) -> bool {
    // The last gate before anything of the title's is written, whichever way
    // led here: only while the player asks for the first person.
    if crate::galifornia::wanted() != 1 {
        return false;
    }
    if !copy_fits(fp, third, stride) {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::warn!(
                fp = format_args!("{fp:#x}"),
                third = format_args!("{third:#x}"),
                stride = format_args!("{stride:#x}"),
                needs = format_args!("{CAMERA_BYTES:#x}"),
                "GALIFORNIA camera: the first-person camera does not fit an object of this pool; nothing is copied"
            );
        }
        return false;
    }
    // The target's first and last byte: the copy is shorter than a page, so
    // those two say it all.
    if !writable(third) || !writable(third + CAMERA_BYTES - 1) {
        return false;
    }
    // The whole object is taken first, then written in one go: a title thread
    // that frees either meanwhile fails the copy instead of faulting it.
    let mut image = vec![0u8; CAMERA_BYTES];
    if !peek_bytes(fp, &mut image) || !poke_bytes(third, &image) {
        return false;
    }
    PATCHED.store(true, Relaxed);
    tracing::warn!(
        fp = format_args!("{fp:#x}"),
        third = format_args!("{third:#x}"),
        slot,
        how,
        "GALIFORNIA camera: the camera the player chose now IS the first-person camera (object copied in the pool)"
    );
    true
}

/// Waits for the title to make its first-person camera and, when it does,
/// copies that object over the camera the player chose. The title only makes
/// it when the player switches to it, which in this title cannot happen: that
/// is why [`watch_pool`] and the injection below exist too.
fn redirect_third_camera(base: usize) {
    let slot = choice();
    let mut last = String::new();
    for _ in 0..24 {
        std::thread::sleep(Duration::from_millis(500));
        if PATCHED.load(Relaxed) {
            return;
        }
        let Ok(scan) = scan_pool(base) else { continue };
        let state = pool_state(&scan);
        if state != last {
            tracing::info!(state = %state, "GALIFORNIA camera: the pool as the title made its first person");
            last = state;
        }
        // With `pov` off the camera is the player's, here as in the watch.
        if crate::galifornia::wanted() != 1 {
            continue;
        }
        if let (Some(fp), Some(third)) = (scan.fp, choose_target(&scan.thirds, slot)) {
            if copy_fp_over(fp, third, scan.stride, slot, "the title made it") {
                return;
            }
        }
    }
    tracing::warn!(pool = %last, "GALIFORNIA camera: the pool never showed a first-person camera to copy; the camera stays as the title made it");
}

/// Watches the pool for as long as the first person is not in place: the title
/// may make its first-person camera at any moment (or never), and the pool may
/// register a camera late. Read-only until there is something to copy, and it
/// logs what the pool holds so a run says why the camera did not change
/// instead of staying silent. Only copies while the player asks for the first
/// person (`pov=1`): with `pov` off the camera is theirs.
///
/// Runs 1429 and 1452: every scan found no pool, and "nothing worth saying"
/// while there is none left both logs without a word of it. Each look now has
/// a verdict ([`failing_link`]), said when it changes and again every minute.
fn watch_pool(base: usize) {
    let slot = choice();
    let mut last = String::new();
    let (mut said_at, mut said) = (0u32, 0u32);
    let mut said_waiting = false;
    let mut said_creator = false;
    for look in 1..=WATCH_MOST {
        std::thread::sleep(WATCH_EVERY);
        if PATCHED.load(Relaxed) {
            return;
        }
        let scan = scan_pool(base);
        let link = failing_link(&scan, slot, crate::galifornia::wanted());
        // What a line would say now: the link, and the pool behind it.
        let now = match &scan {
            Ok(scan) => format!("{} ({})", link.says(), pool_state(scan)),
            Err(no) => format!("{} (pool {:#x})", link.says(), no.pool),
        };
        let changed = now != last;
        if (changed || look - said_at >= VERDICT_AGAIN) && said < VERDICTS_MOST {
            if changed {
                if let Ok(scan) = &scan {
                    tracing::info!(state = %pool_state(scan), wanted = crate::galifornia::wanted(), "GALIFORNIA camera: the pool as it stands");
                }
            }
            say_verdict(&scan, link, slot);
            last = now;
            said_at = look;
            said += 1;
        }
        // The hook counts every call from before the title's first thread:
        // a camera that reads the look input with none counted was not made
        // by that function.
        if !said_creator && THIRD_MADE.load(Relaxed) == 0 && crate::galifornia::camera_seen_within(2000) == 1 {
            said_creator = true;
            tracing::warn!(
                inject = inject_on(),
                "GALIFORNIA camera: the player drives the third-person camera and the title never called 0x143236290: that function is not this camera's creator, and nothing can be injected through it"
            );
        }
        let Ok(scan) = scan else { continue };
        let (Some(fp), Some(third)) = (scan.fp, choose_target(&scan.thirds, slot)) else { continue };
        if link != Link::Copy {
            if !said_waiting {
                said_waiting = true;
                tracing::info!(
                    fp = format_args!("{fp:#x}"),
                    third = format_args!("{third:#x}"),
                    "GALIFORNIA camera: the pool has a first-person camera but the player has not asked for it (pov off); the camera is left to them"
                );
            }
            continue;
        }
        if copy_fp_over(fp, third, scan.stride, slot, "the watch found it") {
            return;
        }
    }
    tracing::warn!(verdict = %last, "GALIFORNIA camera: the watch gave up after five minutes; the camera stays as the title made it");
}

/// Puts the watch on the first-person camera's creator.
///
/// # Safety
/// `base` is the mapped title image and no title thread runs yet.
pub unsafe fn install(base: usize) {
    WATCH_BASE.store(base, Relaxed);
    // SAFETY: the caller's promise.
    unsafe { install_eyes(base) };
    // SAFETY: the caller's promise; `hook_entry` checks the exact prologue.
    match unsafe { vaca_loader::callhook::hook_entry(base + FIRST_PERSON_CREATE, &FIRST_PERSON_CREATE_PROLOGUE, first_person_made) } {
        Ok(()) => tracing::info!("GALIFORNIA camera: watching the title make its first-person camera (0x143236360)"),
        Err(e) => tracing::warn!(error = %e, "GALIFORNIA camera: the first-person camera's creator differs in this build: not watched"),
    }
    // The third-person creator: what report 5.4 takes for the creator of the
    // third on-foot camera, where the FP would be injected
    // (`VACA_GALIFORNIA_CAM_INJECT=1`). Without that it is only counted: the
    // count is what says whether the title calls it at all.
    // SAFETY: as above.
    match unsafe { vaca_loader::callhook::hook_entry(base + THIRD_PERSON_CREATE, &THIRD_PERSON_CREATE_PROLOGUE, third_person_made) } {
        Ok(()) => tracing::info!("GALIFORNIA camera: watching the third-person camera's creator (0x143236290)"),
        Err(e) => tracing::warn!(error = %e, "GALIFORNIA camera: the third-person camera's creator differs in this build: not watched"),
    }
    // The watch: the title makes its first-person camera only when the player
    // switches to it, and this title has no button for that. With the pool on,
    // look for it all the same and put it where the player asked.
    if !pool_on() {
        tracing::info!("GALIFORNIA camera: the pool is not watched (VACA_GALIFORNIA_CAM_POOL=1, written with pov=1 at launch, turns it on): no verdict lines in this run");
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("galifornia-camera-watch".into())
        .spawn(move || watch_pool(base));
    match spawned {
        Ok(_) => tracing::info!(
            slot = choice(),
            inject = inject_on(),
            "GALIFORNIA camera: the pool is watched (a verdict line when it changes and every minute, for five minutes)"
        ),
        Err(_) => tracing::warn!("GALIFORNIA camera: no thread for the camera watch; the pool is not watched"),
    }
}

unsafe extern "C" fn third_person_made(regs: *mut vaca_loader::callhook::Regs) {
    let made = THIRD_MADE.fetch_add(1, Relaxed) + 1;
    // Every call, at first: which of them is the on-foot third camera is not
    // known, and a run with no line here means the hook never fired. Then at
    // each doubling: a creator called every frame must not fill the log.
    if made <= 8 || made.is_power_of_two() {
        // SAFETY: `callhook`'s saved registers, on this thread's stack.
        let r = unsafe { &*regs };
        tracing::info!(
            made,
            pool = pool_on(),
            inject = inject_on(),
            wanted = crate::galifornia::wanted(),
            rcx = format_args!("{:#x}", r.rcx),
            rdx = format_args!("{:#x}", r.rdx),
            "GALIFORNIA camera: the title called the third-person camera's creator"
        );
    }
    if !inject_on() || !pool_on() || PATCHED.load(Relaxed) || crate::galifornia::wanted() != 1 {
        return;
    }
    let tries = INJECT_TRIES.fetch_add(1, Relaxed) + 1;
    if tries > INJECT_MOST {
        static SAID: AtomicBool = AtomicBool::new(false);
        if tries == INJECT_MOST + 1 && !SAID.swap(true, Relaxed) {
            tracing::warn!(
                tries = INJECT_MOST,
                "GALIFORNIA camera: the third camera's creator was used that many times without the pool showing a first-person camera; no more injections, the watch goes on"
            );
        }
        return;
    }
    let _ = std::panic::catch_unwind(|| {
        // SAFETY: `callhook`'s saved registers, on this thread's stack.
        let r = unsafe { &mut *regs };
        // `after_stub` places the stub once and hands its address back.
        match vaca_loader::callhook::after_stub(third_person_after) {
            Ok(stub) => {
                // The return taken is kept with the arguments, for this
                // thread's own call: `third_person_after` gives it back.
                THIRD_CALLS.with(|calls| calls.borrow_mut().push((r.ret, [r.rcx, r.rdx, r.r8, r.r9])));
                r.ret = stub as u64;
            }
            Err(e) => tracing::warn!(error = %e, "GALIFORNIA camera: no after-stub for the third camera"),
        }
    });
}

/// Runs after the third camera's creator returned its handle: create the FP
/// camera with the same arguments, then copy its object over the third. The
/// caller keeps its third handle, whose object is now the FP camera.
unsafe extern "C" fn third_person_after(_third: u64, slot: *mut u64) {
    // The return this thread's call took goes back first, whatever follows.
    // Left alone, the slot still holds the stub's own address and the title's
    // thread goes round the stub for ever: the 07-dic code never wrote it,
    // and only never ran (the title did not call the creator in either run).
    let Some((ret, [a, b, c, d])) = THIRD_CALLS.with(|calls| calls.borrow_mut().pop()) else {
        // Only a return this thread took leads here: as `mousehook`'s.
        std::process::abort();
    };
    // SAFETY: `after_code`'s return-address slot on the stack.
    unsafe { *slot = ret };
    let base = WATCH_BASE.load(Relaxed);
    let _ = std::panic::catch_unwind(move || {
        // SAFETY: the FP creator is taken to have the third one's ABI (report
        // 5.4, not confirmed by any run): why this is only done when asked
        // for (`inject_on`).
        let create: unsafe extern "C" fn(u64, u64, u64, u64) -> u64 =
            unsafe { std::mem::transmute(base + FIRST_PERSON_CREATE) };
        // SAFETY: the arguments the title passed to the third creator.
        let handle = unsafe { create(a, b, c, d) };
        tracing::warn!(
            handle = format_args!("{handle:#x}"),
            "GALIFORNIA camera: created the first-person camera from the third's factory"
        );
        if patch_third_camera_once(base) {
            return;
        }
        // The pool may register the new camera late: look for it a while.
        let _ = std::thread::Builder::new()
            .name("galifornia-camera-patch".into())
            .spawn(move || {
                for _ in 0..20 {
                    std::thread::sleep(Duration::from_millis(500));
                    if PATCHED.load(Relaxed) || patch_third_camera_once(base) {
                        return;
                    }
                }
                tracing::warn!("GALIFORNIA camera: the pool never showed the first-person camera that was created; the camera stays as the title made it");
            });
    });
}

/// One scan and copy: the FP object over the camera the player chose. `false`
/// if the pool does not have one FP and that camera yet.
fn patch_third_camera_once(base: usize) -> bool {
    if PATCHED.load(Relaxed) {
        return true;
    }
    let Ok(scan) = scan_pool(base) else {
        return false;
    };
    let slot = choice();
    match (scan.fp, choose_target(&scan.thirds, slot)) {
        (Some(fp), Some(third)) => copy_fp_over(fp, third, scan.stride, slot, "created from the third camera's factory"),
        _ => false,
    }
}

unsafe extern "C" fn first_person_made(regs: *mut vaca_loader::callhook::Regs) {
    let made = FIRST_MADE.fetch_add(1, Relaxed) + 1;
    if made > 12 {
        return;
    }
    static PATCH_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if pool_on() && !PATCH_STARTED.swap(true, Relaxed) {
        let base = WATCH_BASE.load(Relaxed);
        let _ = std::thread::Builder::new()
            .name("galifornia-camera-pool".into())
            .spawn(move || redirect_third_camera(base));
    }
    let _ = std::panic::catch_unwind(|| {
        // SAFETY: `callhook`'s saved registers, on this thread's stack.
        let r = unsafe { &*regs };
        let base = WATCH_BASE.load(Relaxed);
        let rva = |a: u64| 0x1_4000_0000u64.wrapping_add(a.wrapping_sub(base as u64));
        // The camera's data: its first 0x40 bytes, when they can be read.
        let data: Vec<String> = if r.rdx >= 0x1_0000 && readable(r.rdx as usize) && readable(r.rdx as usize + 0x38) {
            // SAFETY: committed and readable, checked just above.
            (0..8).map(|i| format!("{:#x}", unsafe { ((r.rdx as usize + 8 * i) as *const u64).read_unaligned() })).collect()
        } else {
            Vec::new()
        };
        // Who asked: the title's return addresses found on the stack above
        // the saved registers (a scan, not an unwind: some may be stale).
        let text = (base + TEXT_RVA) as u64..(base + TEXT_RVA + TEXT_SIZE) as u64;
        let mut asked = vec![format!("{:#x}", rva(r.ret))];
        let stack = regs as usize + size_of::<vaca_loader::callhook::Regs>();
        let (mut low, mut high) = (0usize, 0usize);
        // SAFETY: two out-parameters for this thread's own stack.
        unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadStackLimits(&mut low, &mut high) };
        let words = if high > stack { ((high - stack) / 8).min(160) } else { 0 };
        for i in 0..words {
            // SAFETY: this thread's own stack, above the saved registers and
            // below its top.
            let v = unsafe { ((stack + 8 * i) as *const u64).read_unaligned() };
            if text.contains(&v) && asked.len() < 14 {
                asked.push(format!("{:#x}", rva(v)));
            }
        }
        tracing::warn!(
            made,
            rcx = format_args!("{:#x}", r.rcx),
            data_at = format_args!("{:#x}", r.rdx),
            r8 = format_args!("{:#x}", r.r8),
            ?data,
            ?asked,
            "GALIFORNIA camera: the title MADE its first-person camera (camFirstPersonOrFreeCam)"
        );
    });
}

/// GALIFORNIA Ronda 34: the camera the player drives, recorded (nothing of
/// the title's is written).
///
/// `camOrbitAimRigNode` only turns the camera. It is one node of the camera
/// object the constructor at `0x145858710` builds, whose table is
/// `0x1465b60b0`: the kind every census of the pool counted once. From that
/// constructor and the nodes' updates (read in the disassembly, build
/// 1.0.2.1; a run has to confirm what the numbers mean):
///
/// - `+0x2c0` the camera's data;
/// - `+0xea0` the distance: `+8` now, `+0x30`/`+0x34` its two ends;
/// - `+0x1250` the orbit node, whose look block (`+0xa70`) `look_pull` gets;
/// - `+0x3000` the offset (`+0x10`: side, along, height);
/// - `+0x35a0` the pivot (`+0x10` its place, `+0x200` what it hangs from);
/// - `+0x3b40` the boom (`0x140ed5490`): pivot less forward times distance;
/// - `+0x3c70` the place after collisions (`+0x10`).
///
/// After each press of the camera menu's X, once [`RECORD_QUIET`] went by
/// without another, the object is copied twice through the kernel and the
/// log gets those fields, and the numbers that held still between the two
/// copies and differ from the record before.
const ORBIT_LOOK_RETURN: u64 = 0x0420_a147;
const ORBIT_LOOK_IN_CAMERA: u64 = 0x1250 + 0xa70;
const ORBIT_CAMERA_VTABLES: [usize; 2] = [0x65b_60b0, THIRD_VTABLE_RVA];
/// The object's bytes copied (the base camera ends before this).
const RECORD_BYTES: usize = 0x6f00;
/// The camera data's bytes copied.
const RECORD_DATA_BYTES: usize = 0x480;
const RECORD_QUIET: Duration = Duration::from_millis(1500);
const RECORD_STILL: Duration = Duration::from_millis(300);
const RECORDS_MOST: u32 = 16;
/// Numbers that changed told per record, at most.
const RECORD_CHANGES_MOST: usize = 160;

static ORBIT_CAMERA: AtomicU64 = AtomicU64::new(0);
static RECORD_PRESSES: AtomicU64 = AtomicU64::new(0);
static RECORDING: AtomicBool = AtomicBool::new(false);
static RECORDS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static RECORD_LAST: Mutex<Option<Record>> = Mutex::new(None);

struct Record {
    camera: Vec<u8>,
    data: Vec<u8>,
}

/// `look_pull` was called from `rva` with the look block at `block`: the
/// orbit node's call names the camera. An address is kept; nothing is read.
pub(crate) fn note_orbit(rva: u64, block: u64) {
    if rva == ORBIT_LOOK_RETURN {
        ORBIT_CAMERA.store(block.wrapping_sub(ORBIT_LOOK_IN_CAMERA), Relaxed);
    }
}

fn float_at(bytes: &[u8], at: usize) -> f32 {
    bytes.get(at..at + 4).map_or(f32::NAN, |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn floats_at<const N: usize>(bytes: &[u8], at: usize) -> [f32; N] {
    std::array::from_fn(|i| float_at(bytes, at + 4 * i))
}

/// The numbers that held still from `first` to `now` and were others in
/// `before`: where, what they were and what they are. Only values a distance,
/// a height or an angle could have.
fn record_changes(before: &[u8], first: &[u8], now: &[u8]) -> Vec<(usize, f32, f32)> {
    let plausible = |v: f32| v == 0.0 || (v.is_finite() && (0.001..=1000.0).contains(&v.abs()));
    (0..before.len().min(first.len()).min(now.len()) / 4)
        .map(|i| (4 * i, float_at(before, 4 * i), float_at(first, 4 * i), float_at(now, 4 * i)))
        .filter(|&(_, was, a, b)| plausible(was) && plausible(b) && (a - b).abs() < 0.001 && (was - b).abs() > 0.01)
        .map(|(at, was, _, b)| (at, was, b))
        .collect()
}

fn changes_text(changes: &[(usize, f32, f32)]) -> String {
    changes.iter().take(RECORD_CHANGES_MOST).map(|(at, was, now)| format!("+{at:#x}:{was:.3}>{now:.3}")).collect::<Vec<_>>().join(" ")
}

/// A press of the camera menu's X: a record once the presses stop.
fn record_press(base: usize) {
    RECORD_PRESSES.fetch_add(1, Relaxed);
    if RECORDS.load(Relaxed) >= RECORDS_MOST || RECORDING.swap(true, Relaxed) {
        return;
    }
    let spawned = std::thread::Builder::new().name("galifornia-camera-record".into()).spawn(move || {
        let _ = std::panic::catch_unwind(|| record(base));
        RECORDING.store(false, Relaxed);
    });
    if spawned.is_err() {
        RECORDING.store(false, Relaxed);
    }
}

fn record(base: usize) {
    let mut presses = RECORD_PRESSES.load(Relaxed);
    loop {
        std::thread::sleep(RECORD_QUIET);
        let now = RECORD_PRESSES.load(Relaxed);
        if now == presses {
            break;
        }
        presses = now;
    }
    let camera = ORBIT_CAMERA.load(Relaxed) as usize;
    let vtable = if pointer_like(camera) { peek(camera) } else { None };
    if !vtable.is_some_and(|v| ORBIT_CAMERA_VTABLES.iter().any(|rva| v == base + rva)) {
        tracing::warn!(
            presses,
            camera = format_args!("{camera:#x}"),
            vtable = format_args!("{:#x}", vtable.unwrap_or(0).wrapping_sub(base).wrapping_add(0x1_4000_0000)),
            "GALIFORNIA camera record: what the orbit node hangs from is not the camera expected; nothing recorded"
        );
        return;
    }
    let mut first = vec![0u8; RECORD_BYTES];
    let mut now = vec![0u8; RECORD_BYTES];
    let read = peek_bytes(camera, &mut first);
    std::thread::sleep(RECORD_STILL);
    if !read || !peek_bytes(camera, &mut now) || ORBIT_CAMERA.load(Relaxed) as usize != camera {
        tracing::warn!(presses, camera = format_args!("{camera:#x}"), "GALIFORNIA camera record: the camera went away while it was read; press again");
        return;
    }
    let data_at = now[0x2c0..0x2c8].iter().rev().fold(0usize, |v, &b| v << 8 | usize::from(b));
    let mut data = vec![0u8; RECORD_DATA_BYTES];
    if !pointer_like(data_at) || !peek_bytes(data_at, &mut data) {
        data.clear();
    }
    let number = RECORDS.fetch_add(1, Relaxed) + 1;
    tracing::info!(
        number,
        presses,
        on_foot = on_foot(),
        camera = format_args!("{camera:#x}"),
        vtable = format_args!("{:#x}", vtable.unwrap_or(0).wrapping_sub(base).wrapping_add(0x1_4000_0000)),
        data = format_args!("{data_at:#x}"),
        distance = float_at(&now, 0xea8),
        ends = ?floats_at::<2>(&now, 0xed0),
        turn = ?floats_at::<2>(&now, 0x1260),
        offset = ?floats_at::<4>(&now, 0x3010),
        hangs_from = ?floats_at::<3>(&now, 0x37a0),
        pivot = ?floats_at::<3>(&now, 0x35b0),
        boom = ?floats_at::<3>(&now, 0x3b50),
        place = ?floats_at::<3>(&now, 0x3c80),
        "GALIFORNIA camera record"
    );
    let mut last = lock(&RECORD_LAST);
    if let Some(before) = last.as_ref() {
        let changes = record_changes(&before.camera, &first, &now);
        tracing::info!(number, changed = changes.len(), numbers = %changes_text(&changes), "GALIFORNIA camera record: the camera's numbers that changed");
        let changes = record_changes(&before.data, &data, &data);
        tracing::info!(number, changed = changes.len(), numbers = %changes_text(&changes), "GALIFORNIA camera record: its data's numbers that changed");
    }
    *last = Some(Record { camera: now, data });
}

/// GALIFORNIA Ronda 35: the first person, at last: the camera the player
/// chose is put at the eyes.
///
/// Run 212605 (7-dic, standing still, the menu's X pressed nine times)
/// confirmed the layout above and gave what tells the three cameras apart:
/// the distance's two multipliers at `+0xeb0` and `+0xeb4` ([`PRESETS`]).
/// The camera's last step, `0x140fbcc20` (in no other table than this
/// camera's), runs the last nodes and copies the place after collisions
/// (`+0x3c80`) to the frame the title draws from (`+0x50`). When it returns,
/// that place in the frame is written again: what the camera hangs from
/// (`+0x37a0`, the player's neck or so), up to the eyes and a little
/// forward, out of the face. The nodes keep their own distance, so leaving
/// the first person finds the camera where the title has it.
const CAMERA_FRAME: usize = 0x00fb_cc20;
/// `push rsi; sub rsp, 0x90`.
const CAMERA_FRAME_PROLOGUE: [u8; 8] = [0x56, 0x48, 0x81, 0xec, 0x90, 0, 0, 0];
/// The distance's multipliers of the title's cameras 1, 2 and 3.
const PRESETS: [[f32; 2]; 3] = [[0.65, 0.72], [0.76, 1.10], [1.15, 1.45]];
/// The change from one view to the other, in seconds.
const EYES_CHANGE: f32 = 0.3;
/// How long after a press the chosen camera's multipliers alone decide.
const PRESS_LASTS: Duration = Duration::from_secs(3);
/// A place is an offset in a tile of 32 m and, in its fourth word, the tile.
const TILE: f32 = 32.0;

/// Where the eyes are from the player's head (the bone `SKEL_Head`, at the
/// top of the neck), in metres: up, forward (where the player looks, level)
/// and to the right; and how the view goes with the head.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Eyes {
    up: f32,
    forward: f32,
    right: f32,
    /// How much of the head's own movement the view takes: 1 all of it (the
    /// steps of a walk and of a run), 0 a slow follower of the head.
    follow: f32,
    /// The view is kept level: no roll.
    level: bool,
    /// The head is asked of the title. Off: what the camera hangs from, as
    /// in Ronda 35.
    head: bool,
}

const EYES: Eyes = Eyes { up: 0.09, forward: 0.14, right: 0.0, follow: 1.0, level: true, head: true };
/// What the camera hangs from is lower and further back than the head:
/// without the head, the eyes are this much more up and forward (Ronda 35's
/// 0.16 and 0.20, which the player found nearly right).
const HANGS_UP: f32 = 0.07;
const HANGS_FORWARD: f32 = 0.06;
/// The slow follower of the head ([`Eyes::follow`]) is this many seconds behind.
const FOLLOW_SLOW: f32 = 0.35;
/// A head further than this from what the camera hangs from is not the
/// player's: the view then hangs as in Ronda 35.
const HEAD_NEAR: f32 = 1.5;

/// GALIFORNIA Ronda 36: the head. What the camera hangs from is a point the
/// title smooths (the springs `0x67` and `0x68` of the pivot node), so a view
/// put there floats over the steps. The head is the title's own to give:
/// `0x144e258a0` is an entity's skeleton (the default of its table's entry
/// `+0xa8`), `0x14006e840` the index of the bone a hash names (`SKEL_Head` is
/// `joaat("SKEL_Head")`, in 239 places of the title's code) and `0x144fb4f10`
/// that bone's place in the map, in metres. The three only read. They are
/// called as the title calls them one after another at `0x1409111b5`, on the
/// camera's own thread, and only if their first bytes are the ones read here.
const SKELETON_OF: usize = 0x04e2_58a0;
const SKELETON_OF_CODE: [u8; 9] = [0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xce, 0xe8];
const BONE_INDEX: usize = 0x0006_e840;
const BONE_INDEX_CODE: [u8; 12] = [0x56, 0x48, 0x83, 0xec, 0x30, 0x44, 0x89, 0xc0, 0x48, 0x89, 0xd6, 0x4c];
const BONE_PLACE: usize = 0x04fb_4f10;
const BONE_PLACE_CODE: [u8; 16] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x68, 0xc5, 0xf8, 0x29, 0x74, 0x24, 0x50, 0x41, 0x83, 0xf8, 0xff];
const SKEL_HEAD: u32 = 0x34c5_3e77;
/// The player's ped (`crate::mousehook`'s), and a ped's kind at `+0x30`.
const LOCAL_PLAYER: usize = 0x0ab5_6e38;
const ENTITY_PED: u8 = 3;
/// The three functions are the ones read ([`install_eyes`]).
static HEAD_READY: AtomicBool = AtomicBool::new(false);

/// What the title writes a bone's place into (`vmovaps`).
#[repr(C, align(16))]
struct Place([f32; 4]);

/// The player's head in the map, in metres. `None` without a player on
/// foot's skeleton or its head.
///
/// # Safety
/// On a thread of the title's, while it updates its cameras.
unsafe fn head_place(base: usize) -> Option<[f32; 3]> {
    if !HEAD_READY.load(Relaxed) {
        return None;
    }
    let ped = peek(base + LOCAL_PLAYER).filter(|&ped| pointer_like(ped) && ped & 7 == 0)?;
    let mut kind = [0u8];
    if !peek_bytes(ped + 0x30, &mut kind) || kind[0] != ENTITY_PED {
        return None;
    }
    // SAFETY: the title's own functions, checked by their bytes, with the
    // arguments the title gives them (a ped; its skeleton; a hash and where
    // to answer). They read and write nothing but the answers.
    unsafe {
        let skeleton_of: unsafe extern "C" fn(usize) -> usize = std::mem::transmute(base + SKELETON_OF);
        let bone_index: unsafe extern "C" fn(usize, *mut [u32; 2], u32) -> u8 = std::mem::transmute(base + BONE_INDEX);
        let bone_place: unsafe extern "C" fn(usize, *mut Place, i32) = std::mem::transmute(base + BONE_PLACE);
        let skeleton = skeleton_of(ped);
        if !pointer_like(skeleton) {
            return None;
        }
        // A byte that says whether it was found, and the index.
        let mut found = [0u32; 2];
        bone_index(skeleton, &mut found, SKEL_HEAD);
        let index = found[1] as i32;
        if found[0] & 0xff == 0 || index < 0 {
            return None;
        }
        let mut place = Place([f32::NAN; 4]);
        bone_place(skeleton, &mut place, index);
        let [x, y, z, _] = place.0;
        [x, y, z].iter().all(|v| v.is_finite()).then_some([x, y, z])
    }
}

struct EyesFile {
    eyes: Eyes,
    checked: Option<Instant>,
    modified: Option<std::time::SystemTime>,
}

static EYES_FILE: Mutex<EyesFile> = Mutex::new(EyesFile { eyes: EYES, checked: None, modified: None });

struct EyesView {
    on: bool,
    /// 0 the title's place, 1 the eyes.
    weight: f32,
    at: Option<Instant>,
    /// Presses of the menu's X when it was last decided, and when the last was.
    presses: u64,
    pressed: Option<Instant>,
    /// The preset last told in the log, and how many times one was.
    told: Option<(bool, Option<usize>)>,
    lines: u32,
    /// The slow follower of the head ([`follow`]).
    slow: Option<[f32; 3]>,
    /// When the first person was last told of in the log, how many times,
    /// and the most the title rolled the view since (the sine of the angle).
    spoke: Option<Instant>,
    talks: u32,
    roll: f32,
}

static EYES_VIEW: Mutex<EyesView> =
    Mutex::new(EyesView { on: false, weight: 0.0, at: None, presses: 0, pressed: None, told: None, lines: 0, slow: None, spoke: None, talks: 0, roll: 0.0 });

thread_local! {
    /// Calls of [`CAMERA_FRAME`] whose return this thread took: the real
    /// return address and the camera.
    static FRAME_CALLS: RefCell<Vec<(u64, u64)>> = const { RefCell::new(Vec::new()) };
}
static FRAME_AFTER: AtomicU64 = AtomicU64::new(0);

/// The camera (0 to 2) whose multipliers these are, within `most` of both.
fn preset_of(now: [f32; 2], most: f32) -> Option<usize> {
    // `max` passes over a NaN.
    if !now.iter().all(|v| v.is_finite()) {
        return None;
    }
    let error = |p: &[f32; 2]| (p[0] - now[0]).abs().max((p[1] - now[1]).abs());
    PRESETS.iter().position(|p| error(p) <= most && PRESETS.iter().all(|q| error(p) <= error(q)))
}

/// Whether the view is the eyes' now. The chosen camera's multipliers turn it
/// on; running or aiming may move them, so it then stays, unless the menu's
/// X was pressed lately ([`PRESS_LASTS`]: the title takes a couple of seconds
/// from one camera to the next) or they are exactly another camera's.
fn eyes_on(was: bool, pressed: bool, slot: usize, now: [f32; 2]) -> bool {
    if preset_of(now, 0.17) == Some(slot) {
        return true;
    }
    was && !pressed && preset_of(now, 0.03).is_none_or(|other| other == slot)
}

/// The two tiles of a place's fourth word.
fn tiles(w: u32) -> [f32; 2] {
    [f32::from(w as u16 as i16), f32::from((w >> 16) as u16 as i16)]
}

/// A place of the title's (an offset in a tile, and the tile) in metres from
/// the map's origin, as the title's bones are told.
fn whole(place: [f32; 3], tile: u32) -> [f32; 3] {
    let t = tiles(tile);
    [place[0] + TILE * t[0], place[1] + TILE * t[1], place[2]]
}

/// And back: as an offset in that tile.
fn in_tile(place: [f32; 3], tile: u32) -> [f32; 3] {
    let t = tiles(tile);
    [place[0] - TILE * t[0], place[1] - TILE * t[1], place[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `v` a metre long; `None` if it has no length or is not a number.
fn unit(v: [f32; 3]) -> Option<[f32; 3]> {
    let length = dot(v, v).sqrt();
    (length.is_finite() && length > 1e-4).then(|| v.map(|c| c / length))
}

/// The slow follower of the head `passed` seconds later, and where the view
/// hangs: `amount` of the way from the follower to the head. A head that
/// jumped (a door, a cut) takes the follower with it.
fn follow(slow: Option<[f32; 3]>, head: [f32; 3], passed: f32, amount: f32) -> ([f32; 3], [f32; 3]) {
    let near = |s: &[f32; 3]| s.iter().zip(head).all(|(s, h)| (s - h).abs() < 2.0);
    let slow = match slow.filter(near) {
        Some(s) => {
            let step = 1.0 - (-passed.max(0.0) / FOLLOW_SLOW).exp();
            std::array::from_fn(|i| s[i] + (head[i] - s[i]) * step)
        }
        None => head,
    };
    let amount = amount.clamp(0.0, 1.0);
    (slow, std::array::from_fn(|i| slow[i] + (head[i] - slow[i]) * amount))
}

/// The place between the title's (`weight` 0) and the eyes (1): `up`,
/// `forward` and `right` of `from`, all in metres from the map's origin.
/// `None` if any number is odd: the title's place is then left alone.
fn eyes_place(from: [f32; 3], place: [f32; 3], ahead: [f32; 3], [up, forward, right]: [f32; 3], weight: f32) -> Option<[f32; 3]> {
    let level = ahead[0].hypot(ahead[1]);
    if !(0.01..=2.0).contains(&level) {
        return None;
    }
    let (x, y) = (ahead[0] / level, ahead[1] / level);
    // RAGE's axes: x right, y forward, z up.
    let eyes = [from[0] + x * forward + y * right, from[1] + y * forward - x * right, from[2] + up];
    // The title's place is metres away at most: anything else is no camera
    // behind a player.
    if !eyes.iter().zip(place).all(|(e, p)| (e - p).abs() < 50.0) {
        return None;
    }
    let out: [f32; 3] = std::array::from_fn(|i| place[i] + (eyes[i] - place[i]) * weight);
    out.iter().all(|v| v.is_finite()).then_some(out)
}

/// The frame's right and up rows without roll, `weight` of the way there:
/// the right row level, the up row square to it and to the front row, which
/// stays. `None`, with nothing to write, unless the three rows are the frame
/// this was read from (the front row looking where the camera looks, the
/// others square to it and the right way round), or looking straight up or
/// down.
fn level_rows(right: [f32; 3], front: [f32; 3], up: [f32; 3], ahead: [f32; 3], weight: f32) -> Option<([f32; 3], [f32; 3])> {
    let (right, front, up, ahead) = (unit(right)?, unit(front)?, unit(up)?, unit(ahead)?);
    let level = front[0].hypot(front[1]);
    if dot(front, ahead) < 0.99 || level < 0.2 || dot(right, front).abs() > 0.02 || dot(cross(right, front), up) < 0.99 {
        return None;
    }
    let flat = [front[1] / level, -front[0] / level, 0.0];
    if dot(flat, right) < 0.9 {
        return None;
    }
    let weight = weight.clamp(0.0, 1.0);
    let right = unit(std::array::from_fn(|i| right[i] + (flat[i] - right[i]) * weight))?;
    Some((right, unit(cross(right, front))?))
}

/// `galifornia-ojos.txt` beside GALIFORNIA's live file, read again when it
/// changes (at most once a second), so the eyes can be moved while playing.
/// Made with the values in use if it is not there.
fn read_eyes() {
    let mut file = lock(&EYES_FILE);
    if file.checked.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
        return;
    }
    file.checked = Some(Instant::now());
    let Some(path) = std::env::var_os("VACA_GALIFORNIA_LIVE").and_then(|live| Some(std::path::PathBuf::from(live).parent()?.join("galifornia-ojos.txt"))) else {
        return;
    };
    let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
        if file.modified.is_none() {
            if let Err(e) = std::fs::write(&path, eyes_text(EYES)) {
                tracing::warn!(path = %path.display(), error = %e, "GALIFORNIA eyes: could not write the file");
            }
            // Once: a file that cannot be made is not tried every second.
            file.modified = Some(std::time::SystemTime::UNIX_EPOCH);
        }
        return;
    };
    if file.modified == Some(modified) {
        return;
    }
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    file.modified = Some(modified);
    if !text.contains("movimiento") {
        // Ronda 35's file: its numbers were from what the camera hangs from.
        file.eyes = EYES;
        match std::fs::write(&path, eyes_text(EYES)) {
            Ok(()) => tracing::info!(eyes = ?EYES, "GALIFORNIA eyes: galifornia-ojos.txt was the last round's (from another point): written again, from the head"),
            Err(e) => tracing::warn!(path = %path.display(), error = %e, "GALIFORNIA eyes: could not write the file again"),
        }
        return;
    }
    file.eyes = eyes_from(&text);
    tracing::info!(eyes = ?file.eyes, "GALIFORNIA eyes: from galifornia-ojos.txt");
}

fn eyes_text(eyes: Eyes) -> String {
    format!(
        "# GALIFORNIA: los ojos en primera persona, medidos desde la cabeza del personaje, en metros.\r\n\
         # Se puede cambiar jugando: guardar y mirar.\r\n\
         # altura: mas alto o mas bajo. adelante: mas lejos de la cara. lado: a la derecha (negativo, izquierda).\r\n\
         # movimiento: cuanto sigue la vista el vaiven de la cabeza al andar y correr (1 todo, 0 casi nada).\r\n\
         # nivelar: 1 mantiene el horizonte recto, 0 deja la inclinacion que ponga el juego.\r\n\
         # cabeza: 1 la vista va con la cabeza; 0 como en la primera version (flota).\r\n\
         altura={:.2}\r\nadelante={:.2}\r\nlado={:.2}\r\nmovimiento={:.2}\r\nnivelar={}\r\ncabeza={}\r\n",
        eyes.up,
        eyes.forward,
        eyes.right,
        eyes.follow,
        u8::from(eyes.level),
        u8::from(eyes.head)
    )
}

fn eyes_from(text: &str) -> Eyes {
    let mut eyes = EYES;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let Some(value) = value.trim().replace(',', ".").parse::<f32>().ok().filter(|v| v.is_finite()) else {
            continue;
        };
        match key.trim() {
            "altura" => eyes.up = value.clamp(-1.0, 1.0),
            "adelante" => eyes.forward = value.clamp(-1.0, 1.0),
            "lado" => eyes.right = value.clamp(-1.0, 1.0),
            "movimiento" => eyes.follow = value.clamp(0.0, 1.0),
            "nivelar" => eyes.level = value != 0.0,
            "cabeza" => eyes.head = value != 0.0,
            _ => {}
        }
    }
    eyes
}

unsafe extern "C" fn camera_frame_entered(regs: *mut vaca_loader::callhook::Regs) {
    let after = FRAME_AFTER.load(Relaxed);
    if after == 0 {
        return;
    }
    // SAFETY: `callhook`'s saved registers and stack return slot.
    let r = unsafe { &mut *regs };
    FRAME_CALLS.with(|calls| calls.borrow_mut().push((r.ret, r.rcx)));
    r.ret = after;
}

unsafe extern "C" fn camera_frame_returned(_rax: u64, slot: *mut u64) {
    let Some((ret, camera)) = FRAME_CALLS.with(|calls| calls.borrow_mut().pop()) else {
        // Only a return this thread took leads here: as `mousehook`'s.
        std::process::abort();
    };
    // SAFETY: `after_code`'s return-address slot on the stack.
    unsafe { *slot = ret };
    let _ = std::panic::catch_unwind(|| eyes_frame(camera as usize));
}

/// The camera's last step is over: the place in its frame, if it is the
/// player's chosen camera on foot.
fn eyes_frame(camera: usize) {
    let mut view = lock(&EYES_VIEW);
    let asked = crate::galifornia::wanted() == 1;
    if !asked && view.weight == 0.0 {
        view.on = false;
        return;
    }
    // Another camera of this kind (a vehicle's, one fading out) is not it.
    if ORBIT_CAMERA.load(Relaxed) as usize != camera {
        return;
    }
    // SAFETY: `camera` is the live object whose own method has just returned
    // on this thread; every offset lies inside it (`RECORD_BYTES`).
    let word = |at: usize| unsafe { ((camera + at) as *const u32).read_unaligned() };
    let three = |at: usize| -> [f32; 3] { std::array::from_fn(|i| f32::from_bits(word(at + 4 * i))) };
    let multipliers = [f32::from_bits(word(0xeb0)), f32::from_bits(word(0xeb4))];
    let presses = RECORD_PRESSES.load(Relaxed);
    // 4 ("after the 3"): the title's X has three places, so it is the 3 too.
    let slot = choice().min(3) - 1;
    let on_foot = crate::mousehook::vehicle_seat() == crate::mousehook::VehicleSeat::None;
    let now = Instant::now();
    if presses != view.presses {
        view.presses = presses;
        view.pressed = Some(now);
    }
    let pressed = view.pressed.is_some_and(|at| now.duration_since(at) < PRESS_LASTS);
    view.on = asked && on_foot && eyes_on(view.on, pressed, slot, multipliers);
    let passed = view.at.replace(now).map_or(0.0, |at| now.duration_since(at).as_secs_f32().min(0.1));
    let step = passed / EYES_CHANGE;
    view.weight = (view.weight + if view.on { step } else { -step }).clamp(0.0, 1.0);
    let told = Some((view.on, preset_of(multipliers, 0.03)));
    if view.told != told && view.lines < 80 {
        view.told = told;
        view.lines += 1;
        tracing::info!(first_person = view.on, camera = ?preset_of(multipliers, 0.03).map(|c| c + 1), ?multipliers, distance = f32::from_bits(word(0xea8)), on_foot, "GALIFORNIA eyes: the view");
    }
    if view.weight == 0.0 {
        view.slow = None;
        return;
    }
    let weight = view.weight * view.weight * (3.0 - 2.0 * view.weight);
    let eyes = lock(&EYES_FILE).eyes;
    let hangs = whole(three(0x37a0), word(0x37ac));
    let tile = word(0x5c);
    let (place, ahead) = (whole(three(0x50), tile), three(0x2f40));
    // The head, if the title gives one where a player's head can be.
    let head = if eyes.head {
        // SAFETY: on the title's thread, as its camera's last step returns.
        unsafe { head_place(WATCH_BASE.load(Relaxed)) }.filter(|h| h.iter().zip(hangs).all(|(h, c)| (h - c).abs() < HEAD_NEAR))
    } else {
        None
    };
    let (from, offsets) = match head {
        Some(head) => {
            let (slow, from) = follow(view.slow, head, passed, eyes.follow);
            view.slow = Some(slow);
            (from, [eyes.up, eyes.forward, eyes.right])
        }
        None => {
            view.slow = None;
            (hangs, [eyes.up + HANGS_UP, eyes.forward + HANGS_FORWARD, eyes.right])
        }
    };
    let Some(eye) = eyes_place(from, place, ahead, offsets, weight) else {
        return;
    };
    let put = |at: usize, values: [f32; 3]| {
        for (i, v) in values.into_iter().enumerate() {
            // SAFETY: as `word`; the frame, which that method writes too.
            unsafe { ((camera + at + 4 * i) as *mut u32).write_unaligned(v.to_bits()) };
        }
    };
    // The place's tile stays the title's.
    put(0x50, in_tile(eye, tile));
    // The frame's rows: right, front, up.
    let (right, front, up) = (three(0x20), three(0x30), three(0x40));
    if right[2].is_finite() {
        view.roll = view.roll.max(right[2].abs());
    }
    let mut levelled = false;
    if eyes.level {
        if let Some((right, up)) = level_rows(right, front, up, ahead, weight) {
            put(0x20, right);
            put(0x40, up);
            levelled = true;
        }
    }
    // Every five seconds in the first person: what it hangs from, and where
    // the head is from the point of Ronda 35 (ahead, to the right, up).
    if view.on && view.talks < 150 && view.spoke.is_none_or(|at| now.duration_since(at) >= Duration::from_secs(5)) {
        view.spoke = Some(now);
        view.talks += 1;
        let roll_degrees_most = view.roll.min(1.0).asin().to_degrees();
        view.roll = 0.0;
        let level = ahead[0].hypot(ahead[1]).max(1e-3);
        let (x, y) = (ahead[0] / level, ahead[1] / level);
        let head_from_hangs = head.map(|h| {
            let d = [h[0] - hangs[0], h[1] - hangs[1], h[2] - hangs[2]];
            [d[0] * x + d[1] * y, d[0] * y - d[1] * x, d[2]]
        });
        tracing::info!(
            hangs_from = if head.is_some() { "the head" } else { "the camera's own point (no head)" },
            ?head_from_hangs,
            roll_degrees_most,
            levelled,
            ?eyes,
            "GALIFORNIA eyes: in the first person"
        );
    }
}

/// Hooks the camera's last step.
///
/// # Safety
/// As [`install`].
unsafe fn install_eyes(base: usize) {
    match vaca_loader::callhook::after_stub(camera_frame_returned) {
        Ok(stub) => FRAME_AFTER.store(stub as u64, Relaxed),
        Err(e) => {
            tracing::warn!(error = %e, "GALIFORNIA eyes: no after-stub; the first person is off");
            return;
        }
    }
    // SAFETY: the caller's promise; `hook_entry` checks the exact prologue.
    match unsafe { vaca_loader::callhook::hook_entry(base + CAMERA_FRAME, &CAMERA_FRAME_PROLOGUE, camera_frame_entered) } {
        Ok(()) => tracing::info!(slot = choice(), "GALIFORNIA eyes: the camera's last step is hooked (0x140fbcc20)"),
        Err(e) => tracing::warn!(error = %e, "GALIFORNIA eyes: the camera's last step differs in this build; the first person is off"),
    }
    // The head: only with the three functions as they were read.
    let same = |at: usize, code: &[u8]| {
        let mut found = vec![0u8; code.len()];
        peek_bytes(base + at, &mut found) && found == code
    };
    let ready = same(SKELETON_OF, &SKELETON_OF_CODE) && same(BONE_INDEX, &BONE_INDEX_CODE) && same(BONE_PLACE, &BONE_PLACE_CODE);
    HEAD_READY.store(ready, Relaxed);
    if ready {
        tracing::info!("GALIFORNIA eyes: the view goes with the player's head (SKEL_Head, asked of the title)");
    } else {
        tracing::warn!("GALIFORNIA eyes: the title's bone functions differ in this build; the view hangs from the camera's own point");
    }
}

/// While the place of the distance is looked for (or tried), with the button
/// on `auto`, GALIFORNIA's old probe of buttons waits (`crate::galifornia`).
pub fn finding() -> bool {
    matches!(PHASE.load(Relaxed), LEARNING | READY | TRYING)
}

/// GALIFORNIA's own presses of the camera menu, for the learning: with the button
/// on `auto` and the first person asked for, on foot, D-pad down is held
/// [`HOLD_BEFORE_X`], X pressed [`X_FOR`], D-pad down let go [`HOLD_AFTER_X`]
/// later; the next once the copy is over. At most [`DRIVEN_MOST`] (three
/// rounds of the distances); then it is the player's.
const HOLD_BEFORE_X: Duration = Duration::from_millis(600);
const X_FOR: Duration = Duration::from_millis(150);
const HOLD_AFTER_X: Duration = Duration::from_millis(150);
const BETWEEN: Duration = Duration::from_millis(500);
const DRIVEN_MOST: u32 = 9;

struct Drive {
    started: Option<Instant>,
    next_at: Option<Instant>,
    steps: u32,
    said: bool,
}

static DRIVE: Mutex<Drive> = Mutex::new(Drive { started: None, next_at: None, steps: 0, said: false });

/// Every read of the input: whether GALIFORNIA holds D-pad down and X now.
pub fn drive() -> (bool, bool) {
    let mut d = lock(&DRIVE);
    if PHASE.load(Relaxed) != LEARNING || !crate::galifornia::auto_camera() || crate::galifornia::wanted() != 1 {
        d.started = None;
        return (false, false);
    }
    let now = Instant::now();
    if let Some(t0) = d.started {
        if !on_foot() {
            d.started = None;
            d.next_at = Some(now + Duration::from_secs(1));
            return (false, false);
        }
        let e = now.duration_since(t0);
        if e < HOLD_BEFORE_X {
            return (true, false);
        }
        if e < HOLD_BEFORE_X + X_FOR {
            return (true, true);
        }
        if e < HOLD_BEFORE_X + X_FOR + HOLD_AFTER_X {
            return (true, false);
        }
        d.started = None;
        d.steps += 1;
        d.next_at = Some(now + BETWEEN);
        return (false, false);
    }
    if d.steps >= DRIVEN_MOST {
        if !d.said {
            d.said = true;
            tracing::warn!(
                presses = d.steps,
                "GALIFORNIA camera finder: GALIFORNIA's presses are over without the distance; on foot, hold D-pad down and press X yourself, about once a second"
            );
        }
        return (false, false);
    }
    if BUSY.load(Relaxed) || d.next_at.is_some_and(|t| now < t) || !on_foot_third() {
        return (false, false);
    }
    d.started = Some(now);
    tracing::info!(press = d.steps + 1, "GALIFORNIA camera finder: holding D-pad down and pressing X (the camera menu)");
    (true, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_tells_what_held_still_and_is_not_what_it_was() {
        let bytes = |v: [f32; 5]| v.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>();
        // The same; changed and still; moving by itself; not a number; too large.
        let before = bytes([1.0, 2.5, 3.0, 1.0, 1.0]);
        let first = bytes([1.0, 4.0, 5.0, f32::NAN, 1e9]);
        let now = bytes([1.0, 4.0, 5.2, f32::NAN, 1e9]);
        assert_eq!(record_changes(&before, &first, &now), [(4, 2.5, 4.0)]);
        // Data that could not be read: nothing to compare.
        assert!(record_changes(&before, &[], &[]).is_empty());
    }

    #[test]
    fn the_cameras_are_told_apart_by_their_multipliers() {
        assert_eq!(preset_of([1.15, 1.45], 0.03), Some(2));
        assert_eq!(preset_of([0.76, 1.10], 0.17), Some(1));
        assert_eq!(preset_of([0.65, 0.72], 0.17), Some(0));
        // Half way from the 3 to the 1 (run 212605 saw such a blend): none.
        assert_eq!(preset_of([0.90, 1.085], 0.03), None);
        assert_eq!(preset_of([f32::NAN, 1.0], 0.17), None);
    }

    #[test]
    fn the_eyes_stay_until_a_press_or_another_camera() {
        assert!(eyes_on(false, false, 2, [1.15, 1.45]));
        // Running or aiming moves the multipliers: it stays, but does not start.
        assert!(eyes_on(true, false, 2, [0.9, 2.0]));
        assert!(!eyes_on(false, false, 2, [0.9, 2.0]));
        // A press, then the blend to the 1; or the 1 itself, however it came.
        assert!(!eyes_on(true, true, 2, [0.9, 1.0]));
        assert!(!eyes_on(true, false, 2, [0.65, 0.72]));
    }

    #[test]
    fn the_eyes_are_above_and_ahead_of_the_head() {
        let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);
        // Looking along +y (and down): level ahead is +y, the right is +x.
        let at = |weight| eyes_place([1.0, 2.0, 3.0], [1.4, 0.4, 3.1], [0.0, 0.8, -0.6], [0.16, 0.2, 0.1], weight).unwrap();
        assert!(near(at(1.0), [1.1, 2.2, 3.16]));
        assert!(near(at(0.0), [1.4, 0.4, 3.1]));
        // Straight down, not a number, or a camera far away: left alone.
        assert_eq!(eyes_place([0.0; 3], [0.0; 3], [0.0, 0.0, -1.0], [0.1; 3], 1.0), None);
        assert_eq!(eyes_place([f32::NAN; 3], [0.0; 3], [0.0, 1.0, 0.0], [0.1; 3], 1.0), None);
        assert_eq!(eyes_place([0.0; 3], [0.0, 90.0, 0.0], [0.0, 1.0, 0.0], [0.1; 3], 1.0), None);
    }

    #[test]
    fn a_place_in_its_tile_and_in_the_map_are_the_same_place() {
        // One tile west (x -1), two north (y +2).
        let tile = 0x0002_ffffu32;
        assert_eq!(tiles(tile), [-1.0, 2.0]);
        assert_eq!(whole([0.5, 2.0, 3.0], tile), [-31.5, 66.0, 3.0]);
        assert_eq!(in_tile(whole([0.5, 2.0, 3.0], tile), tile), [0.5, 2.0, 3.0]);
        assert_eq!(whole([-19.5, 13.5, 7.5], 0), [-19.5, 13.5, 7.5]);
    }

    #[test]
    fn the_view_follows_the_head_as_much_as_asked() {
        let head = [1.0, 2.0, 3.0];
        // The first frame, and a head that jumped: the follower is the head.
        assert_eq!(follow(None, head, 0.03, 0.0), (head, head));
        assert_eq!(follow(Some([9.0, 2.0, 3.0]), head, 0.03, 0.0), (head, head));
        // All of the head's movement, whatever the follower.
        let (slow, from) = follow(Some([1.0, 2.0, 2.9]), head, 0.03, 1.0);
        assert_eq!(from, head);
        assert!(slow[2] > 2.9 && slow[2] < 2.92);
        // None of it: the follower itself.
        let (slow, from) = follow(Some([1.0, 2.0, 2.9]), head, 0.03, 0.0);
        assert_eq!(from, slow);
    }

    #[test]
    fn a_rolled_view_is_levelled_and_any_other_frame_left_alone() {
        let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);
        // Looking along +y, rolled five degrees.
        let (s, c) = 5f32.to_radians().sin_cos();
        let (right, front) = ([c, 0.0, s], [0.0, 1.0, 0.0]);
        let up = cross(right, front);
        let (r, u) = level_rows(right, front, up, [0.0, 2.0, 0.0], 1.0).unwrap();
        assert!(near(r, [1.0, 0.0, 0.0]) && near(u, [0.0, 0.0, 1.0]));
        // Half way there: still square to the front row.
        let (r, u) = level_rows(right, front, up, front, 0.5).unwrap();
        assert!(r[2] > 0.0 && r[2] < s && dot(r, front).abs() < 1e-5 && near(u, cross(r, front)));
        // Looking down a slope: the right row level, the up row leaning back.
        let front = [0.0, 0.8, -0.6];
        let (r, u) = level_rows([1.0, 0.0, 0.0], front, [0.0, 0.6, 0.8], front, 1.0).unwrap();
        assert!(near(r, [1.0, 0.0, 0.0]) && near(u, [0.0, 0.6, 0.8]));
        // Rows that are not this frame (another order, a mirror, looking
        // elsewhere, straight down): nothing.
        assert_eq!(level_rows(front, [1.0, 0.0, 0.0], [0.0, 0.6, 0.8], front, 1.0), None);
        assert_eq!(level_rows([-1.0, 0.0, 0.0], front, [0.0, 0.6, 0.8], front, 1.0), None);
        assert_eq!(level_rows([1.0, 0.0, 0.0], front, [0.0, 0.6, 0.8], [0.0, 1.0, 0.0], 1.0), None);
        assert_eq!(level_rows([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0], 1.0), None);
    }

    #[test]
    fn the_eyes_file_takes_commas_and_keeps_to_a_metre() {
        let read = eyes_from("# x\r\naltura=0,20\r\nadelante = 9\r\nlado=no\r\nmovimiento=0.5\r\nnivelar=0\r\n");
        assert_eq!(read, Eyes { up: 0.2, forward: 1.0, right: 0.0, follow: 0.5, level: false, head: true });
        assert_eq!(eyes_from(""), EYES);
        // What is written is what is read.
        assert_eq!(eyes_from(&eyes_text(EYES)), EYES);
        let other = Eyes { up: 0.12, forward: 0.1, right: -0.02, follow: 0.25, level: false, head: false };
        assert_eq!(eyes_from(&eyes_text(other)), other);
    }

    #[test]
    fn a_cycle_of_three_is_found_and_ordered() {
        assert_eq!(cycle_of(&[0, 1, 2, 0, 1]), Some([0, 1, 2]));
        assert_eq!(cycle_of(&[2, 0, 1, 2]), Some([0, 1, 2]));
        assert_eq!(cycle_of(&[1, 3, 2, 1, 3]), Some([1, 3, 2]));
        // A press not copied: no step across it.
        assert_eq!(cycle_of(&[0, 1, GAP, 0, 1, 2, 0]), Some([0, 1, 2]));
        assert_eq!(cycle_of(&[0, 1, GAP, 2, 0]), None);
    }

    #[test]
    fn what_does_not_cycle_is_not_the_distance() {
        assert_eq!(cycle_of(&[0, 1, 2, 1, 0]), None);
        assert_eq!(cycle_of(&[0, 1, 0, 1]), None);
        assert_eq!(cycle_of(&[0, 1, 2, 3, 0]), None);
        assert_eq!(cycle_of(&[0, 1]), None);
    }

    #[test]
    fn the_first_person_goes_where_galifornia_says() {
        let known = Known { cycle: Cycle { at: 0, order: [0, 1, 2] }, first: 4 };
        // A fourth camera: from the 3 (value 2) onto the 1 (value 0) is the
        // first person instead, and from it on to the 1.
        assert_eq!(known.plan_for(4), (0, Some(2), 0));
        // In place of the 1: onto 0 from anywhere; from it on to the 2.
        assert_eq!(known.plan_for(1), (0, None, 1));
        // In place of the 3: onto 2; from it on to the 1.
        assert_eq!(known.plan_for(3), (2, None, 0));
        let odd = Known { cycle: Cycle { at: 0, order: [1, 3, 2] }, first: 4 };
        // 1 -> 3 -> 2 -> 1: the cameras 1, 2, 3 are the values 1, 3, 2.
        assert_eq!(odd.plan_for(4), (1, Some(2), 1));
        assert_eq!(odd.plan_for(2), (3, None, 2));
    }

    #[test]
    fn the_slot_chooses_which_camera_becomes_first_person() {
        let thirds = [0x1000usize, 0x2000, 0x3000];
        // 1 to 3: that camera, in place.
        assert_eq!(choose_target(&thirds, 1), Some(0x1000));
        assert_eq!(choose_target(&thirds, 2), Some(0x2000));
        assert_eq!(choose_target(&thirds, 3), Some(0x3000));
        // 4 (the default): after the 3, that is the last one the pool has.
        assert_eq!(choose_target(&thirds, 4), Some(0x3000));
        // A pool with fewer cameras: no target for the slots it has not got.
        assert_eq!(choose_target(&[0x1000], 3), None);
        assert_eq!(choose_target(&[], 4), None);
    }

    /// A pool of three third-person cameras, with or without a first-person one.
    fn pool_of_three(fp: Option<usize>) -> PoolScan {
        PoolScan { fp, thirds: vec![0x2000, 0x3000, 0x4000], objects: 5, stride: 0x7000, kinds: Vec::new() }
    }

    fn no_pool(why: PoolMiss) -> NoPool {
        NoPool { why, pool: 0, header: [0; HEADER_WORDS] }
    }

    #[test]
    fn the_pool_says_what_it_holds() {
        let scan = PoolScan { fp: Some(0x1000), thirds: vec![0x2000, 0x3000], objects: 5, stride: 0x7000, kinds: Vec::new() };
        assert_eq!(pool_state(&scan), "objects=5 fp=true thirds=2");
        let empty = PoolScan { fp: None, thirds: Vec::new(), objects: 0, stride: 0x7000, kinds: Vec::new() };
        assert_eq!(pool_state(&empty), "objects=0 fp=false thirds=0");
    }

    #[test]
    fn the_pool_header_says_why_it_is_not_the_pool() {
        let (pool, list) = (0x1d4_0000_1000usize, 0x1d4_0800_0000usize);
        // As the report describes it: the first object, then the stride.
        assert_eq!(header_miss(pool, Some([list, 0x7000])), None);
        assert_eq!(header_miss(pool, Some([list, STRIDE_LEAST])), None);
        assert_eq!(header_miss(pool, Some([list, STRIDE_MOST])), None);
        // Nothing at the global: the title keeps no pool there (yet).
        assert_eq!(header_miss(0, None), Some(PoolMiss::Empty));
        assert_eq!(header_miss(0, Some([list, 0x7000])), Some(PoolMiss::Empty));
        // A small number, a kernel address, or a pointer to nothing readable.
        assert_eq!(header_miss(0x40, Some([list, 0x7000])), Some(PoolMiss::NotAPool));
        assert_eq!(header_miss(0xffff_8000_0000_1000, Some([list, 0x7000])), Some(PoolMiss::NotAPool));
        assert_eq!(header_miss(pool, None), Some(PoolMiss::NotAPool));
        // A pool whose first word is no pointer.
        assert_eq!(header_miss(pool, Some([0, 0x7000])), Some(PoolMiss::NoObjects));
        assert_eq!(header_miss(pool, Some([0x30, 0x7000])), Some(PoolMiss::NoObjects));
        // A pool laid out another way: a second pointer where the stride
        // would be, or a size no object has.
        assert_eq!(header_miss(pool, Some([list, 0x1d4_0900_0000])), Some(PoolMiss::NoStride));
        assert_eq!(header_miss(pool, Some([list, STRIDE_LEAST - 1])), Some(PoolMiss::NoStride));
        assert_eq!(header_miss(pool, Some([list, STRIDE_MOST + 1])), Some(PoolMiss::NoStride));
        // Run 163142: RAGE fwBasePool packs (u32 stride, u32 capacity) in [pool + 8].
        assert_eq!(pool_layout(0x1e_0000_6f80), Some((0x6f80, 30)));
        assert_eq!(header_miss(0xe_009b_53a0, Some([0xe_009b_5400, 0x1e_0000_6f80])), None);
        assert_eq!(pool_layout(0x7000), Some((0x7000, OBJECTS_MOST)));
        // Packed capacity beyond OBJECTS_MOST is rejected.
        let too_many = ((OBJECTS_MOST as u64 + 1) << 32) as usize | 0x6f80;
        assert_eq!(pool_layout(too_many), None);
        assert_eq!(header_miss(pool, Some([list, too_many])), Some(PoolMiss::NoStride));
    }

    #[test]
    fn the_verdict_names_the_link_that_holds_the_camera_back() {
        // Runs 1429 and 1452: no pool at all, whatever was asked for.
        for why in [PoolMiss::Empty, PoolMiss::NotAPool, PoolMiss::NoObjects, PoolMiss::NoStride] {
            assert_eq!(failing_link(&Err(no_pool(why)), 3, 1), Link::NoPool(why));
        }
        // A pool the title put no first-person camera in: nothing to copy.
        assert_eq!(failing_link(&Ok(pool_of_three(None)), 3, 1), Link::NoFirstPerson);
        // One there, but the pool is short of the camera the setting names.
        let short = PoolScan { fp: Some(0x1000), thirds: vec![0x2000], objects: 2, stride: 0x7000, kinds: Vec::new() };
        assert_eq!(failing_link(&Ok(short), 3, 1), Link::NoTarget);
        // Both there: copied only while the first person is asked for.
        assert_eq!(failing_link(&Ok(pool_of_three(Some(0x1000))), 3, 0), Link::NotAsked);
        assert_eq!(failing_link(&Ok(pool_of_three(Some(0x1000))), 3, 2), Link::NotAsked);
        assert_eq!(failing_link(&Ok(pool_of_three(Some(0x1000))), 3, 1), Link::Copy);
    }

    #[test]
    fn every_link_has_words_of_its_own() {
        let links = [
            Link::NoPool(PoolMiss::Empty),
            Link::NoPool(PoolMiss::NotAPool),
            Link::NoPool(PoolMiss::NoObjects),
            Link::NoPool(PoolMiss::NoStride),
            Link::NoFirstPerson,
            Link::NoTarget,
            Link::NotAsked,
            Link::Copy,
        ];
        for (i, a) in links.iter().enumerate() {
            assert!(!a.says().is_empty());
            for b in &links[i + 1..] {
                assert_ne!(a.says(), b.says(), "{a:?} and {b:?} read the same in a log");
            }
        }
    }

    #[test]
    fn the_kinds_of_object_are_counted_and_told_most_frequent_first() {
        let mut kinds = Vec::new();
        for rva in [FP_VTABLE_RVA, THIRD_VTABLE_RVA, THIRD_VTABLE_RVA, THIRD_VTABLE_RVA] {
            note_kind(&mut kinds, rva);
        }
        assert_eq!(kinds, [(FP_VTABLE_RVA, 1), (THIRD_VTABLE_RVA, 3)]);
        // From the preferred base, as a disassembler shows them.
        assert_eq!(kinds_text(&kinds), "3@0x1463d96d0 1@0x1463d95c0");
        assert_eq!(kinds_text(&[]), "none");
        // More kinds than are kept: the ones already there still count.
        let mut many = Vec::new();
        for rva in 0..KINDS_MOST + 4 {
            note_kind(&mut many, 0x1000 + 8 * rva);
        }
        note_kind(&mut many, 0x1000);
        assert_eq!(many.len(), KINDS_MOST);
        assert_eq!(many[0], (0x1000, 2));
    }

    #[test]
    fn a_copy_must_fit_one_object_and_leave_its_source_whole() {
        let fp = 0x1d4_0800_0000usize;
        // Objects as long as the first-person camera, or longer.
        assert!(copy_fits(fp, fp + CAMERA_BYTES, CAMERA_BYTES));
        assert!(copy_fits(fp + 3 * 0x7000, fp, 0x7000));
        // Shorter objects: the copy would run into the next one.
        assert!(!copy_fits(fp, fp + 0x7000, CAMERA_BYTES - 1));
        assert!(!copy_fits(fp, fp + 0x7000, STRIDE_LEAST));
        // Onto itself, or over part of itself.
        assert!(!copy_fits(fp, fp, 0x7000));
        assert!(!copy_fits(fp, fp + CAMERA_BYTES - 1, 0x7000));
        assert!(!copy_fits(fp + 0x100, fp, 0x7000));
    }

    #[test]
    fn a_pointer_is_told_from_a_count_or_a_kernel_address() {
        assert!(pointer_like(0x1_0000));
        assert!(pointer_like(0x7ffa_d959_0000));
        assert!(!pointer_like(0));
        assert!(!pointer_like(0xffff));
        assert!(!pointer_like(0x8000_0000_0000));
        assert!(!pointer_like(usize::MAX));
    }

    #[test]
    fn a_followed_byte_keeps_its_last_values() {
        let mut f = Followed { at: 0, len: 0, seen: [0; SEEN_MOST] };
        for v in 0..(SEEN_MOST as u8 + 5) {
            f.push(v % 3);
        }
        assert_eq!(f.seen().len(), SEEN_MOST);
        assert_eq!(f.last(), (SEEN_MOST as u8 + 4) % 3);
    }
}
