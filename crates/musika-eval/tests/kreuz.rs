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
        let types: Vec<_> = ids.iter().map(|(_, id)| c.def_types[id].to_string()).collect();
        let it = Interp::new(p.project);
        for ((name, id), ty) in ids.iter().zip(types) {
            let v = it.def_value(*id).unwrap_or_else(|e| panic!("{}: {name}: {e}", path.display()));
            let ok = match &v {
                Value::Events(_) => ty.starts_with("Ereignisse"),
                Value::Sig(_) => ty.starts_with("Signal"),
                Value::List(_) => ty.starts_with("Liste"),
                Value::Func(_) => ty == "Funktion",
                _ => !ty.starts_with("Ereignisse") && !ty.starts_with("Signal") && !ty.starts_with("Liste"),
            };
            assert!(ok, "{}: {name}: geprüft `{ty}`, ausgewertet {}", path.display(), v.kind());
            n += 1;
        }
    }
    assert!(n >= 8, "zu wenige Definitionen geprüft: {n}");
}
