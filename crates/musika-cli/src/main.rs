use musika_text::{parse_with_library, print_project};
use std::path::Path;
use std::process::ExitCode;

fn usage() -> ExitCode {
    eprintln!("Aufruf:\n  musika ereignisse <datei.mus> <name> [takte]  zeigt die Ereignisse einer Definition\n  musika pruefe <datei.mus>     liest ein Stück ein und meldet Fehler je Definition\n  musika drucke <datei.mus>     gibt das Stück in kanonischer Schreibweise aus");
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
            eprintln!("Fehler: {file} nicht lesbar: {e}");
            return ExitCode::from(2);
        }
    };
    let lib = library_for(file);
    let parsed = parse_with_library(&lib, &src);
    match cmd {
        "pruefe" => {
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
                println!("{file}: {n} Definitionen gelesen, keine Fehler");
                ExitCode::SUCCESS
            } else {
                println!(
                    "{file}: {n} Definitionen, {} Lesefehler, {} Typfehler, {} Kopfzeilenprobleme",
                    parsed.errors.len(),
                    diags.len(),
                    problems.len()
                );
                ExitCode::FAILURE
            }
        }
        "drucke" => {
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
        "ereignisse" => {
            let Some(name) = args.get(2) else { return usage() };
            let bars: i64 = args.get(3).and_then(|b| b.parse().ok()).unwrap_or(1);
            let Some(def) = parsed.project.defs.iter().find(|d| d.name == *name && !d.library) else {
                eprintln!("Fehler: keine Definition `{name}`");
                return ExitCode::FAILURE;
            };
            let id = def.id;
            let it = musika_eval::Interp::new(parsed.project);
            match it.def_value(id) {
                Ok(musika_eval::Value::Events(p)) => {
                    for e in p.query(musika_core::Span::new(musika_core::t(0, 1), musika_core::t(bars, 1))) {
                        println!(
                            "{:>8}  dauer {:>6}  {}  stärke {}",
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
                    eprintln!("Fehler: {m}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => usage(),
    }
}
