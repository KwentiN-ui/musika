//! Klang im Hintergrund rechnen: Der Rechner bekommt den Quelltext, rechnet die Schleife
//! (plus Ausklang, der auf den Anfang gefaltet wird) und liefert einen fertigen Puffer.
use musika_audio::Samples;
use musika_eval::audio::SR;
use musika_eval::Interp;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// So viele Takte werden bei langen Schleifen vorab gerechnet.
pub const PREVIEW_BARS: i64 = 8;

#[derive(Clone)]
pub struct Job {
    pub id: u64,
    pub lib: String,
    pub src: String,
    /// Definition, die gehört werden soll; sonst `ausgang`
    pub def: Option<String>,
    pub bars: i64,
    /// erster Takt der Schleife (0-basiert, Songzeit)
    pub from: i64,
}

pub struct Done {
    pub id: u64,
    /// Länge des gelieferten Puffers in Takten
    pub bars: i64,
    /// Vorschau (erste Takte) oder fertiges Ergebnis
    pub last: bool,
    pub result: Result<(Samples, f64), String>,
}

/// Rechnet synchron; Ergebnis: Puffer und Sekunden je Takt.
pub fn render_job(job: &Job) -> Result<(Samples, f64), String> {
    let parsed = musika_text::parse_with_library(&job.lib, &job.src);
    if let Some(e) = parsed.errors.first() {
        return Err(format!("Lesefehler: {}", e.message));
    }
    let (checked, diags) = parsed.check();
    let target = match &job.def {
        Some(n) => parsed
            .project
            .defs
            .iter()
            .find(|d| &d.name == n && !d.library)
            .map(|d| d.id)
            .ok_or(format!("No definition `{n}`"))?,
        None => parsed.project.output.ok_or("The piece has no `output`")?,
    };
    if checked.silent.contains(&target) {
        let why = diags
            .iter()
            .find(|d| d.def == target)
            .map(|d| d.message.clone())
            .unwrap_or_else(|| "depends on a cell with errors".into());
        return Err(format!("Cell is silent: {why}"));
    }
    let it = Interp::new(parsed.project);
    let bar = it.bar_secs()?;
    let secs = job.bars as f64 * bar;
    let tail = 2.0 * bar;
    // Nur Ereignisse der Schleife spielen; ihr Ausklang (`tail`) wird auf den Anfang gefaltet.
    // Vorlauf: bis zu 2 Takte vor dem Start mitrechnen (Hall, Echo und Filter sind dann eingeschwungen)
    let lead_bars = job.from.min(2);
    let lead = lead_bars as f64 * bar;
    let full = it.render_def_limited(target, lead + secs + tail, lead + secs, (job.from - lead_bars) as f64)?;
    let buf = &full[((lead * SR) as usize).min(full.len())..];
    let n = (secs * SR) as usize;
    let mut out: Vec<[f32; 2]> = buf.iter().take(n).map(|s| [s[0] as f32, s[1] as f32]).collect();
    // Ausklang auf den Anfang falten, damit die Schleife nahtlos klingt
    for (i, s) in buf.iter().skip(n).enumerate() {
        if let Some(o) = out.get_mut(i) {
            o[0] += s[0] as f32;
            o[1] += s[1] as f32;
        }
    }
    Ok((Arc::new(out), bar))
}

pub struct Worker {
    tx: Sender<Job>,
    rx: Receiver<Done>,
    next: u64,
}

impl Worker {
    pub fn spawn() -> Worker {
        let (tx, jobs) = channel::<Job>();
        let (done_tx, rx) = channel::<Done>();
        std::thread::spawn(move || {
            let mut next: Option<Job> = None;
            loop {
                let mut job = match next.take() {
                    Some(j) => j,
                    None => match jobs.recv() {
                        Ok(j) => j,
                        Err(_) => break,
                    },
                };
                // Nur der neueste Auftrag zählt
                while let Ok(newer) = jobs.try_recv() {
                    job = newer;
                }
                let run = |job: &Job| {
                    std::panic::catch_unwind(|| render_job(job))
                        .unwrap_or_else(|_| Err("The computation crashed".into()))
                };
                // Lange Schleifen: zuerst die ersten Takte, damit es sofort klingt, dann das Ganze
                if job.bars > PREVIEW_BARS {
                    let result = run(&Job { bars: PREVIEW_BARS, ..job.clone() });
                    let failed = result.is_err();
                    if done_tx.send(Done { id: job.id, bars: PREVIEW_BARS, last: failed, result }).is_err() {
                        break;
                    }
                    if failed {
                        continue;
                    }
                    // Ein neuerer Auftrag hat Vorrang vor dem Rest dieses Auftrags
                    if let Ok(newer) = jobs.try_recv() {
                        next = Some(newer);
                        continue;
                    }
                }
                let result = run(&job);
                if done_tx.send(Done { id: job.id, bars: job.bars, last: true, result }).is_err() {
                    break;
                }
            }
        });
        Worker { tx, rx, next: 1 }
    }

    pub fn submit(&mut self, lib: &str, src: &str, def: Option<String>, bars: i64, from: i64) -> u64 {
        let id = self.next;
        self.next += 1;
        let _ = self.tx.send(Job { id, lib: lib.into(), src: src.into(), def, bars, from });
        id
    }

    /// Das neueste fertige Ergebnis, falls eins da ist.
    pub fn poll(&self) -> Option<Done> {
        let mut last = None;
        while let Ok(d) = self.rx.try_recv() {
            last = Some(d);
        }
        last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_loops_deliver_a_preview_first() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let lib = std::fs::read_to_string(root.join("bibliothek/standard.mus")).unwrap();
        let src = std::fs::read_to_string(root.join("stuecke/01-house-groove.mus")).unwrap();
        let mut w = Worker::spawn();
        let id = w.submit(&lib, &src, None, 16, 0);
        let mut seen = vec![];
        let t0 = std::time::Instant::now();
        while !seen.last().is_some_and(|(_, last)| *last) && t0.elapsed().as_secs() < 120 {
            if let Some(d) = w.poll() {
                assert_eq!(d.id, id);
                assert!(d.result.is_ok());
                seen.push((d.bars, d.last));
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        // der Abfragetakt kann die Vorschau überspringen; das Ergebnis muss aber fertig und 16 Takte lang sein
        assert_eq!(seen.last(), Some(&(16, true)));
    }

    #[test]
    fn starting_mid_song_keeps_the_loop_length() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let lib = std::fs::read_to_string(root.join("bibliothek/standard.mus")).unwrap();
        let src = std::fs::read_to_string(root.join("stuecke/01-house-groove.mus")).unwrap();
        let job = |from| Job { id: 1, lib: lib.clone(), src: src.clone(), def: None, bars: 2, from };
        let (a, bar) = render_job(&job(0)).unwrap();
        let (b, _) = render_job(&job(5)).unwrap();
        assert_eq!(a.len(), b.len());
        assert_eq!(a.len(), (2.0 * bar * SR) as usize);
        assert!(b.iter().any(|s| s[0].abs() > 0.01), "not silent");
    }
}
