//! GALIFORNIA's menus, native: a window of its own drawn with Direct2D after the
//! design the user made (prototype v10, "AI · Galifornia"). The intro, the
//! main menu and its screens (new game, continue, settings, quit), the
//! loading screen, and the pause menu over the game when Esc is pressed in
//! it. Keyboard, mouse and Xbox pads (XInput).

mod escena;
mod hidpad;
mod gfx;
mod pantallas;
mod registro;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Foundation::D2DERR_RECREATE_TARGET;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::XboxController::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::ajustes::Ajustes;
use crate::juego::{Evento, Juego};
use crate::partidas::{self, Partida};
use escena::{Intro, Mark, Mundo};
use gfx::Gfx;

/// The program's icon (the AI mark), for the window.
const ICON: &[u8] = include_bytes!("../../ui/galifornia.ico");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Pantalla {
    Inicio,
    Historia,
    Continuar,
    Ajustes,
    Salir,
    Cargando,
    Guardar,
    SalirPartida,
    Cerrando,
    Shaders,
}

/// What a widget does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Accion {
    Opcion(usize),
    Volver,
    Comenzar,
    Partida(usize),
    Cargar,
    Tab(usize),
    Ajuste(usize),
    Restaurar,
    SalirNexo,
    GuardarAhora,
    SalirMenu,
    SalirEscritorio,
    Shaders,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Widget {
    pub r: D2D_RECT_F,
    pub a: Accion,
}

/// A command, from keys, pad or mouse wheel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cmd {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
    PrevTab,
    NextTab,
    Start,
}

enum Ev {
    Move(f32, f32),
    Down(f32, f32),
    Up,
    Key(u16),
    Close,
    Size(u32, u32),
}

thread_local! {
    static EVENTS: RefCell<Vec<Ev>> = const { RefCell::new(Vec::new()) };
    static DPR: RefCell<f32> = const { RefCell::new(1.0) };
}

pub(crate) struct App {
    pub(super) g: Gfx,
    pub(super) mark: Mark,
    pub(super) mundo: Mundo,
    pub(super) intro: Intro,
    hwnd: HWND,
    root: PathBuf,
    ajustes_file: PathBuf,
    live_file: PathBuf,
    pub(super) ajustes: Ajustes,
    juego: Juego,
    precarga: Option<crate::juego::Precarga>,
    pub(super) pausa: bool,
    pub(super) pantalla: Pantalla,
    pub(super) pantalla_desde: Instant,
    pub(super) activo: usize,
    pub(super) foco: Option<usize>,
    pub(super) widgets: Vec<Widget>,
    pub(super) tab: usize,
    pub(super) partidas: Vec<Partida>,
    pub(super) partida: usize,
    pub(super) toast: Option<(String, bool, Instant)>,
    pub(super) save_result: Option<(String, bool)>,
    pub(super) t0: Instant,
    pub(super) intro_at: Option<Instant>,
    pub(super) intro_done: bool,
    pub(super) cerrando_texto: (&'static str, &'static str),
    /// Closing the game ends GALIFORNIA too (quit to the desktop from the pause menu).
    al_escritorio: bool,
    /// Play time not yet written ([`partidas::sumar_tiempo`]): seconds, and
    /// the last look at the clock.
    jugado_pend: f64,
    jugado_visto: Instant,
    mouse: (f32, f32),
    drag: Option<usize>,
    visible: bool,
    hide_at: Option<Instant>,
    quit: bool,
    pad_prev: u16,
    /// Pads that are not XInput ([`hidpad`]).
    hid: hidpad::HidPad,
    pad_axis_prev: (i8, i8),
    pad_repeat: Option<(Cmd, Instant)>,
    /// The game handed the foreground ([`App::hand_to_game`]) and not seen in
    /// front yet: asked again until this time ([`App::keep_front`]).
    game_front_until: Option<Instant>,
    /// The menus shown and not seen in front yet: asked again until this time.
    menus_front_until: Option<Instant>,
    /// The next time either is asked again.
    front_next: Instant,
    /// The menus up or down, told to the engine ([`crate::win::MenusEvent`]):
    /// with them up the pad is theirs, with them down the game's, whatever
    /// window is in front.
    menus_event: Option<crate::win::MenusEvent>,
    /// For the log, said once per change: whether the menus read the pad with
    /// their window in front, the XInput slot that drives them, and whether a
    /// pad has driven these menus since they were shown.
    pad_front_said: Option<bool>,
    xinput_said: Option<Option<u32>>,
    pad_used_said: bool,
    /// The last Accept or Back from a pad and when ([`App::pad`]).
    face_last: Option<(Cmd, Instant)>,
    /// The pads' state last written to the log ([`App::pad`]).
    pad_state_said: (u16, i8, i8),
    /// Just shown: what the pad already holds (from the game) is not a press here.
    pad_settle: bool,
    /// The pad's Home, from the engine ([`crate::win::PauseEvent`],
    /// `VACA_PAD_PAUSE`): over the game the pause, in it Continue.
    pause_event: Option<crate::win::PauseEvent>,
    /// The menus' keys as last looked at while their window is not in front
    /// ([`App::keys_without_front`]).
    keys_prev: [bool; MENU_KEYS.len()],
}

/// The keys the menus answer ([`App::event`], `Ev::Key`): looked at directly
/// while their window is shown but not in front, so that the keyboard drives
/// them too then (the engine keeps the keys from the game while they are up).
const MENU_KEYS: [VIRTUAL_KEY; 11] = [VK_UP, VK_DOWN, VK_LEFT, VK_RIGHT, VK_RETURN, VK_SPACE, VK_ESCAPE, VK_BACK, VK_PRIOR, VK_NEXT, VK_TAB];

/// How long a window handed the foreground is asked again if it did not get it.
const FRONT_FOR: Duration = Duration::from_secs(3);
/// How often meanwhile.
const FRONT_EVERY: Duration = Duration::from_millis(500);

/// The menus, until the user leaves them.
pub(crate) fn run(root: &Path) -> std::result::Result<(), Box<dyn std::error::Error>> {
    // SAFETY: process-wide setting made before any window.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    // One GALIFORNIA at a time (revision I1): the one already open is brought
    // to the front and this one ends.
    if !crate::win::only_instance() {
        // SAFETY: plain queries and a foreground request for its window.
        unsafe {
            if let Ok(other) = FindWindowW(w!("GALIFORNIA.AICalifornia"), PCWSTR::null()) {
                if !other.0.is_null() {
                    let _ = ShowWindow(other, SW_SHOW);
                    let _ = SetForegroundWindow(other);
                }
            }
        }
        return Ok(());
    }
    let hwnd = create_window()?;
    let mut app = App::new(hwnd, root)?;
    app.show(false);
    let mut msg = MSG::default();
    loop {
        // SAFETY: the usual message pump of this thread.
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        app.tick();
        if app.quit {
            app.juego_cleanup();
            // SAFETY: our window.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            return Ok(());
        }
        if app.visible {
            app.render();
        } else {
            std::thread::sleep(Duration::from_millis(30));
        }
    }
}

fn create_window() -> Result<HWND> {
    // SAFETY: plain window creation on this thread.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let (big, small) = (icon(256), icon(32));
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hIcon: big,
            hIconSm: small,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            // Black, not white, whenever the window is not painted yet.
            hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(
                windows::Win32::Graphics::Gdi::GetStockObject(windows::Win32::Graphics::Gdi::BLACK_BRUSH).0,
            ),
            lpszClassName: w!("GALIFORNIA.AICalifornia"),
            ..Default::default()
        };
        RegisterClassExW(&class);
        let (x, y, cw, ch) = primary_monitor();
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            w!("GALIFORNIA.AICalifornia"),
            w!("AI — Galifornia · GALIFORNIA"),
            WS_POPUP,
            x,
            y,
            cw,
            ch,
            None,
            None,
            instance,
            None,
        )?;
        let dpr = GetDpiForWindow(hwnd) as f32 / 96.0;
        DPR.with(|d| *d.borrow_mut() = if dpr > 0.0 { dpr } else { 1.0 });
        Ok(hwnd)
    }
}

/// The primary monitor's rectangle.
fn primary_monitor() -> (i32, i32, i32, i32) {
    // SAFETY: plain queries.
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            let r = info.rcMonitor;
            return (r.left, r.top, r.right - r.left, r.bottom - r.top);
        }
        (0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
    }
}

/// The icon of `size` from the program's `.ico` (its images are PNG).
fn icon(size: u32) -> HICON {
    let u16_at = |at: usize| ICON.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |at: usize| ICON.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let count = usize::from(u16_at(4));
    let mut best: Option<(u32, usize, usize)> = None;
    for i in 0..count {
        let at = 6 + 16 * i;
        let side = match ICON.get(at).copied().unwrap_or(0) {
            0 => 256,
            s => u32::from(s),
        };
        let (bytes, offset) = (u32_at(at + 8) as usize, u32_at(at + 12) as usize);
        #[allow(clippy::unnecessary_map_or)] // `is_none_or` needs Rust 1.82.
        let better = best.map_or(true, |(b, _, _)| (side >= size && (b < size || side < b)) || (b < size && side > b));
        if better {
            best = Some((side, offset, bytes));
        }
    }
    let Some((side, offset, bytes)) = best else { return HICON::default() };
    let Some(image) = ICON.get(offset..offset + bytes) else { return HICON::default() };
    // SAFETY: the image's bytes, which outlive the call.
    unsafe { CreateIconFromResourceEx(image, true, 0x0003_0000, side as i32, side as i32, LR_DEFAULTCOLOR).unwrap_or_default() }
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let dpr = DPR.with(|d| *d.borrow());
    let xy = || {
        let x = (lparam.0 & 0xFFFF) as i16 as f32 / dpr;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / dpr;
        (x, y)
    };
    let push = |ev: Ev| EVENTS.with(|e| e.borrow_mut().push(ev));
    match msg {
        WM_MOUSEMOVE => {
            let (x, y) = xy();
            push(Ev::Move(x, y));
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = xy();
            push(Ev::Down(x, y));
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            push(Ev::Up);
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN if wparam.0 as u16 != VK_F4.0 => {
            push(Ev::Key(wparam.0 as u16));
            LRESULT(0)
        }
        WM_CLOSE => {
            push(Ev::Close);
            LRESULT(0)
        }
        WM_SIZE => {
            push(Ev::Size((lparam.0 & 0xFFFF) as u32, ((lparam.0 >> 16) & 0xFFFF) as u32));
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xFFFF) as f32;
            DPR.with(|d| *d.borrow_mut() = dpi / 96.0);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            // Drawn by the loop; only validated here.
            // SAFETY: our window.
            unsafe {
                let _ = windows::Win32::Graphics::Gdi::ValidateRect(hwnd, None);
            }
            LRESULT(0)
        }
        // SAFETY: the default handling.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// The menu's options, by mode: name, and what they say below.
pub(super) fn opciones(pausa: bool) -> &'static [(&'static str, &'static str)] {
    if pausa {
        &[
            ("Continuar", "Vuelve a la costa donde la dejaste."),
            ("Guardar", "Haz una copia de tu partida."),
            ("Cámara", ""),
            ("Configuración", "Imagen, mando y controles."),
            ("Salir", "Deja la partida por hoy."),
        ]
    } else {
        &[
            ("Continuar", "Tus últimos kilómetros te están esperando."),
            ("Nueva partida", "Un lugar perfecto para empezar de cero. Otra vez."),
            ("Ajustes", "Ajusta imagen, mando y controles."),
            ("Salir", "La costa puede esperar."),
        ]
    }
}

/// The newest host pipeline library for any adapter under `cache\pipelines`.
fn newest_host_library(root: &Path) -> Option<SystemTime> {
    let adapters = root.join("cache").join("pipelines").join("adapters");
    let mut newest: Option<SystemTime> = None;
    for entry in std::fs::read_dir(adapters).ok()?.flatten() {
        let path = entry.path().join("host-pipelines.bin");
        if let Ok(when) = std::fs::metadata(path).and_then(|m| m.modified()) {
            newest = Some(newest.map_or(when, |old| old.max(when)));
        }
    }
    newest
}

/// When the NVIDIA display driver was installed: the newest `oem*.inf` under
/// `%WINDIR%\INF` that names NVIDIA and Display. `None` if it cannot be read,
/// in which case the menus stay quiet.
fn newest_nvidia_display_inf() -> Option<SystemTime> {
    let mut newest: Option<SystemTime> = None;
    let windir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Windows"));
    for entry in std::fs::read_dir(windir.join("INF")).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !name.starts_with("oem") || !name.ends_with(".inf") {
            continue;
        }
        let Ok(bytes) = std::fs::read(entry.path()) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
        if !text.contains("nvidia") || !text.contains("display") {
            continue;
        }
        if let Ok(when) = entry.metadata().and_then(|m| m.modified()) {
            newest = Some(newest.map_or(when, |old| old.max(when)));
        }
    }
    newest
}

/// A warning for the first screen when the NVIDIA driver is newer than the
/// D3D12 pipeline library: the library is driver-specific and the engine will
/// reject it (`0x887E0002`), then recompile 1,600+ pipelines on the first run.
fn cache_preflight(root: &Path) -> Option<String> {
    let library = newest_host_library(root)?;
    let driver = newest_nvidia_display_inf()?;
    // A minute of slack: the INF and the library can be written in the same
    // driver-install pass.
    if driver > library + Duration::from_secs(60) {
        Some(
            "El driver de NVIDIA es más nuevo que la caché de pipelines. Abre Ajustes → Actualizar caché de shaders antes de jugar; si no, la primera partida recompilará más de 1.600 pipelines y puede parecer que se cuelga."
                .to_owned(),
        )
    } else {
        None
    }
}

impl App {
    fn new(hwnd: HWND, root: &Path) -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let dpr = DPR.with(|d| *d.borrow());
        let mut r = RECT::default();
        // SAFETY: plain query of our window.
        unsafe { GetClientRect(hwnd, &mut r)? };
        let g = Gfx::new(hwnd, (r.right - r.left) as u32, (r.bottom - r.top) as u32, dpr)?;
        let mark = Mark::new(&g)?;
        let ajustes_file = root.join("galifornia-ajustes.txt");
        let live_file = root.join("galifornia-vivo.txt");
        let ajustes = Ajustes::load(&ajustes_file);
        // The menus' own log, with the per-run log on: opened before the pads are looked for.
        if ajustes.on("registro") {
            registro::open(root);
        }
        let menus_event = match crate::win::MenusEvent::new() {
            Ok(event) => {
                registro::line(format!("aviso de menús para el motor ({}) creado", crate::win::MENUS_EVENT));
                Some(event)
            }
            Err(error) => {
                registro::line(format!("no se pudo crear el aviso de menús para el motor (error {error}): el motor seguirá la ventana de delante"));
                None
            }
        };
        let pause_event = match crate::win::PauseEvent::new() {
            Ok(event) => {
                registro::line(format!("aviso de pausa desde el mando ({}) creado: Home del Switch Pro", crate::win::PAUSE_EVENT));
                Some(event)
            }
            Err(error) => {
                registro::line(format!("no se pudo crear el aviso de pausa desde el mando (error {error}): la pausa solo con Esc o F1"));
                None
            }
        };
        let now = Instant::now();
        let cache_warning = cache_preflight(root);
        Ok(Self {
            g,
            mark,
            mundo: Mundo::new(),
            intro: Intro::new(),
            hwnd,
            root: root.to_path_buf(),
            ajustes_file,
            live_file,
            partidas: partidas::list(root),
            ajustes,
            juego: Juego::new(),
            precarga: None,
            pausa: false,
            pantalla: Pantalla::Inicio,
            pantalla_desde: now,
            activo: 0,
            foco: None,
            widgets: Vec::new(),
            tab: 0,
            partida: 0,
            toast: cache_warning.map(|text| (text, true, now)),
            save_result: None,
            t0: now,
            intro_at: None,
            intro_done: false,
            cerrando_texto: ("Hasta\npronto.", "La costa seguirá aquí cuando vuelvas."),
            al_escritorio: false,
            jugado_pend: 0.0,
            jugado_visto: now,
            mouse: (-1.0, -1.0),
            drag: None,
            visible: false,
            hide_at: None,
            quit: false,
            pad_prev: 0,
            hid: hidpad::HidPad::start(),
            pad_axis_prev: (0, 0),
            pad_repeat: None,
            game_front_until: None,
            menus_front_until: None,
            front_next: now,
            menus_event,
            pad_front_said: None,
            xinput_said: None,
            pad_used_said: false,
            face_last: None,
            pad_state_said: (0, 0, 0),
            pad_settle: true,
            pause_event,
            keys_prev: [true; MENU_KEYS.len()],
        })
    }

    pub(super) fn reduced(&self) -> bool {
        self.ajustes.on("ui_movimiento")
    }

    /// The window in front (`topmost` over the game).
    fn show(&mut self, topmost: bool) {
        self.visible = true;
        // The pad is the menus' from now ([`App::pad`]) and no longer the game's.
        if let Some(event) = &self.menus_event {
            event.set(true);
        }
        self.pad_used_said = false;
        self.pad_settle = true;
        self.keys_prev = [true; MENU_KEYS.len()];
        // SAFETY: our window.
        unsafe {
            let (x, y, w, h) = primary_monitor();
            let _ = SetWindowPos(self.hwnd, if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST }, x, y, w, h, SWP_SHOWWINDOW);
            let _ = ShowWindow(self.hwnd, SW_SHOW);
        }
        let front = self.take_front();
        registro::line(format!(
            "menús mostrados ({}): foco {}{}",
            if topmost { "pausa sobre el juego" } else { "inicio" },
            front.said(),
            if front.took() { String::new() } else { format!(", delante sigue {}", crate::win::foreground_owner()) }
        ));
        // Over the game (the pause), asked again for a while if Windows did not
        // give it now (the game had the foreground and the last input). The pad
        // drives the menus either way; the keys need their window in front.
        self.game_front_until = None;
        self.menus_front_until = (topmost && !front.took()).then(|| Instant::now() + FRONT_FOR);
        self.front_next = Instant::now() + FRONT_EVERY;
    }

    /// Asks the foreground for our window ([`crate::win::take_foreground`]: a tap
    /// of Alt only if Windows refuses at first).
    fn take_front(&self) -> crate::win::Front {
        let front = crate::win::take_foreground(self.hwnd.0 as isize);
        // SAFETY: our window.
        unsafe {
            let _ = SetFocus(self.hwnd);
        }
        front
    }

    /// The game in front and the menus out of the way: the game asked to the
    /// front first, while the menus still have the foreground and so may hand it
    /// over. Hidden first (as before), the foreground went to whatever was behind
    /// and the game's ask could be refused: then nothing had the pad
    /// (`VACA_GALIFORNIA_PAUSE=1` leaves it out of the game without its window in
    /// front, and the hidden menus do not read it). Asked again for a while if it
    /// did not take ([`App::keep_front`]).
    fn hand_to_game(&mut self) {
        let front = self.juego.bring_front();
        self.hide();
        registro::line(format!(
            "juego delante: foco {}{}",
            front.said(),
            if front.took() { String::new() } else { format!(", delante sigue {}", crate::win::foreground_owner()) }
        ));
        self.menus_front_until = None;
        self.game_front_until = (!front.took()).then(|| Instant::now() + FRONT_FOR);
        self.front_next = Instant::now() + FRONT_EVERY;
    }

    /// A window handed the foreground and not in front yet is asked again, every
    /// [`FRONT_EVERY`] for at most [`FRONT_FOR`], until it is seen in front once
    /// (then the user may take the foreground wherever they like).
    fn keep_front(&mut self) {
        let now = Instant::now();
        if now < self.front_next {
            return;
        }
        if let Some(until) = self.game_front_until {
            if self.visible || !self.juego.running() || self.juego.in_front() {
                self.game_front_until = None;
            } else if now >= until {
                self.game_front_until = None;
                registro::line(format!(
                    "juego delante: sin foco tras {} s de reintentos; delante sigue {} (el mando va al juego igual: menús ocultos)",
                    FRONT_FOR.as_secs(),
                    crate::win::foreground_owner()
                ));
            } else {
                self.front_next = now + FRONT_EVERY;
                let front = self.juego.bring_front();
                registro::line(format!("juego delante, reintento: foco {}", front.said()));
            }
        }
        if let Some(until) = self.menus_front_until {
            // SAFETY: a plain query.
            let ours = unsafe { GetForegroundWindow() } == self.hwnd;
            if !self.visible || ours {
                self.menus_front_until = None;
            } else if now >= until {
                self.menus_front_until = None;
                registro::line(format!(
                    "menús: sin foco tras {} s de reintentos; delante sigue {} (el mando los mueve igual; el teclado no)",
                    FRONT_FOR.as_secs(),
                    crate::win::foreground_owner()
                ));
            } else {
                self.front_next = now + FRONT_EVERY;
                let front = self.take_front();
                registro::line(format!("menús, reintento: foco {}", front.said()));
            }
        }
    }

    fn hide(&mut self) {
        if self.visible {
            registro::line("menús ocultos: el mando vuelve al juego");
        }
        // The pad is the game's again, whatever window is in front.
        if let Some(event) = &self.menus_event {
            event.set(false);
        }
        self.visible = false;
        // SAFETY: our window.
        unsafe {
            let _ = SetWindowPos(self.hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_HIDEWINDOW);
        }
    }

    /// GALIFORNIA is going: nothing of the game stays behind it.
    fn juego_cleanup(&mut self) {
        self.contar_juego(true);
        self.juego.close_and_wait();
        if let Some(p) = self.precarga.as_mut() {
            p.stop();
        }
    }

    pub(super) fn go(&mut self, pantalla: Pantalla) {
        self.pantalla = pantalla;
        self.pantalla_desde = Instant::now();
        self.foco = None;
        self.drag = None;
        match pantalla {
            Pantalla::Continuar | Pantalla::Guardar | Pantalla::Historia => {
                self.partidas = partidas::list(&self.root);
                self.partida = 0;
            }
            Pantalla::Inicio => self.foco = None,
            _ => {}
        }
        if pantalla != Pantalla::Guardar {
            self.save_result = None;
        }
    }

    pub(super) fn say(&mut self, text: impl Into<String>, error: bool) {
        self.toast = Some((text.into(), error, Instant::now()));
    }

    pub(super) fn set(&mut self, key: &str, value: &str) {
        if self.ajustes.get(key) == value {
            return;
        }
        if self.ajustes.set(key, value) {
            if let Err(e) = self.ajustes.save(&self.ajustes_file, &self.live_file) {
                self.say(format!("No se pudieron guardar los ajustes: {e}"), true);
            }
        }
    }

    /// Time since start, seconds (animations).
    pub(super) fn clock(&self) -> f32 {
        self.t0.elapsed().as_secs_f32()
    }

    /// Play time: counted while the game is in front (GALIFORNIA's window
    /// hidden, not paused, not loading); written every minute and at the end.
    fn contar_juego(&mut self, flush: bool) {
        let now = Instant::now();
        let dt = now.duration_since(self.jugado_visto).as_secs_f64();
        self.jugado_visto = now;
        if self.juego.running() && !self.pausa && !self.visible && dt < 5.0 {
            self.jugado_pend += dt;
        }
        if self.jugado_pend >= 60.0 || (flush && self.jugado_pend >= 1.0) {
            let whole = self.jugado_pend.floor();
            partidas::sumar_tiempo(&self.root, whole as u64);
            self.jugado_pend -= whole;
        }
    }

    fn tick(&mut self) {
        self.contar_juego(false);
        let shown = self.visible;
        match self.juego.tick(shown) {
            Some(Evento::Visible) => {
                registro::line("el juego tiene ventana: la pantalla de carga se va en 1,5 s");
                // The loading screen stays a moment over the game's first frames.
                self.hide_at = Some(Instant::now() + Duration::from_millis(1500));
            }
            Some(Evento::Pausa) => {
                registro::line("Esc o F1 sobre el juego: pausa de GALIFORNIA");
                self.open_pause();
            }
            Some(Evento::Termino(aviso)) => {
                registro::line(format!("el juego terminó{}", if aviso.is_some() { " de forma inesperada" } else { "" }));
                self.contar_juego(true);
                if self.al_escritorio {
                    self.quit = true;
                    return;
                }
                self.pausa = false;
                self.activo = 0;
                self.go(Pantalla::Inicio);
                self.intro_done = true;
                self.show(false);
                if let Some(aviso) = aviso {
                    self.say(aviso, true);
                }
            }
            None => {}
        }
        if let Some(done) = self.precarga.as_mut().and_then(crate::juego::Precarga::done) {
            self.precarga = None;
            self.go(Pantalla::Ajustes);
            match done {
                Ok(()) => self.say("Caché de shaders al día.", false),
                Err(e) => self.say(e, true),
            }
        }
        if self.hide_at.is_some_and(|at| Instant::now() >= at) {
            self.hide_at = None;
            if self.pantalla == Pantalla::Cargando {
                self.hand_to_game();
            }
        }
        self.keep_front();
        // R38: the menus hidden never keep the foreground (run 121420: after the
        // load Windows left it on our hidden window for 501 s, and DLSS Frame
        // Generation makes no frames without the title's window in front).
        if !self.visible && self.juego.running() && Instant::now() >= self.front_next {
            // SAFETY: a plain query.
            if unsafe { GetForegroundWindow() } == self.hwnd {
                self.front_next = Instant::now() + FRONT_EVERY;
                registro::line("los menús ocultos tenían el foco: se lo devuelvo al juego");
                self.juego.bring_front();
            }
        }
        self.pad_pause();
        let events: Vec<Ev> = EVENTS.with(|e| std::mem::take(&mut *e.borrow_mut()));
        for ev in events {
            self.event(ev);
        }
        if self.visible {
            // Without their window in front, the menus read keys and pad only
            // over the game (or nothing) with the engine told (revision C1, M3):
            // never what is typed or pressed in another program.
            // SAFETY: plain query.
            let fg = unsafe { GetForegroundWindow() };
            let in_front = fg == self.hwnd;
            let over_game = self.juego.running()
                && self.menus_event.is_some()
                && (fg.0.is_null() || self.juego.in_front());
            if over_game {
                self.keys_without_front();
            }
            if in_front || over_game {
                self.pad();
            } else {
                self.pad_prev = 0;
            }
        }
    }

    /// GALIFORNIA's pause over the game (Esc or F1 on it, or the pad's Home).
    fn open_pause(&mut self) {
        self.contar_juego(true);
        self.pausa = true;
        self.activo = 0;
        self.go(Pantalla::Inicio);
        self.show(true);
    }

    /// The pad's Home, from the engine (`VACA_PAD_PAUSE`; the game never gets
    /// it): over the game, the pause, as Esc; with the pause up, Continue, from
    /// any of its screens but the ones that cannot be left (closing, loading,
    /// making shaders). Each press is taken once.
    fn pad_pause(&mut self) {
        if !self.pause_event.as_ref().is_some_and(crate::win::PauseEvent::taken) {
            return;
        }
        let busy = matches!(self.pantalla, Pantalla::Cerrando | Pantalla::Cargando | Pantalla::Shaders);
        if self.visible && self.pausa && self.juego.running() && !busy {
            registro::line(format!("Home del mando en la pausa ({:?}): Continuar", self.pantalla));
            self.resume();
        } else if !self.visible && self.juego.pause_allowed() {
            registro::line("Home del mando sobre el juego: pausa de GALIFORNIA");
            self.open_pause();
        } else {
            registro::line(format!(
                "Home del mando sin efecto (menús {}, pausa {}, pantalla {:?}, juego {})",
                if self.visible { "visibles" } else { "ocultos" },
                self.pausa,
                self.pantalla,
                if self.juego.running() { "en marcha" } else { "parado" }
            ));
        }
    }

    /// The keyboard drives the menus while they are shown but Windows left
    /// another window in front (the engine keeps the keys from the game while
    /// they are up, and their own window gets none): the menus' keys looked at
    /// directly, each press once. With their window in front the keys come as
    /// messages, and what is down then is not a press later.
    fn keys_without_front(&mut self) {
        // SAFETY: a plain query.
        let in_front = unsafe { GetForegroundWindow() } == self.hwnd;
        for (i, vk) in MENU_KEYS.iter().enumerate() {
            let down = crate::win::key_down(i32::from(vk.0));
            if !in_front && down && !self.keys_prev[i] {
                self.event(Ev::Key(vk.0));
            }
            self.keys_prev[i] = down;
        }
    }

    fn event(&mut self, ev: Ev) {
        match ev {
            Ev::Size(w, h) => {
                self.g.resize(w, h);
                self.mundo.forget();
            }
            Ev::Close => {
                if self.pausa && self.juego.running() {
                    self.resume();
                } else if !self.juego.running() {
                    self.quit = true;
                }
            }
            Ev::Move(x, y) => {
                self.mouse = (x, y);
                if let Some(i) = self.drag {
                    self.slide_to(i, x);
                    return;
                }
                if let Some(i) = self.widget_at(x, y) {
                    if let Accion::Opcion(o) = self.widgets[i].a {
                        self.activo = o;
                    }
                    self.foco = Some(i);
                }
            }
            Ev::Down(x, y) => {
                self.mouse = (x, y);
                if !self.intro_done {
                    self.intro_input(true);
                    return;
                }
                if let Some(i) = self.widget_at(x, y) {
                    self.foco = Some(i);
                    let a = self.widgets[i].a;
                    if let Accion::Ajuste(s) = a {
                        if matches!(pantallas::DEFS[s].tipo, pantallas::Tipo::Range { .. }) {
                            self.drag = Some(s);
                            self.slide_to(s, x);
                            return;
                        }
                    }
                    self.activate(a);
                }
            }
            Ev::Up => self.drag = None,
            Ev::Key(vk) => {
                let cmd = match VIRTUAL_KEY(vk) {
                    VK_UP => Some(Cmd::Up),
                    VK_DOWN => Some(Cmd::Down),
                    VK_LEFT => Some(Cmd::Left),
                    VK_RIGHT => Some(Cmd::Right),
                    VK_RETURN | VK_SPACE => Some(Cmd::Accept),
                    VK_ESCAPE | VK_BACK => Some(Cmd::Back),
                    VK_PRIOR => Some(Cmd::PrevTab),
                    VK_NEXT | VK_TAB => Some(Cmd::NextTab),
                    _ => None,
                };
                if let Some(cmd) = cmd {
                    self.command(cmd);
                }
            }
        }
    }

    fn widget_at(&self, x: f32, y: f32) -> Option<usize> {
        self.widgets.iter().position(|w| x >= w.r.left && x <= w.r.right && y >= w.r.top && y <= w.r.bottom)
    }

    /// The intro: a press begins it; another, once it has begun, skips it.
    fn intro_input(&mut self, begin_or_skip: bool) {
        match self.intro_at {
            None if begin_or_skip => self.intro_at = Some(Instant::now()),
            Some(at) if at.elapsed().as_secs_f32() < escena::MENU_AT => {
                // Skipped: straight to the menu's arrival.
                self.intro_at = Some(Instant::now() - Duration::from_secs_f32(escena::MENU_AT));
            }
            _ => {}
        }
    }

    fn command(&mut self, cmd: Cmd) {
        if !self.intro_done {
            match cmd {
                Cmd::Accept | Cmd::Start => self.intro_input(true),
                Cmd::Back if self.intro_at.is_some() => self.intro_input(false),
                _ => {}
            }
            return;
        }
        if matches!(self.pantalla, Pantalla::Cargando | Pantalla::Cerrando | Pantalla::Shaders) {
            return;
        }
        let focused = self.foco.and_then(|i| self.widgets.get(i)).map(|w| w.a);
        match cmd {
            Cmd::Up | Cmd::Down => {
                let d: isize = if cmd == Cmd::Down { 1 } else { -1 };
                self.move_focus(d);
            }
            Cmd::Left | Cmd::Right => {
                let d: i32 = if cmd == Cmd::Right { 1 } else { -1 };
                match focused {
                    Some(Accion::Ajuste(s)) => self.adjust(s, d),
                    Some(Accion::Tab(_)) => self.switch_tab(d),
                    _ if self.pantalla != Pantalla::Inicio => self.move_focus(d as isize),
                    _ => {}
                }
            }
            Cmd::Accept => match focused {
                Some(a) => self.activate(a),
                None if self.pantalla == Pantalla::Inicio => self.activate(Accion::Opcion(self.activo)),
                None => self.move_focus(1),
            },
            Cmd::Back => self.back(),
            Cmd::PrevTab | Cmd::NextTab if self.pantalla == Pantalla::Ajustes => self.switch_tab(if cmd == Cmd::NextTab { 1 } else { -1 }),
            Cmd::Start if self.pausa && self.pantalla == Pantalla::Inicio => self.resume(),
            _ => {}
        }
    }

    fn move_focus(&mut self, d: isize) {
        if self.pantalla == Pantalla::Inicio {
            let n = opciones(self.pausa).len() as isize;
            self.activo = ((self.activo as isize + d).rem_euclid(n)) as usize;
            self.foco = self.widgets.iter().position(|w| w.a == Accion::Opcion(self.activo));
            return;
        }
        let n = self.widgets.len() as isize;
        if n == 0 {
            return;
        }
        let next = match self.foco {
            // The first press lands on the screen's first control (not its tabs).
            None if d > 0 => self.widgets.iter().position(|w| !matches!(w.a, Accion::Tab(_))).unwrap_or(0) as isize,
            None => n - 1,
            Some(i) => (i as isize + d).rem_euclid(n),
        };
        self.foco = Some(next as usize);
    }

    fn back(&mut self) {
        match self.pantalla {
            Pantalla::Inicio if self.pausa => self.resume(),
            Pantalla::Inicio => {}
            _ => self.go(Pantalla::Inicio),
        }
    }

    fn switch_tab(&mut self, d: i32) {
        let n = pantallas::TABS.len() as i32;
        self.tab = (self.tab as i32 + d).rem_euclid(n) as usize;
        self.foco = None;
    }

    /// A setting the mode or a preset sets is about to change: the mode's
    /// values become the user's own, the mode goes "Personalizado", and a
    /// preset that pins the setting gives way to "Personalizado".
    fn personalize(&mut self, key: &str) {
        let by_mode = crate::ajustes::DE_LOS_MODOS.contains(&key);
        let by_preset = crate::ajustes::PISADOS.contains(&key);
        if !by_mode && !by_preset {
            return;
        }
        if by_mode && self.ajustes.modo().is_some() {
            for k in crate::ajustes::DE_LOS_MODOS {
                let v = self.ajustes.efectivo(k);
                self.ajustes.set(k, &v);
            }
            self.set("modo", "personal");
        }
        if by_preset && self.ajustes.get("preset") != "personal" {
            self.set("preset", "personal");
        }
    }

    fn adjust(&mut self, s: usize, d: i32) {
        let def = &pantallas::DEFS[s];
        self.personalize(def.key);
        let now = self.ajustes.get(def.key).to_string();
        match def.tipo {
            pantallas::Tipo::Toggle => {
                let want = if d > 0 { "1" } else { "0" };
                if now != want {
                    self.set(def.key, want);
                }
            }
            pantallas::Tipo::Choice(options) => {
                let i = options.iter().position(|o| o.0 == now).unwrap_or(0) as i32;
                let next = options[((i + d).rem_euclid(options.len() as i32)) as usize].0;
                self.set(def.key, next);
            }
            pantallas::Tipo::Range { min, max, step, .. } => {
                let v = (now.parse::<f32>().unwrap_or(min) + d as f32 * step).clamp(min, max);
                self.set(def.key, &trim(v));
            }
        }
        if def.key == "pov" {
            self.pov_said();
        }
    }

    /// A slider set from the mouse at `x`.
    fn slide_to(&mut self, s: usize, x: f32) {
        let Some(w) = self.widgets.iter().find(|w| w.a == Accion::Ajuste(s)) else { return };
        let r = w.r;
        self.personalize(pantallas::DEFS[s].key);
        if let pantallas::Tipo::Range { min, max, step, .. } = pantallas::DEFS[s].tipo {
            let w = Widget { r, a: Accion::Ajuste(s) };
            let k = ((x - w.r.left) / (w.r.right - w.r.left).max(1.0)).clamp(0.0, 1.0);
            let v = min + ((k * (max - min)) / step).round() * step;
            self.set(pantallas::DEFS[s].key, &trim(v.clamp(min, max)));
        }
    }

    fn pov_said(&mut self) {
        if self.ajustes.on("pov") {
            self.say("Primera persona activada: la cámara cambia en cuanto vuelvas a la partida.", false);
        } else {
            self.say("Primera persona desactivada: vuelve la cámara en tercera persona.", false);
        }
    }

    pub(super) fn activate(&mut self, a: Accion) {
        match a {
            Accion::Opcion(i) => {
                self.activo = i;
                match (self.pausa, i) {
                    (false, 0) => self.go(Pantalla::Continuar),
                    (false, 1) => self.go(Pantalla::Historia),
                    (false, 2) | (true, 3) => self.go(Pantalla::Ajustes),
                    (false, _) => self.go(Pantalla::Salir),
                    (true, 0) => self.resume(),
                    (true, 1) => self.go(Pantalla::Guardar),
                    (true, 2) => {
                        let v = if self.ajustes.on("pov") { "0" } else { "1" };
                        self.set("pov", v);
                        self.pov_said();
                    }
                    (true, _) => self.go(Pantalla::SalirPartida),
                }
            }
            Accion::Volver => self.back(),
            Accion::Comenzar => self.start(None, true),
            Accion::Partida(i) => {
                if self.partida == i {
                    self.activate(Accion::Cargar);
                } else {
                    self.partida = i;
                }
            }
            Accion::Cargar => {
                if self.partidas.is_empty() {
                    self.go(Pantalla::Historia);
                } else {
                    let id = self.partidas.get(self.partida).and_then(|p| p.id.clone());
                    self.start(id, false);
                }
            }
            Accion::Tab(t) => {
                self.tab = t;
            }
            Accion::Ajuste(s) => match pantallas::DEFS[s].tipo {
                pantallas::Tipo::Toggle => {
                    let on = self.ajustes.on(pantallas::DEFS[s].key);
                    self.adjust(s, if on { -1 } else { 1 });
                }
                pantallas::Tipo::Choice(_) => self.adjust(s, 1),
                pantallas::Tipo::Range { .. } => {}
            },
            Accion::Restaurar => {
                let mut fresh = Ajustes::defaults();
                for key in ["ui_escala", "ui_movimiento", "ui_contraste"] {
                    fresh.set(key, self.ajustes.get(key));
                }
                self.ajustes = fresh;
                if let Err(e) = self.ajustes.save(&self.ajustes_file, &self.live_file) {
                    self.say(format!("No se pudieron guardar los ajustes: {e}"), true);
                } else {
                    self.say("Valores restaurados", false);
                }
            }
            Accion::SalirNexo => {
                self.cerrando_texto = ("Hasta\npronto.", "La costa seguirá aquí cuando vuelvas.");
                self.quit = true;
            }
            Accion::GuardarAhora => match partidas::guardar(&self.root, "guardada") {
                Ok(_) => {
                    self.save_result = Some(("Copia guardada · la encontrarás en Continuar".into(), false));
                    self.partidas = partidas::list(&self.root);
                }
                Err(e) => self.save_result = Some((e, true)),
            },
            Accion::Shaders => {
                if self.juego.running() {
                    self.say("Cierra la partida para actualizar la caché de shaders.", true);
                } else {
                    match crate::juego::Precarga::start(
                        &self.root,
                        self.ajustes.get("desbordes"),
                        self.ajustes.get("m_profundidad_temprana"),
                        self.ajustes.on("trazado_rayos") || self.ajustes.get("preset") == "rt",
                    ) {
                        Ok(p) => {
                            self.precarga = Some(p);
                            self.go(Pantalla::Shaders);
                        }
                        Err(e) => self.say(e, true),
                    }
                }
            }
            Accion::SalirMenu => {
                self.cerrando_texto = ("Hasta\nla próxima.", "Cerrando la partida y volviendo al menú principal…");
                self.al_escritorio = false;
                self.go(Pantalla::Cerrando);
                self.juego.close();
            }
            Accion::SalirEscritorio => {
                self.cerrando_texto = ("Hasta\npronto.", "Cerrando la partida…");
                self.al_escritorio = true;
                self.go(Pantalla::Cerrando);
                self.juego.close();
            }
        }
    }

    /// The game: a new one, the saves in use (`None`), or a copy.
    fn start(&mut self, copy: Option<String>, new_game: bool) {
        let prepared = if new_game {
            partidas::nueva(&self.root)
        } else if let Some(id) = &copy {
            partidas::cargar(&self.root, id)
        } else {
            Ok(())
        };
        if let Err(e) = prepared {
            self.say(e, true);
            return;
        }
        self.go(Pantalla::Cargando);
        if let Err(e) = self.juego.start(&self.root, &self.ajustes, &self.live_file) {
            self.say(e, true);
            self.go(Pantalla::Inicio);
        }
    }

    /// Back to the game from the pause menu.
    fn resume(&mut self) {
        self.hand_to_game();
        self.juego.hold_pause(Duration::from_millis(900));
    }

    /// The pads drive the menus whenever they are shown (called only then),
    /// whether or not Windows gave their window the foreground: the engine
    /// keeps the pad from the game meanwhile ([`crate::win::MenusEvent`]). Over
    /// the game, the pause shown without the foreground left the pad with no
    /// reader at all (run 220457). Xbox pads (XInput, the first one connected)
    /// and HID ones ([`hidpad`]).
    fn pad(&mut self) {
        // SAFETY: plain query.
        let in_front = unsafe { GetForegroundWindow() } == self.hwnd;
        if self.pad_front_said != Some(in_front) {
            self.pad_front_said = Some(in_front);
            registro::line(if in_front {
                "el mando mueve los menús (su ventana delante)".to_string()
            } else {
                format!("el mando mueve los menús sin su ventana delante (delante: {})", crate::win::foreground_owner())
            });
        }
        let mut state = XINPUT_STATE::default();
        let mut found = None;
        let mut slot = None;
        for user in 0..4 {
            // SAFETY: plain query into our struct.
            if unsafe { XInputGetState(user, &mut state) } == 0 {
                found = Some(state.Gamepad);
                slot = Some(user);
                break;
            }
        }
        if self.xinput_said != Some(slot) {
            self.xinput_said = Some(slot);
            registro::line(match slot {
                Some(user) => format!("XInput: mando en la ranura {user}"),
                None => "XInput: ningún mando".to_string(),
            });
        }
        // A HID pad too (a Switch Pro or generic pad): its buttons whenever the
        // XInput pad has none down, so a pad XInput lists but nobody presses (a
        // remapper's, a virtual one) does not hide it, as it did when the HID pad
        // was read only without any XInput pad.
        let hid = self.hid.state();
        if found.is_none() && hid.is_none() {
            return;
        }
        let pad = found.unwrap_or_default();
        let buttons = if pad.wButtons.0 != 0 { pad.wButtons.0 } else { hid.map_or(0, |h| h.0) };
        let pressed = buttons & !self.pad_prev;
        self.pad_prev = buttons;
        let axis = |v: i16| if v > 16000 { 1i8 } else if v < -16000 { -1 } else { 0 };
        let (hx, hy) = hid.map_or((0, 0), |h| (h.1, h.2));
        let (ax, ay) = match (axis(pad.sThumbLX), axis(pad.sThumbLY)) {
            (0, 0) => (hx, hy),
            xinput => xinput,
        };
        let (px, py) = self.pad_axis_prev;
        self.pad_axis_prev = (ax, ay);
        // Just shown: what is already held (driving, from the game) is not a
        // press here; only what is pressed from now on.
        if std::mem::take(&mut self.pad_settle) {
            self.pad_repeat = None;
            return;
        }
        // What the pads give, each change, while the menus are up (R38: the pause
        // took no order in three runs; this says where they get lost). At most
        // 300 lines a run.
        static SAID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let now_state = (buttons, ax, ay);
        if now_state != self.pad_state_said && SAID.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 300 {
            self.pad_state_said = now_state;
            registro::line(format!(
                "mando: botones {buttons:#06x} eje ({ax}, {ay}) [XInput {:#06x}, HID {:?}] pantalla {:?} delante={}",
                pad.wButtons.0,
                hid,
                self.pantalla,
                // SAFETY: plain query.
                unsafe { GetForegroundWindow() } == self.hwnd
            ));
        }
        let fire = |cmd: Cmd, app: &mut App| {
            let from = if pad.wButtons.0 != 0 || (axis(pad.sThumbLX), axis(pad.sThumbLY)) != (0, 0) { "XInput" } else { "HID" };
            // Said as such on the screens that take no order ([`App::command`]):
            // the loading screen over the game's first frames wrote "orden
            // Accept" with the game in front (run 1429), which read as the
            // menus obeying the pad under the game. They did not, and the
            // engine keeps the pad from the game while they are up.
            let unheard = if matches!(app.pantalla, Pantalla::Cargando | Pantalla::Cerrando | Pantalla::Shaders) {
                " (sin efecto: esta pantalla no admite órdenes)"
            } else {
                ""
            };
            if !app.pad_used_said {
                app.pad_used_said = true;
                registro::line(format!("mando ({from}): primera orden en estos menús: {cmd:?}{unheard}"));
            } else if SAID.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 300 {
                registro::line(format!("mando ({from}): orden {cmd:?}{unheard}"));
            }
            // R38: one press of the Switch Pro gave Accept and, 28 ms later, Back
            // (run 121420), so each press undid itself: the opposite face button
            // within 150 ms of the other is left out.
            if matches!(cmd, Cmd::Accept | Cmd::Back) {
                let now = Instant::now();
                if let Some((last, at)) = app.face_last {
                    if last != cmd && now.duration_since(at) < Duration::from_millis(150) {
                        registro::line(format!("mando: {cmd:?} pegado a {last:?}: no cuenta"));
                        return;
                    }
                }
                app.face_last = Some((cmd, now));
            }
            app.command(cmd);
            app.pad_repeat = matches!(cmd, Cmd::Up | Cmd::Down | Cmd::Left | Cmd::Right).then(|| (cmd, Instant::now() + Duration::from_millis(380)));
        };
        for (mask, cmd) in [
            (XINPUT_GAMEPAD_DPAD_UP.0, Cmd::Up),
            (XINPUT_GAMEPAD_DPAD_DOWN.0, Cmd::Down),
            (XINPUT_GAMEPAD_DPAD_LEFT.0, Cmd::Left),
            (XINPUT_GAMEPAD_DPAD_RIGHT.0, Cmd::Right),
            (XINPUT_GAMEPAD_A.0, Cmd::Accept),
            (XINPUT_GAMEPAD_B.0, Cmd::Back),
            (XINPUT_GAMEPAD_LEFT_SHOULDER.0, Cmd::PrevTab),
            (XINPUT_GAMEPAD_RIGHT_SHOULDER.0, Cmd::NextTab),
            (XINPUT_GAMEPAD_START.0, Cmd::Start),
        ] {
            if pressed & mask != 0 {
                fire(cmd, self);
            }
        }
        if ay != py && ay != 0 {
            fire(if ay > 0 { Cmd::Up } else { Cmd::Down }, self);
        }
        if ax != px && ax != 0 {
            fire(if ax > 0 { Cmd::Right } else { Cmd::Left }, self);
        }
        // Held: repeated.
        let still = |cmd: Cmd| match cmd {
            Cmd::Up => buttons & XINPUT_GAMEPAD_DPAD_UP.0 != 0 || ay > 0,
            Cmd::Down => buttons & XINPUT_GAMEPAD_DPAD_DOWN.0 != 0 || ay < 0,
            Cmd::Left => buttons & XINPUT_GAMEPAD_DPAD_LEFT.0 != 0 || ax < 0,
            Cmd::Right => buttons & XINPUT_GAMEPAD_DPAD_RIGHT.0 != 0 || ax > 0,
            _ => false,
        };
        if let Some((cmd, at)) = self.pad_repeat {
            if !still(cmd) {
                self.pad_repeat = None;
            } else if Instant::now() >= at {
                self.command(cmd);
                self.pad_repeat = Some((cmd, Instant::now() + Duration::from_millis(110)));
            }
        }
    }

    fn render(&mut self) {
        // SAFETY: drawing on our target, begun and ended here.
        let result = unsafe {
            self.g.rt.BeginDraw();
            self.draw();
            self.g.rt.EndDraw(None, None)
        };
        if let Err(e) = result {
            if e.code() == D2DERR_RECREATE_TARGET {
                let mut r = RECT::default();
                // SAFETY: plain query of our window.
                unsafe {
                    let _ = GetClientRect(self.hwnd, &mut r);
                }
                if self.g.recreate(self.hwnd, (r.right - r.left) as u32, (r.bottom - r.top) as u32).is_ok() {
                    if let Ok(mark) = Mark::new(&self.g) {
                        self.mark = mark;
                    }
                    self.mundo.forget();
                }
            }
        }
    }
}

/// A number as the settings file keeps it.
fn trim(v: f32) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".into()
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::trim;

    #[test]
    fn numbers_are_kept_short() {
        assert_eq!(trim(0.06), "0.06");
        assert_eq!(trim(100.0), "100");
        assert_eq!(trim(0.0), "0");
        assert_eq!(trim(0.35), "0.35");
    }
}
