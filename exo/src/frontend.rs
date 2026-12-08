//! GALIFORNIA's front end: the "AI · Galifornia" menus (`ui/index.html`, the
//! user's design) in a window of their own, and the program behind their
//! buttons. Standard library only.
//!
//! - The page is served on this machine alone (127.0.0.1, on a port the
//!   system picks) and every call of its buttons carries a token that only
//!   the window GALIFORNIA opens knows: no other page can press them.
//! - It is shown by Edge in app mode with a profile of its own
//!   (`%LOCALAPPDATA%\GALIFORNIA\edge`): a window without browser bars that this
//!   program opens and closes. Without Edge, the default browser shows it.
//! - The settings live in `galifornia-ajustes.txt` beside `GALIFORNIA.exe` and become
//!   the engine's variables when the game starts (a variable already set in
//!   the environment still wins, as everywhere in GALIFORNIA).
//! - "Guardar" copies the title's saves (`data\<title>\saves`) to
//!   `data\galifornia-partidas\<date>-<why>\saves`. Loading a copy, or starting a
//!   new game, first moves the saves in use there too: nothing is deleted.
//! - While the game runs, Esc with its window in front opens the pause menu.
//!   The engine leaves Esc out of the title's keys then
//!   (`VACA_GALIFORNIA_PAUSE=1`), P is the title's own pause, and the pads drive
//!   the menu while its window is in front.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::{win, Chosen};

/// The page and its icon (the AI mark), built into the program.
const PAGE: &str = include_str!("../ui/index.html");
const ICON: &[u8] = include_bytes!("../ui/galifornia.ico");

/// The settings the menus change, and their defaults: the engine's own where
/// it has one, so that a setting nobody touched changes nothing.
pub(crate) const DEFAULTS: &[(&str, &str)] = &[
    ("dlss", "quality"),
    ("nitidez", "0"),
    ("fg", "2"),
    ("pasos", "1"),
    ("fps_vista", "1"),
    ("pov", "0"),
    ("pantalla_completa", "0"),
    ("controles", "auto"),
    ("zona_muerta", "0"),
    ("vibracion", "1"),
    ("intercambiar_ab", "0"),
    ("playstation", "auto"),
    ("genericos", "1"),
    ("un_mando", "1"),
    ("raton_teclado", "0"),
    ("sens_raton", "0.06"),
    ("invertir_y", "0"),
    ("capturar_raton", "0"),
    ("autocentrado", "0"),
    ("registro", "1"),
    ("ui_escala", "100"),
    ("ui_movimiento", "0"),
    ("ui_contraste", "0"),
];

/// The values a choice may take; anything else keeps the default.
fn allowed(key: &str, value: &str) -> bool {
    let number = |lo: f32, hi: f32| value.parse::<f32>().is_ok_and(|v| v.is_finite() && (lo..=hi).contains(&v));
    match key {
        "dlss" => ["quality", "balanced", "performance", "ultraperformance", "dlaa"].contains(&value),
        "nitidez" => number(0.0, 1.0),
        "fg" => ["0", "2", "3"].contains(&value),
        "controles" => ["auto", "gamepad", "dualsense", "keyboard"].contains(&value),
        "zona_muerta" => number(0.0, 0.35),
        "playstation" => ["auto", "1", "0"].contains(&value),
        "sens_raton" => number(0.01, 0.5),
        "ui_escala" => number(80.0, 120.0),
        "fps_vista" => ["0", "1", "2", "3"].contains(&value),
        "pasos" | "pov" | "pantalla_completa" | "vibracion" | "intercambiar_ab" | "genericos" | "un_mando"
        | "raton_teclado" | "invertir_y" | "capturar_raton" | "autocentrado" | "registro" | "ui_movimiento"
        | "ui_contraste" => ["0", "1"].contains(&value),
        _ => false,
    }
}

/// The menus' settings.
#[derive(Clone)]
pub(crate) struct Ajustes(BTreeMap<String, String>);

impl Ajustes {
    fn defaults() -> Self {
        Self(DEFAULTS.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())
    }

    /// The file's, over the defaults; a line that is not a known setting with
    /// an allowed value is left out.
    fn load(file: &Path) -> Self {
        let mut ajustes = Self::defaults();
        if let Ok(text) = std::fs::read_to_string(file) {
            for line in text.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    ajustes.set(k.trim(), v.trim());
                }
            }
        }
        ajustes
    }

    fn set(&mut self, key: &str, value: &str) -> bool {
        if self.0.contains_key(key) && allowed(key, value) {
            self.0.insert(key.to_string(), value.to_string());
            return true;
        }
        false
    }

    fn get(&self, key: &str) -> &str {
        self.0.get(key).map_or("", String::as_str)
    }

    fn on(&self, key: &str) -> bool {
        self.get(key) == "1"
    }

    fn save(&self, file: &Path) -> std::io::Result<()> {
        let mut text = String::from(
            "# Ajustes de los menús de GALIFORNIA (AI · Galifornia). Los escribe GALIFORNIA.exe;\n\
             # una variable VACA_* que ya esté en el entorno sigue mandando sobre ellos.\n",
        );
        for (k, v) in &self.0 {
            text.push_str(&format!("{k}={v}\n"));
        }
        std::fs::write(file, text)
    }

    /// What GALIFORNIA's own options become (`Chosen`).
    pub(crate) fn chosen(&self) -> Chosen {
        let mode = match self.get("dlss") {
            "balanced" => "balanced",
            "performance" => "performance",
            "ultraperformance" => "ultraperformance",
            "dlaa" => "dlaa",
            _ => "quality",
        };
        Chosen {
            framegen: self.get("fg").parse().unwrap_or(2),
            mode,
            sharpen: self.get("nitidez").parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
            card_steps: self.on("pasos"),
            logging: self.on("registro"),
        }
    }

    /// The FPS viewer: 0 nothing, 1 the frame-rate line, 2 the line and the
    /// stats panel, 3 those and the explainer of what limits the frame.
    fn fps_view(&self) -> u8 {
        self.get("fps_vista").parse().unwrap_or(1)
    }

    /// What the engine reads while the title runs (`VACA_GALIFORNIA_LIVE`): the
    /// FPS viewer and the first-person camera change at once.
    fn live(&self) -> String {
        format!("# GALIFORNIA: lo que el motor cambia en marcha.\nfps={}\npov={}\n", self.fps_view(), self.get("pov"))
    }

    /// The settings file, and the live one beside it.
    fn save_all(&self, ctx: &Ctx) -> std::io::Result<()> {
        self.save(&ctx.ajustes)?;
        std::fs::write(&ctx.live, self.live())
    }

    /// The engine's variables for the rest, over GALIFORNIA's measured ones. A
    /// setting left as the engine has it sets nothing.
    pub(crate) fn engine(&self, live: &Path) -> Vec<(&'static str, String)> {
        let view = self.fps_view();
        let flag = |on: bool| if on { "1" } else { "0" }.to_string();
        let mut env: Vec<(&'static str, String)> = vec![
            ("VACA_GALIFORNIA_PAUSE", "1".into()),
            ("VACA_GALIFORNIA_LIVE", live.display().to_string()),
            ("VACA_FPS_LINE", flag(view >= 1)),
            ("VACA_PANEL", flag(view >= 2)),
            ("VACA_ADVISOR", flag(view >= 3)),
        ];
        let mut put = |name: &'static str, value: &str| env.push((name, value.to_string()));
        if self.on("pantalla_completa") {
            put("VACA_FULLSCREEN", "1");
        }
        if self.get("controles") != "auto" {
            put("VACA_CONTROLS", self.get("controles"));
        }
        if self.get("zona_muerta").parse::<f32>().unwrap_or(0.0) > 0.0 {
            put("VACA_STICK_DEADZONE", self.get("zona_muerta"));
        }
        if !self.on("vibracion") {
            put("VACA_RUMBLE", "0");
        }
        if self.on("intercambiar_ab") {
            put("VACA_BUTTON_MAP", "A=B,B=A");
        }
        if self.get("playstation") != "auto" {
            put("VACA_DUALSENSE", self.get("playstation"));
        }
        if !self.on("genericos") {
            put("VACA_GENERIC_PADS", "0");
        }
        if !self.on("un_mando") {
            put("VACA_ONE_PAD", "0");
        }
        if self.on("raton_teclado") {
            put("VACA_MNK", "1");
        }
        if self.get("sens_raton") != "0.06" {
            put("VACA_MOUSE_SENS", self.get("sens_raton"));
        }
        if self.on("invertir_y") {
            put("VACA_MOUSE_INVERT_Y", "1");
        }
        if self.on("capturar_raton") {
            put("VACA_MOUSE_CAPTURE", "1");
        }
        if self.on("autocentrado") {
            put("VACA_VEHICLE_AUTO_CENTER", "1");
        }
        env
    }

    fn json(&self) -> String {
        let fields: Vec<String> = self.0.iter().map(|(k, v)| format!("{}:{}", quoted(k), quoted(v))).collect();
        format!("{{{}}}", fields.join(","))
    }
}

/// The title's saves and GALIFORNIA's copies of them.
mod partidas {
    use std::path::{Path, PathBuf};
    use std::time::SystemTime;

    /// `data\<title>\saves`: the folder of the first title that has one.
    pub fn saves(root: &Path) -> Option<PathBuf> {
        let data = root.join("data");
        let mut titles: Vec<PathBuf> = std::fs::read_dir(&data).ok()?.flatten().map(|e| e.path()).collect();
        titles.sort();
        titles.into_iter().map(|t| t.join("saves")).find(|s| s.is_dir())
    }

    /// Where the saves go when there is no title folder yet: the one the
    /// engine makes for this title.
    pub fn saves_or_new(root: &Path) -> PathBuf {
        saves(root).unwrap_or_else(|| root.join("data").join("7952987A").join("saves"))
    }

    pub fn copies(root: &Path) -> PathBuf {
        root.join("data").join("galifornia-partidas")
    }

    /// The newest change of a file under `dir`.
    pub fn newest(dir: &Path) -> Option<SystemTime> {
        let mut newest: Option<SystemTime> = None;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(at) = stack.pop() {
            for entry in std::fs::read_dir(&at).ok()?.flatten() {
                let Ok(meta) = entry.metadata() else { continue };
                if meta.is_dir() {
                    stack.push(entry.path());
                } else if let Ok(modified) = meta.modified() {
                    newest = Some(newest.map_or(modified, |n| n.max(modified)));
                }
            }
        }
        newest
    }

    /// Copies `from` into `to` (made), every file and folder for which `keep`
    /// answers yes by its name.
    pub fn copy(from: &Path, to: &Path, keep: &dyn Fn(&str) -> bool) -> std::io::Result<u64> {
        std::fs::create_dir_all(to)?;
        let mut files = 0;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            let name = entry.file_name();
            if !keep(&name.to_string_lossy()) {
                continue;
            }
            let target = to.join(&name);
            if entry.file_type()?.is_dir() {
                files += copy(&entry.path(), &target, keep)?;
            } else {
                std::fs::copy(entry.path(), &target)?;
                files += 1;
            }
        }
        Ok(files)
    }

    /// A name made of what a copy's folder may be called: letters, digits and dashes.
    pub fn valid_id(id: &str) -> bool {
        !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    }
}

/// What the program is doing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Modo {
    /// The main menu.
    Menu,
    /// The game is starting; the window shows the loading screen until the
    /// game shows one of its own.
    Cargando,
    /// The game is in front.
    Juego,
    /// The pause menu is over the game.
    Pausa,
    /// The game was asked to close.
    Cerrando,
}

impl Modo {
    fn name(self) -> &'static str {
        match self {
            Modo::Menu => "menu",
            Modo::Cargando => "cargando",
            Modo::Juego => "juego",
            Modo::Pausa => "pausa",
            Modo::Cerrando => "cerrando",
        }
    }
}

struct Estado {
    modo: Modo,
    juego: Option<Child>,
    edge: Option<Child>,
    edge_desde: Instant,
    /// Close the window at this moment (after the answer has gone out).
    cerrar_edge: Option<Instant>,
    /// Open the window at this route of the page.
    abrir: Option<&'static str>,
    /// Bring the game to the front once the window is closed.
    traer_juego: bool,
    desde: Instant,
    /// No pause before this moment (the Esc that closed the menu is still down).
    pausa_desde: Instant,
    /// After the game: the main menu, or out.
    salir_tras_juego: bool,
    salir: bool,
    aviso: Option<String>,
    log: Option<PathBuf>,
}

struct Ctx {
    root: PathBuf,
    ajustes: PathBuf,
    live: PathBuf,
    token: String,
    port: u16,
}

fn lock(estado: &Mutex<Estado>) -> MutexGuard<'_, Estado> {
    estado.lock().unwrap_or_else(|e| e.into_inner())
}

/// The menus, until the user leaves them.
pub(crate) fn run(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let ctx = Arc::new(Ctx {
        root: root.to_path_buf(),
        ajustes: root.join("galifornia-ajustes.txt"),
        live: root.join("galifornia-vivo.txt"),
        token: token(),
        port: listener.local_addr()?.port(),
    });
    let now = Instant::now();
    let estado = Arc::new(Mutex::new(Estado {
        modo: Modo::Menu,
        juego: None,
        edge: None,
        edge_desde: now,
        cerrar_edge: None,
        abrir: Some(""),
        traer_juego: false,
        desde: now,
        pausa_desde: now,
        salir_tras_juego: false,
        salir: false,
        aviso: None,
        log: None,
    }));
    {
        let (ctx, estado) = (ctx.clone(), estado.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (ctx, estado) = (ctx.clone(), estado.clone());
                std::thread::spawn(move || {
                    let _ = serve(stream, &ctx, &estado);
                });
            }
        });
    }
    println!("GALIFORNIA: menús en http://127.0.0.1:{}/ (la ventana de los menús se abre sola)", ctx.port);
    win::minimize_console();

    let mut esc_was = win::key_down(win::VK_ESCAPE);
    loop {
        std::thread::sleep(Duration::from_millis(40));
        let esc = win::key_down(win::VK_ESCAPE);
        let esc_pressed = esc && !esc_was;
        esc_was = esc;
        let now = Instant::now();
        let mut e = lock(&estado);

        if e.cerrar_edge.is_some_and(|at| now >= at) {
            e.cerrar_edge = None;
            close_edge(&mut e);
            if std::mem::take(&mut e.traer_juego) {
                if let Some(pid) = e.juego.as_ref().map(Child::id) {
                    win::bring_to_front(pid);
                }
            }
        }
        if let Some(route) = e.abrir.take() {
            close_edge(&mut e);
            e.edge = open_window(&ctx, route);
            e.edge_desde = now;
        }

        let ended = match e.juego.as_mut() {
            Some(child) => child.try_wait().ok().flatten(),
            None => None,
        };
        if let Some(status) = ended {
            e.juego = None;
            println!("GALIFORNIA: el motor terminó con {status}.");
            if e.salir_tras_juego {
                e.salir = true;
            } else {
                if !status.success() && e.modo != Modo::Cerrando {
                    let log = e.log.as_ref().map(|l| l.display().to_string()).unwrap_or_default();
                    e.aviso = Some(format!("El juego se cerró de forma inesperada ({status}). Registro: {log}"));
                }
                e.modo = Modo::Menu;
                e.abrir = Some("#menu");
            }
        } else if let Some(pid) = e.juego.as_ref().map(Child::id) {
            match e.modo {
                Modo::Cargando => {
                    if !win::windows_of(pid).is_empty() || e.desde.elapsed() > Duration::from_secs(120) {
                        e.modo = Modo::Juego;
                        e.cerrar_edge = Some(now + Duration::from_millis(1500));
                        e.traer_juego = true;
                        e.pausa_desde = now + Duration::from_secs(2);
                    }
                }
                Modo::Juego => {
                    if esc_pressed && now >= e.pausa_desde && e.cerrar_edge.is_none() && win::foreground_pid() == pid {
                        e.modo = Modo::Pausa;
                        e.abrir = Some("#pausa");
                    }
                }
                Modo::Pausa => {
                    // Closed from the keyboard (Alt+F4): back to the game.
                    if edge_gone(&mut e) && e.edge_desde.elapsed() > Duration::from_secs(3) {
                        e.edge = None;
                        e.modo = Modo::Juego;
                        e.pausa_desde = now + Duration::from_millis(800);
                        win::bring_to_front(pid);
                    }
                }
                Modo::Cerrando => {
                    if e.desde.elapsed() > Duration::from_secs(12) {
                        if let Some(child) = e.juego.as_mut() {
                            let _ = child.kill();
                        }
                    }
                }
                Modo::Menu => {}
            }
        } else if e.modo == Modo::Menu && e.edge.is_some() && edge_gone(&mut e) && e.edge_desde.elapsed() > Duration::from_secs(3) {
            // The menu window was closed (Alt+F4): GALIFORNIA ends with it.
            e.edge = None;
            e.salir = true;
        }

        if e.salir && e.juego.is_none() {
            close_edge(&mut e);
            println!("GALIFORNIA: hasta la próxima.");
            return Ok(());
        }
    }
}

fn edge_gone(e: &mut Estado) -> bool {
    e.edge.as_mut().is_some_and(|edge| edge.try_wait().ok().flatten().is_some())
}

fn close_edge(e: &mut Estado) {
    if let Some(mut edge) = e.edge.take() {
        let _ = edge.kill();
        let _ = edge.wait();
    }
}

/// Edge, where Windows puts it.
fn edge_exe() -> Option<PathBuf> {
    ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
        .iter()
        .filter_map(|base| std::env::var_os(base))
        .map(|base| PathBuf::from(base).join("Microsoft").join("Edge").join("Application").join("msedge.exe"))
        .find(|exe| exe.exists())
}

/// The menus' window at `route` (`""`: the intro; `#menu`; `#pausa`).
fn open_window(ctx: &Ctx, route: &str) -> Option<Child> {
    let url = format!("http://127.0.0.1:{}/?t={}{}", ctx.port, ctx.token, route);
    match edge_exe() {
        Some(exe) => {
            let profile = std::env::var_os("LOCALAPPDATA")
                .map(|l| PathBuf::from(l).join("GALIFORNIA").join("edge"))
                .unwrap_or_else(|| ctx.root.join("cache").join("galifornia-edge"));
            Command::new(exe)
                .arg(format!("--app={url}"))
                .arg(format!("--user-data-dir={}", profile.display()))
                .args([
                    "--start-fullscreen",
                    "--no-first-run",
                    "--no-default-browser-check",
                    "--disable-features=Translate",
                    "--autoplay-policy=no-user-gesture-required",
                    "--hide-crash-restore-bubble",
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| println!("GALIFORNIA: no pude abrir Edge: {e}"))
                .ok()
        }
        None => {
            println!("GALIFORNIA: no encuentro Edge; abro los menús en el navegador: {url}");
            let _ = Command::new("cmd").args(["/C", "start", "", &url]).spawn();
            None
        }
    }
}

/// A token nobody else can guess: the system's random hash keys, twice.
fn token() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut out = String::new();
    for _ in 0..2 {
        let mut h = RandomState::new().build_hasher();
        h.write_u128(SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        h.write_u32(std::process::id());
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}

fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `a=b&c=d`, as forms send it.
fn form(body: &str) -> BTreeMap<String, String> {
    fn decode(text: &str) -> String {
        let bytes = text.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'+' => out.push(b' '),
                b'%' if i + 2 < bytes.len() => {
                    match u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("zz"), 16) {
                        Ok(b) => {
                            out.push(b);
                            i += 2;
                        }
                        Err(_) => out.push(b'%'),
                    }
                }
                b => out.push(b),
            }
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }
    body.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (decode(k), decode(v)),
            None => (decode(p), String::new()),
        })
        .collect()
}

/// One request: the page, or a call of its buttons.
fn serve(stream: TcpStream, ctx: &Ctx, estado: &Mutex<Estado>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let mut parts = first.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let (mut length, mut token_ok) = (0usize, false);
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 {
            break;
        }
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            match name.trim().to_ascii_lowercase().as_str() {
                "content-length" => length = value.trim().parse::<usize>().unwrap_or(0).min(1 << 16),
                "x-galifornia" => token_ok = value.trim() == ctx.token,
                _ => {}
            }
        }
    }
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body)?;
    let path = target.split_once('?').map_or(target, |(p, _)| p);
    let (status, kind, text): (u16, &str, Vec<u8>) = match (method, path) {
        ("GET", "/") => (200, "text/html; charset=utf-8", PAGE.as_bytes().to_vec()),
        ("GET", "/favicon.ico") => (200, "image/x-icon", ICON.to_vec()),
        (_, p) if p.starts_with("/api/") => {
            if token_ok {
                let (status, json) = api(method, p, &form(&String::from_utf8_lossy(&body)), ctx, estado);
                (status, "application/json; charset=utf-8", json.into_bytes())
            } else {
                (403, "application/json; charset=utf-8", br#"{"ok":false,"error":"sin permiso"}"#.to_vec())
            }
        }
        _ => (404, "text/plain; charset=utf-8", b"no existe".to_vec()),
    };
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        _ => "Error",
    };
    let mut out = stream;
    write!(
        out,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        text.len()
    )?;
    out.write_all(&text)?;
    out.flush()
}

fn ok(extra: &str) -> (u16, String) {
    if extra.is_empty() {
        (200, r#"{"ok":true}"#.to_string())
    } else {
        (200, format!(r#"{{"ok":true,{extra}}}"#))
    }
}

fn fail(status: u16, error: &str) -> (u16, String) {
    (status, format!(r#"{{"ok":false,"error":{}}}"#, quoted(error)))
}

fn api(method: &str, path: &str, form: &BTreeMap<String, String>, ctx: &Ctx, estado: &Mutex<Estado>) -> (u16, String) {
    match (method, path) {
        ("GET", "/api/estado") => estado_json(ctx, estado),
        ("POST", "/api/ajustes") => {
            let mut ajustes = Ajustes::load(&ctx.ajustes);
            for (k, v) in form {
                ajustes.set(k, v);
            }
            match ajustes.save_all(ctx) {
                Ok(()) => ok(&format!("\"ajustes\":{}", ajustes.json())),
                Err(e) => fail(500, &format!("no pude guardar los ajustes: {e}")),
            }
        }
        ("POST", "/api/ajustes/restaurar") => {
            let mut ajustes = Ajustes::defaults();
            // The menus' own look stays as the user left it.
            let kept = Ajustes::load(&ctx.ajustes);
            for key in ["ui_escala", "ui_movimiento", "ui_contraste"] {
                ajustes.set(key, kept.get(key));
            }
            match ajustes.save_all(ctx) {
                Ok(()) => ok(&format!("\"ajustes\":{}", ajustes.json())),
                Err(e) => fail(500, &format!("no pude guardar los ajustes: {e}")),
            }
        }
        ("POST", "/api/jugar") => jugar(form, ctx, estado),
        ("POST", "/api/continuar") => {
            let mut e = lock(estado);
            if e.modo == Modo::Pausa {
                e.modo = Modo::Juego;
                e.cerrar_edge = Some(Instant::now() + Duration::from_millis(150));
                e.traer_juego = true;
                e.pausa_desde = Instant::now() + Duration::from_millis(900);
            }
            ok("")
        }
        ("POST", "/api/guardar") => match guardar(&ctx.root, "guardada") {
            Ok(id) => ok(&format!("\"id\":{}", quoted(&id))),
            Err(e) => fail(409, &e),
        },
        ("POST", "/api/salir-partida") | ("POST", "/api/salir") => {
            let mut e = lock(estado);
            let to_desktop = path == "/api/salir";
            match e.juego.as_ref().map(Child::id) {
                Some(pid) => {
                    e.salir_tras_juego = to_desktop;
                    e.modo = Modo::Cerrando;
                    e.desde = Instant::now();
                    win::close_windows(pid);
                }
                None => {
                    if to_desktop {
                        e.salir = true;
                    }
                }
            }
            ok("")
        }
        _ => fail(404, "no existe"),
    }
}

fn estado_json(ctx: &Ctx, estado: &Mutex<Estado>) -> (u16, String) {
    let ajustes = Ajustes::load(&ctx.ajustes);
    let defaults = Ajustes::defaults();
    let secs = |t: SystemTime| t.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let actual = partidas::saves(&ctx.root)
        .and_then(|s| partidas::newest(&s))
        .map_or("null".to_string(), |t| secs(t).to_string());
    let mut copias: Vec<(String, u64)> = std::fs::read_dir(partidas::copies(&ctx.root))
        .map(|dir| {
            dir.flatten()
                .filter(|e| e.path().join("saves").is_dir())
                .map(|e| {
                    let id = e.file_name().to_string_lossy().into_owned();
                    let when = partidas::newest(&e.path().join("saves")).map_or(0, secs);
                    (id, when)
                })
                .filter(|(id, _)| partidas::valid_id(id))
                .collect()
        })
        .unwrap_or_default();
    copias.sort_by(|a, b| b.0.cmp(&a.0));
    let copias: Vec<String> = copias
        .iter()
        .map(|(id, when)| format!(r#"{{"id":{},"cuando":{when}}}"#, quoted(id)))
        .collect();
    let (modo, juego, aviso) = {
        let mut e = lock(estado);
        (e.modo, e.juego.is_some(), e.aviso.take())
    };
    ok(&format!(
        "\"modo\":{},\"juego\":{juego},\"ajustes\":{},\"defaults\":{},\"actual\":{actual},\"copias\":[{}],\"aviso\":{}",
        quoted(modo.name()),
        ajustes.json(),
        defaults.json(),
        copias.join(","),
        aviso.map_or("null".to_string(), |a| quoted(&a)),
    ))
}

/// A copy of the saves as they are now, named by the moment and `why`.
fn guardar(root: &Path, why: &str) -> Result<String, String> {
    let saves = partidas::saves(root).ok_or("Todavía no hay ninguna partida guardada por el juego.")?;
    let id = format!("{}-{why}", crate::stamp());
    let to = partidas::copies(root).join(&id).join("saves");
    match partidas::copy(&saves, &to, &|_| true) {
        Ok(0) => Err("El juego aún no ha escrito ninguna partida.".into()),
        Ok(_) => Ok(id),
        Err(e) => Err(format!("No pude copiar la partida: {e}")),
    }
}

/// The saves in use moved aside to a copy named by the moment and `why`;
/// their folder is left empty. Returns where they went.
fn apartar(root: &Path, why: &str) -> Result<Option<PathBuf>, String> {
    let Some(saves) = partidas::saves(root) else {
        return Ok(None);
    };
    let id = format!("{}-{why}", crate::stamp());
    let to = partidas::copies(root).join(&id);
    std::fs::create_dir_all(&to).map_err(|e| format!("No pude preparar la copia: {e}"))?;
    let moved = to.join("saves");
    std::fs::rename(&saves, &moved).map_err(|e| format!("No pude apartar la partida actual: {e}"))?;
    std::fs::create_dir_all(&saves).map_err(|e| format!("No pude rehacer la carpeta de partidas: {e}"))?;
    Ok(Some(moved))
}

fn jugar(form: &BTreeMap<String, String>, ctx: &Ctx, estado: &Mutex<Estado>) -> (u16, String) {
    let mut e = lock(estado);
    if e.juego.is_some() {
        return fail(409, "El juego ya está en marcha.");
    }
    let root = &ctx.root;
    let modo = form.get("modo").map_or("continuar", String::as_str);
    let prepared = match modo {
        // A new game: the saves in use go aside (the game's own settings and
        // profile come back; the slots of the story stay in the copy).
        "nueva" => apartar(root, "antes-de-nueva-partida").and_then(|moved| {
            if let Some(moved) = moved {
                let saves = partidas::saves_or_new(root);
                partidas::copy(&moved, &saves, &|name| !name.starts_with("SARC"))
                    .map_err(|e| format!("No pude recuperar los ajustes del juego: {e}"))?;
            }
            Ok(())
        }),
        "cargar" => {
            let id = form.get("id").map_or("", String::as_str);
            let from = partidas::copies(root).join(id).join("saves");
            if !partidas::valid_id(id) || !from.is_dir() {
                Err("No encuentro esa partida.".to_string())
            } else {
                apartar(root, "antes-de-cargar").and_then(|_| {
                    partidas::copy(&from, &partidas::saves_or_new(root), &|_| true)
                        .map(|_| ())
                        .map_err(|e| format!("No pude cargar la partida: {e}"))
                })
            }
        }
        _ => Ok(()),
    };
    if let Err(error) = prepared {
        return fail(409, &error);
    }
    let ajustes = Ajustes::load(&ctx.ajustes);
    if let Err(error) = std::fs::write(&ctx.live, ajustes.live()) {
        println!("GALIFORNIA: no pude escribir {}: {error}", ctx.live.display());
    }
    let (mut command, log) = match crate::prepare(root, &ajustes.chosen(), &ajustes.engine(&ctx.live)) {
        Ok(prepared) => prepared,
        Err(error) => return fail(500, &format!("No pude preparar el motor: {error}")),
    };
    match command.spawn() {
        Ok(child) => {
            println!("GALIFORNIA: juego en marcha (registro {}).", log.display());
            e.juego = Some(child);
            e.log = Some(log);
            e.modo = Modo::Cargando;
            e.desde = Instant::now();
            e.salir_tras_juego = false;
            e.aviso = None;
            ok("")
        }
        Err(error) => fail(500, &format!("No pude arrancar el motor: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::{allowed, form, quoted, Ajustes};

    #[test]
    fn forms_decode_as_browsers_send_them() {
        let f = form("modo=cargar&id=20261201-081530-guardada&x=a+b%21");
        assert_eq!(f["modo"], "cargar");
        assert_eq!(f["id"], "20261201-081530-guardada");
        assert_eq!(f["x"], "a b!");
    }

    #[test]
    fn only_known_values_are_kept() {
        assert!(allowed("dlss", "balanced"));
        assert!(!allowed("dlss", "ultra"));
        assert!(allowed("zona_muerta", "0.12"));
        assert!(!allowed("zona_muerta", "0.9"));
        let mut a = Ajustes::defaults();
        assert!(!a.set("controles", "joystick"));
        assert!(a.set("controles", "gamepad"));
        assert!(!a.set("VACA_HW_RT", "1"));
    }

    #[test]
    fn untouched_settings_change_nothing_in_the_engine() {
        let env = Ajustes::defaults().engine(std::path::Path::new("galifornia-vivo.txt"));
        let names: Vec<&str> = env.iter().map(|(n, _)| *n).collect();
        assert_eq!(
            names,
            ["VACA_GALIFORNIA_PAUSE", "VACA_GALIFORNIA_LIVE", "VACA_FPS_LINE", "VACA_PANEL", "VACA_ADVISOR"]
        );
    }

    #[test]
    fn the_live_file_says_the_viewer_and_the_camera() {
        let mut a = Ajustes::defaults();
        assert!(a.set("fps_vista", "3"));
        assert!(a.set("pov", "1"));
        assert!(a.live().contains("fps=3\npov=1\n"));
        let env = a.engine(std::path::Path::new("x"));
        assert!(env.contains(&("VACA_ADVISOR", "1".to_string())));
    }

    #[test]
    fn json_strings_are_escaped() {
        assert_eq!(quoted("a\"b\\c\n"), r#""a\"b\\c\n""#);
    }
}
