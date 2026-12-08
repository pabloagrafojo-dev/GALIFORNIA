//! The screens of the design, laid out and drawn each frame: the main menu
//! and the pause menu (options on the left, the AI mark on the right), the
//! screens over them (new game, continue, settings, save, quit), the loading
//! screen and the notices. Everything the user can press is also left in
//! `App::widgets` for the mouse, the keys and the pad.
//!
//! Sizes are the design's CSS pixels, scaled by the menus' own scale setting.

use std::mem::ManuallyDrop;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

use super::escena::{self, brand_mark_place, clamp, MARK_H, MARK_W};
use super::gfx::{ellipse, hex, rect, rgba, scale, Align, Color, Fuente, Gfx, Txt, IDENTITY};
use super::{opciones, Accion, App, Pantalla, Widget};

#[derive(Clone, Copy, Debug)]
pub enum Fmt {
    Pct,
    ZonaMuerta,
    Veces,
    Escala,
    Sombras,
    Ms,
    Mb,
}

#[derive(Clone, Copy, Debug)]
pub enum Tipo {
    Toggle,
    Choice(&'static [(&'static str, &'static str)]),
    Range { min: f32, max: f32, step: f32, fmt: Fmt },
}

/// A setting as the settings screen shows it.
pub struct Def {
    pub tab: usize,
    pub key: &'static str,
    pub label: &'static str,
    pub tipo: Tipo,
    pub hint: &'static str,
}

// "Rayos" goes last: the tabs before it keep their numbers.
pub const TABS: [&str; 8] = ["Juego", "Imagen", "Luz y efectos", "Mando", "Teclado y ratón", "Interfaz", "Avanzado", "Rayos"];

pub static DEFS: &[Def] = &[
    // Juego.
    Def { tab: 0, key: "pov", label: "Cámara en primera persona (POV)", tipo: Tipo::Toggle, hint: "A pie, la cámara elegida abajo se ve desde los ojos. Se cambia como siempre: cruceta abajo y X. La altura y la distancia a la cara se ajustan en galifornia-ojos.txt. También desde la pausa: Esc o F1 → Cámara." },
    Def {
        tab: 0,
        key: "fps_vista",
        label: "Visor de FPS",
        tipo: Tipo::Choice(&[("0", "Desactivado"), ("1", "FPS totales"), ("2", "Desglosados"), ("3", "FPS + avanzado")]),
        hint: "Totales: la línea de FPS. Desglosados: también el panel con gráficas. Avanzado: además, qué limita cada fotograma. Cambia en marcha.",
    },
    Def {
        tab: 0,
        key: "boton_camara",
        label: "Botón que cambia la cámara en el juego",
        tipo: Tipo::Choice(&[("view", "View"), ("rs", "Stick derecho (R3)"), ("ls", "Stick izquierdo (L3)"), ("down", "Cruceta abajo"), ("up", "Cruceta arriba"), ("left", "Cruceta izquierda"), ("right", "Cruceta derecha"), ("y", "Y"), ("x", "X"), ("rb", "RB"), ("lb", "LB")]),
        hint: "No hay buscador: GALIFORNIA no pulsa teclas para encontrar la cámara. La cámara 3 se sustituye en el pool de cámaras (experimental). View abre el mapa en este juego.",
    },
    Def {
        tab: 0,
        key: "camara_primera",
        label: "Dónde va la primera persona",
        tipo: Tipo::Choice(&[("4", "Cámara 4, después de la 3"), ("1", "En lugar de la cámara 1"), ("2", "En lugar de la cámara 2"), ("3", "En lugar de la cámara 3")]),
        hint: "En el juego, mantén la cruceta abajo y cambia de cámara con X. Cámara 3: la tercera del menú pasa a ser la primera persona; no hay búsqueda ni pulsaciones automáticas.",
    },
    // Imagen.
    Def {
        tab: 1,
        key: "preset",
        label: "Preset de rendimiento",
        tipo: Tipo::Choice(&[("mejor", "Mejor (recomendado)"), ("normal", "Normal (igual que Mejor)"), ("rendimiento", "Rendimiento (DLSS Balanced, sin FG)"), ("reflejos", "Reflejos baratos"), ("cache", "Caché de vistas (A/B)"), ("rt", "RT experimental (no estable)"), ("personal", "Personalizado")]),
        hint: "Mejor: DLSS Quality, FG 2X y envío separado, sin stand-in ni filtro verde (28,9 FPS medidos); el default. Normal: igual que Mejor. Rendimiento: DLSS Balanced y sin FG (más FPS, menos definición; sin los destellos del generador). Reflejos: añade el stand-in de reflejos (puede dejar sombras raras). Caché: A/B de caché de vistas. RT: solo diagnóstico; puede perder el dispositivo. El A/B de texturas se retiró: bajaba las tablas dinámicas y el juego fallaba al cerrar la lista de comandos (0x80070057). Si el primer vídeo sale negro, prueba Normal o --fg0.",
    },
    Def {
        tab: 1,
        key: "modo",
        label: "Modo",
        tipo: Tipo::Choice(&[("auto", "Automático (tu equipo)"), ("fps", "Máximo de FPS"), ("equilibrado", "Equilibrado"), ("calidad", "Calidad"), ("personal", "Personalizado")]),
        hint: "Máximo de FPS: DLSS Equilibrado. Equilibrado: DLAA nativo, el probado. Calidad: DLAA y texturas al máximo. Los tres con el modelo K y Frame Generation 2x si tu tarjeta lo tiene.",
    },
    Def {
        tab: 1,
        key: "dlss",
        label: "Escala de DLSS",
        tipo: Tipo::Choice(&[("quality", "Calidad · 1706×960"), ("balanced", "Equilibrado · 1484×835"), ("performance", "Rendimiento · 1280×720"), ("ultraperformance", "Ultra rendimiento · 853×480"), ("dlaa", "DLAA · nativa 2560×1440"), ("off", "Desactivado")]),
        hint: "A qué resolución pinta el juego antes de que DLSS la lleve a 2560×1440. Cambiarlo pasa el modo a Personalizado.",
    },
    Def {
        tab: 1,
        key: "fg",
        label: "Frame Generation",
        tipo: Tipo::Choice(&[("0", "Desactivada"), ("2", "2x"), ("3", "3x (MFG Unlocker)")]),
        hint: "Fotogramas generados por cada uno pintado (RTX 40 o posterior). Solo con la ventana del juego delante.",
    },
    Def {
        tab: 1,
        key: "modelo_dlss",
        label: "Modelo de DLSS",
        tipo: Tipo::Choice(&[("auto", "Automático (el que recomienda NVIDIA)"), ("", "El del juego"), ("k", "K"), ("j", "J"), ("m", "M"), ("l", "L")]),
        hint: "K: el probado, el más nítido con DLAA. Automático: el que recomienda NVIDIA para cada escala.",
    },
    Def { tab: 1, key: "nitidez", label: "Nitidez de DLSS", tipo: Tipo::Range { min: 0.0, max: 1.0, step: 0.05, fmt: Fmt::Pct }, hint: "" },
    Def {
        tab: 1,
        key: "limite_fps",
        label: "Límite de fotogramas",
        tipo: Tipo::Choice(&[("1000", "Sin límite"), ("120", "120"), ("60", "60"), ("30", "30 (el del juego)")]),
        hint: "Sin límite es lo probado. Un límite nunca sube los FPS; solo reparte los fotogramas más parejos.",
    },
    Def { tab: 1, key: "fg_pausa_videos", label: "Pausar Frame Generation en los vídeos", tipo: Tipo::Toggle, hint: "El juego trabaja con un vídeo casi cada fotograma en el mundo: activado puede dejar Frame Generation apagada toda la partida. Apagado es lo probado." },
    Def { tab: 1, key: "m_forzar_mfg", label: "Forzar 3x en RTX 40 (mod)", tipo: Tipo::Choice(&[("", "No"), ("1", "Sí")]), hint: "Solo con Frame Generation 3x: obliga al mod MFG Unlocker en tarjetas RTX 40. Experimental." },
    Def { tab: 1, key: "pasos", label: "Pasos en la tarjeta", tipo: Tipo::Toggle, hint: "Copias y rellenos de cada envío hechos en la GPU: más FPS." },
    Def {
        tab: 1,
        key: "m_anisotropo",
        label: "Filtrado anisótropo",
        tipo: Tipo::Choice(&[("16,all", "16x en todo el mundo (recomendado)"), ("16", "16x solo donde el juego ya lo usa"), ("", "Como la consola (2x-8x)")]),
        hint: "Nitidez de carreteras, aceras y paredes vistas de lado, en los filtros que el juego guarda en sus montones. Cuesta muy poco a la tarjeta.",
    },
    Def { tab: 1, key: "pantalla_completa", label: "Pantalla completa sin bordes", tipo: Tipo::Toggle, hint: "" },
    // Luz y efectos (los del F1).
    Def {
        tab: 2,
        key: "luz",
        label: "Estimación de luz indirecta",
        tipo: Tipo::Choice(&[("0.6", "0,6 (recomendada)"), ("0.8", "0,8"), ("1", "1"), ("0.5", "0,5"), ("0", "Desactivada")]),
        hint: "Sustituye la luz que el juego calcula con rayos (sin rayos, el interior queda negro).",
    },
    Def { tab: 2, key: "reflejos", label: "Estimación de reflejos", tipo: Tipo::Toggle, hint: "Quita algo de gris en hojas a la sombra, pero deja manchas oscuras en la ropa según el ángulo. Apagada por defecto." },
    Def { tab: 2, key: "aclarar_sombras", label: "Aclarar sombras", tipo: Tipo::Range { min: 0.0, max: 0.3, step: 0.03, fmt: Fmt::Sombras }, hint: "" },
    Def {
        tab: 2,
        key: "niebla",
        label: "Límite de la niebla",
        tipo: Tipo::Choice(&[("1", "1 (recomendado)"), ("1.5", "1,5"), ("2", "2"), ("0", "Sin límite")]),
        hint: "Sin rayos, el aire de las habitaciones toma la luz del cielo: un velo marrón al atardecer.",
    },
    Def { tab: 2, key: "luz_un_rebote", label: "Luz indirecta de un solo rebote", tipo: Tipo::Toggle, hint: "La estimación no se ilumina a sí misma: menos velo gris en sombras y habitaciones claras." },
    Def { tab: 2, key: "filtro_verde", label: "Filtro del verde neón", tipo: Tipo::Toggle, hint: "Quita los picos verde ácido de las palmeras." },
    Def { tab: 2, key: "sondas_neutras", label: "Luz neutra en las sondas", tipo: Tipo::Toggle, hint: "Quita destellos de color en la luz indirecta, y también su color bueno." },
    // Rayos: the rays' own tab (7-dic), for whoever wants to try them.
    Def {
        tab: 7,
        key: "rt_ahorro",
        label: "Sin rayos: saltar lo que solo les sirve a ellos",
        tipo: Tipo::Choice(&[("1", "El reparto de sombras (probado)"), ("2", "Todo (por probar: mirar pelo y personajes)"), ("0", "Nada")]),
        hint: "Con los rayos apagados el juego sigue preparando trabajo para ellos. Probado el 7-dic: quitar el reparto del coste de sombras ahorra 1,5 ms por fotograma sin cambio a la vista. «Todo» quita además la geometría que solo se calcula para los rayos (personajes animados, pelo, sondas): sin probar. Con los rayos encendidos no se quita nada.",
    },
    Def { tab: 7, key: "trazado_rayos", label: "Trazado de rayos por hardware (experimental)", tipo: Tipo::Toggle, hint: "La luz, sombras y reflejos del propio juego con la RTX, sin nuestra luz de sustitución. ~10-12 FPS. Hoy se cuelga a los 45-70 s (en estudio): solo para pruebas." },
    Def {
        tab: 2,
        key: "desbordes",
        label: "Píxeles demasiado brillantes",
        tipo: Tipo::Choice(&[("1", "En negro (probado)"), ("2", "Al brillo máximo (experimental)")]),
        hint: "Faros, sol en el asfalto o la arena: un valor que se sale de rango salía como una mota negra. Cambiarlo rehace la caché de shaders (Ajustes → actualizar shaders, o un arranque más lento).",
    },
    Def { tab: 2, key: "luz_agua", label: "Luz del agua", tipo: Tipo::Toggle, hint: "Puede dejar bloques oscuros bajo el agua." },
    Def {
        tab: 2,
        key: "caras_calima",
        label: "Reubicación de calcomanías y calima",
        tipo: Tipo::Choice(&[("fuera", "Las dos fuera (más rápido)"), ("calcomanias", "Solo calcomanías (sin calima)"), ("calima", "Solo calima"), ("dentro", "Las dos dentro (puede emborronar)")]),
        hint: "Dos pasadas del juego: recolocar calcomanías (marcas en el suelo) y la calima del calor. La calima emborrona bloques de la imagen con DLSS (carretera, siluetas de personajes); por eso se pueden elegir por separado.",
    },
    // Mando.
    Def {
        tab: 3,
        key: "controles",
        label: "Tipo de control",
        tipo: Tipo::Choice(&[("auto", "Automático"), ("gamepad", "Mando Xbox"), ("dualsense", "DualSense nativo"), ("keyboard", "Solo teclado")]),
        hint: "Automático usa el mando que haya conectado y el teclado a la vez.",
    },
    Def {
        tab: 3,
        key: "playstation",
        label: "Mandos de PlayStation",
        tipo: Tipo::Choice(&[("auto", "Si no hay mando Xbox"), ("1", "Siempre, junto a los Xbox"), ("0", "Nunca")]),
        hint: "",
    },
    Def {
        tab: 3,
        key: "zona_muerta",
        label: "Zona muerta de los sticks",
        tipo: Tipo::Range { min: 0.0, max: 0.35, step: 0.01, fmt: Fmt::ZonaMuerta },
        hint: "Súbela si la cámara o el personaje se mueven solos.",
    },
    Def { tab: 3, key: "vibracion", label: "Vibración", tipo: Tipo::Toggle, hint: "" },
    Def { tab: 3, key: "intercambiar_ab", label: "Intercambiar A y B", tipo: Tipo::Toggle, hint: "Para quien viene de mandos donde aceptar es el botón de la derecha." },
    Def { tab: 3, key: "un_mando", label: "Un solo mando para todo", tipo: Tipo::Toggle, hint: "Recomendado: el juego ve siempre un mando, aunque lo conectes o desconectes." },
    Def { tab: 3, key: "genericos", label: "Mandos genéricos USB", tipo: Tipo::Toggle, hint: "" },
    // Teclado y ratón.
    Def { tab: 4, key: "raton_teclado", label: "Ratón y teclado nativos", tipo: Tipo::Toggle, hint: "El ratón mueve la cámara como en un juego de PC." },
    Def { tab: 4, key: "sens_raton", label: "Sensibilidad del ratón", tipo: Tipo::Range { min: 0.02, max: 0.2, step: 0.005, fmt: Fmt::Veces }, hint: "" },
    Def { tab: 4, key: "invertir_y", label: "Invertir eje vertical", tipo: Tipo::Toggle, hint: "" },
    Def { tab: 4, key: "capturar_raton", label: "Capturar el ratón", tipo: Tipo::Toggle, hint: "El puntero no sale de la ventana del juego." },
    Def { tab: 4, key: "teclado_ingles", label: "Teclado en inglés dentro del juego", tipo: Tipo::Toggle, hint: "Para que otro idioma de entrada de Windows no se quede con las teclas." },
    Def { tab: 4, key: "autocentrado", label: "Autocentrar la cámara en vehículos", tipo: Tipo::Toggle, hint: "" },
    // Interfaz.
    Def { tab: 5, key: "ui_escala", label: "Escala de los menús", tipo: Tipo::Range { min: 80.0, max: 120.0, step: 1.0, fmt: Fmt::Escala }, hint: "" },
    Def { tab: 5, key: "ui_movimiento", label: "Reducir movimiento", tipo: Tipo::Toggle, hint: "Sin flotar, sin ondas y sin la animación de entrada." },
    Def { tab: 5, key: "ui_contraste", label: "Contraste reforzado", tipo: Tipo::Toggle, hint: "" },
    Def { tab: 5, key: "registro", label: "Registro de rendimiento", tipo: Tipo::Toggle, hint: "Un log y un CSV por partida en la carpeta logs." },
    // Avanzado.
    Def {
        tab: 6,
        key: "texturas_repintadas",
        label: "Texturas que el juego repinta",
        tipo: Tipo::Choice(&[("0", "Revisión normal"), ("4", "Revisar cada 4 fotogramas"), ("1", "Revisar cada fotograma")]),
        hint: "Las que el juego cambia sin avisar: más a menudo, menos destellos y texturas tardías; cuesta tiempo.",
    },
    Def { tab: 6, key: "texturas_sin_espera", label: "No esperar a las texturas", tipo: Tipo::Toggle, hint: "Una textura que aún carga se ve como esté: menos tirones, borrosa un momento." },
    // Avanzado · texturas (deslizadores).
    Def { tab: 6, key: "m_ms_texturas", label: "Tiempo por fotograma para subir texturas", tipo: Tipo::Range { min: 4.0, max: 32.0, step: 2.0, fmt: Fmt::Ms }, hint: "Cuánto puede tardar cada fotograma en poner al día las texturas. Más: menos texturas tardías y grises; menos: más FPS. Probado: 16." },
    Def { tab: 6, key: "m_vram_texturas", label: "Memoria de vídeo para texturas", tipo: Tipo::Range { min: 50.0, max: 97.0, step: 1.0, fmt: Fmt::Escala }, hint: "Parte del presupuesto de la tarjeta que pueden ocupar las texturas. Probado: 96 %." },
    Def { tab: 6, key: "m_margen_caras_mb", label: "Reserva para caras y piel", tipo: Tipo::Range { min: 0.0, max: 512.0, step: 64.0, fmt: Fmt::Mb }, hint: "Memoria guardada para las primeras subidas de caras: sin ella una cara puede salir negra un momento. Probado: 512 MB." },
    // Avanzado · motor (lo que ofrecía el menú F1; por defecto, lo medido).
    Def { tab: 6, key: "m_relevo", label: "Relevo de envíos", tipo: Tipo::Choice(&[("2", "2 (probado)"), ("1", "1"), ("0", "Apagado")]), hint: "Un hilo aparte prepara y envía el trabajo a la tarjeta. 2 es lo medido." },
    Def { tab: 6, key: "m_hilos_traduccion", label: "Traducción en hilos propios", tipo: Tipo::Choice(&[("1", "Sí (probado)"), ("0", "No")]), hint: "Las llamadas del juego se traducen en hilos del motor. Sin ella, Frame Generation necesita el envío asíncrono." },
    Def { tab: 6, key: "m_unir_partes", label: "Unir partes de envíos", tipo: Tipo::Choice(&[("8", "8 (probado)"), ("", "No")]), hint: "" },
    Def { tab: 6, key: "m_envio_asincrono", label: "Envío asíncrono", tipo: Tipo::Choice(&[("", "No (probado)"), ("1", "Sí")]), hint: "Para Frame Generation sin la traducción en hilos propios." },
    Def { tab: 6, key: "m_envio_separado", label: "Envío separado", tipo: Tipo::Choice(&[("1", "Sí (probado)"), ("", "No")]), hint: "Un hilo manda lo preparado mientras el de envío prepara el siguiente: en la prueba 17, 26–31 FPS y menos espera del cerrojo." },
    Def { tab: 6, key: "m_constantes_en_sitio", label: "Montón de constantes en su sitio", tipo: Tipo::Choice(&[("1", "Sí"), ("", "No (pruebas)")]), hint: "Sí: la tarjeta lo lee de la memoria del PC (PCIe) y trabaja ~35 % más. No: tarjeta más libre, pero hoy deja ecos en lo que se mueve." },
    Def { tab: 6, key: "m_bloque_en_tarjeta", label: "Bloque de constantes en la tarjeta", tipo: Tipo::Choice(&[("1", "Sí (probado)"), ("", "No")]), hint: "Sí: el bloque vive en la memoria de la tarjeta y ella misma copia lo que escribe la CPU; la tarjeta trabaja ~40 % menos. No: la tarjeta lo lee del PC." },
    Def { tab: 6, key: "m_lista_guarda_texturas", label: "Texturas guardadas por lista", tipo: Tipo::Choice(&[("", "No (recomendado)"), ("1", "Sí")]), hint: "No: cada ranura guarda la suya; con «Sí» el pelo se vio peor. Sí: cada lista de dibujos guarda una vez las texturas de sus tablas; la traducción cuesta ~10 % menos." },
    Def { tab: 6, key: "m_anisotropo_shaders", label: "Anisótropo también en los filtros de los shaders", tipo: Tipo::Choice(&[("", "No (recomendado)"), ("1", "Sí")]), hint: "Sí: también los filtros fijos de los shaders. Rehace los pipelines: la primera partida (y quizá la segunda) carga muy despacio y va a tirones varios minutos mientras se compilan." },
    Def { tab: 6, key: "m_cola_por_fotograma", label: "Cola de texturas por fotograma", tipo: Tipo::Choice(&[("1", "Sí (recomendado)"), ("", "No")]), hint: "Sí: la revisión de las texturas mira solo las que tocan en cada fotograma, y los hilos que traducen esperan menos a la cola. No: la recorre entera cada vez." },
    Def { tab: 6, key: "m_lotes_indirectos", label: "Lotes de dibujos indirectos", tipo: Tipo::Choice(&[("2", "2 (probado)"), ("1", "1"), ("0", "Apagado")]), hint: "" },
    Def { tab: 6, key: "m_sin_copias_grandes", label: "Saltar copias de vuelta grandes", tipo: Tipo::Choice(&[("1", "Sí (probado)"), ("", "No")]), hint: "" },
    Def { tab: 6, key: "m_vistas_suaves", label: "Vistas suaves (sin congelaciones al cortar)", tipo: Tipo::Choice(&[("copies", "Sí (probado)"), ("", "No")]), hint: "" },
    Def { tab: 6, key: "m_profundidad_temprana", label: "Prueba de profundidad temprana", tipo: Tipo::Choice(&[("1", "Sí (probado)"), ("", "No")]), hint: "La de la consola. Cambiarla rehace la caché de shaders." },
    Def { tab: 6, key: "m_barreras_estrechas", label: "Barreras de la tarjeta estrechas", tipo: Tipo::Choice(&[("", "No (probado)"), ("1", "Sí")]), hint: "Medido: ruido (+0,4 a +1,2 ms)." },
    Def { tab: 6, key: "m_constantes_tras_copias", label: "Constantes tras copias colocadas", tipo: Tipo::Choice(&[("", "No (probado)"), ("1", "Sí")]), hint: "" },
    Def { tab: 6, key: "m_comparar_desde_kb", label: "Comparar en la tarjeta desde", tipo: Tipo::Choice(&[("", "Lo del motor"), ("64", "64 KB"), ("1024", "1024 KB")]), hint: "" },
    Def {
        tab: 7,
        key: "rt_prueba",
        label: "Prueba del trazado de rayos",
        tipo: Tipo::Choice(&[("normal", "Normal"), ("sin_rayos", "Estructuras sin rayos por hardware"), ("sin_refit", "Estructuras rehechas enteras"), ("en_sitio", "Reescribir en sitio (como antes de la Ronda 32)")]),
        hint: "Solo con el trazado por hardware activado, para diagnóstico. Normal: desde la Ronda 32 ninguna estructura se reescribe en el búfer que tiene (por probar). Los otros tres se colgaban.",
    },
    Def {
        tab: 6,
        key: "consola",
        label: "Consola que se emula",
        tipo: Tipo::Choice(&[("series-x", "Series X (2560×1440)"), ("series-s", "Series S (más rápida, menos detalle)")]),
        hint: "Series S: menos objetos y detalle, sin DLAA (pasa a DLSS Calidad). En una RTX 4090 da casi los mismos FPS con mucha menos calidad (probado).",
    },
    Def { tab: 6, key: "perfil", label: "Perfil de rendimiento (90-210 s)", tipo: Tipo::Toggle, hint: "Apagado por defecto. Encendido, de los 90 a los 210 s de partida apunta dónde se va el tiempo de los hilos, en un fichero junto al registro (hace falta el «Registro de rendimiento»). Mientras dura, la partida va algo más lenta (en 220457, de 2 a 9 ms por fotograma muestreando cada 5 ms; ahora muestrea cada 10 ms)." },
];

/// A setting's value as the screen shows it.
fn shown(fmt: Fmt, v: f32) -> String {
    match fmt {
        Fmt::Pct => format!("{}%", (v * 100.0).round()),
        Fmt::ZonaMuerta if v <= 0.0 => "Del juego".into(),
        Fmt::ZonaMuerta => format!("{}%", (v * 100.0).round()),
        Fmt::Veces => format!("×{:.2}", v / 0.06),
        Fmt::Escala => format!("{}%", v.round()),
        Fmt::Sombras => format!("{}%", (v / 0.3 * 100.0).round()),
        Fmt::Ms => format!("{} ms", v.round()),
        Fmt::Mb => format!("{} MB", v.round()),
    }
}

const PAPER: u32 = 0xfff1ec;
const PINK: u32 = 0xff4e9b;
const ORANGE: u32 = 0xffad75;
const AQUA: u32 = 0x77e1dc;

/// One frame of the menus being drawn (or, `dry`, only measured).
struct Ui<'a> {
    app: &'a App,
    g: &'a Gfx,
    rt: &'a ID2D1RenderTarget,
    /// The menus' scale, and the window in the menus' pixels.
    s: f32,
    w: f32,
    h: f32,
    clock: f32,
    dry: bool,
    /// Whether what is drawn can be pressed (not under a screen fading in).
    live: bool,
    out: Vec<Widget>,
    /// The screen's "← Volver", pressed last in the order of the keys and the pad.
    back: Option<D2D_RECT_F>,
}

impl App {
    /// The frame, between `BeginDraw` and `EndDraw`.
    pub(super) fn draw(&mut self) {
        let reduced = self.reduced();
        if !self.intro_done {
            if self.intro_at.is_none() && self.t0.elapsed() > Duration::from_millis(700) {
                self.intro_at = Some(Instant::now());
            }
            if let Some(at) = self.intro_at {
                let t = at.elapsed().as_secs_f32();
                if reduced && t < escena::MENU_AT {
                    self.intro_at = Some(Instant::now() - Duration::from_secs_f32(escena::MENU_AT));
                }
                if t >= escena::MENU_AT + escena::MENU_FOR {
                    self.intro_done = true;
                }
            }
        }
        if let Some((_, error, at)) = &self.toast {
            if at.elapsed().as_secs_f32() > if *error { 7.6 } else { 3.8 } {
                self.toast = None;
            }
        }
        let _ = self.mundo.ensure(&self.g, &self.mark);
        let s = (self.ajustes.number("ui_escala") / 100.0).clamp(0.8, 1.2);
        let out = {
            let mut ui = Ui {
                app: &*self,
                g: &self.g,
                rt: &self.g.rt,
                s,
                w: self.g.w / s,
                h: self.g.h / s,
                clock: self.clock(),
                dry: false,
                live: true,
                out: Vec::new(),
                back: None,
            };
            ui.frame();
            ui.out
        };
        self.widgets = out;
    }
}

impl Ui<'_> {
    // --- Drawing, measuring, pressing.

    fn reduced(&self) -> bool {
        self.app.reduced()
    }

    /// An alpha, stronger with the contrast setting.
    fn a(&self, alpha: f32) -> f32 {
        if self.app.ajustes.on("ui_contraste") {
            (alpha * 1.3 + 0.1).min(1.0)
        } else {
            alpha
        }
    }

    fn c(&self, rgb: u32, alpha: f32) -> Color {
        hex(rgb, self.a(alpha))
    }

    fn fill(&self, r: D2D_RECT_F, c: Color) {
        if !self.dry {
            // SAFETY: drawing between BeginDraw and EndDraw.
            unsafe { self.rt.FillRectangle(&r, self.g.solid(c)) };
        }
    }

    fn fill_with(&self, r: D2D_RECT_F, brush: &ID2D1Brush) {
        if !self.dry {
            // SAFETY: as above.
            unsafe { self.rt.FillRectangle(&r, brush) };
        }
    }

    /// A gradient from `(x0, y0)` to `(x1, y1)`; none when only measuring.
    fn grad(&self, x0: f32, y0: f32, x1: f32, y1: f32, stops: &[(f32, Color)]) -> Option<ID2D1LinearGradientBrush> {
        if self.dry {
            return None;
        }
        self.g.linear(x0, y0, x1, y1, stops).ok()
    }

    fn hit(&mut self, r: D2D_RECT_F, a: Accion) {
        if self.dry || !self.live {
            return;
        }
        let s = self.s;
        self.out.push(Widget { r: D2D_RECT_F { left: r.left * s, top: r.top * s, right: r.right * s, bottom: r.bottom * s }, a });
    }

    /// Whether `a` (at `r`) has the focus or the mouse.
    fn lit(&self, a: Accion, r: D2D_RECT_F) -> bool {
        if self.dry || !self.live {
            return false;
        }
        let focused = self.app.foco.and_then(|i| self.app.widgets.get(i)).is_some_and(|w| w.a == a);
        let (mx, my) = (self.app.mouse.0 / self.s, self.app.mouse.1 / self.s);
        focused || (mx >= r.left && mx <= r.right && my >= r.top && my <= r.bottom)
    }

    /// One line of text with its top at `y`; its size.
    fn text(&self, t: &Txt, x: f32, y: f32, align: Align, c: Color) -> (f32, f32) {
        let Ok(layout) = self.g.layout(t, 0.0) else { return (0.0, 0.0) };
        let (w, h) = Gfx::size(&layout);
        if !self.dry {
            let x = match align {
                Align::Left => x,
                Align::Center => x - w / 2.0,
                Align::Right => x - w,
            };
            self.g.draw(self.rt, &layout, x, y, self.g.solid(c));
        }
        (w, h)
    }

    /// Wrapped text, `max_w` wide, lines `line` apart; its height.
    fn para(&self, t: &Txt, x: f32, y: f32, max_w: f32, line: f32, c: Color) -> f32 {
        let Ok(layout) = self.g.layout(t, max_w) else { return 0.0 };
        self.g.line_height(&layout, line);
        if !self.dry {
            self.g.draw(self.rt, &layout, x, y, self.g.solid(c));
        }
        Gfx::size(&layout).1
    }

    fn measure(&self, t: &Txt) -> (f32, f32) {
        self.g.measure(t)
    }

    /// What `f` draws, at `alpha` over what is below.
    fn faded(&mut self, alpha: f32, f: impl FnOnce(&mut Self)) {
        if alpha >= 0.999 || self.dry {
            f(self);
            return;
        }
        // SAFETY: a layer of this target, pushed and popped here.
        let layer = unsafe { self.rt.CreateLayer(None) };
        let Ok(layer) = layer else {
            f(self);
            return;
        };
        let params = D2D1_LAYER_PARAMETERS {
            contentBounds: rect(-1e6, -1e6, 2e6, 2e6),
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: IDENTITY,
            opacity: alpha.max(0.0),
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        // SAFETY: as above.
        unsafe { self.rt.PushLayer(&params, &layer) };
        f(self);
        // SAFETY: as above.
        unsafe { self.rt.PopLayer() };
    }

    fn window_space(&self) {
        // SAFETY: plain setting on our target.
        unsafe { self.rt.SetTransform(&IDENTITY) };
    }

    fn menu_space(&self) {
        // SAFETY: plain setting on our target.
        unsafe { self.rt.SetTransform(&scale(self.s, self.s)) };
    }

    // --- The frame.

    fn frame(&mut self) {
        self.window_space();
        // SAFETY: drawing between BeginDraw and EndDraw.
        unsafe { self.rt.Clear(Some(&hex(0x080710, 1.0))) };
        if !self.app.intro_done {
            let t = self.app.intro_at.map(|at| at.elapsed().as_secs_f32());
            let _ = self.app.intro.draw(self.g, self.rt, &self.app.mark, t, self.clock, self.reduced());
            let k = t.map_or(0.0, |t| ((t - escena::MENU_AT) / escena::MENU_FOR).clamp(0.0, 1.0));
            if k > 0.0 {
                let k = k * k * (3.0 - 2.0 * k);
                self.live = false;
                self.faded(k, |ui| ui.menus());
                self.live = true;
            }
            return;
        }
        self.menus();
    }

    fn menus(&mut self) {
        let app = self.app;
        let since = app.pantalla_desde.elapsed().as_secs_f32();
        let k = if self.reduced() { 1.0 } else { (since / 0.48).clamp(0.0, 1.0) };
        let over = app.pantalla != Pantalla::Inicio;
        if !over || k < 1.0 {
            let live = self.live;
            self.live = live && !over;
            self.home();
            self.live = live;
        }
        if over {
            self.faded(k, |ui| ui.screen());
        }
        self.toast();
        self.window_space();
    }

    // --- The main menu and the pause menu.

    fn home(&mut self) {
        let (g, rt, app) = (self.g, self.rt, self.app);
        self.window_space();
        if let Some(world) = &app.mundo.sharp {
            // SAFETY: drawing between BeginDraw and EndDraw.
            unsafe { rt.DrawBitmap(world, Some(&rect(0.0, 0.0, g.w, g.h)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
        }
        if app.pausa {
            self.pause_veil(g.w, g.h);
        }
        self.menu_space();
        self.topbar();
        self.brand();
        self.menu_panel();
        self.pad_hints();
        self.footer();
    }

    /// The paused dusk: darker, more on the left and below.
    fn pause_veil(&self, w: f32, h: f32) {
        self.fill(rect(0.0, 0.0, w, h), rgba(0, 0, 0, 0.28));
        let stops = [(0.0, rgba(6, 5, 15, 0.62)), (0.30, rgba(8, 6, 17, 0.38)), (0.62, rgba(10, 7, 20, 0.08)), (1.0, rgba(7, 8, 18, 0.06))];
        if let Some(b) = self.grad(0.0, 0.0, w, 0.0, &stops) {
            self.fill_with(rect(0.0, 0.0, w, h), &b);
        }
        if let Some(b) = self.grad(0.0, h, 0.0, h * 0.55, &[(0.0, rgba(5, 8, 17, 0.45)), (1.0, rgba(5, 8, 17, 0.0))]) {
            self.fill_with(rect(0.0, h * 0.55, w, h * 0.45), &b);
        }
    }

    fn topbar(&mut self) {
        let (w, pad, y) = (self.w, 0.052 * self.w, 25.0);
        // Left (the bar is reversed): single player.
        let dot = self.c(AQUA, 1.0);
        if !self.dry {
            if let Ok(glow) = self.g.radial(pad + 2.5, y + 13.5, 8.0, 8.0, &[(0.0, hex(AQUA, 0.5)), (1.0, hex(AQUA, 0.0))]) {
                // SAFETY: drawing between BeginDraw and EndDraw.
                unsafe { self.rt.FillEllipse(&ellipse(pad + 2.5, y + 13.5, 8.0, 8.0), &glow) };
            }
            // SAFETY: as above.
            unsafe { self.rt.FillEllipse(&ellipse(pad + 2.5, y + 13.5, 2.5, 2.5), self.g.solid(dot)) };
        }
        self.text(&Txt::new("Single player", Fuente::Mono, 8.0).spacing(0.25).upper(), pad + 13.0, y + 8.0, Align::Left, self.c(0xffefeb, 0.72));
        // Right: the mark, a divider, the name.
        let name = Txt::new("AI", Fuente::Mono, 11.0).spacing(0.22);
        let what = Txt::new("Galifornia / Open world", Fuente::Mono, 7.0).spacing(0.17).upper();
        let tw = self.measure(&name).0.max(self.measure(&what).0);
        let tx = w - pad - tw;
        self.text(&name, tx, y + 3.0, Align::Left, self.c(0xfff4ef, 1.0));
        self.text(&what, tx, y + 19.0, Align::Left, self.c(0xffefeb, 0.6));
        let dx = tx - 14.0 - 1.0;
        if let Some(b) = self.grad(0.0, y, 0.0, y + 27.0, &[(0.0, rgba(255, 255, 255, 0.0)), (0.5, rgba(255, 255, 255, 0.42)), (1.0, rgba(255, 255, 255, 0.0))]) {
            self.fill_with(rect(dx, y, 1.0, 27.0), &b);
        }
        if !self.dry {
            self.app.mark.draw(self.g, self.rt, dx - 14.0 - 35.0, y + 0.3, 35.0, true, 1.0, false);
        }
    }

    /// The AI mark on the right, its kicker, and its reflection.
    fn brand(&mut self) {
        let (w, h) = (self.w, self.h);
        let (x, y, mw) = brand_mark_place(w, h);
        let mh = mw * MARK_H / MARK_W;
        let still = self.app.pausa || self.reduced();
        let float = if still { 0.0 } else { -8.0 * (0.5 - 0.5 * (std::f32::consts::TAU * self.clock / 8.0).cos()) };
        let (y, right) = (y + float, x + mw);
        // The kicker, with its line on the right.
        let kicker = Txt::new("Atlantic coast · Estado dorado", Fuente::Mono, 9.0).spacing(0.36).upper();
        self.text(&kicker, right - 29.0 - 12.0, y - 35.0, Align::Right, self.c(0xffece7, 0.82));
        if let Some(b) = self.grad(right - 29.0, 0.0, right, 0.0, &[(0.0, hex(PINK, 1.0)), (1.0, hex(ORANGE, 1.0))]) {
            self.fill_with(rect(right - 29.0, y - 35.0 + 6.0, 29.0, 1.0), &b);
        }
        if self.dry {
            return;
        }
        let (g, rt, mark) = (self.g, self.rt, &self.app.mark);
        if let Ok(glow) = g.radial(x + mw / 2.0, y + mh / 2.0 + 8.0, mw * 0.62, mh * 0.62, &[(0.0, rgba(255, 74, 151, 0.16)), (1.0, rgba(255, 74, 151, 0.0))]) {
            // SAFETY: drawing between BeginDraw and EndDraw.
            unsafe { rt.FillEllipse(&ellipse(x + mw / 2.0, y + mh / 2.0 + 8.0, mw * 0.62, mh * 0.62), &glow) };
        }
        mark.draw(g, rt, x, y, mw, true, 1.0, false);
        // The reflection: breathing, rippled.
        let rh = clamp(58.0, 0.072 * w, 102.0);
        let breathe = if still { 0.5 } else { 0.5 - 0.5 * (std::f32::consts::PI * self.clock / 7.0).cos() };
        let alpha = 0.88 * (0.42 + 0.22 * breathe);
        let ripple = if self.reduced() { 0.0 } else { 3.0 };
        mark.reflection(g, rt, x, y + mh - 1.0, mw, rh, self.clock, alpha, ripple, &[(0.0, 0.62), (0.48, 0.34), (1.0, 0.0)]);
    }

    /// The options on the left.
    fn menu_panel(&mut self) {
        let app = self.app;
        let ops = opciones(app.pausa);
        let (w, h) = (self.w, self.h);
        let x = 0.08 * w + 2.0;
        let cx = x + 9.0;
        let pw = 400.0f32.min(w * 0.42);
        let (row_h, gap) = (50.0, 4.0);
        let ph = 16.0 + 34.0 + ops.len() as f32 * (row_h + gap) + 13.0 + 36.0 + 7.0;
        let top = 0.12 * h + (0.78 * h - ph) / 2.0;
        // The shade behind, and the accent above.
        if !self.dry {
            let (gx, gy, gw, gh) = (x - 20.0, top - 25.0, pw + 55.0, ph + 45.0);
            if let Ok(shade) = self.g.radial(gx + gw / 2.0, gy + gh / 2.0, gw / 2.0 * 1.1, gh / 2.0 * 1.1, &[(0.0, rgba(33, 15, 49, 0.31)), (0.48, rgba(18, 12, 35, 0.12)), (0.72, rgba(18, 12, 35, 0.0))]) {
                // SAFETY: drawing between BeginDraw and EndDraw.
                unsafe { self.rt.FillEllipse(&ellipse(gx + gw / 2.0, gy + gh / 2.0, gw / 2.0 * 1.1, gh / 2.0 * 1.1), &shade) };
            }
        }
        if let Some(b) = self.grad(x + 9.0, 0.0, x + 71.0, 0.0, &[(0.0, hex(PINK, 0.9)), (0.5, hex(ORANGE, 0.9)), (1.0, hex(ORANGE, 0.0))]) {
            self.fill_with(rect(x + 9.0, top, 62.0, 1.0), &b);
        }
        // The label.
        let (first, second) = if app.pausa { ("Pausa", "La partida espera") } else { ("Menú principal", "Selecciona una opción") };
        let label = |s| Txt::new(s, Fuente::Mono, 8.0).spacing(0.34).upper();
        let ly = top + 16.0;
        let lw = self.text(&label(first), cx, ly, Align::Left, self.c(0xffebe6, 0.74)).0;
        let sw = self.text(&label(" / "), cx + lw, ly, Align::Left, self.c(PINK, 1.0)).0;
        self.text(&label(second), cx + lw + sw, ly, Align::Left, self.c(0xffebe6, 0.74));
        // The options.
        let y0 = ly + 34.0;
        let pov = app.ajustes.on("pov");
        for (i, &(name, _)) in ops.iter().enumerate() {
            let y = y0 + i as f32 * (row_h + gap);
            let r = rect(cx, y, pw - 9.0, row_h);
            self.hit(r, Accion::Opcion(i));
            let active = i == app.activo;
            let dx = if active { 9.0 } else { 0.0 };
            let mid = y + row_h / 2.0;
            if active {
                let stops = [(0.0, rgba(255, 77, 157, 0.34)), (0.48, rgba(255, 132, 137, 0.2)), (0.82, rgba(255, 190, 126, 0.06)), (1.0, rgba(255, 190, 126, 0.0))];
                if let Some(b) = self.grad(cx - 13.0 + dx, 0.0, cx + pw - 13.0 + dx, 0.0, &stops) {
                    self.fill_with(rect(cx - 13.0 + dx, y + 5.0, pw - 9.0 + 13.0 - 4.0, row_h - 10.0), &b);
                }
                self.fill(rect(cx - 1.0 + dx - 3.0, y + 12.0, 8.0, row_h - 24.0), rgba(255, 92, 159, 0.16));
                if let Some(b) = self.grad(0.0, y + 14.0, 0.0, y + row_h - 14.0, &[(0.0, hex(PINK, 1.0)), (1.0, hex(ORANGE, 1.0))]) {
                    self.fill_with(rect(cx - 1.0 + dx, y + 14.0, 2.0, row_h - 28.0), &b);
                }
            }
            let number = Txt::new("", Fuente::Mono, 9.0);
            let n = format!("{:02}", i + 1);
            let number = Txt { s: &n, ..number };
            let nh = self.measure(&number).1;
            self.text(&number, cx + dx, mid - nh / 2.0, Align::Left, if active { self.c(0xffd18b, 1.0) } else { self.c(0xffcdcc, 0.48) });
            let label = Txt::new(name, Fuente::Display, 20.0).spacing(0.12).upper();
            let (tw, th) = self.measure(&label);
            let tx = cx + dx + 30.0 + 14.0;
            if active && !self.dry {
                let stops = [(0.0, hex(0xff78b2, 1.0)), (0.54, hex(0xffb18b, 1.0)), (1.0, hex(0xffe0a2, 1.0))];
                self.text(&label, tx, mid - th / 2.0 + 1.0, Align::Left, rgba(255, 103, 166, 0.22));
                if let Ok(b) = self.g.linear(tx, 0.0, tx + tw, 0.0, &stops) {
                    if let Ok(layout) = self.g.layout(&label, 0.0) {
                        self.g.draw(self.rt, &layout, tx, mid - th / 2.0, &b);
                    }
                }
            } else {
                self.text(&label, tx, mid - th / 2.0, Align::Left, self.c(0xfff2ef, 0.6));
            }
            let right = cx + pw - 9.0 - 4.0 + dx;
            if app.pausa && i == 2 {
                let tag = Txt::new(if pov { "1ª persona" } else { "3ª persona" }, Fuente::Mono, 9.0).spacing(0.2).upper();
                let tagh = self.measure(&tag).1;
                self.text(&tag, right, mid - tagh / 2.0, Align::Right, if active { self.c(0x8cebe3, 1.0) } else { self.c(AQUA, 0.7) });
            } else {
                let arrow = Txt::new("↗", Fuente::Sans, 16.0);
                let ah = self.measure(&arrow).1;
                self.text(&arrow, right, mid - ah / 2.0, Align::Right, if active { self.c(0x8cebe3, 1.0) } else { self.c(ORANGE, 1.0) });
            }
            if i + 1 < ops.len() {
                self.fill(rect(cx, y + row_h + gap / 2.0, pw - 9.0, 1.0), self.c(0xffede6, 0.12));
            }
        }
        // The note of the active option.
        let ny = y0 + ops.len() as f32 * (row_h + gap) + 13.0;
        let note = if app.pausa && app.activo == 2 {
            if pov {
                "Ahora en primera persona. Pulsa para volver a la tercera."
            } else {
                "Ahora en tercera persona. Pulsa para verlo en primera."
            }
        } else {
            ops.get(app.activo).map_or("", |o| o.1)
        };
        self.para(&Txt::new(note, Fuente::Sans, 10.0).spacing(0.035), cx, ny, 300.0, 17.5, self.c(0xffebe5, 0.7));
    }

    fn pad_hints(&mut self) {
        let (x, y) = (0.052 * self.w, self.h - 46.0 - 17.0);
        let back = if self.app.pausa && self.app.pantalla == Pantalla::Inicio { "Al juego" } else { "Volver" };
        let mut at = x;
        for (key, what) in [("A", "Elegir"), ("B", back), ("LB RB", "Pestañas")] {
            let k = Txt::new(key, Fuente::Mono, 8.0);
            let (kw, kh) = self.measure(&k);
            let bw = (kw + 8.0).max(17.0);
            if !self.dry {
                let r = D2D1_ROUNDED_RECT { rect: rect(at + 0.5, y + 0.5, bw - 1.0, 16.0), radiusX: 8.5, radiusY: 8.5 };
                // SAFETY: drawing between BeginDraw and EndDraw.
                unsafe { self.rt.DrawRoundedRectangle(&r, self.g.solid(self.c(0xffebe6, 0.35)), 1.0, None) };
            }
            self.text(&k, at + bw / 2.0, y + 8.5 - kh / 2.0, Align::Center, self.c(0xfff5ee, 0.85));
            let t = Txt::new(what, Fuente::Mono, 8.0).spacing(0.18).upper();
            let (tw, th) = self.measure(&t);
            self.text(&t, at + bw + 6.0, y + 8.5 - th / 2.0, Align::Left, self.c(0xffeee7, 0.42));
            at += bw + 6.0 + tw + 18.0;
        }
    }

    fn footer(&mut self) {
        let (pad, y) = (0.052 * self.w, self.h - 20.0 - 11.0);
        let t = |s| Txt::new(s, Fuente::Mono, 8.0).spacing(0.2).upper();
        let dim = self.c(0xffeee7, 0.53);
        self.text(&t("GALIFORNIA · Build 0.10"), pad, y, Align::Left, dim);
        self.text(&t("Galifornia · Atlantic coast"), self.w / 2.0, y, Align::Center, self.c(ORANGE, 0.85));
        self.text(&t("AI Interactive"), self.w - pad, y, Align::Right, dim);
    }

    // --- The screens over the menu.

    fn screen(&mut self) {
        let (g, rt, app) = (self.g, self.rt, self.app);
        self.window_space();
        if let Some(blurred) = &app.mundo.blurred {
            // SAFETY: drawing between BeginDraw and EndDraw.
            unsafe { rt.DrawBitmap(blurred, Some(&rect(0.0, 0.0, g.w, g.h)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
        }
        if app.pausa {
            self.fill(rect(0.0, 0.0, g.w, g.h), rgba(0, 0, 0, 0.28));
        }
        let stops = [(0.0, rgba(8, 7, 19, 0.82)), (0.52, rgba(8, 7, 19, 0.56)), (1.0, rgba(8, 7, 19, 0.15))];
        if let Some(b) = self.grad(0.0, 0.0, g.w, 0.0, &stops) {
            self.fill_with(rect(0.0, 0.0, g.w, g.h), &b);
        }
        self.menu_space();
        let x = 0.09 * self.w;
        let pw = (self.w - x - 0.085 * self.w).min(800.0);
        let dry = self.dry;
        self.dry = true;
        let ph = self.body(x, 0.0, pw);
        self.dry = dry;
        let (top_pad, bottom_pad) = (95.0, 68.0);
        let top = top_pad + ((self.h - top_pad - bottom_pad) - ph).max(0.0) / 2.0;
        // The line down the left.
        if let Some(b) = self.grad(0.0, top + 4.0, 0.0, top + ph - 8.0, &[(0.0, hex(PINK, 0.8)), (0.5, hex(ORANGE, 0.8)), (1.0, hex(ORANGE, 0.0))]) {
            self.fill_with(rect(x - 25.0, top + 4.0, 2.0, ph - 12.0), &b);
        }
        self.body(x, top, pw);
    }

    /// The screen's contents from `y`; their height.
    fn body(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let app = self.app;
        let mut at = y + 8.0;
        match app.pantalla {
            Pantalla::Inicio => {}
            Pantalla::Historia => {
                at += self.subtop(x, at, w, "01 / Nuevo comienzo", None);
                at += self.title(x, at, "Todo empieza\nen la costa.");
                at += self.copy(x, at, "Galifornia te recibe con las puertas abiertas, un cielo imposible y una ciudad que siempre quiere algo de ti. Tienes un coche prestado, una dirección apuntada en una servilleta y cero planes sensatos. Es suficiente para empezar.");
                if app.partidas.iter().any(|p| p.id.is_none()) {
                    at += self.copy(x, at - 18.0, "Tu partida actual no se pierde: se guarda como copia automática y podrás recuperarla desde Continuar.");
                }
                at += self.buttons(x, at, &[("Comenzar aventura  ↗", Accion::Comenzar, true), ("Ahora no", Accion::Volver, false)]);
            }
            Pantalla::Continuar => {
                at += self.subtop(x, at, w, "02 / Partidas guardadas", None);
                at += self.title(x, at, "Continuar");
                at += self.copy(x, at, "«Partida actual» es la última que guardó el juego. Las demás son copias que hiciste con Guardar en la pausa. Al cargar una copia, la partida actual se guarda antes como copia automática.");
                at += self.slots(x, at, w);
                let load = if app.partidas.is_empty() { "Nueva partida  ↗" } else { "Cargar partida  ↗" };
                at += self.buttons(x, at, &[(load, Accion::Cargar, true)]);
            }
            Pantalla::Ajustes => {
                let (index, title) = if app.pausa { ("03 / Configuración", "Configuración") } else { ("03 / Preferencias", "Ajustes") };
                at += self.subtop(x, at, w, index, None);
                at += self.title(x, at, title);
                at += self.settings(x, at, w);
                at += self.buttons(x, at, &[("Actualizar caché de shaders", Accion::Shaders, false), ("Restaurar valores", Accion::Restaurar, false), ("Volver", Accion::Volver, false)]);
            }
            Pantalla::Salir => {
                at += self.subtop(x, at, w, "04 / Salir", None);
                at += self.title(x, at, "¿Te marchas?");
                at += self.copy(x, at, "La costa seguirá aquí cuando vuelvas.");
                at += self.buttons(x, at, &[("Salir de GALIFORNIA  ↗", Accion::SalirNexo, true), ("Quedarme un rato más", Accion::Volver, false)]);
            }
            Pantalla::Guardar => {
                at += self.subtop(x, at, w, "02 / Guardar", None);
                at += self.title(x, at, "Guardar");
                at += self.copy(x, at, "Guarda una copia de tu partida tal como el juego la guardó por última vez. Si quieres el momento exacto, guarda antes desde el menú del propio juego (tecla P o botón Menú del mando) y después haz la copia aquí.");
                at += self.buttons(x, at, &[("Guardar copia ahora  ↗", Accion::GuardarAhora, true), ("Volver", Accion::Volver, false)]);
                at += self.save_result(x, at);
                at += self.mini_list(x, at, w);
            }
            Pantalla::SalirPartida => {
                at += self.subtop(x, at, w, "04 / Salir", None);
                at += self.title(x, at, "¿Lo dejamos\naquí?");
                at += self.copy(x, at, "Lo que no haya guardado el juego se pierde al salir. Si quieres conservarlo, guarda antes desde el menú del juego (tecla P o botón Menú).");
                at += self.buttons(x, at, &[("Salir al menú principal  ↗", Accion::SalirMenu, true), ("Salir al escritorio", Accion::SalirEscritorio, false), ("Volver", Accion::Volver, false)]);
            }
            Pantalla::Cargando => {
                let t = app.pantalla_desde.elapsed().as_secs_f32();
                let label = if t < 6.0 {
                    "Inicializando"
                } else if t < 25.0 {
                    "Arrancando el motor"
                } else {
                    "Cargando la costa"
                };
                at += self.subtop(x, at, w, "Conectando con Galifornia", Some("No apagues el motor"));
                at += self.title(x, at, "Preparando\nla aventura.");
                at += self.copy(x, at, "Cargando el mapa, ajustando la radio y buscando aparcamiento...");
                at += self.loading(x, at, w, label, "La ventana del juego tomará el relevo en cuanto esté lista");
            }
            Pantalla::Shaders => {
                let t = app.pantalla_desde.elapsed().as_secs();
                let label = format!("Compilando · {}:{:02}", t / 60, t % 60);
                at += self.subtop(x, at, w, "Caché de shaders", Some("No cierres GALIFORNIA"));
                at += self.title(x, at, "Afinando\nlos shaders.");
                at += self.copy(x, at, "Traduciendo y compilando todos los shaders del juego para tu tarjeta, también los del trazado de rayos. Tarda unos minutos; después el juego no dará tirones la primera vez que vea cada sitio.");
                at += self.loading(x, at, w, &label, "El registro queda en la carpeta logs");
            }
            Pantalla::Cerrando => {
                let (title, copy) = app.cerrando_texto;
                at += self.subtop(x, at, w, "Cerrando", Some("Un momento"));
                at += self.title(x, at, title);
                at += self.copy(x, at, copy);
                at += self.loading(x, at, w, "Cerrando", "Un momento");
            }
        }
        if let Some(r) = self.back.take() {
            self.hit(r, Accion::Volver);
        }
        at + 18.0 - y
    }

    /// The row over a screen: where it is, and back (or a second label).
    fn subtop(&mut self, x: f32, y: f32, w: f32, index: &str, right: Option<&str>) -> f32 {
        let label = |s| Txt::new(s, Fuente::Mono, 9.0).spacing(0.32).upper();
        let (_, ih) = self.measure(&label(index));
        let row = ih + 18.0;
        self.text(&label(index), x, y + 9.0, Align::Left, self.c(0xffb4ba, 1.0));
        match right {
            Some(s) => {
                self.text(&label(s), x + w, y + 9.0, Align::Right, self.c(0xffb4ba, 1.0));
            }
            None => {
                let back = Txt::new("← Volver", Fuente::Mono, 9.0).spacing(0.24).upper();
                let (bw, bh) = self.measure(&back);
                let r = rect(x + w - bw, y, bw, bh + 18.0);
                let lit = self.lit(Accion::Volver, r);
                if !self.dry {
                    self.back = Some(r);
                }
                let c = if lit { self.c(ORANGE, 1.0) } else { self.c(0xffefe9, 0.7) };
                self.text(&back, x + w, y + 9.0, Align::Right, c);
                self.fill(rect(x + w - bw, y + bh + 18.0, bw, 1.0), if lit { hex(ORANGE, 1.0) } else { self.c(0xffefe9, 0.22) });
            }
        }
        row + 34.0
    }

    fn title(&mut self, x: f32, y: f32, s: &str) -> f32 {
        let size = clamp(47.0, 0.066 * self.w, 82.0);
        let line = size * 0.95;
        let mut at = y;
        for part in s.split('\n') {
            let t = Txt::new(part, Fuente::Display, size).spacing(0.055).upper().weight(500);
            let th = self.measure(&t).1;
            // Set on its line as CSS does (`line-height: .95`).
            let ty = at + (line - th) / 2.0;
            self.text(&t, x, ty + 5.0, Align::Left, rgba(0, 0, 0, 0.16));
            self.text(&t, x, ty, Align::Left, hex(PAPER, 1.0));
            at += line;
        }
        at - y
    }

    fn copy(&mut self, x: f32, y: f32, s: &str) -> f32 {
        let t = Txt::new(s, Fuente::Sans, 13.0);
        let h = self.para(&t, x, y + 18.0, 570.0, 13.0 * 1.85, self.c(0xffeee6, 0.78));
        18.0 + h + 18.0
    }

    /// A row of buttons as the design draws them: underlined capitals.
    fn buttons(&mut self, x: f32, y: f32, list: &[(&str, Accion, bool)]) -> f32 {
        let top = y + 27.0;
        let mut at = x;
        let mut height = 0.0f32;
        for &(label, a, primary) in list {
            let t = Txt::new(label, Fuente::Mono, 9.0).spacing(0.23).upper();
            let (tw, th) = self.measure(&t);
            let bh = th + 26.0;
            height = height.max(bh);
            let r = rect(at, top, tw, bh);
            let lit = self.lit(a, r);
            self.hit(r, a);
            let lift = if lit { -2.0 } else { 0.0 };
            let color = if lit {
                self.c(AQUA, 1.0)
            } else if primary {
                self.c(0xfff5ee, 1.0)
            } else {
                self.c(0xfff1ef, 0.7)
            };
            self.text(&t, at, top + 13.0 + lift, Align::Left, color);
            let line = rect(at, top + bh - 1.0 + lift, tw, 1.0);
            if lit {
                self.fill(line, hex(AQUA, 1.0));
            } else if primary {
                if let Some(b) = self.grad(at, 0.0, at + tw, 0.0, &[(0.0, hex(PINK, 1.0)), (1.0, hex(ORANGE, 1.0))]) {
                    self.fill_with(line, &b);
                }
            } else {
                self.fill(line, self.c(0xfff1ef, 0.28));
            }
            at += tw + 23.0;
        }
        27.0 + height
    }

    // --- Continue: the saves.

    fn slots(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let app = self.app;
        let w = w.min(660.0);
        let top = y + 4.0;
        let (c1, c2) = ((w - 30.0) * 0.9 / 3.3, (w - 30.0) * 1.2 / 3.3);
        let row = |ui: &mut Self, at: f32, small: &str, strong: &str, when: &str, sel: bool, dim: f32| -> f32 {
            let k = Txt::new(small, Fuente::Mono, 9.0).spacing(0.2);
            let n = Txt::new(strong, Fuente::Display, 18.0).spacing(0.08).upper().weight(500);
            let d = Txt::new(when, Fuente::Mono, 10.0);
            let dry = ui.dry;
            ui.dry = true;
            let hk = ui.para(&k, 0.0, 0.0, c1, 14.0, hex(0, 0.0));
            let hn = ui.para(&n, 0.0, 0.0, c2, 22.0, hex(0, 0.0));
            let hd = ui.para(&d, 0.0, 0.0, c2, 15.0, hex(0, 0.0));
            ui.dry = dry;
            let rh = 32.0 + hk.max(hn).max(hd);
            let dx = if sel { 5.0 } else { 0.0 };
            if sel {
                let stops = [(0.0, rgba(255, 92, 159, 0.2)), (0.8, rgba(255, 92, 159, 0.0))];
                if let Some(b) = ui.grad(x, 0.0, x + w, 0.0, &stops) {
                    ui.fill_with(rect(x + dx, at, w, rh), &b);
                }
            }
            let mid = at + rh / 2.0;
            ui.para(&k, x + dx + 5.0, mid - hk / 2.0, c1, 14.0, ui.c(ORANGE, dim));
            ui.para(&n, x + dx + 5.0 + c1 + 15.0, mid - hn / 2.0, c2, 22.0, ui.c(PAPER, dim));
            ui.para(&d, x + dx + 5.0 + c1 + c2 + 30.0, mid - hd / 2.0, c2, 15.0, ui.c(0xffefe9, 0.78 * dim));
            let border = if sel { rgba(255, 175, 160, 0.8) } else { ui.c(0xffebe6, 0.17) };
            ui.fill(rect(x + dx, at + rh - 1.0, w, 1.0), border);
            rh
        };
        let mut at = top;
        if app.partidas.is_empty() {
            at += row(self, at, "SIN PARTIDAS", "Todavía nada", "Empieza una partida nueva\ny el juego guardará aquí.", false, 0.55);
            return at - y;
        }
        for (i, p) in app.partidas.iter().enumerate().take(5) {
            let (strong, when) = match p.id {
                None => ("Donde lo dejaste".to_string(), format!("{}\n{}{}", fecha(p.cuando), hace(p.cuando), jugado(p.jugado))),
                Some(_) => (format!("Copia del {}", fecha(p.cuando)), format!("{}{}", hace(p.cuando), jugado(p.jugado))),
            };
            // The row's box first, to know whether it is lit.
            let probe = rect(x, at, w, 64.0);
            let lit = self.lit(Accion::Partida(i), probe);
            let sel = i == app.partida || lit;
            let rh = row(self, at, p.kind(), &strong, &when, sel, 1.0);
            self.hit(rect(x, at, w, rh), Accion::Partida(i));
            at += rh;
        }
        at - y
    }

    // --- Settings.

    fn settings(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let app = self.app;
        let gw = w.min(690.0);
        let mut at = y + 4.0;
        // The tabs.
        let mut tx = x;
        let mut tab_h = 0.0f32;
        for (i, name) in TABS.iter().enumerate() {
            let t = Txt::new(name, Fuente::Mono, 9.0).spacing(0.26).upper();
            let (tw, th) = self.measure(&t);
            let r = rect(tx, at, tw, th + 19.0);
            tab_h = tab_h.max(th + 19.0);
            let lit = self.lit(Accion::Tab(i), r);
            self.hit(r, Accion::Tab(i));
            let active = i == app.tab;
            let c = if active || lit { self.c(0xfff5ee, 1.0) } else { self.c(0xffefe9, 0.55) };
            self.text(&t, tx, at + 10.0, Align::Left, c);
            if active {
                if let Some(b) = self.grad(tx, 0.0, tx + tw, 0.0, &[(0.0, hex(PINK, 1.0)), (1.0, hex(ORANGE, 1.0))]) {
                    self.fill_with(rect(tx, at + th + 18.0, tw, 1.0), &b);
                }
            }
            tx += tw + 20.0;
        }
        at += tab_h + 6.0;
        // The grid: choices and sliders, two to a row.
        let grid: Vec<usize> = (0..DEFS.len()).filter(|&s| DEFS[s].tab == app.tab && !matches!(DEFS[s].tipo, Tipo::Toggle)).collect();
        let col = (gw - 36.0) / 2.0;
        if !grid.is_empty() {
            at += 23.0;
            for pair in grid.chunks(2) {
                let mut rh = 0.0f32;
                // Measured first, so both cells of a row end on one line.
                let dry = self.dry;
                self.dry = true;
                for &s in pair {
                    rh = rh.max(self.setting(s, 0.0, 0.0, col, 0.0));
                }
                self.dry = dry;
                for (k, &s) in pair.iter().enumerate() {
                    self.setting(s, x + k as f32 * (col + 36.0), at, col, rh);
                }
                at += rh + 21.0;
            }
            at -= 21.0;
        }
        // The switches.
        let toggles: Vec<usize> = (0..DEFS.len()).filter(|&s| DEFS[s].tab == app.tab && matches!(DEFS[s].tipo, Tipo::Toggle)).collect();
        if !toggles.is_empty() {
            at += 6.0;
            for s in toggles {
                at += self.toggle_row(s, x, at, gw);
            }
        }
        // The note.
        let note = match (app.tab, app.pausa) {
            (0, _) => "Se guardan solos · la cámara y el visor de FPS cambian en marcha".to_string(),
            (1, _) => {
                let pc = crate::equipo::detectado();
                let modo = match app.ajustes.modo() {
                    Some(m) => format!("modo en uso: {}", m.label()),
                    None => "ajustes personalizados".into(),
                };
                let preset = app.ajustes.get("preset");
                let aviso = if preset == "personal" {
                    String::new()
                } else {
                    format!(" · preset {preset} activo: al cambiar DLSS, FG, modo o efectos pasa a Personalizado")
                };
                format!("Tu equipo: {} · el automático elige {} · {modo}{aviso}", pc.line(), pc.modo().label())
            }
            (_, true) => "Se guardan solos · se aplican la próxima vez que arranque el juego".to_string(),
            _ => "Se guardan solos · se aplican al arrancar la partida".to_string(),
        };
        let t = Txt::new(&note, Fuente::Mono, 9.0).spacing(0.18).upper();
        at += 14.0;
        at += self.para(&t, x, at, gw, 14.0, self.c(0xffe2da, 0.6));
        at - y
    }

    /// A choice or a slider; its height (or `height`, its row's).
    fn setting(&mut self, s: usize, x: f32, y: f32, w: f32, height: f32) -> f32 {
        let def = &DEFS[s];
        let value = self.app.ajustes.mostrado(def.key);
        let value = value.as_str();
        let head = Txt::new(def.label, Fuente::Sans, 12.0);
        let (_, hh) = self.text(&head, x, y, Align::Left, self.c(0xfff2eb, 0.9));
        let mut at = y + hh + 13.0;
        let a = Accion::Ajuste(s);
        match def.tipo {
            Tipo::Range { min, max, fmt, .. } => {
                let v = value.parse::<f32>().unwrap_or(min);
                let out = shown(fmt, v);
                self.text(&Txt::new(&out, Fuente::Mono, 10.0), x + w, y + 2.0, Align::Right, self.c(AQUA, 1.0));
                let r = rect(x, at - 4.0, w, 24.0);
                let lit = self.lit(a, r);
                self.hit(r, a);
                if lit {
                    self.fill(r, rgba(119, 225, 220, 0.08));
                }
                let k = ((v - min) / (max - min)).clamp(0.0, 1.0);
                let ty = at + 8.0;
                if !self.dry {
                    let track = D2D1_ROUNDED_RECT { rect: rect(x, ty - 2.0, w, 4.0), radiusX: 2.0, radiusY: 2.0 };
                    let done = D2D1_ROUNDED_RECT { rect: rect(x, ty - 2.0, w * k, 4.0), radiusX: 2.0, radiusY: 2.0 };
                    let knob = ellipse(x + w * k, ty, 8.0, 8.0);
                    // SAFETY: drawing between BeginDraw and EndDraw.
                    unsafe {
                        self.rt.FillRoundedRectangle(&track, self.g.solid(rgba(255, 255, 255, 0.18)));
                        self.rt.FillRoundedRectangle(&done, self.g.solid(hex(PINK, 1.0)));
                        self.rt.FillEllipse(&knob, self.g.solid(hex(PINK, 1.0)));
                        if lit {
                            self.rt.DrawEllipse(&ellipse(x + w * k, ty, 12.0, 12.0), self.g.solid(rgba(119, 225, 220, 0.8)), 1.0, None);
                        }
                    }
                }
                at += 22.0;
            }
            Tipo::Choice(options) => {
                let label = options.iter().find(|o| o.0 == value).map_or(value, |o| o.1);
                let t = Txt::new(label, Fuente::Display, 14.0).spacing(0.09).upper().weight(500);
                let (_, th) = self.measure(&t);
                let ch = th + 18.0;
                let r = rect(x, at, w, ch);
                let lit = self.lit(a, r);
                self.hit(r, a);
                if lit {
                    self.fill(r, rgba(119, 225, 220, 0.1));
                }
                let c = if lit { self.c(AQUA, 1.0) } else { self.c(0xfff5ee, 1.0) };
                let arrows = if lit { self.c(AQUA, 1.0) } else { self.c(0xffd6c8, 0.45) };
                let mark = |s| Txt::new(s, Fuente::Mono, 15.0);
                let mh = self.measure(&mark("‹")).1;
                self.text(&mark("‹"), x + 2.0, at + ch / 2.0 - mh / 2.0, Align::Left, arrows);
                self.text(&mark("›"), x + w - 2.0, at + ch / 2.0 - mh / 2.0, Align::Right, arrows);
                self.text(&t, x + w / 2.0, at + 9.0, Align::Center, c);
                self.fill(rect(x, at + ch - 1.0, w, 1.0), if lit { hex(AQUA, 1.0) } else { self.c(0xffebe6, 0.2) });
                at += ch;
            }
            Tipo::Toggle => {}
        }
        if !def.hint.is_empty() {
            at += 5.0;
            at += self.para(&Txt::new(def.hint, Fuente::Sans, 9.5).spacing(0.01), x, at, w, 14.25, self.c(0xffe8e0, 0.52));
        }
        at += 13.0;
        let bottom = if height > 0.0 { y + height - 1.0 } else { at };
        self.fill(rect(x, bottom, w, 1.0), self.c(0xffebe6, 0.16));
        bottom + 1.0 - y
    }

    /// A switch with its label and hint; its height.
    fn toggle_row(&mut self, s: usize, x: f32, y: f32, w: f32) -> f32 {
        let def = &DEFS[s];
        let on = self.app.ajustes.on(def.key);
        let label_w = w - 39.0 - 15.0;
        let dry = self.dry;
        self.dry = true;
        let mut inner = self.measure(&Txt::new(def.label, Fuente::Sans, 12.0)).1;
        if !def.hint.is_empty() {
            inner += 5.0 + self.para(&Txt::new(def.hint, Fuente::Sans, 9.5).spacing(0.01), 0.0, 0.0, label_w, 14.25, hex(0, 0.0));
        }
        self.dry = dry;
        let rh = 24.0 + inner.max(22.0);
        let r = rect(x, y, w, rh);
        let a = Accion::Ajuste(s);
        let lit = self.lit(a, r);
        self.hit(r, a);
        if lit {
            self.fill(rect(x - 8.0, y, w + 16.0, rh), rgba(119, 225, 220, 0.08));
        }
        let top = y + 12.0 + (inner.max(22.0) - inner) / 2.0;
        let (_, lh) = self.text(&Txt::new(def.label, Fuente::Sans, 12.0), x, top, Align::Left, self.c(0xfff2eb, 0.9));
        if !def.hint.is_empty() {
            self.para(&Txt::new(def.hint, Fuente::Sans, 9.5).spacing(0.01), x, top + lh + 5.0, label_w, 14.25, self.c(0xffe8e0, 0.52));
        }
        if !self.dry {
            let (sx, sy) = (x + w - 39.0, y + rh / 2.0 - 11.0);
            let body = D2D1_ROUNDED_RECT { rect: rect(sx, sy, 39.0, 22.0), radiusX: 11.0, radiusY: 11.0 };
            let fill = if on { rgba(255, 113, 166, 0.57) } else { rgba(255, 255, 255, 0.18) };
            let knob = ellipse(if on { sx + 39.0 - 11.0 } else { sx + 11.0 }, sy + 11.0, 8.0, 8.0);
            // SAFETY: drawing between BeginDraw and EndDraw.
            unsafe {
                self.rt.FillRoundedRectangle(&body, self.g.solid(fill));
                self.rt.FillEllipse(&knob, self.g.solid(hex(0xffffff, 1.0)));
                if lit {
                    let ring = D2D1_ROUNDED_RECT { rect: rect(sx - 5.0, sy - 5.0, 49.0, 32.0), radiusX: 16.0, radiusY: 16.0 };
                    self.rt.DrawRoundedRectangle(&ring, self.g.solid(rgba(119, 225, 220, 0.8)), 1.0, None);
                }
            }
        }
        self.fill(rect(x, y + rh - 1.0, w, 1.0), self.c(0xffebe6, 0.16));
        rh
    }

    // --- Save, from the pause menu.

    fn save_result(&mut self, x: f32, y: f32) -> f32 {
        let Some((text, error)) = &self.app.save_result else { return 18.0 + 22.0 };
        let t = Txt::new(text, Fuente::Mono, 10.0).spacing(0.16).upper();
        let c = if *error { hex(0xff9aa8, 1.0) } else { self.c(AQUA, 1.0) };
        let h = self.para(&t, x, y + 18.0, 560.0, 16.0, c);
        18.0 + h.max(22.0)
    }

    fn mini_list(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let copias: Vec<_> = self.app.partidas.iter().filter(|p| p.id.is_some()).take(4).collect();
        if copias.is_empty() {
            return 0.0;
        }
        let w = w.min(560.0);
        let mut at = y + 20.0;
        for p in copias {
            let k = Txt::new(p.kind(), Fuente::Mono, 10.0).spacing(0.08);
            let d = fecha(p.cuando);
            let d = Txt::new(&d, Fuente::Mono, 10.0).spacing(0.08);
            let (_, kh) = self.text(&k, x, at + 9.0, Align::Left, self.c(0xfff5ee, 0.88));
            self.text(&d, x + w, at + 9.0, Align::Right, self.c(0xffede6, 0.62));
            let rh = kh + 18.0;
            self.fill(rect(x, at + rh - 1.0, w, 1.0), self.c(0xffebe6, 0.12));
            at += rh;
        }
        at - y
    }

    // --- Loading and closing.

    fn loading(&mut self, x: f32, y: f32, w: f32, label: &str, hint: &str) -> f32 {
        let mut at = y + 30.0 - 18.0;
        let t = Txt::new(label, Fuente::Mono, 9.0).spacing(0.18).upper();
        let (_, th) = self.text(&t, x, at, Align::Left, self.c(0xfff1ef, 0.6));
        at += th + 12.0;
        let w = w.min(690.0);
        self.fill(rect(x, at, w, 2.0), rgba(255, 255, 255, 0.14));
        if !self.dry {
            // The sweep: a band of colour crossing the track every 1.8 s.
            let p = if self.reduced() { 0.5 } else { (self.clock / 1.8).fract() };
            let band = w * 2.0;
            let start = x + w - p * (band + w) * 1.0 + w * 0.0 - band / 2.0;
            let stops = [(0.0, hex(PINK, 0.0)), (0.25, hex(PINK, 1.0)), (0.5, hex(ORANGE, 1.0)), (0.75, hex(AQUA, 1.0)), (1.0, hex(AQUA, 0.0))];
            if let Ok(b) = self.g.linear(start, 0.0, start + band, 0.0, &stops) {
                // SAFETY: drawing between BeginDraw and EndDraw.
                unsafe {
                    self.rt.PushAxisAlignedClip(&rect(x, at, w, 2.0), D2D1_ANTIALIAS_MODE_ALIASED);
                    self.rt.FillRectangle(&rect(start, at, band, 2.0), &b);
                    self.rt.PopAxisAlignedClip();
                }
            }
        }
        at += 2.0 + 16.0;
        let hint = Txt::new(hint, Fuente::Mono, 9.0).spacing(0.16).upper();
        let (_, hh) = self.text(&hint, x, at, Align::Left, self.c(0xffe8e0, 0.5));
        at += hh;
        at - y
    }

    // --- Notices.

    fn toast(&mut self) {
        let Some((text, error, at)) = &self.app.toast else { return };
        let t = at.elapsed().as_secs_f32();
        let life = if *error { 7.0 } else { 3.2 };
        let k_in = (t / 0.35).min(1.0);
        let k_out = 1.0 - ((t - life) / 0.35).clamp(0.0, 1.0);
        let a = k_in * k_out;
        if a <= 0.0 {
            return;
        }
        self.menu_space();
        let ease = 1.0 - (1.0 - (t / 0.45).min(1.0)).powi(3);
        let dy = 16.0 * (1.0 - ease);
        let max_w = 680.0f32.min(0.86 * self.w);
        let txt = Txt::new(text, Fuente::Sans, 11.0);
        let Ok(layout) = self.g.layout(&txt, max_w - 40.0) else { return };
        self.g.line_height(&layout, 17.6);
        let (tw, th) = Gfx::size(&layout);
        let (bw, bh) = (tw + 40.0, th + 26.0);
        let (bx, by) = (self.w / 2.0 - bw / 2.0, self.h - 64.0 - bh + dy);
        if self.dry {
            return;
        }
        if let Ok(shadow) = self.g.radial(bx + bw / 2.0, by + bh / 2.0 + 18.0, bw * 0.7, bh * 1.4, &[(0.0, rgba(0, 0, 0, 0.35 * a)), (1.0, rgba(0, 0, 0, 0.0))]) {
            // SAFETY: drawing between BeginDraw and EndDraw.
            unsafe { self.rt.FillEllipse(&ellipse(bx + bw / 2.0, by + bh / 2.0 + 18.0, bw * 0.7, bh * 1.4), &shadow) };
        }
        self.fill(rect(bx, by, bw, bh), rgba(10, 8, 22, 0.9 * a));
        self.fill(rect(bx, by, 2.0, bh), if *error { hex(0xff6b86, a) } else { hex(PINK, a) });
        self.g.draw(self.rt, &layout, bx + 20.0, by + 13.0, self.g.solid(hex(0xfff1ec, a)));
    }
}

/// A moment as the menus write it: "mar, 1 dic, 08:34".
fn fecha(secs: u64) -> String {
    const DAYS: [&str; 7] = ["dom", "lun", "mar", "mié", "jue", "vie", "sáb"];
    const MONTHS: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"];
    if secs == 0 {
        return String::new();
    }
    let Some(t) = local(secs) else { return String::new() };
    format!(
        "{}, {} {}, {:02}:{:02}",
        DAYS[usize::from(t.wDayOfWeek) % 7],
        t.wDay,
        MONTHS[usize::from(t.wMonth.clamp(1, 12)) - 1],
        t.wHour,
        t.wMinute
    )
}

/// Seconds since 1970 in the computer's own time.
fn local(secs: u64) -> Option<SYSTEMTIME> {
    let ticks = (secs + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut utc, mut here) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: plain conversions into our structs.
    unsafe {
        FileTimeToSystemTime(&ft, &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &utc, &mut here).ok()?;
    }
    Some(here)
}

/// How long ago, as the menus say it.
/// Time played, after the "hace …" of a row: " · 2 h 05 min jugados".
fn jugado(secs: u64) -> String {
    let min = secs / 60;
    match min {
        0 if secs == 0 => String::new(),
        0 => " · menos de 1 min jugado".into(),
        1..=59 => format!(" · {min} min jugados"),
        _ => format!(" · {} h {:02} min jugados", min / 60, min % 60),
    }
}

fn hace(secs: u64) -> String {
    if secs == 0 {
        return String::new();
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let s = now.saturating_sub(secs);
    match s {
        0..=89 => "hace un momento".into(),
        90..=3599 => format!("hace {} min", (s as f32 / 60.0).round()),
        3600..=86_399 => format!("hace {} h", (s as f32 / 3600.0).round()),
        _ => format!("hace {} días", (s as f32 / 86_400.0).round()),
    }
}

#[cfg(test)]
mod tests {
    use super::{shown, Fmt, Tipo, DEFS, TABS};

    #[test]
    fn every_setting_is_a_setting_of_the_file() {
        for def in DEFS {
            assert!(def.tab < TABS.len(), "{}", def.key);
            assert!(
                crate::ajustes::DEFAULTS.iter().any(|(k, _)| *k == def.key)
                    || crate::ajustes::MOTOR.iter().any(|(k, ..)| *k == def.key),
                "{}",
                def.key
            );
            if let Tipo::Choice(options) = def.tipo {
                for (value, _) in options {
                    assert!(crate::ajustes::allowed(def.key, value), "{}={value}", def.key);
                }
            }
            if let Tipo::Range { min, max, .. } = def.tipo {
                assert!(crate::ajustes::allowed(def.key, &min.to_string()) && crate::ajustes::allowed(def.key, &max.to_string()), "{}", def.key);
            }
        }
        for (key, _) in crate::ajustes::DEFAULTS {
            assert!(DEFS.iter().any(|d| d.key == *key), "{key} has no place on the settings screen");
        }
        for (key, ..) in crate::ajustes::MOTOR {
            assert!(DEFS.iter().any(|d| d.key == *key), "{key} has no place on the settings screen");
        }
    }

    #[test]
    fn values_read_as_the_design_writes_them() {
        assert_eq!(shown(Fmt::Pct, 0.35), "35%");
        assert_eq!(shown(Fmt::ZonaMuerta, 0.0), "Del juego");
        assert_eq!(shown(Fmt::Veces, 0.06), "×1.00");
        assert_eq!(shown(Fmt::Escala, 100.0), "100%");
    }
}
