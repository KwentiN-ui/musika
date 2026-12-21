//! Umbenennen in den echten Stücken: jede Bindung wird ersetzt und das Stück bleibt dasselbe.
use musika_text::{parse_with_library, print_project, rename::rename};

fn lib() -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bibliothek/standard.mus"))
        .unwrap()
}

fn piece(name: &str) -> String {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../stuecke");
    let f =
        std::fs::read_dir(dir).unwrap().flatten().find(|f| f.file_name().to_string_lossy().starts_with(name)).unwrap();
    std::fs::read_to_string(f.path()).unwrap()
}

/// Ersetzt ein ganzes Wort (nicht Teilwörter).
fn word_replace(s: &str, from: &str, to: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    let f: Vec<char> = from.chars().collect();
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut i = 0;
    while i < cs.len() {
        if cs[i..].starts_with(&f) && (i == 0 || !ident(cs[i - 1])) && !cs.get(i + f.len()).copied().is_some_and(ident)
        {
            out.push_str(to);
            i += f.len();
        } else {
            out.push(cs[i]);
            i += 1;
        }
    }
    out
}

fn find(src: &str, needle: &str) -> (usize, usize) {
    for (i, l) in src.lines().enumerate() {
        if let Some(j) = l.find(needle) {
            return (i + 1, l[..j].chars().count() + 1);
        }
    }
    panic!("{needle} not found")
}

#[test]
fn renaming_in_piece_13_changes_every_bound_place_and_nothing_else() {
    let (lib, src) = (lib(), piece("13"));
    let before = print_project(&parse_with_library(&lib, &src).project);
    for (what, needle, new) in [("def", "verse = ", "strophe"), ("field", "drum_parts: ", "drums")] {
        let (l, c) = find(&src, needle);
        let (out, plan) = rename(&lib, &src, l, c, new).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(plan.edits.len() >= 2, "{what}: {}", plan.edits.len());
        let after = parse_with_library(&lib, &out);
        assert!(after.errors.iter().all(|e| e.file != 0), "{what}: {:?}", after.errors);
        // gleicher Baum: gedruckt entspricht er dem alten mit ersetztem Wort
        let printed = print_project(&after.project);
        if what == "def" {
            assert_eq!(printed, word_replace(&before, &plan.old, new), "{what}");
        } else {
            // `drum_parts` ist hier Feld UND Definition: umbenannt wird nur das Feld
            assert!(printed.contains("drum_parts = flow.drums |"), "the definition keeps its name");
            assert!(!printed.contains("flow.drum_parts") && !printed.contains("drum_parts:"), "{what}");
        }
    }
}

#[test]
fn a_local_name_keeps_the_others_alone() {
    let (lib, src) = (lib(), piece("13"));
    let (l, c) = find(&src, "fill(a)");
    let (out, plan) = rename(&lib, &src, l, c + 5, "section").unwrap();
    assert_eq!(plan.edits.len(), 2, "the parameter and its one use");
    assert!(out.contains("fill(section) = section |"), "{out}");
}
