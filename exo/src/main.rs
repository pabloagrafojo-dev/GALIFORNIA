//! `GALIFORNIA.exe`: one double click, the title runs with the settings the A/B
//! harness (`galifornia\scripts\run-ab.ps1`) settled, and each run leaves its log and
//! its per-frame CSV in `logs\`.
//!
//! Why it exists: every measurement of the 2026-12-01 rounds was taken through
//! that script, with some forty `VACA_*` variables; typing or copying them
//! by hand drifts from what was measured. This binary sets exactly those and
//! nothing else, so what the user plays is what was measured.
//!
//! Four ways in:
//!
//! - `GALIFORNIA.exe`: the "AI · Galifornia" menus, native, in GALIFORNIA's own window
//!   (`ui/`): new game, continue, settings (game, graphics, gamepad, keyboard
//!   and mouse, interface), and with the game running, Esc or F1 opens the
//!   pause menu over it (continue, save, camera, settings, quit). The
//!   engine's own F1 menu stays shut: the settings are changed here only.
//! - `GALIFORNIA.exe --consola`: straight into the title, no menu, with the measured settings.
//! - `GALIFORNIA.exe --fg3`: the same plus MFG Unlocker (someone else's MIT mod, fetched
//!   by `galifornia\engine\scripts\get-mfg-unlocker.ps1`) and DLSS Frame Generation
//!   asked for 3 frames per rendered one. NVIDIA's own answer on this card is
//!   2x (`num_frames_to_generate_max=1`); the mod answers for it past that.
//! - `GALIFORNIA.exe --ajustes`: a graphics menu first (upscaling mode, the on-card
//!   steps, DLSS sharpness, frame generation), then the title.
//!
//! It finds the tree from its own place (it lives in `DEEPSEEK\`): the working
//! engine is `galifornia\runtime\neon-engine.exe`, the title `game\`, and the caches
//! `cache\` and `data\`. Options are the environment it was started with, so
//! `set VACA_CARD_STEPS=0` still wins: the engine's own rule is that an
//! environment that is set is not overwritten here.

// A windowed program: no console window behind the menus (the command-line
// ways in attach one, `win::attach_console`).
#![cfg_attr(windows, windows_subsystem = "windows")]

mod ajustes;
mod equipo;
mod juego;
mod partidas;
#[cfg(windows)]
mod ui;
mod win;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What the user asked for on the command line, or in the menu.
struct Chosen {
    /// Frames shown for each one rendered: 0 off, 2 or 3.
    framegen: u32,
    /// `VACA_DLSS_MODE`'s name.
    mode: &'static str,
    /// `VACA_DLSS_SHARPEN`, 0..1.
    sharpen: f32,
    /// `VACA_CARD_STEPS=1`: the submissions' fills and copies done on the card.
    card_steps: bool,
    /// Per-run log and CSV under `logs\`.
    logging: bool,
    /// The sampling profile beside the log (`VACA_PROFILE`, 90-210 s): only when asked.
    profiling: bool,
    /// The console the title is run as (`series-x`, `series-s`).
    console: &'static str,
}

impl Default for Chosen {
    fn default() -> Self {
        Self {
            framegen: 2,
            mode: "quality",
            sharpen: 0.0,
            card_steps: true,
            logging: true,
            profiling: false,
            console: "series-x",
        }
    }
}

fn main() {
    if let Err(e) = run() {
        report(&e.to_string());
        std::process::exit(1);
    }
}

/// An error, where the user sees it: in the console of the command-line ways
/// in, in a box for the menus.
fn report(text: &str) {
    if win::has_console() {
        eprintln!("GALIFORNIA: {text}");
        eprintln!("GALIFORNIA: pulsa Enter para cerrar.");
        let mut line = String::new();
        let _ = io::stdin().read_line(&mut line);
    } else {
        win::error_box(&format!("GALIFORNIA se ha encontrado un error:\n\n{text}"));
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let root = root()?;
    let mut chosen = Chosen::default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        // A fault in the menus: said in a box.
        std::panic::set_hook(Box::new(|info| report(&format!("fallo interno de los menús: {info}"))));
        #[cfg(windows)]
        return ui::run(&root);
        #[cfg(not(windows))]
        return Err("los menús de GALIFORNIA son de Windows; aquí, `--consola`".into());
    }
    win::attach_console();
    for arg in &args {
        match arg.trim() {
            "--consola" | "--directo" | "-c" => {}
            "--fg3" | "-3" => chosen.framegen = 3,
            "--fg2" | "-2" => chosen.framegen = 2,
            "--fg0" => chosen.framegen = 0,
            "--ajustes" | "--settings" | "-a" => menu(&mut chosen)?,
            "--ayuda" | "--help" | "-h" => {
                help();
                return Ok(());
            }
            other => {
                help();
                return Err(format!("no conozco la opción {other}").into());
            }
        }
    }
    play(&root, &chosen)
}

fn help() {
    println!("GALIFORNIA.exe               los menús de AI · Galifornia (Esc en la partida: pausa)");
    println!("GALIFORNIA.exe --consola     el juego directo, con los ajustes medidos (CARD_STEPS=1, DLSS quality, FG 2x)");
    println!("GALIFORNIA.exe --fg3         lo mismo con MFG Unlocker y DLSS Frame Generation 3x");
    println!("GALIFORNIA.exe --ajustes     menú de opciones gráficas y después el juego");
    println!("GALIFORNIA.exe --fg0         sin Frame Generation");
    println!("(lo que esté en el entorno manda, salvo las variables de seguridad que el lanzador limpia)");
}

fn menu(chosen: &mut Chosen) -> Result<(), Box<dyn std::error::Error>> {
    let modes = ["quality", "balanced", "performance", "ultraperformance", "dlaa"];
    let sharp = [0.0f32, 0.3, 0.4, 0.5];
    loop {
        println!("\n=== GALIFORNIA · opciones gráficas ===");
        println!("1) Escala de DLSS ....... {}  ({})", chosen.mode, render_size(chosen.mode));
        println!("2) Pasos en la tarjeta .. {}", if chosen.card_steps { "sí (más fps)" } else { "no (como antes)" });
        println!("3) Nitidez de DLSS ...... {:.1}", chosen.sharpen);
        println!("4) Frame Generation ..... {}", match chosen.framegen { 0 => "off", 2 => "2x", _ => "3x (MFG Unlocker)" });
        println!("5) Log y CSV por corrida  {}", if chosen.logging { "sí" } else { "no" });
        println!("Enter) jugar      q) salir");
        print!("> ");
        io::stdout().flush()?;
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 {
            return Ok(());
        }
        match line.trim() {
            "" => return Ok(()),
            "q" | "Q" => std::process::exit(0),
            "1" => chosen.mode = next(&modes, chosen.mode),
            "2" => chosen.card_steps = !chosen.card_steps,
            "3" => chosen.sharpen = next_f32(&sharp, chosen.sharpen),
            "4" => chosen.framegen = match chosen.framegen { 0 => 2, 2 => 3, _ => 0 },
            "5" => chosen.logging = !chosen.logging,
            other => println!("no entiendo {other}"),
        }
    }
}

fn next(list: &[&'static str], now: &str) -> &'static str {
    let at = list.iter().position(|m| *m == now).unwrap_or(0);
    list[(at + 1) % list.len()]
}

fn next_f32(list: &[f32], now: f32) -> f32 {
    let at = list.iter().position(|v| (*v - now).abs() < 0.01).unwrap_or(0);
    list[(at + 1) % list.len()]
}

/// The render size DLSS makes of the 2560x1440 output at that mode (DLSS's ratios).
fn render_size(mode: &str) -> &'static str {
    match mode {
        "quality" => "1706x960",
        "balanced" => "1484x835",
        "performance" => "1280x720",
        "ultraperformance" => "853x480",
        _ => "2560x1440 (nativa)",
    }
}

/// Writes the engine's own settings file — `%LOCALAPPDATA%\vaca\vaca-settings.txt`,
/// the one the F1 menu saves and `vaca play` applies over its own — so that
/// there is **one** place the defaults come from: this one. The F1 menu still
/// changes things in a session and saves them there; the next start of `GALIFORNIA.exe`
/// puts back what was measured (a line's empty value means "unset", the file's
/// own convention).
///
/// Why it exists: the file the F1 menu had left behind turned the relay off
/// (`VACA_RELAY=0`), turned hardware ray tracing on (`VACA_HW_RT=1`,
/// `VACA_BVH_BUILDER=1`), forced MFG on an RTX 40 and moved the picture to
/// `1080to1440` with `balanced`: launched from `play`, that is a different game
/// from the one measured, and the upscaler changed with it (2026-12-01).
fn write_settings(chosen: &Chosen) -> Result<(), Box<dyn std::error::Error>> {
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        return Ok(());
    };
    let dir = local.join("vaca");
    std::fs::create_dir_all(&dir)?;
    let framegen = match chosen.framegen {
        0 => "0",
        2 => "2",
        _ => "3",
    };
    // What is measured (the harness's base) plus, unset on purpose, everything
    // that overrode it: an empty value unsets the line.
    let lines: Vec<(&str, String)> = vec![
        ("VACA_MENU_CONSOLE", chosen.console.into()),
        ("VACA_MENU_RES", "1440".into()),
        ("VACA_MENU_DLSS", chosen.mode.into()),
        ("VACA_MENU_FRAMEGEN", framegen.into()),
        ("VACA_MENU_FG_TYPE", "dlss".into()),
        ("VACA_MENU_FPS", "60".into()),
        ("VACA_DLSS_PRESET", "auto".into()),
        ("VACA_DLSS_SHARPEN", format!("{:.2}", chosen.sharpen)),
        ("VACA_RELAY", "2".into()),
        ("VACA_RELAY_COPY", "1".into()),
        ("VACA_JOIN_PARTS", "8".into()),
        ("VACA_CARD_STEPS", u8::from(chosen.card_steps).to_string()),
        ("VACA_TEXTURE_ROOM_PERCENT", "90".into()),
        ("VACA_FACE_HEADROOM_MB", "512".into()),
        // `0`, not empty: the engine treats an unset `VACA_AMBIENT_CHROMA_SCRUB`
        // as ON. The reflection stand-in is off (empty means no specular).
        ("VACA_AMBIENT_CHROMA_SCRUB", "0".into()),
        ("VACA_AMBIENT_SPECULAR", String::new()),
        ("VACA_DYNAMIC_SLOTS", crate::ajustes::DYNAMIC_SLOTS_SEGUROS.into()),
        // 2026-12-08: `checked` again. With 1 a slot given to another texture of the
        // same size went on showing the old one: the road in black-speckled rectangles
        // until it was repainted. The grey flashes `checked` had (ronda 10c) were moved
        // textures taken for other ones; the engine now knows them by what the slot's
        // copy was uploaded from.
        ("VACA_KEEP_SHOWN", "checked".into()),
        ("VACA_HW_RT", String::new()),
        ("VACA_BVH_BUILDER", String::new()),
        ("VACA_FORCE_MFG_RTX40", String::new()),
        ("VACA_MFG_UNLOCKER", if chosen.framegen > 2 { "1".into() } else { String::new() }),
        ("VACA_WATER_LIGHT", String::new()),
        ("VACA_TEXTURE_NO_WAIT", String::new()),
        ("VACA_PIPELINE_WORKERS", "10".into()),
        ("VACA_PIPELINE_COMPUTE_WAIT_MS", "1500".into()),
        ("VACA_SCREEN_WAIT_MS", "2500".into()),
        ("VACA_DSTORAGE_WORKERS", "12".into()),
        ("VACA_CARD_BUFFERS_MIN_KB", "1024".into()),
        ("VACA_MOVIE_GATE", "1".into()),
        ("VACA_PANEL", "0".into()),
        ("VACA_PROBE_NEUTRAL", "0".into()),
        ("VACA_FPS_LINE", "0".into()),
        ("VACA_ADVISOR", "1".into()),
    ];
    // No `VACA_ADAPTER` and no `VACA_KEEP_RAM_GB`: the first pinned an RTX
    // 4090 on every machine, and the second a 28 GB figure. The engine picks
    // the adapter and the memory policy for the machine it is on.
    let mut text = String::from(
        "# Escrito por GALIFORNIA.exe (2026-12-01). Es el UNICO sitio de los ajustes por defecto:\n\
         # el motor aplica este fichero sobre los ajustes de 'play' en cada arranque, y el\n\
         # menu F1 lo reescribe si cambias algo alli; el siguiente GALIFORNIA.exe lo deja como\n\
         # aqui. Un valor vacio desactiva ese ajuste (lo deja sin definir).\n",
    );
    for (name, value) in lines {
        text.push_str(&format!("{name}={value}\n"));
    }
    std::fs::write(dir.join("vaca-settings.txt"), text)?;
    Ok(())
}

fn play(root: &Path, chosen: &Chosen) -> Result<(), Box<dyn std::error::Error>> {
    let (mut command, log) = prepare(root, chosen, &[])?;
    limpiar_heredados(&mut command, &[]);
    let status = command.status()?;
    println!("GALIFORNIA: el motor terminó con {status}.");
    if !status.success() {
        return Err(format!("el motor terminó con {status}; mira {}", log.display()).into());
    }
    Ok(())
}

/// The engine's command with the measured settings and `extra` over them (the
/// menus' choices; a variable already set in the environment still wins), its
/// output going to a log of its own, which is returned with it.
fn prepare(
    root: &Path,
    chosen: &Chosen,
    extra: &[(&'static str, String)],
) -> Result<(Command, PathBuf), Box<dyn std::error::Error>> {
    let runtime = root.join("runtime");
    let engine = runtime.join("neon-engine.exe");
    let game = game_dir(root).join("game_scarlett_master.exe");
    let logs = root.join("logs");
    for (what, path) in [("el motor", &engine), ("el juego", &game)] {
        if !path.exists() {
            let hint = if what == "el juego" {
                format!(
                    "\nSi el juego está en otra carpeta, escribe `juego=<carpeta>` en {}",
                    root.join("galifornia-rutas.txt").display()
                )
            } else {
                String::new()
            };
            return Err(format!("no encuentro {what}: {}{hint}", path.display()).into());
        }
    }
    std::fs::create_dir_all(&logs)?;
    let stamp = stamp();
    let log = logs.join(format!("galifornia-{stamp}.log"));
    let csv = logs.join(format!("bench-galifornia-{stamp}.csv"));
    write_settings(chosen)?;

    // The base the harness measures (run-ab.ps1, the launcher's own settings),
    // set only where the environment does not say otherwise.
    let mut settings: Vec<(&str, String)> = vec![
        ("VACA_GAME_DIR", path(&game_dir(root))),
        ("VACA_CACHE_DIR", path(&root.join("cache"))),
        ("VACA_DATA_DIR", path(&root.join("data"))),
        ("VACA_STREAMLINE_DIR", path(&runtime.join("nvidia-sdk").join("Streamline").join("bin").join("x64"))),
        ("VACA_FIDELITYFX_DIR", path(&runtime.join("fidelityfx"))),
        ("VACA_LOG", "info".into()),
        ("VACA_DLSS", "1".into()),
        ("VACA_DLSS_MODE", chosen.mode.into()),
        ("VACA_DLSS_PRESET", "auto".into()),
        ("VACA_DLSS_SHARPEN", format!("{:.2}", chosen.sharpen)),
        ("VACA_FRAMEGEN", u8::from(chosen.framegen != 0).to_string()),
        ("VACA_FRAMEGEN_X", chosen.framegen.max(2).to_string()),
        ("VACA_FRAMEGEN_ROOM_RESERVE", "1".into()),
        // Series X only, as `play` sets it: Series S draws its own 1280x720 into 1920x1080.
        ("VACA_NATIVE_1440P", if chosen.console == "series-x" { "1".into() } else { String::new() }),
        // The tail was 8: the startup pass looked at 55,000 textures every
        // 8 frames (358 ms of "looking again" in one frame). 32 still caps
        // the stale window and takes the startup storm down four times.
        ("VACA_RECHECK_TAIL", "32".into()),
        ("VACA_DYNAMIC_SLOTS", crate::ajustes::DYNAMIC_SLOTS_SEGUROS.into()),
        ("VACA_SHOW_AFTER", "1".into()),
        ("VACA_SHOW_NEW_LATER", "1".into()),
        ("VACA_TABLED_REREAD", "1".into()),
        // `checked` (2026-12-08): see `write_settings`. Ronda 10 had 1 here because
        // `checked` showed the grey stand-in in 99.3 % of the slots the title moved.
        ("VACA_KEEP_SHOWN", "checked".into()),
        ("VACA_LEAVE_OUT", "02384a60fda6f2d0,731a39171b568298".into()),
        // Ronda 10d (2026-12-01): the measured set of `vaca play` (apps/vaca/src/play.rs
        // SETTINGS), which `run` (what GALIFORNIA starts) never applies. Left out: the four that change
        // the shaders' translation (NAN_SCRUB, BVH_MISS, EARLY_DEPTH, SAMPLED_MARKS), SYNC_FINE
        // (A/B 043807: +1.1 ms) and those this file unsets on purpose. Run 050919 against
        // 034059/050005: 9.08 -> 7.61 ms per 1,000 draws, about -5 ms a frame; copy-back
        // 10-17 MB -> 0.3 MB a frame; the user: "lo noto bien".
        ("VACA_WIDE_BACK", "1".into()),
        ("VACA_CARD_REHASH_RUNS", "1".into()),
        ("VACA_JOIN_COPIES", "1".into()),
        ("VACA_INDIRECT_WINDOW", "1".into()),
        ("VACA_INDIRECT_BATCH", "2".into()),
        ("VACA_UPLOAD_AHEAD", "1".into()),
        ("VACA_MAP_THREADS", "1".into()),
        // Ronda 22 (2026-12-01): 16, not play's 8 (on cards over 12 GB the pass gets twice
        // that: 32 ms a frame). In-run A/B 151935 (73 phases of 10 s, factorial with GUARD_HOT
        // and COPY_BESIDE): frame median -1.4 +- 1.2 ms (no cost), textures due -64 +- 57 of
        // ~250; the user saw the flashing foliage gone in the phases with it on (F12, F37).
        ("VACA_TEXSPK_PASS_MS", "16".into()),
        ("VACA_PASSES_HOT", "1".into()),
        ("VACA_WC_NO_BACK", "1".into()),
        ("VACA_WC_NO_BACK_MIN_KB", "1024".into()),
        ("VACA_SOFT_VIEWS", "copies".into()),
        ("VACA_TEXTURE_POOL", "1".into()),
        ("VACA_RIPE_BLOCKS", "0".into()),
        ("VACA_TEXTURE_CATCHUP", "1".into()),
        ("VACA_TEXTURE_STAGE_MS", "24".into()),
        ("VACA_LEVELS_ON_DEMAND", "0".into()),
        ("VACA_PRELUDE_UPLOADS", "1".into()),
        ("VACA_POOL_SMALL", "0".into()),
        ("VACA_QUEUE_HOST_TEXTURES", "0".into()),
        ("VACA_SPANS_QUICK", "1".into()),
        ("VACA_HEAP_SYNC_AT_SUBMIT", "1".into()),
        ("VACA_PIPELINE_BOOK", "1".into()),
        ("VACA_SLOT_EVICT", "1".into()),
        ("VACA_SAMPLED_EVICT", "0".into()),
        ("VACA_ALLOCATOR_TRIM", "1".into()),
        ("VACA_BUDGET_PACK", "1".into()),
        ("VACA_QUIET_WAITS", "1".into()),
        ("VACA_COMPILE_MEMORY", "0".into()),
        ("VACA_TEXTURE_SOFT_MB", "3000".into()),
        ("VACA_LAZY_COMPARE_MB", "64".into()),
        ("VACA_LAZY_NARROW", "1".into()),
        ("VACA_TABLE_SAME", "1".into()),
        // Ronda 19f: not the #3838 copy-back classes (VACA_UNIFIED_BACK with WC_PIECES=2,
        // WC_NO_BACK_PC=1, WC_NO_BACK_MIN_BYTES=1024). Upstream (trustno1-coder/Vaca-NVIDIA
        // 075750a4, 2026-11-30) took them out of play's defaults: shader writes left on the card in
        // write-combined memory pulled faces and hair to a point on every card, RT on and off
        // (#4028 #4055 #4012 #4024 #4038 #4058). Their gain was 1 fps.
        // Ronda 10g (2026-12-01): the title's small graphics heap (185 MB) lives in card memory
        // in place, no host copy (`port.rs`): the submitting thread 37.7 -> 30.0 ms a frame (run
        // 062222), +0.6-0.9 fps at 7-12 thousand draws against the run before; no picture fault seen.
        // 2-dic: on. Off frees the card (58 -> 38 ms a frame, Nsight 122842 / 131307) but leaves
        // echoes on what moves (runs 131307, 140318; gone with it on, 141138).
        ("VACA_PORT_CONSTANTS", "1".into()),
        // 2-dic (run 171943 against 170939, same build): the heap's twin in card memory
        // (`port_card.rs`), the title's writes copied up by the card's copy engine before each
        // submission: the card 50.2 -> 29.4 ms a frame, PCIe from the PC 5.85 -> 3.33 GB/s and to
        // it 1.61 -> 0.65, frame 61.4 -> 58.6 ms; the player: the best version so far, no echoes.
        ("VACA_PORT_CARD", "1".into()),
        // 2-dic (A/B 201108, 4 phases on and 4 off): the list holds what its tables' views show,
        // once a list, instead of each dynamic slot (`descriptor/host.rs` `list_holds`): slots that
        // took a reference 53,000-108,000 -> 15,000-24,000 a frame, translation 10.17 -> 9.14 us a
        // call, a new table slot 3.25 -> 2.75 us, about -7.7 ms a frame at the same draws.
        // Off again (2-dic, run 211108 against 203905/204146): the player saw the hair better without
        // it (worse with it, with rays and without). No cause found yet; the menus still have it.
        ("VACA_LIST_HOLDS", String::new()),
        // Ronda 11 (2026-12-01): the title's stores into its view heap hooked (`heap_hooks`): the
        // heap is synced by the slots they note, not by scanning its pages (400,000 slots looked
        // at a frame before). Run 072621 at 5,150 draws: all 340 sites matched, same fps as 062222
        // (21), refreshes 9.5 -> 6.2 ms, waits for the heaps' records 4.9 -> 8.9 ms; the user sees
        // the textures better.
        ("VACA_HEAP_HOOKS", "1".into()),
        // Ronda 13 (2026-12-01): a slot draws read through tables that now holds no view is
        // left to those draws (they make it null when they read it), and guarded textures
        // are hashed by turns every 32 frames instead of 8 (99 % of the 22-48 MB of texture
        // memory read a frame was that turn). A/B 075622 and 081456: within noise on the
        // frame (1-2 %), fewer slots made null at the rounds; the user saw nothing amiss.
        ("VACA_TABLED_NONE_LATER", "1".into()),
        ("VACA_TEXTURE_HASH_SPARSE", "1".into()),
        // The four of `play`'s set that change the shaders' translation (cache key): precompiled
        // with `claude\\preload.cmd`. NaN/Inf colours to 0, no purple light from unbuilt
        // structures, the console's early depth test, sampled-texture marks.
        ("VACA_NAN_SCRUB", "1".into()),
        ("VACA_BVH_MISS", "1".into()),
        ("VACA_EARLY_DEPTH", "1".into()),
        ("VACA_SAMPLED_MARKS", "1".into()),
        ("VACA_HEAP_SYNC_FIRST", "1".into()),
        ("VACA_SYNC_IN_PLACE", "1".into()),
        ("VACA_UAV_FOLD", "1".into()),
        ("VACA_WAIT_SHARE", "1".into()),
        ("VACA_CARD_ALL", "1".into()),
        ("VACA_CARD_CPU_FILE", "1".into()),
        ("VACA_AMBIENT", "0.8".into()),
        ("VACA_AMBIENT_AIR", "1".into()),
        ("VACA_AMBIENT_RT", "0.3,1.2".into()),
        // Softer, wider creases around lamps and corners: less hard shade,
        // more even in interiors. Strength, radius (metres).
        ("VACA_AMBIENT_SHADE", "0.6,1.0".into()),
        // Per-copy range memo: ranges taken whole stay known as unchanged
        // between frames until a page of the copy is written. It is the
        // small, safe first step of the global refresh cache; the cross-copy
        // one still needs its write-generation design.
        ("VACA_RANGE_MEMO", "1".into()),
        ("VACA_RAM_TRIM_MB", "6144".into()),
        // 7-dic: the process-memory line off. Its walk of the address space (500-670 ms every
        // 5 s on a thread of ours) coincided with 13 of the 22 frames over 100 ms of run 145212
        // and 10 of 12 of run 142925; only that line of the log is lost.
        ("VACA_PROCESS_MEMORY", "0".into()),
        ("VACA_FRAME_INTERVAL_US", "1000".into()),
        ("VACA_RELAY", "2".into()),
        ("VACA_RELAY_COPY", "1".into()),
        // The compares capture the pieces they already read, so the copy-back
        // merges them without fetching them again (VACA_LAND_CAPTURE_MB,
        // 128 MB of capture). It targets the 6–8 ms "copying back" for 0.8 MB.
        // The land capture wrote host copies of land textures; placed views of
        // vegetation that alias that memory were the white blocks ("HERO
        // LEAD"). Off removes the white blocks but leaves the road's own
        // textures uncaptured (black patches), so it stays on: the road comes
        // first until a per-view copy exists.
        ("VACA_LAND_CAPTURE", "1".into()),
        ("VACA_THIN", "1".into()),
        ("VACA_FAST_CORES", "2".into()),
        ("VACA_SUBMIT_PRIORITY", "2".into()),
        ("VACA_LAND_THREADS", "8".into()),
        ("VACA_WIDE_THREADS", "8".into()),
        ("VACA_CARD_STEPS", u8::from(chosen.card_steps).to_string()),
        // Share of the card's budget for textures picked by index, and headroom for
        // first uploads of faces. 90% leaves ~2 GB for WDDM/DLSS-FG (at 96%, run 163142
        // spilled 12.1 GB into shared RAM with 24 DXGI budget changes).
        ("VACA_TEXTURE_ROOM_PERCENT", "90".into()),
        ("VACA_FACE_HEADROOM_MB", "512".into()),
        // The green/chroma scrub: 0 disables it. The engine treats an unset
        // (or empty) value as ON, so an explicit 0 is what turns it off. The
        // presets force this too; the caller removes an inherited 1.
        ("VACA_AMBIENT_CHROMA_SCRUB", "0".into()),
    ];
    // More than 2x: MFG Unlocker (someone else's mod) loaded before the device
    // and Streamline, which is where it wraps NVIDIA's frame generation.
    let mut mfg_note = String::new();
    if chosen.framegen > 2 {
        match std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            Some(local) => {
                let dll = local.join("vaca").join("mfg-unlocker").join("MFGUnlocker.dll");
                if dll.exists() {
                    settings.push(("VACA_MFG_UNLOCKER", "1".into()));
                    settings.push(("VACA_MFG_UNLOCKER_DLL", dll.display().to_string()));
                    mfg_note = format!("MFG Unlocker: {}", dll.display());
                } else {
                    mfg_note = format!("MFG Unlocker no está en {}: se juega a 2x", dll.display());
                }
            }
            None => mfg_note = "sin LOCALAPPDATA: no encuentro MFG Unlocker, se juega a 2x".into(),
        }
        if mfg_note.starts_with("MFG Unlocker:") {
            // The mod writes its own settings beside the program; the engine asks 3x there.
            settings.push(("VACA_FRAMEGEN_X", "3".into()));
        } else {
            settings.push(("VACA_FRAMEGEN_X", "2".into()));
        }
    }
    settings.push(("VACA_BENCH_CSV", if chosen.logging { csv.display().to_string() } else { String::new() }));
    // Only when asked (the `perfil` setting, Avanzado; off by default since run 220457), with the
    // per-run log: where the busiest threads' time goes, sampled every 5 ms from 90 s to 210 s
    // after the start (the world is in from ~50 s), written at 210 s as `module+rva` stacks
    // beside the log (`vaca-loader` `profile.rs`; nothing is written if the game is closed
    // before). Read on the PC that built the engine, with its symbols. It stops the 28 busiest
    // threads every 5 ms: run 220457, at the same calls a frame, +1.5 to +3 ms a frame at
    // 45,000-65,000 calls and ~9 ms at 72,000 while it ran; nothing after 210 s.
    let profile = logs.join(format!("perfil-galifornia-{stamp}.txt"));
    let profiling = chosen.logging && chosen.profiling;
    // Cada 10 ms (antes 5): la mitad de suspensiones, y en 120 s siguen siendo
    // unas 85.000 muestras de los hilos de traducción (R36, vuelta 2).
    settings.push(("VACA_PROFILE", if profiling { format!("90,210,10,{}", profile.display()) } else { String::new() }));
    // R38: la ventana y la barra de tareas con el icono de GALIFORNIA, no el del juego
    // (el motor lo carga de un .ico con VACA_ICON).
    let icono = root.join("exo").join("ui").join("galifornia.ico");
    if icono.is_file() {
        settings.push(("VACA_ICON", icono.display().to_string()));
    }
    // Ronda 38: F12 en la partida guarda el fotograma en `capturas` (PNG), para ver
    // aquí lo mismo que ve el jugador (`VACA_GALIFORNIA_SHOTS`, vaca-gpu `screenshot.rs`).
    settings.push(("VACA_GALIFORNIA_SHOTS", root.join("capturas").display().to_string()));
    for (name, value) in extra {
        match settings.iter_mut().find(|(n, _)| *n == *name) {
            Some(slot) => slot.1 = value.clone(),
            None => settings.push((name, value.clone())),
        }
    }
    let mut command = Command::new(&engine);
    // What the engine runs with, for the head of its log: the one place that
    // says it (the engine's F1 menu and its file are not read with `run`).
    let mut applied = String::new();
    for (name, value) in settings {
        match std::env::var(name) {
            Err(std::env::VarError::NotPresent) => {
                // Empty: left unset (the engine's own default; the menus' "off").
                if value.is_empty() {
                    continue;
                }
                applied.push_str(&format!("GALIFORNIA ajuste: {name}={value}\n"));
                command.env(name, value);
            }
            Ok(own) => applied.push_str(&format!("GALIFORNIA ajuste: {name}={own} (del entorno; GALIFORNIA habría puesto {value:?})\n")),
            Err(_) => applied.push_str(&format!("GALIFORNIA ajuste: {name} (del entorno, no es texto)\n")),
        }
    }
    // No console window of its own: its output goes to the log below.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
        .current_dir(&runtime)
        .env("VACA_DSTORAGE_WORKERS", keep_or("VACA_DSTORAGE_WORKERS", "12"))
        .env("VACA_HELPER_PRIORITY", keep_or("VACA_HELPER_PRIORITY", "1"))
        .args(["run", &game.display().to_string(), "--console", chosen.console, "--execute"])
        .stdin(Stdio::null());
    // Test-only switches that must not reach a player's run: the independent
    // copy queue (large uploads ended in a command list that would not close,
    // 0x80070057) and the pipeline fast cores (black first video). This
    // launcher never sets them; a shell or an old BAT may still have them.
    command.env_remove("VACA_UPLOAD_QUEUE").env_remove("VACA_PIPELINE_FAST_CORES");
    // The range memo is ours: an old `VACA_RANGE_MEMO=0` in the user's
    // environment kept it off while the base said 1. Force it for this run.
    command.env("VACA_RANGE_MEMO", "1");
    // The engine's own log goes to the file: a log per run, as the harness does.
    let mut out = std::fs::File::create(&log)?;
    out.write_all(applied.as_bytes())?;
    println!("GALIFORNIA: DLSS {} ({}), pasos en la tarjeta {}, nitidez {:.1}, FG {}", chosen.mode, render_size(chosen.mode), if chosen.card_steps { "sí" } else { "no" }, chosen.sharpen, match chosen.framegen { 0 => "off".to_string(), n => format!("{n}x") });
    if !mfg_note.is_empty() {
        println!("GALIFORNIA: {mfg_note}");
    }
    println!("GALIFORNIA: motor {}, juego {}", engine.display(), game.display());
    println!("GALIFORNIA: log {}  csv {}", log.display(), csv.display());
    if chosen.framegen != 0 {
        println!("GALIFORNIA: el Frame Generation solo genera con esta ventana en primer plano.");
    }
    println!("GALIFORNIA: VRAM para texturas: hasta el 90 % del presupuesto de la tarjeta, y 512 MB de margen para las primeras subidas de caras (VACA_TEXTURE_ROOM_PERCENT / VACA_FACE_HEADROOM_MB).");
    command.stdout(Stdio::from(out.try_clone()?)).stderr(Stdio::from(out));
    Ok((command, log))
}

/// Variables a previous run, a BAT or a shell may leave behind, and that the
/// menus always decide: the copy queue (0x80070057 with large uploads), the
/// pipeline fast cores (black first video), the RT/reflection switches of an
/// old test, the repaint and the green scrub. `extra`'s last value wins; an
/// empty one is removed from the child instead of inherited.
pub(crate) fn limpiar_heredados(command: &mut Command, extra: &[(&'static str, String)]) {
    const HEREDADOS: &[&str] = &[
        "VACA_UPLOAD_QUEUE",
        "VACA_PIPELINE_FAST_CORES",
        "VACA_HW_RT",
        "VACA_RAYMISS_KEEP",
        "VACA_AMBIENT_SPECULAR",
        "VACA_AMBIENT_ONCE",
        "VACA_AMBIENT_CHROMA_SCRUB",
        "VACA_PAINTED_EVERY",
        // A/B runs from a shell or a previous test: their bits override the
        // switches (toggled! reads ab::bit first), so a stale VACA_AB can
        // turn the range memo off, change the recheck tail or worse.
        "VACA_AB",
        // The camera finder and the experimental pool redirect must not be
        // inherited from a shell: no automatic taps and no blind overwrite
        // unless the user deliberately sets it for a test.
        "VACA_GALIFORNIA_POV_BUTTON",
        "VACA_GALIFORNIA_CAM_POOL",
        // A shell that still says 262144 would starve the dynamic tables.
        // The menus set 393216; `--consola` falls back to the engine default.
        "VACA_DYNAMIC_SLOTS",
    ];
    // With no menu value (the `--consola` path) these default to off in the
    // engine, so removing an inherited value is what leaves them off. The
    // chroma scrub is the exception: the base settings own it (on, 1) and it
    // is never removed from the child here.
    const SIEMPRE_FUERA: &[&str] = &[
        "VACA_UPLOAD_QUEUE",
        "VACA_PIPELINE_FAST_CORES",
        "VACA_HW_RT",
        "VACA_RAYMISS_KEEP",
        "VACA_AMBIENT_SPECULAR",
        "VACA_AMBIENT_ONCE",
        "VACA_PAINTED_EVERY",
        "VACA_AB",
        "VACA_GALIFORNIA_POV_BUTTON",
        "VACA_GALIFORNIA_CAM_POOL",
        "VACA_DYNAMIC_SLOTS",
    ];
    for name in HEREDADOS {
        let found = extra.iter().rev().find(|(n, _)| *n == *name).map(|(_, value)| value);
        match found {
            Some(value) if !value.is_empty() => {
                command.env(*name, value.as_str());
            }
            Some(_) => {
                command.env_remove(*name);
            }
            None if SIEMPRE_FUERA.contains(name) => {
                command.env_remove(*name);
            }
            None => {}
        }
    }
}

/// The tree: the directory holding this binary (it is built into `DEEPSEEK\`)
/// or, if it was left elsewhere, one of those above it.
fn root() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let exe = std::env::current_exe()?;
    let here = exe.parent().ok_or("el ejecutable no tiene carpeta")?.to_path_buf();
    let has_engine = |dir: &Path| dir.join("runtime").join("neon-engine.exe").exists();
    if has_engine(&here) {
        return Ok(here);
    }
    for up in 1..=4 {
        let mut candidate = here.clone();
        for _ in 0..up {
            candidate = match candidate.parent() {
                Some(parent) => parent.to_path_buf(),
                None => break,
            };
        }
        if has_engine(&candidate) {
            return Ok(candidate);
        }
    }
    Err(format!("no encuentro la raíz de DEEPSEEK desde {}", here.display()).into())
}

/// The title's folder: `game\` beside GALIFORNIA.exe if it is there, else the
/// `juego=` line of `galifornia-rutas.txt` beside it (the game stays where it
/// is installed: 208 GB are not moved), else `..\DEEPSEEK\game`.
pub(crate) fn game_dir(root: &Path) -> PathBuf {
    let here = root.join("game");
    if here.join("game_scarlett_master.exe").exists() {
        return here;
    }
    if let Ok(text) = std::fs::read_to_string(root.join("galifornia-rutas.txt")) {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let v = PathBuf::from(v.trim());
                if k.trim() == "juego" && v.join("game_scarlett_master.exe").exists() {
                    return v;
                }
            }
        }
    }
    root.parent().map_or(here.clone(), |up| up.join("DEEPSEEK").join("game"))
}

fn path(p: &Path) -> String {
    p.display().to_string()
}

fn keep_or(name: &str, fallback: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| fallback.to_string())
}

/// `20261201-033000`, local time, without a dependency: the log's name.
fn stamp() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // UTC+1 in December (Europe/Madrid, as the harness's logs are named).
    let local = now as i64 + 3600;
    let (days, secs) = (local / 86_400, local % 86_400);
    let (y, m, d) = civil(days);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", secs / 3600, (secs / 60) % 60, secs % 60)
}

/// Days since 1970 as a calendar date (Howard Hinnant's `civil_from_days`).
fn civil(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::{civil, limpiar_heredados, next};
    use std::process::Command;

    #[test]
    fn dates_come_out_as_the_calendar_has_them() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(19_723), (2024, 1, 1));
        // 2026-12-01 is 20,788 days after the epoch (56 years, 14 leap days,
        // and the 334 days of 2026 up to December).
        assert_eq!(civil(20_788), (2026, 12, 1));
    }

    #[test]
    fn the_menu_wraps_its_lists() {
        let modes = ["quality", "performance"];
        assert_eq!(next(&modes, "quality"), "performance");
        assert_eq!(next(&modes, "performance"), "quality");
        assert_eq!(next(&modes, "dlaa"), "performance", "an unknown one starts the list over");
    }

    #[test]
    fn inherited_safety_switches_do_not_reach_the_engine() {
        use std::ffi::OsStr;
        let mut command = Command::new("engine");
        command
            .env("VACA_UPLOAD_QUEUE", "8")
            .env("VACA_HW_RT", "1")
            .env("VACA_RAYMISS_KEEP", "1")
            .env("VACA_AMBIENT_CHROMA_SCRUB", "1")
            .env("VACA_DYNAMIC_SLOTS", "262144");
        limpiar_heredados(&mut command, &[]);
        let envs: Vec<(&OsStr, Option<&OsStr>)> = command.get_envs().collect();
        let value = |name: &str| envs.iter().find(|(n, _)| *n == OsStr::new(name)).map(|(_, v)| *v);
        assert_eq!(value("VACA_UPLOAD_QUEUE"), Some(None));
        assert_eq!(value("VACA_HW_RT"), Some(None));
        assert_eq!(value("VACA_RAYMISS_KEEP"), Some(None));
        assert_eq!(value("VACA_DYNAMIC_SLOTS"), Some(None));
        // The base settings own the scrub (on, `1`); it is not removed here.
        assert_eq!(value("VACA_AMBIENT_CHROMA_SCRUB"), Some(Some(OsStr::new("1"))));

        let extra = [
            ("VACA_HW_RT", "1".to_string()),
            ("VACA_AMBIENT_CHROMA_SCRUB", "0".to_string()),
            ("VACA_DYNAMIC_SLOTS", "393216".to_string()),
        ];
        limpiar_heredados(&mut command, &extra);
        let envs: Vec<(&OsStr, Option<&OsStr>)> = command.get_envs().collect();
        let value = |name: &str| envs.iter().find(|(n, _)| *n == OsStr::new(name)).map(|(_, v)| *v);
        assert_eq!(value("VACA_HW_RT"), Some(Some(OsStr::new("1"))));
        assert_eq!(value("VACA_AMBIENT_CHROMA_SCRUB"), Some(Some(OsStr::new("0"))));
        assert_eq!(value("VACA_DYNAMIC_SLOTS"), Some(Some(OsStr::new("393216"))));
    }
}
