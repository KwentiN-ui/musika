//! Klang im Hintergrund rechnen: Der Rechner bekommt den Quelltext, rechnet die Schleife
//! (plus Ausklang, der auf den Anfang gefaltet wird) und liefert einen fertigen Puffer.
use musika_audio::Samples;
use musika_eval::audio::SR;
use musika_eval::Interp;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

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
    let buf = it.render_def_limited(target, secs + tail, secs, job.from as f64)?;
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
            while let Ok(mut job) = jobs.recv() {
                // Nur der neueste Auftrag zählt
                while let Ok(newer) = jobs.try_recv() {
                    job = newer;
                }
                let id = job.id;
                let result = std::panic::catch_unwind(|| render_job(&job))
                    .unwrap_or_else(|_| Err("The computation crashed".into()));
                if done_tx.send(Done { id, result }).is_err() {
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
