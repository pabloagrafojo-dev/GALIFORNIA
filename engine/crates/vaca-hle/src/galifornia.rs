//! What GALIFORNIA.exe changes while the title runs (`VACA_GALIFORNIA_LIVE=<file>`,
//! set by GALIFORNIA's menus): the FPS viewer and the first-person camera.
//!
//! The file is a few `key=value` lines that GALIFORNIA rewrites whenever its
//! settings change, from the main menu or from the pause menu over the game:
//!
//! - `fps=0..3`: nothing, the frame-rate line, the line and the stats panel,
//!   or those and the explainer of what limits the frame. Read by the
//!   presents (`vaca_gpu`'s `galifornia_live_poll`), not here: this file is
//!   read from the input's polling, which is no clock for the picture.
//! - `pov=0|1`: the first-person camera on foot.
//!
//! The first-person camera is the title's own. The game's look input has one
//! reader, `look_pull` (`crate::mousehook`), called by the camera that is
//! active: `camOrbitAimRigNode::Update` (third person) or
//! `camFirstPersonOrFreeCam::Update` (first person). Where the call comes from
//! says which camera the player has, and the title's own View button cycles
//! them: with `pov=1`, while the player is on foot, out of menus, and the
//! camera is not the first-person one, View is tapped (a short press, then a
//! wait for the camera to change) until it is, at most [`MOST_TAPS`] times
//! per change. Turned off, it taps back to the third person once, and then
//! leaves the camera to the player. In vehicles it does nothing: their
//! cameras are others.

use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

/// `camFirstPersonOrFreeCam::Update` and `camOrbitAimRigNode::Update`
/// (build 1.0.2.1, from the preferred base `0x140000000`, as `mousehook`).
const FIRST_PERSON_UPDATE: u64 = 0x0322_0c70;
const ORBIT_UPDATE: u64 = 0x0420_a0e0;
/// How far into those functions a call of theirs may lie.
const FUNCTION_SPAN: u64 = 0x1_0000;

/// The camera last seen reading the look input: 0 not known, 1 third person,
/// 2 first person; and the milliseconds since the first call when it was.
static SEEN: AtomicU8 = AtomicU8::new(0);
static SEEN_AT: AtomicU64 = AtomicU64::new(0);
/// Distinct callers of `look_pull` logged so far (for whoever reads the log).
static LOGGED: AtomicU32 = AtomicU32::new(0);

/// What the player asked for: 0 leave the camera to them, 1 first person,
/// 2 back to third person (then 0).
static WANTED: AtomicU8 = AtomicU8::new(0);

fn since_start() -> u64 {
    static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
    START.elapsed().as_millis() as u64
}

/// The camera seen reading the look input in the last half second: 0 none,
/// 1 third person, 2 first person (for `crate::camview`).
pub(crate) fn camera_seen() -> u8 {
    camera_seen_within(500)
}

/// The same, seen within the last `ms` milliseconds.
pub(crate) fn camera_seen_within(ms: u64) -> u8 {
    let seen = SEEN.load(Relaxed);
    if seen != 0 && since_start().saturating_sub(SEEN_AT.load(Relaxed)) <= ms { seen } else { 0 }
}

/// GALIFORNIA's camera button is `auto` (`crate::camview` presses the camera menu itself).
pub(crate) fn auto_camera() -> bool {
    auto()
}

/// What the player asked for ([`WANTED`]), for `crate::camview`.
pub(crate) fn wanted() -> u8 {
    WANTED.load(Relaxed)
}

/// `look_pull` was called from `rva` (its return address, less the image's base).
pub fn note_camera(rva: u64) {
    let seen = if rva.wrapping_sub(ORBIT_UPDATE) < FUNCTION_SPAN {
        1
    } else if rva.wrapping_sub(FIRST_PERSON_UPDATE) < FUNCTION_SPAN {
        2
    } else {
        0
    };
    if seen != 0 {
        SEEN.store(seen, Relaxed);
        SEEN_AT.store(since_start(), Relaxed);
    }
    // The first few callers, once each: says whether the classes above are
    // the ones that read the look input in this build.
    static CALLERS: Mutex<Vec<u64>> = Mutex::new(Vec::new());
    if LOGGED.load(Relaxed) < 8 {
        let mut callers = CALLERS.lock().unwrap_or_else(|e| e.into_inner());
        if !callers.contains(&rva) && callers.len() < 8 {
            callers.push(rva);
            LOGGED.fetch_add(1, Relaxed);
            let what = match seen {
                1 => "third person (camOrbitAimRigNode)",
                2 => "first person (camFirstPersonOrFreeCam)",
                _ => "another caller",
            };
            tracing::info!(rva = format_args!("{:#x}", 0x1_4000_0000u64 + rva), what, "GALIFORNIA camera: look input read from");
        }
    }
}

/// The live file, read again when it changes (at most every 300 ms).
struct Live {
    path: Option<std::path::PathBuf>,
    checked: Option<Instant>,
    modified: Option<SystemTime>,
}

static LIVE: Mutex<Live> = Mutex::new(Live { path: None, checked: None, modified: None });

fn read_live() {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    if live.checked.is_some_and(|at| at.elapsed() < Duration::from_millis(300)) {
        return;
    }
    if live.checked.is_none() {
        live.path = std::env::var_os("VACA_GALIFORNIA_LIVE").map(std::path::PathBuf::from);
    }
    live.checked = Some(Instant::now());
    let Some(path) = live.path.clone() else {
        return;
    };
    let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
        return;
    };
    if live.modified == Some(modified) {
        return;
    }
    live.modified = Some(modified);
    drop(live);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    for line in text.lines() {
        match line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
            // `fps=`: read by the presents (`vaca_gpu`'s `galifornia_live_poll`).
            Some(("pov", v)) => {
                let on = v == "1";
                let wanted = WANTED.load(Relaxed);
                let next = match (on, wanted) {
                    (true, _) => 1,
                    (false, 1) => 2,
                    (false, other) => other,
                };
                if next != wanted {
                    WANTED.store(next, Relaxed);
                    *TAPS.lock().unwrap_or_else(|e| e.into_inner()) = Taps::default();
                    tracing::info!(first_person = on, "GALIFORNIA camera: asked for");
                    crate::camview::asked(on);
                }
            }
            _ => {}
        }
    }
}

/// Taps at most this many times for one change: the title's cycle has four
/// cameras on foot, so this goes round it once and a half and then gives up.
/// No automatic taps. The camera path is the pool redirect and the memory
/// trial (`VACA_GALIFORNIA_CAM_TRY`), never GALIFORNIA pressing View: in this
/// title View opens the map and the player saw it as a freeze.
const MOST_TAPS: u32 = 0;

/// [`MOST_TAPS`], or with `auto` a round for every button.
fn most_taps() -> u32 {
    if auto() { u32::MAX } else { MOST_TAPS }
}

/// How the taps for one change ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TapsEnd {
    /// None are allowed ([`MOST_TAPS`] is 0): nothing was tapped, so nothing
    /// failed. Runs 1429 and 1452 (07-dic) logged "gave up, View taps did not
    /// bring the first-person camera taps=0" three milliseconds after the
    /// third-person camera first read the look input, and it read as the
    /// camera's failure when it was only this.
    Off,
    /// Taps were made and did not bring the camera asked for.
    Spent,
}

/// Whether the taps are over after `made` of at most `most`, and how.
fn taps_end(made: u32, most: u32) -> Option<TapsEnd> {
    match most {
        0 => Some(TapsEnd::Off),
        most if made >= most => Some(TapsEnd::Spent),
        _ => None,
    }
}

#[derive(Default)]
struct Taps {
    /// View held until then.
    held_until: Option<Instant>,
    /// No look before then (the camera is changing).
    settle_until: Option<Instant>,
    count: u32,
    /// What the switch waits for, as last logged.
    waiting: Option<&'static str>,
    /// The taps ran out (logged once).
    gave_up: bool,
}

static TAPS: Mutex<Taps> = Mutex::new(Taps { held_until: None, settle_until: None, count: 0, waiting: None, gave_up: false });

/// The pad button the switch taps (`VACA_GALIFORNIA_POV_BUTTON`: view, rs, ls,
/// up, down, left, right, y, x, rb, lb, or auto; view if not set). In this
/// title View opens the map (run 113000): the camera's button is GALIFORNIA's
/// setting. With `auto` the button tapped now ([`AUTO_BUTTONS`]).
pub fn pov_button() -> &'static str {
    let set = pov_button_set();
    if set == "auto" {
        return AUTO_BUTTONS[(PROBE.load(Relaxed) as usize).min(AUTO_BUTTONS.len() - 1)];
    }
    set
}

fn pov_button_set() -> &'static str {
    static SET: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SET.get_or_init(|| std::env::var("VACA_GALIFORNIA_POV_BUTTON").unwrap_or_default().trim().to_ascii_lowercase()).as_str()
}

/// GALIFORNIA Ronda 29, `auto`: the buttons tried in turn, each for a whole round of
/// the title's cameras on foot ([`AUTO_TAPS_EACH`]), until the first-person
/// camera (`camFirstPersonOrFreeCam`) reads the look input. View is left out:
/// in this title it opens the map. The stick clicks first (in this series a
/// tap only looks back or crouches), then the D-pad. Ronda 30: D-pad down
/// held opens the title's camera menu ("Cámara 1/2/3" with X), which
/// `crate::camview` drives itself; this probe only runs if that gave up.
const AUTO_BUTTONS: [&str; 5] = ["rs", "ls", "left", "right", "up"];
const AUTO_TAPS_EACH: u32 = 4;
/// The place in [`AUTO_BUTTONS`] of the button tried now.
static PROBE: AtomicU32 = AtomicU32::new(0);

fn auto() -> bool {
    pov_button_set() == "auto"
}

/// With `auto`, the next button (after a round of taps without the camera, or
/// a tap that opened something else): whether there is one.
fn next_probe(taps: &mut Taps, why: &str) -> bool {
    let was = pov_button();
    let next = PROBE.load(Relaxed) + 1;
    if next as usize >= AUTO_BUTTONS.len() {
        tracing::warn!(tried = ?AUTO_BUTTONS, "GALIFORNIA camera (auto): no button tried brought the first-person camera");
        return false;
    }
    PROBE.store(next, Relaxed);
    taps.count = 0;
    taps.gave_up = false;
    tracing::info!(was, why, next = AUTO_BUTTONS[next as usize], "GALIFORNIA camera (auto): next button");
    true
}

/// Called at every read of the input: whether View is to be held now.
pub fn view_held() -> bool {
    read_live();
    let wanted = WANTED.load(Relaxed);
    // Ronda 30: with the place of the distance on foot known, the camera is
    // steered there and nothing is tapped.
    if let Some(done) = crate::camview::steer(wanted) {
        if wanted == 2 && done {
            WANTED.store(0, Relaxed);
        }
        return false;
    }
    if wanted == 0 {
        return false;
    }
    // With the button on `auto`, the place of the distance is looked for by
    // `crate::camview`, which presses the camera menu itself.
    if auto() && crate::camview::finding() {
        return false;
    }
    let now = Instant::now();
    let mut taps = TAPS.lock().unwrap_or_else(|e| e.into_inner());
    if taps.held_until.is_some_and(|until| now < until) {
        return true;
    }
    if taps.settle_until.is_some_and(|until| now < until) {
        return false;
    }
    // A copy of the title's data after a press, or values being tried
    // (`crate::camview`): no tap meanwhile.
    if crate::camview::busy() {
        return false;
    }
    // Only a camera seen lately counts: the look input is read every frame
    // while the player controls the camera.
    let seen = SEEN.load(Relaxed);
    if seen == 0 || since_start().saturating_sub(SEEN_AT.load(Relaxed)) > 500 {
        // A tap that took the camera away (a map, a menu) is not tapped again:
        // the button is not the camera's.
        if taps.count > 0 && taps.count < most_taps() {
            tracing::warn!(button = pov_button(), taps = taps.count, "GALIFORNIA camera: a tap opened something else (the map?): no more taps for this change");
            // With `auto`, the next button once the player is back.
            if !(auto() && next_probe(&mut taps, "a tap opened something else")) {
                taps.count = most_taps();
                taps.gave_up = true;
            }
        }
        let why = "no camera has read the look input lately";
        if taps.waiting != Some(why) {
            taps.waiting = Some(why);
            tracing::info!(why, seen, "GALIFORNIA camera: waiting");
        }
        return false;
    }
    let goal = if wanted == 1 { 2 } else { 1 };
    if seen == goal {
        if taps.count > 0 {
            tracing::info!(taps = taps.count, first_person = goal == 2, button = pov_button(), "GALIFORNIA camera: switched");
            if auto() && goal == 2 {
                tracing::warn!(
                    button = pov_button(),
                    taps = taps.count,
                    "GALIFORNIA camera (auto): FOUND the first-person button of this title (GALIFORNIA: Ajustes, Juego, the camera's button)"
                );
            }
        }
        taps.count = 0;
        if wanted == 2 {
            WANTED.store(0, Relaxed);
        }
        return false;
    }
    if auto() && wanted == 1 && taps.count >= AUTO_TAPS_EACH && taps.count < most_taps() {
        if !next_probe(&mut taps, "a round of taps without the first-person camera") {
            taps.count = most_taps();
        }
    }
    if let Some(end) = taps_end(taps.count, most_taps()) {
        if !taps.gave_up {
            taps.gave_up = true;
            match end {
                TapsEnd::Off => tracing::info!(
                    seen,
                    wanted,
                    pool = crate::camview::pool_watched(),
                    "GALIFORNIA camera: no button is tapped for this change (this title has none for the camera: View opens the map); with the pool watched, the lines \"GALIFORNIA camera: verdict\" say what keeps the chosen camera as it is"
                ),
                TapsEnd::Spent => tracing::warn!(taps = taps.count, seen, "GALIFORNIA camera: gave up, View taps did not bring the first-person camera"),
            }
        }
        return false;
    }
    // A camera that reads the look input is one the player drives: the
    // title's pause and menu flags are not asked (in run 104525 the switch
    // waited there for minutes); the F1 overlay, the map and vehicles are.
    let why = if vaca_gpu::SETTINGS_MENU_OPEN.load(Relaxed) {
        Some("the F1 menu is open")
    } else if crate::mousehook::is_map_active() {
        Some("the map is open")
    } else if crate::mousehook::vehicle_seat() != crate::mousehook::VehicleSeat::None {
        Some("in a vehicle")
    } else {
        None
    };
    if let Some(why) = why {
        if taps.waiting != Some(why) {
            taps.waiting = Some(why);
            tracing::info!(why, "GALIFORNIA camera: waiting");
        }
        return false;
    }
    taps.waiting = None;
    taps.count += 1;
    tracing::info!(tap = taps.count, seen, wanted, button = pov_button(), "GALIFORNIA camera: tapped");
    taps.held_until = Some(now + Duration::from_millis(150));
    taps.settle_until = Some(now + Duration::from_millis(900));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_taps_allowed_is_not_a_tap_that_failed() {
        // This title: no button is tapped, so nothing "gave up".
        assert_eq!(taps_end(0, 0), Some(TapsEnd::Off));
        // With taps allowed: over only once they are all made.
        assert_eq!(taps_end(0, 6), None);
        assert_eq!(taps_end(5, 6), None);
        assert_eq!(taps_end(6, 6), Some(TapsEnd::Spent));
        // `auto` (a round for every button) never runs out by count.
        assert_eq!(taps_end(40, u32::MAX), None);
    }
}
