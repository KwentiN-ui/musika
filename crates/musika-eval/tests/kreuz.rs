//! Kreuztest: Für jede Definition aus den `stufe1`-Kopfzeilen passt die Art des ausgewerteten Werts
//! zum geprüften Typ. Prüfer und Auswerter dürfen in der Form nicht auseinanderlaufen.
use musika_eval::{Interp, Value};
use musika_text::parse_with_library;

#[test]
fn checked_type_matches_evaluated_kind() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = std::fs::read_to_string(root.join("bibliothek/standard.mus")).unwrap();
    let mut n = 0;
    for entry in std::fs::read_dir(root.join("stuecke")).unwrap() {
        let path = entry.unwrap().path();
        let src = std::fs::read_to_string(&path).unwrap();
        let p = parse_with_library(&lib, &src);
        let names: Vec<String> =
            p.headers.iter().filter(|(k, _)| k.starts_with("stage1")).flat_map(|(_, v)| v.clone()).collect();
        if names.is_empty() {
            continue;
        }
        let (c, _) = p.check();
        let ids: Vec<_> = names
            .iter()
            .map(|n| (n.clone(), p.project.defs.iter().find(|d| &d.name == n && !d.library).unwrap().id))
            .collect();
        let types: Vec<_> = ids
            .iter()
            .map(|(n, id)| {
                c.def_types.get(id).unwrap_or_else(|| panic!("{}: `{n}` has no type", path.display())).to_string()
            })
            .collect();
        let it = Interp::new(p.project);
        for ((name, id), ty) in ids.iter().zip(types) {
            let v = it.def_value(*id).unwrap_or_else(|e| panic!("{}: {name}: {e}", path.display()));
            let ok = match &v {
                Value::Events(_) => ty.starts_with("events"),
                Value::Sig(_) => ty.starts_with("signal"),
                Value::List(_) => ty.starts_with("list"),
                Value::Func(_) | Value::Form(_) => ty == "function",
                // Klang (Spuren und Signale mit Ton) wird als Signal oder Liste von Signalen geprüft
                Value::Track(_) | Value::Audio(_) => ty.starts_with("signal") || ty.starts_with("list"),
                _ => !ty.starts_with("events") && !ty.starts_with("signal") && !ty.starts_with("list"),
            };
            assert!(ok, "{}: {name}: geprüft `{ty}`, ausgewertet {}", path.display(), v.kind());
            n += 1;
        }
    }
    assert!(n >= 8, "zu wenige Definitionen geprüft: {n}");
}

/// Was der Prüfer bei Rechenarten über Einheiten und Zeitformen annimmt, muss sich rechnen lassen und die
/// geprüfte Einheit liefern (Verlässlichkeit V2).
#[test]
fn checked_arithmetic_over_units_and_time_forms_evaluates() {
    let fixed = ["2", "3 Hz", "2 ht", "5 dB", "100 ms"];
    let signals = ["sine(0.2 Hz)", "curve([at(0 bar, 0), at(1 bar, 1)])"];
    let mut operands: Vec<String> = fixed.iter().map(|s| s.to_string()).collect();
    for s in signals {
        operands.push(s.to_string());
        for u in ["1 ht", "1 Hz", "1 dB", "1 s"] {
            operands.push(format!("{s} * {u}"));
        }
    }
    let mut bad = vec![];
    let mut checked = 0;
    for a in &operands {
        for b in &operands {
            for op in ["+", "-", "*", "/"] {
                let src = format!("tempo = 60\nx = ({a}) {op} ({b})\n");
                let p = parse_with_library("", &src);
                if !p.errors.is_empty() {
                    continue;
                }
                let (c, _) = p.check();
                let id = p.project.defs.iter().find(|d| d.name == "x").unwrap().id;
                if c.diagnostics.iter().any(|d| d.def == id) {
                    continue;
                }
                let ty = c.def_types.get(&id).map(|t| t.to_string()).unwrap_or_default();
                let it = Interp::new(p.project);
                checked += 1;
                match it.def_value(id) {
                    Err(e) => bad.push(format!("{src:?}: geprüft `{ty}`, Fehler: {e}")),
                    Ok(Value::Audio(au)) => {
                        let name = au.dim.name();
                        if !ty.contains(name.as_str()) && name != "number without unit" {
                            bad.push(format!("{src:?}: geprüft `{ty}`, gerechnet {name}"));
                        }
                    }
                    Ok(_) => {}
                }
            }
        }
    }
    assert!(checked > 100, "zu wenige geprüft: {checked}");
    assert!(
        bad.is_empty(),
        "{} Abweichungen, z. B.:\n{}",
        bad.len(),
        bad.iter().take(15).cloned().collect::<Vec<_>>().join("\n")
    );
}
