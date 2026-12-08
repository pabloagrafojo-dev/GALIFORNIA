//! The run's numbers on the picture, in every build (`VACA_PANEL=1`; off
//! by default; F3 or the settings menu shows and hides it while our window
//! has the focus; the time spent recording is counted in diagnostics builds
//! only): white
//! text on a black box in the upper left corner of what is shown, so that a
//! screenshot carries them, with what it costs itself on the submitting
//! thread. Made again twice a second from the counters of
//! the frame-rate line, memory and textures; a frame itself only copies the
//! box out of a buffer in the card's memory. Copied onto the swap chain's
//! buffer, behind the title's picture: saved frames and the frame recorder
//! see the title's own.

use std::sync::{Once, OnceLock};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_F3, VK_F7, VK_F8};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use super::estilo;
use super::font::colours;
use super::{Host, HostList, transition};

/// How often the numbers change.
const EVERY: Duration = Duration::from_millis(500);

/// A character's dots, and with the space beside and below it.
#[cfg(test)]
const GLYPH: (u32, u32) = (5, 7);
const CELL: (u32, u32) = (6, 9);
/// Characters in a line, lines, and the box's rim in dots.
const COLUMNS: u32 = 40;
const LINES: u32 = 13;
const RIM: u32 = 3;

/// Graphs under the text (FPS, the game's CPU, its memory, the card's
/// memory): each [`GRAPH`] dots high with [`GRAPH_GAP`] below, one sample a
/// dot across the box, the newest on the right (two minutes at [`EVERY`]).
const GRAPHS: u32 = 4;
const GRAPH: u32 = 16;
const GRAPH_GAP: u32 = 3;
const HISTORY: usize = (COLUMNS * CELL.0) as usize;

/// The texts are put into one of these in turn: the card reads the others,
/// at most half a second old.
const UPLOADS: usize = 4;

fn asked() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::switch::on("VACA_PANEL"))
}

/// Whether it is shown now.
pub(super) fn shown() -> &'static AtomicBool {
    static SHOWN: OnceLock<AtomicBool> = OnceLock::new();
    SHOWN.get_or_init(|| AtomicBool::new(asked()))
}

/// F3 was pressed since the last call, with one of our windows in front.
fn pressed() -> bool {
    static DOWN: AtomicBool = AtomicBool::new(false);
    // SAFETY: a plain query.
    let down = unsafe { GetAsyncKeyState(i32::from(VK_F3)) } < 0;
    if DOWN.swap(down, Ordering::Relaxed) || !down {
        return false;
    }
    let mut process = 0;
    // SAFETY: plain queries; room for the answer.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut process) };
    process == std::process::id()
}

/// The F3 key, gathered on a thread of its own every 10 ms: a frame lasts
/// 50 ms and more, and a short press would fall between two presents and
/// never toggle the panel (the settings menu's keys run on one for the
/// same reason).
fn watch_f3() {
    static WATCH: Once = Once::new();
    WATCH.call_once(|| {
        let _ = std::thread::Builder::new().name("panel keys".into()).spawn(|| loop {
            std::thread::sleep(Duration::from_millis(10));
            if pressed() {
                shown().fetch_xor(true, Ordering::Relaxed);
            }
        });
    });
}

/// F8 or F7 was pressed since the last call, with one of our windows in
/// front: the flush it asks for (`crate::resource::ask_flush`).
fn flush_pressed() -> Option<u8> {
    static DOWN: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
    let mut asked = None;
    let keys = [
        (VK_F8, crate::resource::FLUSH_SOFT),
        (VK_F7, crate::resource::FLUSH_HARD),
    ];
    for (was, (key, kind)) in DOWN.iter().zip(keys) {
        // SAFETY: a plain query.
        let down = unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
        if !was.swap(down, Ordering::Relaxed) && down {
            asked = Some(kind);
        }
    }
    let kind = asked?;
    let mut process = 0;
    // SAFETY: plain queries; room for the answer.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut process) };
    (process == std::process::id()).then_some(kind)
}

/// A box's characters in a line, and lines.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Shape {
    columns: u32,
    lines: u32,
    /// Graphs under the lines ([`GRAPHS`]).
    graphs: u32,
}

/// The numbers panel's box.
const PANEL: Shape = Shape { columns: COLUMNS, lines: LINES, graphs: GRAPHS };

/// The box's size in pixels, a dot being `scale` of them each way.
const fn size(shape: Shape, scale: u32) -> (u32, u32) {
    (
        (shape.columns * CELL.0 + 2 * RIM) * scale,
        (shape.lines * CELL.1 + shape.graphs * (GRAPH + GRAPH_GAP) + 2 * RIM) * scale,
    )
}

/// Pixels to a dot for a picture that high: a 720-line screenshot of it
/// shows one and a third.
fn scale(height: u32) -> u32 {
    (height / 540).max(1)
}

/// The box as rows of `pitch` bytes (`estilo`): its lines, the first as a
/// title, and the stats panel's graphs with their names, latest values and
/// scales (the samples: FPS of 60, the game's CPU, its memory of the PC's,
/// the card's memory of its budget, as [`Panel::sample`] keeps them).
fn painted(lines: &[String], graphs: &[Vec<f32>], shape: Shape, scale: u32, formato: estilo::Formato, pitch: usize) -> Vec<u8> {
    let of = |i: usize| graphs.get(i).map_or(&[][..], Vec::as_slice);
    let last = |i: usize| of(i).last().copied().unwrap_or(0.0);
    let pct = |v: f32| format!("{:.0}%", v * 100.0);
    let all = [
        estilo::Grafica { muestras: of(0), nombre: "FPS", valor: format!("{:.1}", last(0) * 60.0), escala: "", color: 0x77e1dc, referencia: Some((0.5, "30 FPS")) },
        estilo::Grafica { muestras: of(1), nombre: "CPU DEL JUEGO", valor: pct(last(1)), escala: "0-100%", color: 0xff4e9b, referencia: None },
        estilo::Grafica { muestras: of(2), nombre: "RAM DEL JUEGO", valor: format!("{} DEL PC", pct(last(2))), escala: "0-100%", color: 0xffad75, referencia: None },
        estilo::Grafica { muestras: of(3), nombre: "MEMORIA DE VIDEO", valor: pct(last(3)), escala: "0-100%", color: 0x9b7bff, referencia: None },
    ];
    let named: Vec<estilo::Grafica> = all.into_iter().take(shape.graphs as usize).collect();
    let caja = estilo::Caja {
        lineas: lines,
        columnas: shape.columns,
        filas: shape.lines,
        borde: RIM,
        graficas: &named,
        alto_grafica: GRAPH,
        hueco_grafica: GRAPH_GAP,
        visible: (shape.columns, shape.lines),
        titulo: true,
        menu: false,
    };
    estilo::pintar(&caja, scale, formato, pitch)
}

/// The counters read for it. They grow, and go back to 0 with the frame-rate
/// line (right behind a look of ours).
#[derive(Clone, Copy, Default)]
struct Counters([u64; COUNTERS]);

const COUNTERS: usize = 11;

impl Counters {
    fn now() -> Counters {
        use super::{CARD_CLOCK_US, COPY_BACK, PREPARING};
        #[cfg(feature = "diagnostics")]
        let recording = crate::copystat::peek(crate::copystat::C::RecordNs);
        #[cfg(not(feature = "diagnostics"))]
        let recording = 0;
        let get = |a: &std::sync::atomic::AtomicU64| a.load(Ordering::Relaxed);
        Counters([
            super::worked(),
            get(&CARD_CLOCK_US[0]),
            get(&CARD_CLOCK_US[1]),
            get(&CARD_CLOCK_US[2]),
            get(&PREPARING[3]),
            get(&COPY_BACK[0]),
            get(&COPY_BACK[1]),
            get(&crate::shadow::CARD_STATS[0]),
            crate::draw::dropped_now(),
            recording,
            crate::draw::drawn(),
        ])
    }

    /// What came since `before`, per frame.
    fn since(self, before: Counters, frames: f64) -> [f64; COUNTERS] {
        let mut out = [0.0; COUNTERS];
        for (i, out) in out.iter_mut().enumerate() {
            let (was, is) = (before.0[i], self.0[i]);
            *out = if is >= was { is - was } else { is } as f64 / frames;
        }
        out
    }
}

/// The process's memory in bytes: in physical memory, and committed
/// (private bytes).
pub(super) fn process_memory() -> (u64, u64) {
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut c = PROCESS_MEMORY_COUNTERS {
        cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: our own process and a sized structure.
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    (c.WorkingSetSize as u64, c.PagefileUsage as u64)
}

/// The PC's memory in bytes: physical free and in all, and what is left to
/// commit before the system's limit.
fn pc_memory() -> (u64, u64, u64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: plain data the call fills in.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: a sized structure.
    unsafe { GlobalMemoryStatusEx(&mut m) };
    (m.ullAvailPhys, m.ullTotalPhys, m.ullAvailPageFile)
}

/// CPU time in 100 ns units: this process's (kernel and user), and the
/// whole PC's idle and busy-or-idle (kernel, which holds idle, and user).
fn cpu_times() -> (u64, u64, u64) {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes, GetSystemTimes};
    let t = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    let z = || FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut created, mut exited, mut kernel, mut user) = (z(), z(), z(), z());
    // SAFETY: our own process; room for the answers.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) };
    let (mut idle, mut sys_kernel, mut sys_user) = (z(), z(), z());
    // SAFETY: room for the answers.
    unsafe { GetSystemTimes(&mut idle, &mut sys_kernel, &mut sys_user) };
    (t(kernel) + t(user), t(idle), t(sys_kernel) + t(sys_user))
}

/// The game's and the PC's CPU use in percent between two [`cpu_times`]
/// `seconds` apart on `cores` logical processors.
fn cpu_percent(before: (u64, u64, u64), now: (u64, u64, u64), seconds: f64, cores: f64) -> (f64, f64) {
    let ours = now.0.saturating_sub(before.0) as f64 / 1e7;
    let game = 100.0 * ours / (seconds * cores).max(1e-9);
    let (idle, all) = (now.1.saturating_sub(before.1) as f64, now.2.saturating_sub(before.2) as f64);
    let pc = if all > 0.0 { 100.0 * (all - idle) / all } else { 0.0 };
    (game.clamp(0.0, 100.0), pc.clamp(0.0, 100.0))
}

/// What the panel says of the PC beside the run's counters.
#[derive(Clone, Copy, Default)]
struct Pc {
    cpu_game: f64,
    cpu_pc: f64,
    free: u64,
    total: u64,
    commit_left: u64,
}

/// The lines of [`Pc`].
fn pc_lines(pc: Pc) -> [String; 2] {
    let gb = |bytes: u64| bytes as f64 / (1u64 << 30) as f64;
    [
        format!("CPU GAME {:.0}%  PC {:.0}%", pc.cpu_game, pc.cpu_pc),
        format!("FREE RAM {:.1}/{:.0} GB  COMMIT LEFT {:.1}", gb(pc.free), gb(pc.total), gb(pc.commit_left)),
    ]
}

/// The line that names the graphs, top to bottom.
const LEGEND: &str = "GRAPHS 2 MIN: FPS/60 CPU RAM/PC VRAM";

/// Show the applied mode and, when the backend reports it, the last present count.
fn generated(fps: f64, reading: crate::streamline::FramegenReading) -> String {
    use crate::streamline::FramegenReading;
    match reading {
        FramegenReading::Off => "FRAME GEN OFF".to_owned(),
        FramegenReading::Dlss(None) => "FRAME GEN ON  WAITING FOR PRESENT".to_owned(),
        FramegenReading::Dlss(Some(per)) => {
            format!("FRAME GEN ON {per}X  SHOWN {:.1} FPS", fps * f64::from(per))
        }
        FramegenReading::Fsr => "FSR 3 FRAME GEN ON  TARGET 2X".to_owned(),
    }
}

/// The upscaling line: DLSS's mode and preset, or that the title's own
/// upscaling runs.
fn upscaler(dlss: Option<(&str, Option<char>)>) -> String {
    match dlss {
        Some((mode, Some(preset))) => format!("DLSS {mode}  PRESET {preset}").to_uppercase(),
        Some((mode, None)) => format!("DLSS {mode}").to_uppercase(),
        None => "DLSS OFF  THE TITLE UPSCALES".to_owned(),
    }
}

/// The text. `c`: [`Counters`] per frame, `ms` a frame's time, `worst` the
/// longest frame's, `cost` what this takes of a frame, in microseconds,
/// `output` the picture's size.
fn text(c: &[f64; COUNTERS], ms: f64, worst: f64, cost: f64, pc: Pc, output: (u32, u32), host: &Host) -> Vec<String> {
    let gb = |bytes: u64| bytes as f64 / (1u64 << 30) as f64;
    let (_, private) = process_memory();
    let [budget, used, _, shared] = host.video_memory().unwrap_or_default();
    let idle = (c[1] / 1e3).min(ms);
    let fps = 1e3 / ms.max(0.001);
    let console = match crate::console::current() {
        crate::console::Console::SeriesS => "SERIES S",
        crate::console::Console::SeriesX => "SERIES X",
    };
    let dlss = crate::streamline::upscaled_lately();
    let size = |[w, h]: [u32; 2]| format!("{w}X{h}");
    let picture = match dlss {
        Some((_, scene, out, _)) => format!("SCENE {}  OUTPUT {}", size(scene), size(out)),
        None => format!("OUTPUT {}", size([output.0, output.1])),
    };
    // Which ray tracing runs: the card's own (DXR, `VACA_HW_RT=1`), ours
    // in shaders (`VACA_BVH_BUILDER=1`), or none.
    let rays = if crate::hwrt::active() {
        "RAY TRACING HARDWARE (DXR)"
    } else if std::env::var_os("VACA_BVH_BUILDER").is_some_and(|v| v == "1") {
        "RAY TRACING SOFTWARE"
    } else {
        "RAY TRACING OFF"
    };
    let [cpu, free] = pc_lines(pc);
    vec![
        format!("FPS {fps:.1}  FRAME {ms:.1} MS  LONGEST {worst:.0}"),
        format!("{console}  BUILD {}", env!("VACA_BUILD")).to_uppercase(),
        picture,
        upscaler(dlss.map(|(mode, _, _, preset)| (mode, preset))),
        generated(fps, crate::streamline::framegen_reading()),
        rays.to_owned(),
        format!("GPU BUSY {:.1} MS  WAITS FOR GPU {:.1}", ms - idle, c[3] / 1e3),
        format!("DRAWS {:.0}  DROPPED {:.0}", c[10], c[8]),
        format!("RAM {:.1} GB", gb(private)),
        format!("VRAM {:.1}/{:.1} GB  SHARED {:.1}", gb(used), gb(budget), gb(shared)),
        cpu,
        free,
        format!("THIS PANEL {:.0} US A FRAME", cost),
        LEGEND.to_owned(),
    ]
}

/// The buffers of a box that size and format.
struct Buffers {
    shape: Shape,
    format: DXGI_FORMAT,
    scale: u32,
    pitch: u32,
    uploads: Vec<(ID3D12Resource, *mut u8)>,
    card: ID3D12Resource,
    /// The upload written last.
    turn: usize,
    /// It is not in the card's buffer yet.
    fresh: bool,
}

// SAFETY: free-threaded resources, and memory only written under the presenter's lock.
unsafe impl Send for Buffers {}

impl Buffers {
    fn new(host: &Host, shape: Shape, format: DXGI_FORMAT, scale: u32) -> Option<Buffers> {
        let (width, height) = size(shape, scale);
        let pitch = (width * colours(format)?[0].len() as u32).next_multiple_of(256);
        let bytes = u64::from(pitch) * u64::from(height);
        let uploads = (0..UPLOADS).map(|_| host.upload_buffer(bytes)).collect::<Option<Vec<_>>>()?;
        let heap = D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_DEFAULT,
            ..Default::default()
        };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: bytes,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let mut card: Option<ID3D12Resource> = None;
        // SAFETY: plain creation of a buffer.
        unsafe {
            host.device
                .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut card)
                .ok()?;
        }
        Some(Buffers { shape, format, scale, pitch, uploads, card: card?, turn: 0, fresh: false })
    }

    fn write(&mut self, lines: &[String], graphs: &[Vec<f32>]) {
        let Some(formato) = super::font::formato(self.format) else { return };
        let picture = painted(lines, graphs, self.shape, self.scale, formato, self.pitch as usize);
        self.turn = (self.turn + 1) % UPLOADS;
        // SAFETY: a mapped upload buffer of the picture's size, which the card read a second or more ago.
        unsafe { std::ptr::copy_nonoverlapping(picture.as_ptr(), self.uploads[self.turn].1, picture.len()) };
        self.fresh = true;
    }

    /// Records the copy of the box onto `back` (of `width` x `height`, in the
    /// state to be copied into), its upper left corner at `at`.
    fn copy(&mut self, list: &ID3D12GraphicsCommandList, back: &ID3D12Resource, at: (u32, u32), (width, height): (u32, u32)) {
        let (w, h) = size(self.shape, self.scale);
        if at.0 >= width || at.1 >= height {
            return;
        }
        // SAFETY: an open list and live resources; the box lies within both.
        unsafe {
            if std::mem::take(&mut self.fresh) {
                list.CopyResource(&self.card, &self.uploads[self.turn].0);
                crate::barstat::rb(list, &[transition(&self.card, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            }
            let from = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(&self.card),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: 0,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                            Format: self.format,
                            Width: w,
                            Height: h,
                            Depth: 1,
                            RowPitch: self.pitch,
                        },
                    },
                },
            };
            let to = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(back),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            let part = D3D12_BOX { left: 0, top: 0, front: 0, right: w.min(width - at.0), bottom: h.min(height - at.1), back: 1 };
            list.CopyTextureRegion(&to, at.0, at.1, 0, &from, Some(&part));
        }
    }
}

/// The panel of a presenter.
pub(super) struct Panel {
    since: Instant,
    frames: u32,
    last: Instant,
    worst: f64,
    /// What this took since the last text.
    cost: Duration,
    before: Counters,
    lines: Vec<String>,
    changed: bool,
    buffers: Option<Buffers>,
    failed: bool,
    /// The picture the failed buffers were for: a change of it tries again.
    failed_at: Option<(DXGI_FORMAT, u32)>,
    /// The picture's size, as the last draw had it.
    output: (u32, u32),
    /// The graphs' samples, 0 to 1 of their scales ([`GRAPHS`]).
    history: Vec<Vec<f32>>,
    /// [`cpu_times`] at the last text, and when.
    cpu: Option<((u64, u64, u64), Instant)>,
}

impl Panel {
    pub(super) fn new() -> Panel {
        watch_f3();
        let now = Instant::now();
        Panel {
            since: now,
            frames: 0,
            last: now,
            worst: 0.0,
            cost: Duration::ZERO,
            before: Counters::default(),
            lines: Vec::new(),
            changed: false,
            buffers: None,
            failed: false,
            failed_at: None,
            output: (0, 0),
            history: vec![Vec::new(); GRAPHS as usize],
            cpu: None,
        }
    }

    /// The PC's numbers now, and a sample for each graph.
    fn sample(&mut self, fps: f64, host: &Host) -> Pc {
        let now = (cpu_times(), Instant::now());
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        let (cpu_game, cpu_pc) = match self.cpu.replace(now) {
            Some((before, at)) => cpu_percent(before, now.0, (now.1 - at).as_secs_f64(), cores),
            None => (0.0, 0.0),
        };
        let (free, total, commit_left) = pc_memory();
        let (_, private) = process_memory();
        let [budget, used, ..] = host.video_memory().unwrap_or_default();
        let ratio = |a: u64, b: u64| if b == 0 { 0.0 } else { a as f32 / b as f32 };
        let samples = [(fps / 60.0) as f32, (cpu_game / 100.0) as f32, ratio(private, total), ratio(used, budget)];
        for (graph, sample) in self.history.iter_mut().zip(samples) {
            if graph.len() == HISTORY {
                graph.remove(0);
            }
            graph.push(sample);
        }
        Pc { cpu_game, cpu_pc, free, total, commit_left }
    }

    /// A frame was presented; `line`: the counters go back to 0 right behind
    /// this call. (Not shown it asks for the key's state and no more.)
    pub(super) fn frame(&mut self, line: bool) {
        if let Some(kind) = flush_pressed() {
            crate::resource::ask_flush(kind);
        }
        if !shown().load(Ordering::Relaxed) {
            self.frames = 0;
            return;
        }
        let now = Instant::now();
        if self.frames == 0 {
            // Shown from here on, whatever the hidden gap was: a window
            // that keeps it in `since` and `last` prints the gap as a
            // frame time (the panel re-shown within a second printed
            // about a second a frame) and spreads the counters over it.
            (self.since, self.last, self.worst, self.before) = (now, now, 0.0, Counters::now());
        }
        self.frames += 1;
        self.worst = self.worst.max((now - self.last).as_secs_f64() * 1e3);
        self.last = now;
        let elapsed = now - self.since;
        if elapsed < EVERY && !(line && elapsed * 2 >= EVERY) {
            return;
        }
        let Some(host) = super::host() else { return };
        let frames = f64::from(self.frames);
        let counters = Counters::now();
        let c = counters.since(self.before, frames);
        self.before = counters;
        let cost = self.cost.as_secs_f64() * 1e6 / frames;
        let ms = elapsed.as_secs_f64() * 1e3 / frames;
        let pc = self.sample(1e3 / ms.max(0.001), host);
        self.lines = text(&c, ms, self.worst, cost, pc, self.output, host);
        self.changed = true;
        (self.since, self.frames, self.worst) = (now, 0, 0.0);
        self.cost = now.elapsed();
    }

    /// Records the copy of the box onto `back`, a buffer of the swap chain of
    /// that size and format in the state to be copied into.
    pub(super) fn draw(
        &mut self,
        host: &Host,
        list: &HostList,
        back: &ID3D12Resource,
        (width, height): (u32, u32),
        format: DXGI_FORMAT,
    ) {
        // A failed making of the buffers gives up on this picture only: a
        // resize (or a format change) tries again.
        let scale = scale(height);
        if self.failed && self.failed_at == Some((format, scale)) {
            return;
        }
        if !shown().load(Ordering::Relaxed) || self.lines.is_empty() {
            return;
        }
        let began = Instant::now();
        self.output = (width, height);
        // Not the title's: the frame recorder leaves it out.
        #[cfg(feature = "diagnostics")]
        let _ours = crate::replay::record::unrecorded();
        if self.buffers.as_ref().is_none_or(|b| (b.format, b.scale) != (format, scale)) {
            // (What the card may still read stays: a picture's size changes once or twice in a run.)
            std::mem::forget(self.buffers.take());
            self.buffers = Buffers::new(host, PANEL, format, scale);
            self.failed = self.buffers.is_none();
            self.failed_at = self.failed.then_some((format, scale));
            self.changed = true;
        }
        let Some(buffers) = &mut self.buffers else { return };
        if std::mem::take(&mut self.changed) {
            buffers.write(&self.lines, &self.history);
        }
        buffers.copy(&list.list, back, (0, 0), (width, height));
        self.cost += began.elapsed();
    }
}

/// How long the start's notice stays.
const NOTICE_FOR: Duration = Duration::from_secs(30);
/// The longest notice line, in characters.
const NOTICE_COLUMNS: u32 = 52;

/// What this card does for frame generation, said at the top of the picture
/// for the first [`NOTICE_FOR`] of a run (`crate::streamline::notice`); in
/// every build, nothing without a notice.
pub(super) struct Notice {
    lines: Vec<String>,
    shape: Shape,
    since: Option<Instant>,
    buffers: Option<Buffers>,
    written: bool,
    done: bool,
}

impl Notice {
    pub(super) fn new() -> Notice {
        // The first start of a new vaca.exe says first that it restarts by itself (menu.rs).
        let warmup = super::menu::warmup_seconds().map(super::menu::warmup_notice).unwrap_or_default();
        // What the start itself has to say comes before both, with an empty line after it.
        let mut start = crate::start_notice::lines();
        if !start.is_empty() {
            start.push(String::new());
        }
        let mut lines: Vec<String> =
            start.into_iter().chain(warmup).chain(crate::streamline::notice()).map(|l| l.to_ascii_uppercase()).collect();
        // R38: started by GALIFORNIA, nothing of the old engine's start notice on
        // the screen (the card, the F1 menu's frame generation): its menus say
        // what matters and the log keeps the rest.
        if std::env::var_os("VACA_GALIFORNIA_PAUSE").is_some_and(|v| v == "1") {
            for line in &lines {
                if !line.is_empty() {
                    tracing::info!(line = %line, "start notice, not shown under GALIFORNIA");
                }
            }
            lines.clear();
        }
        let columns = lines.iter().map(|l| l.len() as u32).max().unwrap_or(0).min(NOTICE_COLUMNS);
        let shape = Shape { columns, lines: lines.len() as u32, graphs: 0 };
        Notice { done: lines.is_empty(), lines, shape, since: None, buffers: None, written: false }
    }

    /// Records the copy of the notice onto `back` (as [`Panel::draw`]), at
    /// the top in the middle, while it is due.
    pub(super) fn draw(&mut self, host: &Host, list: &HostList, back: &ID3D12Resource, (width, height): (u32, u32), format: DXGI_FORMAT) {
        if self.done {
            return;
        }
        let since = *self.since.get_or_insert_with(Instant::now);
        if since.elapsed() > NOTICE_FOR {
            // (Its buffers stay: the card may still read them.)
            std::mem::forget(self.buffers.take());
            self.done = true;
            return;
        }
        #[cfg(feature = "diagnostics")]
        let _ours = crate::replay::record::unrecorded();
        let scale = scale(height);
        if self.buffers.as_ref().is_none_or(|b| (b.format, b.scale) != (format, scale)) {
            std::mem::forget(self.buffers.take());
            self.buffers = Buffers::new(host, self.shape, format, scale);
            self.written = false;
            if self.buffers.is_none() {
                self.done = true;
                return;
            }
        }
        let Some(buffers) = &mut self.buffers else { return };
        if !std::mem::replace(&mut self.written, true) {
            buffers.write(&self.lines, &[]);
        }
        let (w, _) = size(self.shape, scale);
        let at = (width.saturating_sub(w) / 2, 24 * scale);
        buffers.copy(&list.list, back, at, (width, height));
    }
}

/// Whether the performance explainer is shown (`VACA_ADVISOR=1`; the settings menu's
/// "WHAT LIMITS FPS" changes it).
pub(super) fn advisor_shown() -> &'static AtomicBool {
    static SHOWN: OnceLock<AtomicBool> = OnceLock::new();
    SHOWN.get_or_init(|| AtomicBool::new(crate::switch::on("VACA_ADVISOR")))
}

/// The explainer's box: what holds the frame rate back now, and what helps.
const ADVISOR: Shape = Shape { columns: 68, lines: 9, graphs: 0 };
/// The lines [`advice`] may fill; the last two are the first start's ([`FIRST_START`]).
const ADVICE_LINES: usize = 7;

/// F2 was pressed since the last call, with one of our windows in front: the explainer is
/// shown or hidden.
fn f2_pressed() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_F2;
    static DOWN: AtomicBool = AtomicBool::new(false);
    // SAFETY: a plain query.
    let down = unsafe { GetAsyncKeyState(i32::from(VK_F2)) } < 0;
    if DOWN.swap(down, Ordering::Relaxed) || !down {
        return false;
    }
    let mut process = 0;
    // SAFETY: plain queries; room for the answer.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut process) };
    process == std::process::id()
}

/// How long the explainer is shown on the first start of a build, whether it is asked for.
const FIRST_START_FOR: Duration = Duration::from_secs(60);
/// What it says then, below the advice.
const FIRST_START: [&str; 2] = [
    "SHOWN FOR 1 MINUTE ON THE FIRST START OF A NEW BUILD, TO SAY WHAT",
    "THE GAME IS DOING. KEEP IT ON: F2, OR F1 > WHAT LIMITS FPS (F2)",
];

/// Whether this is the first start of this build here: its mark
/// (`%LOCALAPPDATA%\vaca\advisor-shown\<build>`) is written now, so the next start is not.
/// Only with `VACA_ADVISOR_FIRST=1`: by itself the explainer is not shown (2026-12-08: a
/// player who had not asked for any overlay got the box and its F2 hint at the first start
/// of every new build).
fn first_start_of_build() -> bool {
    if std::env::var_os("VACA_ADVISOR_FIRST").is_none_or(|v| v != "1") {
        return false;
    }
    let Some(home) = std::env::var_os("LOCALAPPDATA") else { return false };
    let build: String = env!("VACA_BUILD").chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect();
    let mark = std::path::Path::new(&home).join("vaca").join("advisor-shown").join(build);
    if mark.exists() {
        return false;
    }
    let _ = std::fs::create_dir_all(mark.parent().unwrap_or(&mark));
    // (Unwritten, it is shown again at the next start: no harm.)
    let _ = std::fs::write(&mark, "the performance explainer was shown on this build's first start\r\n");
    true
}

/// What a half second of play said, for [`advice`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sample {
    fps: f64,
    /// A frame's time, the card's busy part of it and the submitting thread's wait for the card.
    ms: f64,
    gpu_ms: f64,
    wait_ms: f64,
    /// Pipelines being made, and draws a frame skipped for want of one.
    making: u64,
    dropped: f64,
    /// Video memory in use and the budget, in GB.
    vram: f64,
    budget: f64,
    /// The frame rate cap (0: none), ray tracing, the upscaler's mode, frame generation's factor.
    cap: f64,
    rays: bool,
    dlss: Option<&'static str>,
    framegen: u32,
}

/// The explainer's lines for `s`: a headline, then each cause with what helps.
fn advice(s: &Sample) -> Vec<String> {
    let mut out = vec![format!("{:.0} FPS  ({:.1} MS PER FRAME)", s.fps, s.ms)];
    let mut add = |what: String, help: &str| {
        if out.len() + 2 <= ADVICE_LINES {
            out.push(what);
            out.push(format!("  TRY: {help}"));
        }
    };
    let capped = s.cap > 0.0 && s.fps >= s.cap * 0.95;
    let gpu = s.gpu_ms >= s.ms * 0.85 || s.wait_ms >= s.ms * 0.25;
    let gpu_help = if s.rays {
        "TURN OFF RAY TRACING IN F1, OR PICK A LOWER DLSS MODE"
    } else if matches!(s.dlss, Some("quality" | "dlaa") | None) {
        "SET DLSS TO BALANCED OR PERFORMANCE IN F1"
    } else if s.framegen < 2 {
        "TURN ON FRAME GENERATION IN F1"
    } else {
        "PICK A LOWER DLSS MODE OR A SMALLER RESOLUTION"
    };
    let gpu_line = |lead: &str| format!("{lead}: YOUR GPU IS FULLY BUSY ({:.0} OF EVERY {:.0} MS)", s.gpu_ms, s.ms);
    if s.making > 0 {
        // The processor is making them: what it says of the CPU then is the compiling.
        add(
            format!("LIMIT: {} SHADERS STILL COMPILING (STUTTER, MISSING OBJECTS)", s.making),
            "WAIT, IT CLEARS BY ITSELF. RUN THE PRELOAD BEFORE PLAYING",
        );
        if gpu {
            add(gpu_line("ALSO"), gpu_help);
        }
    } else if capped {
        add(format!("LIMIT: THE FRAME RATE CAP ({:.0} FPS)", s.cap), "RAISE FRAME RATE CAP IN F1");
    } else if gpu {
        add(gpu_line("LIMIT"), gpu_help);
    } else {
        let help = if s.framegen < 2 {
            "TURN ON FRAME GENERATION IN F1. LOWER GRAPHICS WILL NOT HELP"
        } else {
            "CLOSE BACKGROUND APPS. LOWER GRAPHICS WILL NOT HELP"
        };
        let idle = (s.ms - s.gpu_ms).max(0.0);
        add(format!("LIMIT: YOUR CPU (THE GPU WAITS {idle:.0} OF EVERY {:.0} MS)", s.ms), help);
    }
    if s.budget > 0.0 && s.vram >= s.budget * 0.97 {
        add(
            format!("ALSO: VIDEO MEMORY IS FULL ({:.1} OF {:.1} GB)", s.vram, s.budget),
            "A LOWER DLSS MODE, OR CLOSE APPS THAT USE THE GPU",
        );
    }
    if s.making == 0 && s.dropped >= 1.0 {
        add(
            format!("NOTE: {:.0} DRAWS SKIPPED, THEIR SHADERS CANNOT BE CONVERTED YET", s.dropped),
            "NOTHING ON YOUR SIDE. A LATER BUILD FIXES THESE",
        );
    }
    out
}

/// The explainer at the top in the middle (`VACA_ADVISOR=1`, or F1): what limits the frame
/// rate now (shaders being made, video memory, the card, the processor or the cap) and what
/// helps, made again twice a second from the stats panel's counters.
pub(super) struct Advisor {
    since: Instant,
    frames: u32,
    before: Counters,
    lines: Vec<String>,
    changed: bool,
    buffers: Option<Buffers>,
    failed: bool,
    /// The first start of this build ([`first_start_of_build`]): shown for [`FIRST_START_FOR`]
    /// from when it is first drawn, whether it is asked for.
    first: bool,
    first_since: Option<Instant>,
}

impl Advisor {
    /// Whether it is shown now: asked for, or the first start's minute.
    fn on(&self) -> bool {
        advisor_shown().load(Ordering::Relaxed) || self.first
    }

    pub(super) fn new() -> Advisor {
        Advisor {
            since: Instant::now(),
            frames: 0,
            before: Counters::default(),
            lines: Vec::new(),
            changed: false,
            buffers: None,
            failed: false,
            first: first_start_of_build(),
            first_since: None,
        }
    }

    /// A frame was presented.
    pub(super) fn frame(&mut self) {
        if f2_pressed() {
            // On during the first start's minute: kept on. Off: off, that minute too.
            let on = !self.on();
            advisor_shown().store(on, Ordering::Relaxed);
            self.first = false;
            self.changed = true;
        }
        if self.first_since.is_some_and(|at| at.elapsed() >= FIRST_START_FOR) {
            self.first = false;
            self.changed = true;
        }
        if !self.on() {
            self.frames = 0;
            return;
        }
        let now = Instant::now();
        if self.frames == 0 {
            (self.since, self.before) = (now, Counters::now());
        }
        self.frames += 1;
        let elapsed = now - self.since;
        if elapsed < EVERY || self.frames < 2 {
            return;
        }
        let Some(host) = super::host() else { return };
        let frames = f64::from(self.frames - 1);
        let counters = Counters::now();
        let c = counters.since(self.before, frames);
        self.before = counters;
        let ms = elapsed.as_secs_f64() * 1e3 / frames;
        let [budget, used, _, _] = host.video_memory().unwrap_or_default();
        let gb = |bytes: u64| bytes as f64 / (1u64 << 30) as f64;
        let dlss = crate::streamline::upscaled_lately().map(|(mode, ..)| mode);
        let dlss = dlss.and_then(|m| {
            ["quality", "balanced", "performance", "ultraperformance", "dlaa"].into_iter().find(|k| m.eq_ignore_ascii_case(k))
        });
        let cap = std::env::var("VACA_MENU_FPS").ok().and_then(|v| v.parse::<f64>().ok()).filter(|&c| c < 1000.0);
        let sample = Sample {
            fps: 1e3 / ms.max(0.001),
            ms,
            gpu_ms: ms - (c[1] / 1e3).min(ms),
            wait_ms: c[3] / 1e3,
            making: crate::pipeline::making(),
            dropped: c[8],
            vram: gb(used),
            budget: gb(budget),
            cap: cap.unwrap_or(0.0),
            rays: std::env::var_os("VACA_BVH_BUILDER").is_some_and(|v| v == "1"),
            dlss,
            framegen: crate::streamline::shown_per_frame(),
        };
        self.lines = advice(&sample);
        self.changed = true;
        (self.since, self.frames) = (now, 1);
    }

    /// Records the copy of the box onto `back` (as [`Panel::draw`]), at the top in the middle;
    /// not while the start's notice has that place.
    pub(super) fn draw(
        &mut self,
        host: &Host,
        list: &HostList,
        back: &ID3D12Resource,
        (width, height): (u32, u32),
        format: DXGI_FORMAT,
        notice: bool,
    ) {
        if notice || !self.on() || self.lines.is_empty() || self.failed {
            return;
        }
        if self.first && self.first_since.is_none() {
            self.first_since = Some(Instant::now());
        }
        #[cfg(feature = "diagnostics")]
        let _ours = crate::replay::record::unrecorded();
        let scale = scale(height);
        if self.buffers.as_ref().is_none_or(|b| (b.format, b.scale) != (format, scale)) {
            std::mem::forget(self.buffers.take());
            self.buffers = Buffers::new(host, ADVISOR, format, scale);
            self.failed = self.buffers.is_none();
            self.changed = true;
        }
        let Some(buffers) = &mut self.buffers else { return };
        if std::mem::take(&mut self.changed) {
            let mut lines = self.lines.clone();
            lines.resize(ADVICE_LINES, String::new());
            if self.first && !advisor_shown().load(Ordering::Relaxed) {
                lines.extend(FIRST_START.map(str::to_owned));
            }
            lines.resize(ADVISOR.lines as usize, String::new());
            buffers.write(&lines, &[]);
        }
        let (w, _) = size(ADVISOR, scale);
        buffers.copy(&list.list, back, (width.saturating_sub(w) / 2, 0), (width, height));
    }
}

impl Notice {
    /// Whether the start's notice is still due.
    pub(super) fn showing(&self) -> bool {
        !self.done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::font::glyph;

    /// A panel re-shown within a second starts its window over: the hidden
    /// gap is not a frame time (`LONGEST` printed about a second), and the
    /// counters are not spread over it.
    #[test]
    fn a_re_shown_panel_starts_its_window_over() {
        let was = shown().load(Ordering::Relaxed);
        shown().store(true, Ordering::Relaxed);
        let mut p = Panel::new();
        p.frame(false);
        // Hidden again, its window frozen where the hide caught it.
        shown().store(false, Ordering::Relaxed);
        p.frame(false);
        p.last -= Duration::from_millis(800);
        p.since -= Duration::from_millis(800);
        // Re-shown within the second: the window starts over.
        shown().store(true, Ordering::Relaxed);
        p.frame(false);
        assert_eq!(p.worst, 0.0, "the hidden gap became a frame time");
        assert_eq!(p.frames, 1);
        shown().store(was, Ordering::Relaxed);
    }

    /// Every character the lines use has its own picture, and no two look
    /// alike.
    #[test]
    fn characters_differ() {
        let used: Vec<u8> = (b'0'..=b'9').chain(b'A'..=b'Z').chain(*b"./- %:").collect();
        for (i, a) in used.iter().enumerate() {
            assert_ne!(glyph(*a), glyph(b'#'), "{} has a picture", *a as char);
            assert!(glyph(*a).iter().all(|row| row >> GLYPH.0 == 0));
            for b in &used[i + 1..] {
                assert_ne!(glyph(*a), glyph(*b), "{} {}", *a as char, *b as char);
            }
        }
    }

    /// The frame generation line fits the box and says what is shown.
    #[test]
    fn generated_frames_are_told() {
        use crate::streamline::FramegenReading::*;
        assert_eq!(generated(27.5, Off), "FRAME GEN OFF");
        assert_eq!(generated(27.5, Dlss(None)), "FRAME GEN ON  WAITING FOR PRESENT");
        assert_eq!(generated(27.5, Dlss(Some(0))), "FRAME GEN ON 0X  SHOWN 0.0 FPS");
        assert_eq!(generated(27.5, Dlss(Some(1))), "FRAME GEN ON 1X  SHOWN 27.5 FPS");
        assert_eq!(generated(27.5, Dlss(Some(2))), "FRAME GEN ON 2X  SHOWN 55.0 FPS");
        assert_eq!(generated(27.5, Fsr), "FSR 3 FRAME GEN ON  TARGET 2X");
        assert!(generated(999.9, Dlss(Some(6))).len() <= COLUMNS as usize);
    }

    /// The upscaling line names DLSS's mode and preset, and fits the box.
    #[test]
    fn the_upscaler_is_told() {
        assert_eq!(upscaler(Some(("quality", Some('K')))), "DLSS QUALITY  PRESET K");
        assert_eq!(upscaler(Some(("ultra performance", None))), "DLSS ULTRA PERFORMANCE");
        assert_eq!(upscaler(None), "DLSS OFF  THE TITLE UPSCALES");
        assert!(upscaler(Some(("ultra performance", Some('M')))).len() <= COLUMNS as usize);
    }

    #[test]
    fn a_box_is_painted() {
        let lines = vec!["FPS 20.0".to_owned(), "RAM 1.0 GB".to_owned()];
        let graphs = vec![vec![0.3, 0.4], vec![0.5], vec![0.2], vec![0.6]];
        for scale in [1, 2, 4] {
            let (width, height) = size(PANEL, scale);
            let pitch = (width * 4).next_multiple_of(256) as usize;
            let picture = painted(&lines, &graphs, PANEL, scale, estilo::Formato::Rgb10a2, pitch);
            assert_eq!(picture.len(), pitch * height as usize);
            // Not one colour: there are letters and graphs on the ground.
            let first = &picture[..4];
            assert!(picture.chunks(4).take(width as usize * height as usize).any(|p| p != first));
        }
    }

    /// The box holds the lines and the graphs.
    #[test]
    fn graphs_are_under_the_lines() {
        let (_, height) = size(PANEL, 1);
        assert_eq!(height, RIM + LINES * CELL.1 + GRAPHS * (GRAPH + GRAPH_GAP) + RIM);
    }

    /// CPU use in percent: the game's of all processors, the PC's of its
    /// busy time.
    #[test]
    fn cpu_use_is_told_in_percent() {
        // One second on 4 processors; the game used 2 s of CPU; the PC was
        // idle 1 s of 4.
        let (game, pc) = cpu_percent((0, 0, 0), (20_000_000, 10_000_000, 40_000_000), 1.0, 4.0);
        assert!((game - 50.0).abs() < 1e-6);
        assert!((pc - 75.0).abs() < 1e-6);
        assert_eq!(cpu_percent((5, 5, 5), (5, 5, 5), 1.0, 4.0), (0.0, 0.0));
    }

    /// The PC's lines and the legend fit the box.
    #[test]
    fn the_pc_lines_fit() {
        let pc = Pc { cpu_game: 100.0, cpu_pc: 100.0, free: 127 << 30, total: 128 << 30, commit_left: 199 << 30 };
        for line in pc_lines(pc).iter().map(String::as_str).chain([LEGEND]) {
            assert!(line.len() <= COLUMNS as usize, "{line}");
        }
    }

    #[test]
    fn counters_that_went_back_to_nothing_count_from_there() {
        let (mut a, mut b) = (Counters::default(), Counters::default());
        (a.0[0], b.0[0]) = (10, 30);
        (a.0[1], b.0[1]) = (50, 20);
        let c = b.since(a, 10.0);
        assert_eq!((c[0], c[1]), (2.0, 2.0));
    }

    #[test]
    fn the_advisor_names_what_limits_the_frame_rate() {
        let base = Sample {
            fps: 20.0,
            ms: 50.0,
            gpu_ms: 46.0,
            wait_ms: 1.0,
            budget: 10.0,
            vram: 6.0,
            rays: true,
            dlss: Some("quality"),
            ..Sample::default()
        };
        let lines = advice(&base);
        assert!(lines[1].starts_with("LIMIT: YOUR GPU"), "{lines:?}");
        assert!(lines[2].contains("TURN OFF RAY TRACING"), "{lines:?}");
        let cpu = advice(&Sample { gpu_ms: 20.0, ..base });
        assert!(cpu[1].starts_with("LIMIT: YOUR CPU") && cpu[1].contains("WAITS 30"), "{cpu:?}");
        let busy = advice(&Sample { making: 40, dropped: 12.0, vram: 10.0, ..base });
        assert!(busy[1].starts_with("LIMIT: 40 SHADERS") && busy[3].starts_with("ALSO: YOUR GPU") && busy[5].starts_with("ALSO: VIDEO MEMORY"), "{busy:?}");
        assert_eq!(busy.len(), ADVICE_LINES);
        let skipped = advice(&Sample { dropped: 47.0, ..base });
        assert!(skipped[3].starts_with("NOTE: 47 DRAWS SKIPPED"), "{skipped:?}");
        let capped = advice(&Sample { fps: 60.0, ms: 16.7, cap: 60.0, ..base });
        assert!(capped[1].contains("CAP"), "{capped:?}");
        let compiling = advice(&Sample { making: 247, gpu_ms: 39.0, ..base });
        assert!(compiling[1].starts_with("LIMIT: 247 SHADERS") && !compiling.iter().any(|l| l.contains("CPU")), "{compiling:?}");
        let first = FIRST_START.map(str::to_owned);
        for line in lines.iter().chain(&cpu).chain(&busy).chain(&skipped).chain(&capped).chain(&compiling).chain(&first) {
            assert!(line.len() <= ADVISOR.columns as usize, "{line}");
            assert!(line.bytes().all(|b| b == b' ' || glyph(b) != glyph(b'~')), "{line}");
        }
    }
}
