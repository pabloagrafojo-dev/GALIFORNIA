use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::time::Instant;

pub(super) struct FrameLog {
    file: BufWriter<File>,
    start: Instant,
    last: Instant,
    drawn: u64,
    frame: u64,
    /// The two columns that count from the start of the run, as last written.
    neutral: u64,
    rewritten: u64,
}

impl FrameLog {
    pub(super) fn open(now: Instant, drawn: u64) -> Option<Self> {
        let path = std::env::var_os("VACA_BENCH_CSV")?;
        let path = Path::new(&path);
        Self::create(path, now, drawn)
            .inspect_err(|error| {
                tracing::warn!(path = %path.display(), %error, "cannot create frame CSV");
            })
            .ok()
    }

    fn create(path: &Path, now: Instant, drawn: u64) -> io::Result<Self> {
        let mut file = BufWriter::new(File::create_new(path)?);
        // The columns after `draws` are the submitting thread's work per frame
        // (`super::csv`): the first five in milliseconds; `stale_layers`, the
        // ranges still to bring up to date when lists went to the card, which
        // the fence of `super::refresh_beside` keeps at 0; and the last two, what
        // a streaming texture costs — slots shown neutral, and slots rewritten
        // with a view of another texture, both since the start of the run.
        writeln!(
            file,
            "frame,elapsed_ms,frame_ms,draws,submit_ms,refresh_ms,copies_ms,flights_ms,fence_ms,stale_layers,neutral,rewritten"
        )?;
        Ok(Self {
            file,
            start: now,
            last: now,
            drawn,
            frame: 0,
            neutral: 0,
            rewritten: 0,
        })
    }

    pub(super) fn present(&mut self, now: Instant, drawn: u64, counters: [u64; 8]) -> io::Result<()> {
        self.frame += 1;
        let elapsed = now.duration_since(self.start).as_secs_f64() * 1000.0;
        let ms = now.duration_since(self.last).as_secs_f64() * 1000.0;
        // The five of the submitting thread's work are microseconds (`super::csv`).
        let of = |i: usize| counters[i] as f64 / 1000.0;
        // The last two count from the start of the run: what this frame added.
        let (neutral, rewritten) = (counters[6], counters[7]);
        let added = (
            neutral.saturating_sub(self.neutral),
            rewritten.saturating_sub(self.rewritten),
        );
        self.neutral = neutral;
        self.rewritten = rewritten;
        writeln!(
            self.file,
            "{},{elapsed:.3},{ms:.3},{},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{}",
            self.frame,
            drawn.saturating_sub(self.drawn),
            of(0),
            of(1),
            of(2),
            of(3),
            of(4),
            counters[5],
            added.0,
            added.1
        )?;
        if self.frame.is_multiple_of(16) {
            self.file.flush()?;
        }
        self.last = now;
        self.drawn = drawn;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn csv_records_intervals_and_draw_deltas_without_replacing_a_capture() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("frames.csv");
        let start = Instant::now();
        let mut log = FrameLog::create(&path, start, 10).unwrap();
        log.present(start + Duration::from_millis(12), 14, [1_500, 900, 400, 2_000, 100, 0, 30, 40]).unwrap();
        // (The two that count from the start do not go back: this frame added none.)
        log.present(start + Duration::from_millis(27), 19, [0, 0, 0, 0, 0, 0, 30, 40]).unwrap();
        log.present(start + Duration::from_millis(40), 21, [0, 0, 0, 0, 0, 2, 33, 45]).unwrap();
        drop(log);
        assert!(FrameLog::create(&path, start, 10).is_err());
        let csv = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            csv,
            "frame,elapsed_ms,frame_ms,draws,submit_ms,refresh_ms,copies_ms,flights_ms,fence_ms,stale_layers,neutral,rewritten\n\
             1,12.000,12.000,4,1.500,0.900,0.400,2.000,0.100,0,30,40\n\
             2,27.000,15.000,5,0.000,0.000,0.000,0.000,0.000,0,0,0\n\
             3,40.000,13.000,2,0.000,0.000,0.000,0.000,0.000,2,3,5\n"
        );
    }
}
