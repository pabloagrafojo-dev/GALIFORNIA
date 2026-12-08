//! The menus' settings: what they are, their defaults (the engine's own where
//! it has one, so that a setting nobody touched changes nothing), the values
//! each may take, and what they become for the engine.
//!
//! They live in `galifornia-ajustes.txt` beside `GALIFORNIA.exe`. The FPS viewer and the
//! first-person camera also go to `galifornia-vivo.txt`, which the engine reads
//! again while the title runs (`VACA_GALIFORNIA_LIVE`); the rest is read when
//! the game starts. A variable already set in the environment still wins.
//!
//! The image settings follow a mode (`modo`): automatic (by the PC,
//! `crate::equipo`), maximum frame rate, balanced or quality, each with its
//! DLSS, frame generation, sharpness, model and texture checks; or the
//! user's own (`personal`), which is what the separate settings say. The
//! F1 menu's settings of the engine are here too (light, reflections,
//! fog, ray tracing, frame cap, console): with `run`, which GALIFORNIA starts,
//! the engine does not read the F1 menu's file.

use std::collections::BTreeMap;
use std::path::Path;

use crate::equipo::{self, Modo};
use crate::Chosen;

/// The engine's own switches (what its old F1 menu offered), each a setting of
/// the menus: the setting, the engine's variable, its default (the measured
/// base of `prepare`, so that nothing changes until it is touched) and the
/// values it may take (empty list: a number, checked by `allowed`). An empty
/// value leaves the variable unset (the engine's own default).
pub(crate) const MOTOR: &[(&str, &str, &str, &[&str])] = &[
    ("m_relevo", "VACA_RELAY", "2", &["2", "1", "0"]),
    ("m_hilos_traduccion", "VACA_THIN", "1", &["1", "0"]),
    ("m_unir_partes", "VACA_JOIN_PARTS", "8", &["8", ""]),
    ("m_envio_asincrono", "VACA_ASYNC_SUBMIT", "", &["", "1"]),
    // Un hilo manda lo preparado mientras el de envío prepara el siguiente:
    // 4 minutos de prueba 17, 26-31 FPS y preparing 14-17 ms, sin fallos.
    ("m_envio_separado", "VACA_SUBMIT_SPLIT", "1", &["1", ""]),
    // On (2-dic): off, the card works 58 -> 38 ms a frame (Nsight A/B 122842 / 131307: it read
    // the heap across PCIe, 7.0 against 3.7 GB/s), but the player saw echoes on everything that
    // moves (runs 131307, 140318; gone again with it on, 141138): constants that arrive late.
    ("m_constantes_en_sitio", "VACA_PORT_CONSTANTS", "1", &["1", ""]),
    // On (2-dic): the heap's twin in card memory, written bytes copied up by the card (run 171943:
    // the card 50.2 -> 29.4 ms a frame, no echoes).
    ("m_bloque_en_tarjeta", "VACA_PORT_CARD", "1", &["1", ""]),
    // Off (2-dic): on, the list holds its tables' textures once, not each slot (A/B 201108:
    // translation 10.17 -> 9.14 us a call), but the player saw the hair worse with it (runs 203905,
    // 204146) and better without (211108).
    ("m_lista_guarda_texturas", "VACA_LIST_HOLDS", "", &["", "1"]),
    // 2-dic: the samplers' anisotropy, 16x where the title asks 2x-8x and for its trilinear
    // samplers that repeat (`vaca_shader::emit::host_anisotropy`): the road and the walls seen at
    // a slant keep their detail. Those of the view heaps; the ones in shader code only with the
    // next one, which gives new pipelines (the library's took 1.2-7.6 s each to compile).
    ("m_anisotropo", "VACA_ANISO", "16,all", &["16,all", "16", ""]),
    ("m_anisotropo_shaders", "VACA_ANISO_STATIC", "", &["", "1"]),
    // 2-dic: the queue of textures picked by index kept by the frame each is due at (`VACA_DUE_INDEX`,
    // `descriptor/host.rs` `DueBuckets`): with the looks for good after an upload (run 211108) it
    // holds 22,000-27,000 slots, all of them looked at under its lock at every pass before.
    ("m_cola_por_fotograma", "VACA_DUE_INDEX", "1", &["1", ""]),
    ("m_lotes_indirectos", "VACA_INDIRECT_BATCH", "2", &["2", "1", "0"]),
    ("m_sin_copias_grandes", "VACA_WC_NO_BACK", "1", &["1", ""]),
    ("m_vistas_suaves", "VACA_SOFT_VIEWS", "copies", &["copies", ""]),
    ("m_profundidad_temprana", "VACA_EARLY_DEPTH", "1", &["1", ""]),
    ("m_barreras_estrechas", "VACA_NARROW_BARRIERS", "", &["", "1"]),
    ("m_constantes_tras_copias", "VACA_PLACED_FILLS", "", &["", "1"]),
    ("m_comparar_desde_kb", "VACA_CARD_BUFFERS_MIN_KB", "", &["", "64", "1024"]),
    ("m_forzar_mfg", "VACA_FORCE_MFG_RTX40", "", &["", "1"]),
    ("m_ms_texturas", "VACA_TEXSPK_PASS_MS", "16", &[]),
    ("m_vram_texturas", "VACA_TEXTURE_ROOM_PERCENT", "90", &[]),
    ("m_margen_caras_mb", "VACA_FACE_HEADROOM_MB", "512", &[]),
];

/// The dynamic descriptor slots the measured build runs with: the engine's
/// `PORTABLE_DYNAMIC_DEFAULT`, which leaves the title 606.783 views.
///
/// Do not lower this from the menus. `VACA_DYNAMIC_SLOTS=262144` leaves the
/// title more views but is the engine's bare `DYNAMIC` minimum, which the
/// engine itself documents as running out while a new area streams in; a
/// draw then has no table and the host command list fails to close with
/// `0x80070057` (the two city runs of 2026-12-06 that crashed the game).
pub(crate) const DYNAMIC_SLOTS_SEGUROS: &str = "393216";

pub(crate) const DEFAULTS: &[(&str, &str)] = &[
    ("preset", "mejor"),
    ("modo", "auto"),
    ("boton_camara", "view"),
    ("camara_primera", "4"),
    ("luz_un_rebote", "1"),
    ("modelo_dlss", "k"),
    ("limite_fps", "1000"),
    ("texturas_repintadas", "4"),
    ("texturas_sin_espera", "0"),
    ("consola", "series-x"),
    ("luz", "0.6"),
    ("reflejos", "0"),
    ("aclarar_sombras", "0"),
    ("niebla", "1"),
    ("filtro_verde", "0"),
    ("sondas_neutras", "0"),
    ("trazado_rayos", "0"),
    ("rt_prueba", "normal"),
    // 1: the shadows' ray-cost pass left out without the rays (prueba 24,
    // 7-dic: 1.5 ms of the card a frame, the player saw no change).
    ("rt_ahorro", "1"),
    ("fg_pausa_videos", "0"),
    // 1, the base measured in play: mode 2 has never run a whole game yet
    // (Ronda GALIFORNIA: three cold starts with it ended without a trace at 64-75 s).
    ("desbordes", "1"),
    ("teclado_ingles", "0"),
    ("luz_agua", "0"),
    ("caras_calima", "fuera"),
    ("dlss", "dlaa"),
    ("nitidez", "0.2"),
    ("fg", "2"),
    ("pasos", "1"),
    ("fps_vista", "1"),
    ("pov", "0"),
    ("pantalla_completa", "1"),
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
    // Off unless asked (2-dic): the sampling profile beside the log (`VACA_PROFILE`, 90-210 s;
    // needs `registro`). It stops the 28 busiest threads every 5 ms: run 220457, at the same
    // calls a frame, +1.5 to +3 ms a frame at 45,000-65,000 calls and ~9 ms at 72,000 while it ran.
    ("perfil", "0"),
    ("ui_escala", "100"),
    ("ui_movimiento", "0"),
    ("ui_contraste", "0"),
];

/// The values a setting may take; anything else keeps what it had.
pub(crate) fn allowed(key: &str, value: &str) -> bool {
    let number = |lo: f32, hi: f32| value.parse::<f32>().is_ok_and(|v| v.is_finite() && (lo..=hi).contains(&v));
    match key {
        "preset" => ["mejor", "normal", "rendimiento", "reflejos", "cache", "rt", "personal"].contains(&value),
        "modo" => ["auto", "fps", "equilibrado", "calidad", "personal"].contains(&value),
        "boton_camara" => ["view", "rs", "ls", "up", "down", "left", "right", "y", "x", "rb", "lb"].contains(&value),
        "camara_primera" => ["4", "1", "2", "3"].contains(&value),
        "modelo_dlss" => ["", "auto", "k", "j", "m", "l"].contains(&value),
        "limite_fps" => ["1000", "120", "60", "30"].contains(&value),
        "texturas_repintadas" => ["0", "4", "1"].contains(&value),
        "consola" => ["series-x", "series-s"].contains(&value),
        "rt_prueba" => ["normal", "sin_rayos", "sin_refit", "en_sitio"].contains(&value),
        "m_ms_texturas" => number(4.0, 32.0),
        "m_vram_texturas" => number(50.0, 97.0),
        "m_margen_caras_mb" => number(0.0, 512.0),
        k if k.starts_with("m_") => MOTOR.iter().any(|&(key, _, _, values)| key == k && values.contains(&value)),
        "desbordes" => ["1", "2"].contains(&value),
        "luz" => ["0.6", "0.8", "1", "0.5", "0"].contains(&value),
        "aclarar_sombras" => number(0.0, 0.3),
        "niebla" => ["1", "1.5", "2", "0"].contains(&value),
        "caras_calima" => ["fuera", "calcomanias", "calima", "dentro"].contains(&value),
        "rt_ahorro" => ["0", "1", "2"].contains(&value),
        "dlss" => ["quality", "balanced", "performance", "ultraperformance", "dlaa", "off"].contains(&value),
        "nitidez" => number(0.0, 1.0),
        "fg" => ["0", "2", "3"].contains(&value),
        "fps_vista" => ["0", "1", "2", "3"].contains(&value),
        "controles" => ["auto", "gamepad", "dualsense", "keyboard"].contains(&value),
        "zona_muerta" => number(0.0, 0.35),
        "playstation" => ["auto", "1", "0"].contains(&value),
        "sens_raton" => number(0.01, 0.5),
        "ui_escala" => number(80.0, 120.0),
        "pasos" | "pov" | "pantalla_completa" | "vibracion" | "intercambiar_ab" | "genericos" | "un_mando"
        | "raton_teclado" | "invertir_y" | "capturar_raton" | "autocentrado" | "registro" | "perfil" | "ui_movimiento"
        | "ui_contraste" | "texturas_sin_espera" | "reflejos" | "filtro_verde" | "sondas_neutras" | "trazado_rayos"
        | "luz_agua" | "luz_un_rebote" | "fg_pausa_videos" | "teclado_ingles" => ["0", "1"].contains(&value),
        _ => false,
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Ajustes(BTreeMap<String, String>);

impl Ajustes {
    pub(crate) fn defaults() -> Self {
        let mut all: BTreeMap<String, String> = DEFAULTS.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        for &(key, _, default, _) in MOTOR {
            all.insert(key.to_string(), default.to_string());
        }
        Self(all)
    }

    /// The file's, over the defaults; a line that is not a known setting with
    /// an allowed value is left out.
    pub(crate) fn load(file: &Path) -> Self {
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

    pub(crate) fn set(&mut self, key: &str, value: &str) -> bool {
        if self.0.contains_key(key) && allowed(key, value) {
            self.0.insert(key.to_string(), value.to_string());
            return true;
        }
        false
    }

    pub(crate) fn get(&self, key: &str) -> &str {
        self.0.get(key).map_or("", String::as_str)
    }

    pub(crate) fn on(&self, key: &str) -> bool {
        self.get(key) == "1"
    }

    pub(crate) fn number(&self, key: &str) -> f32 {
        self.get(key).parse().unwrap_or(0.0)
    }

    /// The settings file and the live one beside it.
    pub(crate) fn save(&self, file: &Path, live: &Path) -> std::io::Result<()> {
        let mut text = String::from(
            "# Ajustes de los menús de GALIFORNIA (AI · Galifornia). Los escribe GALIFORNIA.exe;\n\
             # una variable VACA_* del entorno sigue mandando, salvo las de seguridad que el\n\
             # lanzador limpia (copy queue, RT/reflejos heredados, filtro verde, repintado).\n",
        );
        for (k, v) in &self.0 {
            text.push_str(&format!("{k}={v}\n"));
        }
        std::fs::write(file, text)?;
        std::fs::write(live, self.live())
    }

    /// The FPS viewer: 0 nothing, 1 the frame-rate line, 2 the line and the
    /// stats panel, 3 those and the explainer of what limits the frame.
    pub(crate) fn fps_view(&self) -> u8 {
        self.get("fps_vista").parse().unwrap_or(1)
    }

    /// What the engine reads while the title runs.
    pub(crate) fn live(&self) -> String {
        format!("# GALIFORNIA: lo que el motor cambia en marcha.\nfps={}\npov={}\n", self.fps_view(), self.get("pov"))
    }

    /// The mode in force: the one asked for, the PC's for `auto`; `None`
    /// for the user's own settings.
    pub(crate) fn modo(&self) -> Option<Modo> {
        match self.get("modo") {
            "fps" => Some(Modo::Fps),
            "equilibrado" => Some(Modo::Equilibrado),
            "calidad" => Some(Modo::Calidad),
            "personal" => None,
            _ => Some(equipo::detectado().modo()),
        }
    }

    /// A setting as it is used: a mode's own for the settings modes set,
    /// else what the user set. Frame generation and DLSS only where the
    /// card runs them.
    pub(crate) fn efectivo(&self, key: &str) -> String {
        let pc = equipo::detectado();
        let own = match self.modo() {
            None => None,
            Some(modo) => mode_value(modo, key),
        };
        let mut value = own.map_or_else(|| self.get(key).to_string(), str::to_string);
        if self.modo().is_some() {
            if key == "fg" && !pc.framegen() {
                value = "0".into();
            }
            if key == "dlss" && !pc.dlss() {
                value = "off".into();
            }
        }
        value
    }

    /// A setting as the menus must show it: a preset's own value where the
    /// preset pins it, else the user's. Without this the screen showed
    /// `efectivo()` while the engine got `chosen()`/the preset: `preset=mejor`
    /// with `dlss=balanced` showed Balanced and played Quality.
    pub(crate) fn mostrado(&self, key: &str) -> String {
        let preset = self.get("preset");
        if preset == "personal" {
            return self.efectivo(key);
        }
        match key {
            "dlss" => if preset == "rendimiento" { "balanced" } else { "quality" }.into(),
            "fg" => if preset == "rt" || preset == "rendimiento" { "0" } else { "2" }.into(),
            "reflejos" => if preset == "reflejos" { "1" } else { "0" }.into(),
            "luz_un_rebote" => if preset == "reflejos" || preset == "rt" { "1" } else { "0" }.into(),
            "filtro_verde" => "0".into(),
            "trazado_rayos" => if preset == "rt" { "1" } else { "0" }.into(),
            _ => self.efectivo(key),
        }
    }

    /// What GALIFORNIA's own options become (`Chosen`).
    pub(crate) fn chosen(&self) -> Chosen {
        let preset = self.get("preset");
        // The presets are the supported modes. `personal` leaves the old
        // per-setting path untouched (and the A/B environment still wins).
        let dlss = match preset {
            "mejor" | "normal" | "reflejos" | "cache" | "rt" => "quality".to_owned(),
            // The performance preset keeps the measured safe base (no RT, no
            // stand-in, 393,216 dynamic slots) and only lowers the DLSS
            // render size from Quality to Balanced.
            "rendimiento" => "balanced".to_owned(),
            _ => self.efectivo("dlss"),
        };
        let mode = match dlss.as_str() {
            "balanced" => "balanced",
            "performance" => "performance",
            "ultraperformance" => "ultraperformance",
            "dlaa" => "dlaa",
            _ => "quality",
        };
        let console = if self.get("consola") == "series-s" { "series-s" } else { "series-x" };
        // Series S has no DLAA: with its scene at 1920x1080 the title stops during the boot
        // screens (the engine's `play.rs`, S_SIZES); there DLAA is Quality's 1280x720.
        let mode = if console == "series-s" && mode == "dlaa" { "quality" } else { mode };
        // 3x on an RTX 40 is the MFG Unlocker's territory (`GALIFORNIA.exe
        // --fg3`); the normal menu setting stays at NVIDIA's 2x. Without
        // this, a 3x setting silently asked the driver for more than it
        // answers, which is what made the frame timer and the presents
        // behave: fogonazos and skipped presents.
        let mut framegen = match preset {
            // Rendimiento no usa Frame Generation: su present se iba a
            // 17,4 ms por frame, dejaba la GPU al 86 % y añadía destellos
            // blancos. Sin FG la GPU trabaja más seguido y la imagen no
            // arrastra los artefactos del generador. Quien lo quiera puede
            // poner FG 2X en Personal.
            "rendimiento" => 0,
            "mejor" | "normal" | "reflejos" | "cache" => 2,
            "rt" => 0,
            _ => self.efectivo("fg").parse().unwrap_or(2),
        };
        if framegen > 2 && !equipo::detectado().framegen_multi() {
            framegen = 2;
        }
        Chosen {
            framegen,
            mode,
            sharpen: self.efectivo("nitidez").parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0),
            card_steps: self.on("pasos"),
            logging: self.on("registro"),
            profiling: self.on("perfil"),
            console,
        }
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
        let mut put = |name: &'static str, value: &str| {
            // The last word wins, and an empty value really leaves the
            // variable unset. Before this, an empty preset value only pushed
            // another entry: the earlier one (the menu's) stayed, and the
            // preset could not undo the green filter or the stand-in.
            env.retain(|(existing, _)| *existing != name);
            env.push((name, value.to_string()));
        };
        if self.on("pantalla_completa") {
            put("VACA_FULLSCREEN", "1");
        }
        // The image, by the mode (or the user's own settings).
        if self.efectivo("dlss") == "off" {
            put("VACA_DLSS", "0");
        }
        put("VACA_DLSS_PRESET", &self.efectivo("modelo_dlss"));
        let interval = match self.get("limite_fps") {
            "120" => "8333",
            "60" => "16667",
            "30" => "33333",
            _ => "1000",
        };
        put("VACA_FRAME_INTERVAL_US", interval);
        let painted = self.efectivo("texturas_repintadas");
        put("VACA_PAINTED_EVERY", if painted == "0" { "" } else { &painted });
        if self.on("texturas_sin_espera") {
            put("VACA_TEXTURE_NO_WAIT", "1");
        }
        // Light and effects (the F1 menu's).
        put("VACA_AMBIENT", if self.get("luz") == "0" { "" } else { self.get("luz") });
        // The reflections' estimate follows the miss program: it runs only
        // with that program kept (the engine leaves it out by default, Ronda 19b).
        // At 0.3 of the estimate: at 1, white flecks on leaves and dark
        // plastic in the shade (Ronda 19c, tuned on the live file with the player).
        // Off by default: at 0.3 still dark blotches on clothes that move
        // with the angle; at 0 the player saw them gone (Ronda 19d).
        put("VACA_AMBIENT_SPECULAR", if self.on("reflejos") { "0.3" } else { "" });
        put("VACA_RAYMISS_KEEP", if self.on("reflejos") { "1" } else { "" });
        if self.on("luz_un_rebote") {
            put("VACA_AMBIENT_ONCE", "1");
        }
        // The engine's version of the title's fade between levels of detail
        // (pixels left out by a sample mask) made trees and a stretch of road
        // flicker; without it the player saw both steady, at the same frame rate
        // (prueba 20, 7-dic). VACA_SAMPLE_MASK=1 in the environment: as before.
        put("VACA_SAMPLE_MASK", "0");
        put("VACA_GALIFORNIA_POV_BUTTON", self.get("boton_camara"));
        // The direct pool redirect is the camera path now; the finder stays
        // out. It is experimental: the engine gates it on this variable.
        if self.on("pov") {
            // VACA_GALIFORNIA_CAM_TRY is not written: it tried values on bytes
            // of the title's data that were another in every run (7-dic).
            put("VACA_GALIFORNIA_CAM_POOL", "1");
        }
        // Ronda 30: where the first person goes among the title's cameras on
        // foot (D-pad down held, X: "Cámara 1/2/3"): 4 a fourth after the 3,
        // or in place of the 1, 2 or 3 (`vaca-hle` `camview`).
        put("VACA_GALIFORNIA_POV_SLOT", self.get("camara_primera"));
        put("VACA_SHADOW_LIFT", self.get("aclarar_sombras"));
        put("VACA_AMBIENT_AIR", if self.get("niebla") == "0" { "" } else { self.get("niebla") });
        // A correction, not a green filter: the scrub caps the acid-green and
        // cyan spikes on thin foliage edges. Off was what made the tree
        // crowns flash in the distance. `filtro_verde` is no longer wired to
        // it; the scrub stays on, as the engine's own default.
        put("VACA_AMBIENT_CHROMA_SCRUB", "1");
        if self.on("sondas_neutras") {
            put("VACA_PROBE_NEUTRAL", "0.3");
        }
        // Ronda 35: a pixel past the HDR range at its end, not black (`VACA_NAN_SCRUB=2`).
        // In the shaders' translation: a change needs the shader cache made again.
        put("VACA_NAN_SCRUB", self.get("desbordes"));
        if self.on("trazado_rayos") {
            put("VACA_HW_RT", "1");
            // R38: with rays, the light crash tracing (what list a removed or hung
            // card stopped in and its faulting address; costs little).
            put("VACA_D3D12_DRED", "light");
            // Ronda 25: the game's own traced light, not ours on top of it. The
            // estimate (`VACA_AMBIENT`), its one bounce and the band that held
            // the traced light near it (`VACA_AMBIENT_RT`, set by GALIFORNIA's base)
            // stand in for the rays when there are none; with the rays they only
            // bent the real light (dark bands, Ronda 10). Empty: left unset.
            put("VACA_AMBIENT", "");
            put("VACA_AMBIENT_ONCE", "");
            put("VACA_AMBIENT_RT", "");
            // Ronda 35: nothing of ours on the game's own light with the rays
            // either: the fog cap, the green filter of the probes, the neutral
            // probes and the reflections' estimate are for the stand-in.
            put("VACA_AMBIENT_AIR", "");
            put("VACA_AMBIENT_CHROMA_SCRUB", "0");
            put("VACA_PROBE_NEUTRAL", "");
            put("VACA_AMBIENT_SPECULAR", "");
            put("VACA_RAYMISS_KEEP", "");
            // Which half of it hangs the card (Ronda 19e): the structures
            // built but no ray walked on the hardware (`LIFT=0`, a shader
            // key of its own), or dynamic structures built whole (`REFIT=0`).
            match self.get("rt_prueba") {
                "sin_rayos" => put("VACA_HW_RT_LIFT", "0"),
                "sin_refit" => put("VACA_HW_RT_REFIT", "0"),
                // Ronda 32: as before it, structures written again in the
                // buffer they have (to tell whether that hung the card).
                "en_sitio" => put("VACA_HW_RT_FRESH", "0"),
                _ => {}
            }
        }
        if self.on("luz_agua") {
            put("VACA_WATER_LIGHT", "1");
        }
        // The two of the engine's F1 menu the menus lacked (that menu stays
        // shut with GALIFORNIA: `VACA_GALIFORNIA_PAUSE`).
        // Off is written as 0, not left unset: unset is whatever the engine's
        // base says, and the menu says off.
        put("VACA_MOVIE_GATE", if self.on("fg_pausa_videos") { "1" } else { "0" });
        if self.on("teclado_ingles") {
            put("VACA_IME_ENGLISH", "1");
        }
        // The title's programs left out, by hash: the decal heap's
        // relocation and the heat haze, each by the menu's choice; and,
        // without the rays, the shadows' pass that only balances the rays'
        // cost (`rt_ahorro`). With `rt_ahorro=2` also what the engine knows
        // as work for the rays alone (`VACA_RT_SKIP_DEAD`).
        let rayos = self.mostrado("trazado_rayos") == "1";
        let fuera = leave_out(self.get("caras_calima"), self.get("rt_ahorro"), rayos);
        put("VACA_LEAVE_OUT", &fuera);
        if !rayos && self.get("rt_ahorro") == "2" {
            put("VACA_RT_SKIP_DEAD", "1");
        }
        if self.get("controles") != "auto" {
            put("VACA_CONTROLS", self.get("controles"));
        }
        if self.number("zona_muerta") > 0.0 {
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
        // The engine's own switches, always said: over the measured base when
        // the menus changed one, the same value when not (`MOTOR`).
        for &(key, var, _, _) in MOTOR {
            put(var, self.get(key));
        }
        // Presets: the supported modes, applied after the individual settings
        // (unless `personal`, where the user/A-B environment keeps control).
        // `GALIFORNIA.exe` is the only launcher; the old BATs are only a
        // compatibility shortcut and an environment already set still wins.
        match self.get("preset") {
            "mejor" | "normal" | "rendimiento" | "reflejos" | "cache" | "rt" => {
                put("VACA_SUBMIT_SPLIT", "1");
                // Do not turn on the copy queue here: with 8 MiB+ uploads the
                // city run ended in "host command list did not close"
                // (0x80070057). It stays off until that path is fixed.
                // The paint setting is left to the user (default 4): forcing
                // it empty left dynamic textures (faces, hands) two frames
                // stale and showed ghost heads. The tree flicker was with 1,
                // every frame; 4 is the measured default.
                put("VACA_VIEW_CACHE", "0");
                // The measured, safe sizing. The 262,144 of the 6-dic presets
                // left the title more views but is the engine's bare
                // `DYNAMIC` minimum: it ran out while the city streamed in,
                // and the host command list then failed to close with
                // 0x80070057. 393,216 is the default the stable runs used.
                put("VACA_DYNAMIC_SLOTS", DYNAMIC_SLOTS_SEGUROS);
                put("VACA_AMBIENT_SPECULAR", "");
                put("VACA_RAYMISS_KEEP", "");
                // `luz_un_rebote` may have been written before the preset;
                // `Mejor` must not keep that one bounce either.
                put("VACA_AMBIENT_ONCE", "");
                // The chroma scrub is not a preset's to decide: the base owns
                // it, on (the engine's own default; off made the tree crowns
                // flash in the distance). The presets used to force it off
                // here, which undid the base's correction. Only `rt` turns it
                // off, with all the other ambient corrections.
                put("VACA_HW_RT", "");
                put("VACA_D3D12_DRED", "");
                // `Mejor` does not use the reflection/miss stand-in: at 0.3 it
                // left dark blotches and odd light on clothes and foliage.
                // `reflejos` keeps it on purpose.
                if self.get("preset") == "reflejos" {
                    put("VACA_AMBIENT_SPECULAR", "0.3");
                    put("VACA_RAYMISS_KEEP", "1");
                    put("VACA_AMBIENT_ONCE", "1");
                }
                if self.get("preset") == "cache" {
                    put("VACA_VIEW_CACHE", "1");
                    put("VACA_VIEW_CACHE_MAX_TEXELS", "1048576");
                }
                if self.get("preset") == "rt" {
                    // Explicitly experimental: the hardware path is not stable,
                    // but the ray-miss fix is in. FG is off in `chosen`.
                    put("VACA_HW_RT", "1");
                    put("VACA_D3D12_DRED", "light");
                    put("VACA_RAYMISS_KEEP", "1");
                }
            }
            _ => {}
        }
        env
    }
}

/// What a mode sets, by setting; `None` for those it leaves to the user.
///
/// The frame rate here follows the processor, not the card: a frame is about
/// 38 ms preparing what the title sends and 35-45 ms copying back, both on the
/// CPU (Ronda 19g). So DLAA cost no frames against DLSS Quality (10.3 ms per
/// thousand draws with DLAA + K, 8-10.6 with Quality + auto), and the player called
/// DLAA + model K + frame generation 2x "casi perfecto": that is Balanced, fixed.
/// Max FPS and Quality sit below and above it, still to be tested.
pub(crate) fn mode_value(modo: Modo, key: &str) -> Option<&'static str> {
    Some(match (modo, key) {
        (Modo::Fps, "dlss") => "balanced",
        (Modo::Equilibrado, "dlss") => "dlaa",
        (Modo::Calidad, "dlss") => "dlaa",
        (_, "fg") => "2",
        (Modo::Fps, "nitidez") => "0.35",
        (Modo::Equilibrado, "nitidez") => "0.2",
        (Modo::Calidad, "nitidez") => "0.1",
        (_, "modelo_dlss") => "k",
        (Modo::Fps, "texturas_repintadas") => "0",
        (Modo::Equilibrado, "texturas_repintadas") => "4",
        (Modo::Calidad, "texturas_repintadas") => "1",
        _ => return None,
    })
}

/// `CS_DefragHeap_ComputeRelocations`, `CS_IndirectApplyDiffusionInScattering_HeatHaze`
/// and `CS_ShadowTileBalanceRTCost` (GTA VI 1.0.2.1), as `VACA_LEAVE_OUT` names them.
const DECAL_RELOCATION: &str = "02384a60fda6f2d0";
const HEAT_HAZE: &str = "731a39171b568298";
const SHADOW_RAY_COST: &str = "7b2c3c1db2298f44";

/// `VACA_LEAVE_OUT` for the menu's choices: `decals` is `caras_calima`
/// (which of the two passes run), `saving` is `rt_ahorro`, `rays` whether the
/// rays are on (nothing of theirs is left out then).
fn leave_out(decals: &str, saving: &str, rays: bool) -> String {
    let mut out: Vec<&str> = Vec::new();
    if matches!(decals, "fuera" | "calima") || decals.is_empty() {
        out.push(DECAL_RELOCATION);
    }
    if matches!(decals, "fuera" | "calcomanias") || decals.is_empty() {
        out.push(HEAT_HAZE);
    }
    if !rays && matches!(saving, "1" | "2") {
        out.push(SHADOW_RAY_COST);
    }
    out.join(",")
}

/// The settings the modes set (changing one makes the settings the user's own).
pub(crate) const DE_LOS_MODOS: [&str; 5] = ["dlss", "fg", "nitidez", "modelo_dlss", "texturas_repintadas"];

/// Settings a non-personal preset pins: touching one of them must move the
/// preset to `personal`, or the screen would show a value the engine never
/// receives.
pub(crate) const PISADOS: &[&str] = &[
    "modo",
    "dlss",
    "fg",
    "reflejos",
    "luz_un_rebote",
    "filtro_verde",
    "trazado_rayos",
];

#[cfg(test)]
mod tests {
    use super::{allowed, leave_out, mode_value, Ajustes, DE_LOS_MODOS, DYNAMIC_SLOTS_SEGUROS};

    #[test]
    fn what_is_left_out_follows_the_two_passes_and_the_rays() {
        // As before the 7-dic: both out, or neither.
        assert_eq!(leave_out("fuera", "0", false), "02384a60fda6f2d0,731a39171b568298");
        assert_eq!(leave_out("dentro", "0", false), "");
        // Each by itself.
        assert_eq!(leave_out("calcomanias", "0", false), "731a39171b568298");
        assert_eq!(leave_out("calima", "0", false), "02384a60fda6f2d0");
        // The shadows' ray-cost pass: out without the rays, never with them.
        assert_eq!(leave_out("dentro", "1", false), "7b2c3c1db2298f44");
        assert_eq!(leave_out("fuera", "2", false), "02384a60fda6f2d0,731a39171b568298,7b2c3c1db2298f44");
        assert_eq!(leave_out("dentro", "1", true), "");
        // A file without the setting: the default, both out.
        assert_eq!(leave_out("", "", false), "02384a60fda6f2d0,731a39171b568298");
    }
    use crate::equipo::Modo;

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
        // The 6-dic A/B that lowered the dynamic tables is retired.
        assert!(!a.set("preset", "texturas"));
        assert!(a.set("preset", "rendimiento"));
    }

    #[test]
    fn the_defaults_keep_the_measured_engine() {
        // The light and the frame rate as GALIFORNIA measured them; reflections
        // estimated (the silver sheen of Ronda 18b).
        let env = Ajustes::defaults().engine(std::path::Path::new("galifornia-vivo.txt"));
        let has = |n: &str, v: &str| env.iter().any(|(k, x)| *k == n && x == v);
        assert!(has("VACA_AMBIENT", "0.6"));
        // The default preset does not use the reflection/miss stand-in: it
        // caused odd shadows and lights. `reflejos` keeps it.
        let last = |k: &str| env.iter().rev().find(|(n, _)| *n == k).map(|(_, v)| v.clone());
        assert_eq!(last("VACA_AMBIENT_SPECULAR").as_deref(), Some(""));
        assert_eq!(last("VACA_RAYMISS_KEEP").as_deref(), Some(""));
        assert_eq!(last("VACA_AMBIENT_ONCE").as_deref(), Some(""));
        assert!(!env.iter().any(|(k, _)| *k == "VACA_PIPELINE_FAST_CORES"));
        assert!(has("VACA_AMBIENT_AIR", "1"));
        assert!(has("VACA_FRAME_INTERVAL_US", "1000"));
        assert!(has("VACA_FULLSCREEN", "1"));
        assert!(has("VACA_SUBMIT_SPLIT", "1"));
        // The measured sizing, not the 262,144 that starved the dynamic
        // tables and ended in a command list that would not close.
        assert!(has("VACA_DYNAMIC_SLOTS", DYNAMIC_SLOTS_SEGUROS));
        // The base owns the scrub: on, as the engine's own default.
        assert_eq!(last("VACA_AMBIENT_CHROMA_SCRUB").as_deref(), Some("1"));
        assert_eq!(last("VACA_PAINTED_EVERY").as_deref(), Some("4"));
        assert!(!env.iter().any(|(k, _)| *k == "VACA_UPLOAD_QUEUE"));
        assert_eq!(env.iter().rev().find(|(k, _)| *k == "VACA_HW_RT").map(|(_, v)| v.as_str()), Some(""));
    }

    #[test]
    fn the_preset_keeps_the_repaint_and_the_scrub_on() {
        let mut a = Ajustes::defaults();
        assert!(a.set("modo", "personal"));
        assert!(a.set("filtro_verde", "1"));
        assert!(a.set("texturas_repintadas", "1"));
        let env = a.engine(std::path::Path::new("x"));
        let last = |k: &str| env.iter().rev().find(|(n, _)| *n == k).map(|(_, v)| v.clone());
        // `filtro_verde` no longer wires to the scrub: the base keeps it on
        // whatever the menus say about the old green filter.
        assert_eq!(last("VACA_AMBIENT_CHROMA_SCRUB").as_deref(), Some("1"));
        // The preset no longer forces the repaint off: the dynamic textures
        // (faces, hands) were left stale and showed ghost heads.
        assert_eq!(last("VACA_PAINTED_EVERY").as_deref(), Some("1"));
        assert_eq!(last("VACA_DYNAMIC_SLOTS").as_deref(), Some(DYNAMIC_SLOTS_SEGUROS));
    }

    #[test]
    fn the_safe_base_is_the_default() {
        // What the app opens with: `Mejor`, no RT/stand-in/green, repaint 4
        // and the measured dynamic tables. This is the base the 6-dic fix left.
        let a = Ajustes::defaults();
        assert_eq!(a.get("preset"), "mejor");
        assert_eq!(a.get("modo"), "auto");
        assert!(!a.on("trazado_rayos"));
        assert!(!a.on("reflejos"));
        assert!(!a.on("filtro_verde"));
        let c = a.chosen();
        assert_eq!(c.mode, "quality");
        assert_eq!(c.framegen, 2);
        let env = a.engine(std::path::Path::new("x"));
        let last = |k: &str| env.iter().rev().find(|(n, _)| *n == k).map(|(_, v)| v.clone());
        assert_eq!(last("VACA_DYNAMIC_SLOTS").as_deref(), Some(DYNAMIC_SLOTS_SEGUROS));
        assert_eq!(last("VACA_HW_RT").as_deref(), Some(""));
        assert_eq!(last("VACA_AMBIENT_SPECULAR").as_deref(), Some(""));
        assert_eq!(last("VACA_RAYMISS_KEEP").as_deref(), Some(""));
        assert_eq!(last("VACA_AMBIENT_CHROMA_SCRUB").as_deref(), Some("1"));
        assert_eq!(last("VACA_PAINTED_EVERY").as_deref(), Some("4"));
    }

    #[test]
    fn the_menu_shows_the_preset_value_it_applies() {
        let mut a = Ajustes::defaults();
        assert!(a.set("modo", "personal"));
        assert!(a.set("dlss", "balanced"));
        // Mejor still plays Quality; the screen must say so.
        assert_eq!(a.mostrado("dlss"), "quality");
        assert!(a.set("preset", "rendimiento"));
        assert_eq!(a.mostrado("dlss"), "balanced");
        assert_eq!(a.mostrado("fg"), "0");
        assert!(a.set("preset", "personal"));
        assert_eq!(a.mostrado("dlss"), "balanced");
    }

    #[test]
    fn the_performance_preset_uses_balanced() {
        let mut a = Ajustes::defaults();
        assert!(a.set("preset", "rendimiento"));
        let c = a.chosen();
        assert_eq!(c.mode, "balanced");
        assert_eq!(c.framegen, 0);
        let env = a.engine(std::path::Path::new("x"));
        let last = |k: &str| env.iter().rev().find(|(n, _)| *n == k).map(|(_, v)| v.clone());
        assert_eq!(last("VACA_DYNAMIC_SLOTS").as_deref(), Some(DYNAMIC_SLOTS_SEGUROS));
        assert_eq!(last("VACA_HW_RT").as_deref(), Some(""));
        assert_eq!(last("VACA_AMBIENT_SPECULAR").as_deref(), Some(""));
        assert_eq!(last("VACA_RAYMISS_KEEP").as_deref(), Some(""));
        assert_eq!(last("VACA_AMBIENT_CHROMA_SCRUB").as_deref(), Some("1"));
    }

    #[test]
    fn a_legacy_file_with_a_retired_value_keeps_the_default() {
        // `boton_camara=auto` was retired: a file written by an older build
        // must not poison the setting. `load` goes through `set`, which
        // rejects a retired value and leaves the default in place.
        let dir = std::env::temp_dir().join("galifornia-legacy-load-test");
        std::fs::create_dir_all(&dir).expect("crear la carpeta temporal");
        let file = dir.join("galifornia-ajustes.txt");
        std::fs::write(&file, "boton_camara=auto\npreset=mejor\n").expect("escribir el fichero viejo");
        let a = Ajustes::load(&file);
        assert_eq!(a.get("boton_camara"), "view", "el valor retirado cae al default");
        assert_eq!(a.get("preset"), "mejor", "los valores vigentes se cargan");
        std::fs::remove_file(&file).ok();
        std::fs::remove_dir(&dir).ok();
    }

    #[test]
    fn every_mode_sets_what_it_says() {
        for modo in [Modo::Fps, Modo::Equilibrado, Modo::Calidad] {
            for key in DE_LOS_MODOS {
                let v = mode_value(modo, key).expect(key);
                assert!(allowed(key, v), "{key}={v}");
            }
        }
        let mut a = Ajustes::defaults();
        assert!(a.set("modo", "equilibrado"));
        assert_eq!(a.efectivo("nitidez"), "0.2");
        assert_eq!(a.efectivo("modelo_dlss"), "k");
        assert_eq!(mode_value(Modo::Equilibrado, "dlss"), Some("dlaa"));
        assert!(a.set("nitidez", "0.5"));
        assert!(a.set("modo", "personal"));
        assert_eq!(a.efectivo("nitidez"), "0.5");
    }

    #[test]
    fn real_rays_take_away_the_stand_in_light() {
        let mut a = Ajustes::defaults();
        assert!(a.set("preset", "rt"));
        assert!(a.set("trazado_rayos", "1"));
        let env = a.engine(std::path::Path::new("x"));
        let last = |k: &str| env.iter().rev().find(|(n, _)| *n == k).map(|(_, v)| v.clone());
        assert_eq!(last("VACA_HW_RT").as_deref(), Some("1"));
        assert_eq!(last("VACA_AMBIENT").as_deref(), Some(""));
        assert_eq!(last("VACA_AMBIENT_RT").as_deref(), Some(""));
        assert_eq!(last("VACA_AMBIENT_AIR").as_deref(), Some(""));
        // RT also says 0, not empty: an unset scrub would mean ON.
        assert_eq!(last("VACA_AMBIENT_CHROMA_SCRUB").as_deref(), Some("0"));
        assert_eq!(last("VACA_NAN_SCRUB").as_deref(), Some("1"));
    }

    #[test]
    fn the_engine_switches_start_as_the_measured_base() {
        let a = Ajustes::defaults();
        for &(key, _, default, values) in super::MOTOR {
            assert_eq!(a.get(key), default, "{key}");
            assert!(allowed(key, default), "{key}");
            assert!(values.is_empty() || values.contains(&default), "{key}");
        }
        let env = a.engine(std::path::Path::new("x"));
        let last = |k: &str| env.iter().rev().find(|(n, _)| *n == k).map(|(_, v)| v.clone());
        assert_eq!(last("VACA_RELAY").as_deref(), Some("2"));
        assert_eq!(last("VACA_TEXSPK_PASS_MS").as_deref(), Some("16"));
        assert_eq!(last("VACA_TEXTURE_ROOM_PERCENT").as_deref(), Some("90"));
        assert_eq!(last("VACA_TEXTURE_NO_WAIT").as_deref(), None);
        assert_eq!(last("VACA_ASYNC_SUBMIT").as_deref(), Some(""));
        let mut b = Ajustes::defaults();
        assert!(b.set("m_relevo", "1"));
        assert!(!b.set("m_relevo", "5"));
        assert!(b.set("m_ms_texturas", "24"));
        assert!(!b.set("m_ms_texturas", "99"));
    }

    #[test]
    fn series_s_never_gets_dlaa() {
        let mut a = Ajustes::defaults();
        assert!(a.set("modo", "personal"));
        assert!(a.set("dlss", "dlaa"));
        assert!(a.set("consola", "series-s"));
        let c = a.chosen();
        assert_eq!(c.console, "series-s");
        assert_ne!(c.mode, "dlaa");
    }

    #[test]
    fn the_profile_runs_only_when_asked() {
        let mut a = Ajustes::defaults();
        assert!(a.chosen().logging);
        assert!(!a.chosen().profiling, "off by default (run 220457)");
        assert!(a.set("perfil", "1"));
        assert!(a.chosen().profiling);
        assert!(!a.set("perfil", "2"));
        assert!(a.set("perfil", "0"));
        assert!(!a.chosen().profiling);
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
}
