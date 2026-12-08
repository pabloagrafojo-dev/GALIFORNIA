//! GALIFORNIA's own log, `logs\lanzador-<fecha>.log` (with the per-run log on:
//! the setting `registro`). It records the pads the menus find and lose and
//! the reports they send, the menus shown and hidden, the foreground handed
//! over and whether Windows gave it, and who drives the menus. The menus have
//! no console, so this is the one place that says why a pad did nothing
//! (run 220457). Light: a line per event, never per frame, and at most
//! [`MOST`] bytes. The time is UTC, as in the engine's log: the two can be
//! read side by side.

use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

/// The open log and the bytes written to it so far.
static LOG: Mutex<Option<(std::fs::File, u64)>> = Mutex::new(None);

/// No more than this is written (a line per event: far more than a session needs).
const MOST: u64 = 1 << 20;

/// Opens `logs\lanzador-<stamp>.log` under GALIFORNIA's folder.
pub(super) fn open(root: &Path) {
    let logs = root.join("logs");
    if std::fs::create_dir_all(&logs).is_err() {
        return;
    }
    let path = logs.join(format!("lanzador-{}.log", crate::stamp()));
    if let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        *LOG.lock().unwrap_or_else(|e| e.into_inner()) = Some((file, 0));
        line(format!("GALIFORNIA (menús) en marcha, proceso {}", std::process::id()));
    }
}

/// One line, after the time. Nothing if the log is not open.
pub(super) fn line(text: impl AsRef<str>) {
    let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
    let Some((file, written)) = log.as_mut() else {
        return;
    };
    if *written >= MOST {
        return;
    }
    let text = format!("{} {}\n", now_utc(), text.as_ref());
    if file.write_all(text.as_bytes()).is_ok() {
        *written += text.len() as u64;
        if *written >= MOST {
            let _ = file.write_all("(registro lleno: no se escribe nada más)\n".as_bytes());
        }
    }
}

/// `2026-12-03T07:15:02.123Z`.
fn now_utc() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    utc(now.as_secs() as i64, now.subsec_millis())
}

fn utc(secs: i64, millis: u32) -> String {
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = crate::civil(days);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{millis:03}Z", rest / 3600, (rest / 60) % 60, rest % 60)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_time_is_written_as_the_engine_writes_it() {
        // 2026-12-02T21:08:41.270Z, when run 220457's title lost the foreground.
        assert_eq!(super::utc(1_796_245_721, 270), "2026-12-02T21:08:41.270Z");
    }
}
