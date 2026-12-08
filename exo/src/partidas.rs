//! The title's saves and GALIFORNIA's copies of them.
//!
//! "Guardar" copies the title's saves (`data\<title>\saves`) to
//! `data\galifornia-partidas\<date>-<why>\saves`. Loading a copy, or starting a new
//! game, first moves the saves in use there too: nothing is deleted.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// `data\<title>\saves`: the folder of the first title that has one.
pub(crate) fn saves(root: &Path) -> Option<PathBuf> {
    let data = root.join("data");
    let mut titles: Vec<PathBuf> = std::fs::read_dir(&data).ok()?.flatten().map(|e| e.path()).collect();
    titles.sort();
    titles.into_iter().map(|t| t.join("saves")).find(|s| s.is_dir())
}

/// Where the saves go when there is no title folder yet: the one the engine
/// makes for this title.
pub(crate) fn saves_or_new(root: &Path) -> PathBuf {
    saves(root).unwrap_or_else(|| root.join("data").join("7952987A").join("saves"))
}

pub(crate) fn copies(root: &Path) -> PathBuf {
    root.join("data").join("galifornia-partidas")
}

/// Time played, in seconds, as GALIFORNIA counts it (the game keeps its own
/// count inside its saves, compressed and unreadable): beside the saves in
/// use (`data\<title>\`), and in each copy's folder; it travels with them.
const TIEMPO: &str = "galifornia-tiempo.txt";

/// Where the time of the saves in use is kept.
fn tiempo_actual(root: &Path) -> PathBuf {
    saves_or_new(root).parent().map_or_else(|| root.join("data"), Path::to_path_buf).join(TIEMPO)
}

fn leer_tiempo(file: &Path) -> u64 {
    std::fs::read_to_string(file).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}

/// `secs` more played on the saves in use.
pub(crate) fn sumar_tiempo(root: &Path, secs: u64) {
    if secs == 0 {
        return;
    }
    let file = tiempo_actual(root);
    let total = leer_tiempo(&file) + secs;
    if let Err(e) = std::fs::write(&file, total.to_string()) {
        println!("GALIFORNIA: no pude escribir {}: {e}", file.display());
    }
}

/// The newest change of a file under `dir`.
pub(crate) fn newest(dir: &Path) -> Option<SystemTime> {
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

/// Copies `from` into `to` (made), every file and folder whose name `keep` accepts.
pub(crate) fn copy(from: &Path, to: &Path, keep: &dyn Fn(&str) -> bool) -> std::io::Result<u64> {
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
pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// One place to come back from: the saves in use, or a copy.
#[derive(Clone, Debug)]
pub(crate) struct Partida {
    /// `None`: the saves in use.
    pub id: Option<String>,
    /// Seconds since 1970 of its newest file.
    pub cuando: u64,
    /// Seconds played, as GALIFORNIA counted them ([`sumar_tiempo`]).
    pub jugado: u64,
}

impl Partida {
    /// What it is, in the menus' words.
    pub fn kind(&self) -> &'static str {
        match self.id.as_deref() {
            None => "PARTIDA ACTUAL · ÚLTIMO GUARDADO DEL JUEGO",
            Some(id) if id.ends_with("-guardada") => "COPIA GUARDADA",
            Some(id) if id.ends_with("-antes-de-cargar") => "COPIA AUTOMÁTICA · ANTES DE CARGAR",
            Some(id) if id.ends_with("-antes-de-nueva-partida") => "COPIA AUTOMÁTICA · ANTES DE EMPEZAR DE NUEVO",
            Some(_) => "COPIA",
        }
    }
}

fn secs(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The saves in use (if the title has written any) and the copies, newest first.
pub(crate) fn list(root: &Path) -> Vec<Partida> {
    let mut out = Vec::new();
    if let Some(when) = saves(root).and_then(|s| newest(&s)) {
        out.push(Partida { id: None, cuando: secs(when), jugado: leer_tiempo(&tiempo_actual(root)) });
    }
    let mut copias: Vec<Partida> = std::fs::read_dir(copies(root))
        .map(|dir| {
            dir.flatten()
                .filter(|e| e.path().join("saves").is_dir())
                .map(|e| {
                    let id = e.file_name().to_string_lossy().into_owned();
                    let cuando = newest(&e.path().join("saves")).map_or(0, secs);
                    let jugado = leer_tiempo(&e.path().join(TIEMPO));
                    Partida { id: Some(id), cuando, jugado }
                })
                .filter(|p| p.id.as_deref().is_some_and(valid_id))
                .collect()
        })
        .unwrap_or_default();
    copias.sort_by(|a, b| b.id.cmp(&a.id));
    out.extend(copias);
    out
}

/// A copy of the saves as they are now, named by the moment and `why`.
pub(crate) fn guardar(root: &Path, why: &str) -> Result<String, String> {
    let saves = saves(root).ok_or("Todavía no hay ninguna partida guardada por el juego.")?;
    let id = format!("{}-{why}", crate::stamp());
    let to = copies(root).join(&id).join("saves");
    match copy(&saves, &to, &|_| true) {
        Ok(0) => Err("El juego aún no ha escrito ninguna partida.".into()),
        Ok(_) => {
            let _ = std::fs::copy(tiempo_actual(root), copies(root).join(&id).join(TIEMPO));
            Ok(id)
        }
        Err(e) => Err(format!("No pude copiar la partida: {e}")),
    }
}

/// The saves in use moved aside to a copy named by the moment and `why`; their
/// folder is left empty. Returns where they went.
fn apartar(root: &Path, why: &str) -> Result<Option<PathBuf>, String> {
    let Some(saves) = saves(root) else {
        return Ok(None);
    };
    let id = format!("{}-{why}", crate::stamp());
    let to = copies(root).join(&id);
    std::fs::create_dir_all(&to).map_err(|e| format!("No pude preparar la copia: {e}"))?;
    let moved = to.join("saves");
    std::fs::rename(&saves, &moved).map_err(|e| format!("No pude apartar la partida actual: {e}"))?;
    std::fs::create_dir_all(&saves).map_err(|e| format!("No pude rehacer la carpeta de partidas: {e}"))?;
    // Its time goes with it; the saves in use start again from none.
    let tiempo = tiempo_actual(root);
    if tiempo.is_file() {
        let _ = std::fs::rename(&tiempo, to.join(TIEMPO));
    }
    Ok(Some(moved))
}

/// A new game: the saves in use go aside; the game's own settings and profile
/// come back, the story's slots stay in the copy.
pub(crate) fn nueva(root: &Path) -> Result<(), String> {
    if let Some(moved) = apartar(root, "antes-de-nueva-partida")? {
        copy(&moved, &saves_or_new(root), &|name| !name.starts_with("SARC"))
            .map_err(|e| format!("No pude recuperar los ajustes del juego: {e}"))?;
    }
    Ok(())
}

/// The copy `id` becomes the saves in use; those in use go aside first.
pub(crate) fn cargar(root: &Path, id: &str) -> Result<(), String> {
    let from = copies(root).join(id).join("saves");
    if !valid_id(id) || !from.is_dir() {
        return Err("No encuentro esa partida.".into());
    }
    apartar(root, "antes-de-cargar")?;
    copy(&from, &saves_or_new(root), &|_| true).map_err(|e| format!("No pude cargar la partida: {e}"))?;
    // The copy's time comes with it.
    let tiempo = copies(root).join(id).join(TIEMPO);
    if tiempo.is_file() {
        let _ = std::fs::copy(&tiempo, tiempo_actual(root));
    }
    Ok(())
}
