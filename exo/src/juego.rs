//! The game, from GALIFORNIA's side: starting it, knowing when its window is up,
//! noticing Esc or F1 over it (the pause menu), and closing it: all of it,
//! from the menus (the window is asked to close, the title saves its state
//! and ends; what has not ended in [`CLOSE_FOR`] is ended with everything
//! it started).

use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Duration, Instant};

use crate::ajustes::Ajustes;
use crate::win;

/// What happened to the game since the last look.
pub(crate) enum Evento {
    /// Its window is up: the menus give way.
    Visible,
    /// Esc over its window: the pause menu.
    Pausa,
    /// It ended; with a notice if it ended badly.
    Termino(Option<String>),
}

/// How long a game asked to close has to end by itself (the title is
/// suspended within a second and the engine ends after it).
const CLOSE_FOR: Duration = Duration::from_secs(6);

/// The raw handle of a process just started, for [`win::Job::take`].
#[cfg(windows)]
fn handle_of(child: &Child) -> isize {
    use std::os::windows::io::AsRawHandle;
    child.as_raw_handle() as isize
}

#[cfg(not(windows))]
fn handle_of(_child: &Child) -> isize {
    0
}

pub(crate) struct Juego {
    /// The engine and whatever it starts, ended together.
    job: Option<win::Job>,
    f1_was: bool,
    child: Option<Child>,
    log: Option<PathBuf>,
    desde: Instant,
    visible: bool,
    cerrando: Option<Instant>,
    esc_was: bool,
    pausa_desde: Instant,
}

impl Juego {
    pub(crate) fn new() -> Self {
        Self {
            job: win::Job::new(),
            f1_was: true,
            child: None,
            log: None,
            desde: Instant::now(),
            visible: false,
            cerrando: None,
            esc_was: true,
            pausa_desde: Instant::now(),
        }
    }

    pub(crate) fn running(&self) -> bool {
        self.child.is_some()
    }

    fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(Child::id)
    }

    /// Starts the engine with the settings, after writing the live file.
    pub(crate) fn start(&mut self, root: &Path, ajustes: &Ajustes, live: &Path) -> Result<(), String> {
        if self.running() {
            return Err("El juego ya está en marcha.".into());
        }
        if let Err(error) = std::fs::write(live, ajustes.live()) {
            println!("GALIFORNIA: no pude escribir {}: {error}", live.display());
        }
        let extra = ajustes.engine(live);
        let (mut command, log) =
            crate::prepare(root, &ajustes.chosen(), &extra).map_err(|e| format!("No pude preparar el motor: {e}"))?;
        // The menus' values are the final word for these: an old BAT or a shell
        // that left `VACA_RAYMISS_KEEP`, `VACA_HW_RT` or the copy queue behind
        // must not change the run. Empty in `extra` means "unset".
        crate::limpiar_heredados(&mut command, &extra);
        let child = command.spawn().map_err(|e| format!("No pude arrancar el motor: {e}"))?;
        if let Some(job) = &self.job {
            if !job.take(handle_of(&child)) {
                println!("GALIFORNIA: el motor no entró en el trabajo de GALIFORNIA; se cerrará solo por su proceso.");
            }
        }
        println!("GALIFORNIA: juego en marcha (registro {}).", log.display());
        self.child = Some(child);
        self.log = Some(log);
        self.desde = Instant::now();
        self.visible = false;
        self.cerrando = None;
        Ok(())
    }

    /// Asks the game to close, as its close button does; it is ended outright,
    /// with everything it started, if it has not after [`CLOSE_FOR`] (at once
    /// if it has no window to ask).
    pub(crate) fn close(&mut self) {
        if let Some(pid) = self.pid() {
            if self.cerrando.is_none() {
                self.cerrando = Some(Instant::now());
            }
            if !win::close_windows(pid) && self.visible {
                self.kill();
            }
        }
    }

    /// Ends the engine and what it started, now.
    fn kill(&mut self) {
        if let Some(job) = &self.job {
            job.kill();
        }
        if let Some(child) = self.child.as_mut() {
            let _ = child.kill();
        }
    }

    /// Closes the game and waits until nothing of it is left (GALIFORNIA is going):
    /// asked to close, then ended after [`CLOSE_FOR`].
    pub(crate) fn close_and_wait(&mut self) {
        if self.child.is_none() {
            return;
        }
        self.close();
        let until = Instant::now() + CLOSE_FOR;
        loop {
            let ended = match self.child.as_mut() {
                Some(child) => !matches!(child.try_wait(), Ok(None)),
                None => true,
            };
            if ended {
                break;
            }
            if Instant::now() >= until {
                self.kill();
                if let Some(child) = self.child.as_mut() {
                    let _ = child.wait();
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.child = None;
        // Whatever the engine started and left behind goes with it.
        if let Some(job) = &self.job {
            job.kill();
        }
    }

    /// No pause before `d` from now (the Esc that closed the menus may still be down).
    pub(crate) fn hold_pause(&mut self, d: Duration) {
        self.pausa_desde = Instant::now() + d;
    }

    /// Whether the pause may open now from the pad's Home (`VACA_PAD_PAUSE`):
    /// as with Esc or F1 ([`Juego::tick`]), the game's window up, not closing,
    /// past the hold; with any window in front, as the pad drives the game
    /// whichever it is.
    pub(crate) fn pause_allowed(&self) -> bool {
        self.child.is_some() && self.visible && self.cerrando.is_none() && Instant::now() >= self.pausa_desde
    }

    /// Asks for the game's window in front; what Windows did, for the log.
    pub(crate) fn bring_front(&self) -> win::Front {
        match self.pid() {
            Some(pid) => win::bring_to_front(pid),
            None => win::Front::NoWindow,
        }
    }

    /// Whether a window of the game is the one in front.
    pub(crate) fn in_front(&self) -> bool {
        self.pid().is_some_and(|pid| win::foreground_pid() == pid)
    }

    /// A look at the game; `menus_shown`: whether GALIFORNIA's window is in front.
    pub(crate) fn tick(&mut self, menus_shown: bool) -> Option<Evento> {
        let esc = win::key_down(win::VK_ESCAPE);
        let f1 = win::key_down(win::VK_F1);
        let pressed = (esc && !self.esc_was) || (f1 && !self.f1_was);
        self.esc_was = esc;
        self.f1_was = f1;
        let child = self.child.as_mut()?;
        if let Ok(Some(status)) = child.try_wait() {
            self.child = None;
            // What the engine started and left behind goes with it.
            if let Some(job) = &self.job {
                job.kill();
            }
            println!("GALIFORNIA: el motor terminó con {status}.");
            let closing = self.cerrando.take().is_some();
            let aviso = (!status.success() && !closing).then(|| aviso(&status, self.log.as_deref()));
            return Some(Evento::Termino(aviso));
        }
        let pid = child.id();
        if self.cerrando.is_some_and(|at| at.elapsed() > CLOSE_FOR) {
            if let Some(job) = &self.job {
                job.kill();
            }
            let _ = child.kill();
        }
        if !self.visible {
            if !win::windows_of(pid).is_empty() || self.desde.elapsed() > Duration::from_secs(120) {
                self.visible = true;
                self.pausa_desde = Instant::now() + Duration::from_secs(2);
                return Some(Evento::Visible);
            }
            return None;
        }
        if pressed && !menus_shown && self.cerrando.is_none() && Instant::now() >= self.pausa_desde && win::foreground_pid() == pid {
            return Some(Evento::Pausa);
        }
        None
    }
}

/// What the menus say when the game ends badly: the status, a known cause if
/// the tail of its log names one, and the log's path.
fn aviso(status: &std::process::ExitStatus, log: Option<&Path>) -> String {
    let mut text = format!("El juego se cerró de forma inesperada ({status}).");
    if let Some(log) = log {
        if let Some(pista) = fallo_conocido(log) {
            text.push(' ');
            text.push_str(pista);
        }
        text.push_str(&format!(" Registro: {}", log.display()));
    }
    text
}

/// The last 256 KiB of the run's log, for the two failures that can be named:
/// a host command list that would not close (the dynamic descriptor tables
/// running out) and a device removed by the card.
fn fallo_conocido(log: &Path) -> Option<&'static str> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(log).ok()?;
    let len = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(256 * 1024))).ok()?;
    let mut tail = String::new();
    file.take(256 * 1024).read_to_string(&mut tail).ok()?;
    if tail.contains("host GPU failure") || tail.contains("did not close") {
        Some(
            "El motor gráfico falló al cerrar una lista de comandos (0x80070057). \
             Vuelve a abrir GALIFORNIA: el preset Mejor ya usa las tablas dinámicas seguras (393.216).",
        )
    } else if tail.contains("device removed") {
        Some("La tarjeta perdió el dispositivo (device removed). No uses RT: vuelve a Mejor.")
    } else {
        None
    }
}

/// The shader cache brought up to date (`neon-engine.exe preload`, as
/// `claude\preload.cmd`): every shader of the title translated and every
/// pipeline the runs have noted made, with the switches that change the
/// translation set as the game runs them (`main.rs`) and the hardware ray
/// tracing's too, so the cache serves the game with or without it.
pub(crate) struct Precarga {
    child: Child,
    log: PathBuf,
}

impl Precarga {
    /// `nan_scrub`: the game's `VACA_NAN_SCRUB` (the setting `desbordes`), in the
    /// translations' key: the cache made must be the one the game asks for.
    pub(crate) fn start(
        root: &Path,
        nan_scrub: &str,
        early_depth: &str,
        hw_rt: bool,
    ) -> Result<Precarga, String> {
        let runtime = root.join("runtime");
        let engine = runtime.join("neon-engine.exe");
        let game = crate::game_dir(root);
        if !engine.exists() {
            return Err(format!("No encuentro el motor: {}", engine.display()));
        }
        let logs = root.join("logs");
        std::fs::create_dir_all(&logs).map_err(|e| e.to_string())?;
        let log = logs.join(format!("preload-{}.log", crate::stamp()));
        let out = std::fs::File::create(&log).map_err(|e| e.to_string())?;
        let err = out.try_clone().map_err(|e| e.to_string())?;
        let mut command = std::process::Command::new(&engine);
        command
            .current_dir(&runtime)
            .env("VACA_GAME_DIR", &game)
            .env("VACA_CACHE_DIR", root.join("cache"))
            .env("VACA_DATA_DIR", root.join("data"))
            .env("VACA_LOG", "info")
            // Keep the pipeline workers that make a slow one on the fast
            // cores while the cache is being built, as the game run does.
            .env("VACA_PIPELINE_FAST_CORES", "1")
            .env("VACA_NAN_SCRUB", nan_scrub)
            .env("VACA_BVH_MISS", "1")
            .env("VACA_SAMPLED_MARKS", "1")
            .arg("preload")
            .arg(&game)
            .stdin(std::process::Stdio::null())
            .stdout(out)
            .stderr(err);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        // The ray-tracing key is part of the shader cache: build the cache the
        // game will ask for. The normal run leaves `VACA_HW_RT` unset; only a
        // run with the setting on gets the RT translations. Before this, the
        // button always built HW-RT shaders and the normal game translated
        // them again (the duplicate cache the tests found).
        if hw_rt {
            command.env("VACA_HW_RT", "1");
        } else {
            command.env_remove("VACA_HW_RT");
        }
        // As the game gets it (an empty value: unset), so the cache made is the one it asks for.
        if early_depth.is_empty() {
            command.env_remove("VACA_EARLY_DEPTH");
        } else {
            command.env("VACA_EARLY_DEPTH", early_depth);
        }
        let child = command.spawn().map_err(|e| format!("No pude arrancar la precompilación: {e}"))?;
        println!("GALIFORNIA: precompilando shaders (registro {}).", log.display());
        Ok(Precarga { child, log })
    }

    /// Whether it has ended, and how.
    pub(crate) fn done(&mut self) -> Option<Result<(), String>> {
        match self.child.try_wait() {
            Ok(Some(status)) if status.success() => Some(Ok(())),
            Ok(Some(status)) => Some(Err(format!("La precompilación terminó con {status}. Registro: {}", self.log.display()))),
            Ok(None) => None,
            Err(e) => Some(Err(e.to_string())),
        }
    }

    pub(crate) fn stop(&mut self) {
        let _ = self.child.kill();
    }
}
