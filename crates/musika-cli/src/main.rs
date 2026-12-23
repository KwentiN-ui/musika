use musika_text::{parse_with_library, print_project};
use std::path::Path;
use std::process::ExitCode;

fn usage() -> ExitCode {
    eprintln!("Usage:\n  musika render <file.mus> <out.wav> [seconds] [name]  renders the output into a WAV file\n  musika events <file.mus> <name> [bars]  shows the events of a definition\n  musika check <file.mus>     reads a piece and reports errors per definition\n  musika print <file.mus>     prints the piece in canonical form");
    ExitCode::from(2)
}

/// Sucht `bibliothek/standard.mus` oberhalb der Datei.
fn library_for(file: &str) -> String {
    let mut dir = Path::new(file).canonicalize().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    while let Some(d) = dir {
        let c = d.join("bibliothek/standard.mus");
        if let Ok(s) = std::fs::read_to_string(&c) {
            return s;
        }
        dir = d.parent().map(Path::to_path_buf);
    }
    String::new()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (cmd, file) = match args.as_slice() {
        [c, f, ..] => (c.as_str(), f.as_str()),
        _ => return usage(),
    };
    let src = match std::fs::read_to_string(file) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error: {file} not readable: {e}");
            return ExitCode::from(2);
        }
    };
    let lib = library_for(file);
    let parsed = parse_with_library(&lib, &src);
    match cmd {
        "check" => {
            for e in &parsed.errors {
                eprint!("{}", e.render(if e.file == 1 { &lib } else { &src }));
            }
            let (_checked, diags) = parsed.check();
            for d in &diags {
                eprint!("{}", musika_text::render_diagnostic(&parsed.project, d));
            }
            let problems = parsed.check_headers_typed();
            for p in &problems {
                eprintln!("Kopfzeile: {p}");
            }
            let n = parsed.project.defs.iter().filter(|d| !d.library).count();
            if parsed.errors.is_empty() && diags.is_empty() && problems.is_empty() {
                println!("{file}: {n} definitions read, no errors");
                ExitCode::SUCCESS
            } else {
                println!(
                    "{file}: {n} definitions, {} read errors, {} type errors, {} header problems",
                    parsed.errors.len(),
                    diags.len(),
                    problems.len()
                );
                ExitCode::FAILURE
            }
        }
        "print" => {
            print!("{}", print_project(&parsed.project));
            if parsed.errors.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        "typen" => {
            let (c, _) = parsed.check();
            for d in parsed.project.defs.iter().filter(|d| !d.library) {
                match c.def_types.get(&d.id) {
                    Some(t) => println!("{}: {t}", d.name),
                    None => println!("{}: (schweigt)", d.name),
                }
            }
            ExitCode::SUCCESS
        }
        "definitionen" => {
            for n in parsed.valid_defs() {
                println!("{n}");
            }
            ExitCode::SUCCESS
        }
        "render" => {
            let Some(out) = args.get(2) else { return usage() };
            // Export: Rückkopplungen mit Integral rechnen sechzehnfach überabgetastet
            musika_eval::audio::set_oversampling(16);
            let secs: f64 = args.get(3).and_then(|b| b.parse().ok()).unwrap_or(8.0);
            let named =
                args.get(4).and_then(|n| parsed.project.defs.iter().find(|d| d.name == *n && !d.library)).map(|d| d.id);
            // Ohne `output` bilden die namenlosen Klangzeilen den Ausgang
            let parsed = if named.is_none() {
                musika_text::parse_with_auto_output(&lib, &src, &musika_eval::sound_flags)
            } else {
                parsed
            };
            let it = musika_eval::Interp::new(parsed.project);
            match named.map_or_else(|| it.render_output(secs), |id| it.render_def(id, secs)) {
                Ok(mut buf) => {
                    let peak = buf.iter().fold(0.0f64, |m, s| m.max(s[0].abs()).max(s[1].abs()));
                    // Ohne `begrenzen` im Stück würde die Datei übersteuern: auf 0,95 herunterziehen.
                    if peak > 0.95 {
                        for s in &mut buf {
                            s[0] *= 0.95 / peak;
                            s[1] *= 0.95 / peak;
                        }
                    }
                    if let Err(e) = std::fs::write(out, musika_eval::wav::to_wav(&buf)) {
                        eprintln!("Error: {out} not writable: {e}");
                        return ExitCode::FAILURE;
                    }
                    for n in musika_eval::audio::take_notes() {
                        eprintln!("Note: {n}");
                    }
                    println!("{out}: {secs} s, Spitze {peak:.3}");
                    ExitCode::SUCCESS
                }
                Err(m) => {
                    eprintln!("Error: {m}");
                    ExitCode::FAILURE
                }
            }
        }
        "events" => {
            let Some(name) = args.get(2) else { return usage() };
            let bars: i64 = args.get(3).and_then(|b| b.parse().ok()).unwrap_or(1);
            let Some(def) = parsed.project.defs.iter().find(|d| d.name == *name && !d.library) else {
                eprintln!("Error: no definition `{name}`");
                return ExitCode::FAILURE;
            };
            let id = def.id;
            let it = musika_eval::Interp::new(parsed.project);
            match it.def_value(id) {
                Ok(musika_eval::Value::Events(p)) => {
                    for e in p.query(musika_core::Span::new(musika_core::t(0, 1), musika_core::t(bars, 1))) {
                        println!(
                            "{:>8}  duration {:>6}  {}  strength {}",
                            musika_eval::value::fmt_time(e.start),
                            musika_eval::value::fmt_time(e.dur),
                            e.value,
                            e.strength()
                        );
                    }
                    ExitCode::SUCCESS
                }
                Ok(v) => {
                    println!("{v}");
                    ExitCode::SUCCESS
                }
                Err(m) => {
                    eprintln!("Error: {m}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => usage(),
    }
}
