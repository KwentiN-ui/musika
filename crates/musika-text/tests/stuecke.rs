//! Die Stücke unter `stuecke/` sind die Abnahme: einlesen, drucken, wieder einlesen ergibt denselben Baum.
use musika_text::{parse_with_library, print_project};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn library() -> String {
    std::fs::read_to_string(root().join("bibliothek/standard.mus")).unwrap()
}

fn stuecke() -> Vec<(String, String)> {
    let mut v: Vec<_> = std::fs::read_dir(root().join("stuecke"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "mus"))
        .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(p).unwrap()))
        .collect();
    v.sort();
    v
}

/// IDs nach erstem Auftreten neu nummeriert: gleicher Baum, auch wenn Knoten in anderer Folge entstanden sind.
fn canon(s: &str) -> String {
    let mut map = std::collections::HashMap::new();
    let mut out = String::new();
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '#' && cs.get(i + 1).is_some_and(|c| c.is_ascii_digit()) {
            let mut j = i + 1;
            while j < cs.len() && cs[j].is_ascii_digit() {
                j += 1;
            }
            let k: String = cs[i + 1..j].iter().collect();
            let n = map.len();
            let id = *map.entry(k).or_insert(n);
            out.push_str(&format!("#{id}"));
            i = j;
        } else {
            out.push(cs[i]);
            i += 1;
        }
    }
    out
}

#[test]
fn library_reads_without_errors() {
    let p = parse_with_library(&library(), "");
    assert!(p.errors.is_empty(), "{:?}", p.errors);
}

#[test]
fn pieces_one_to_twelve_read_and_headers_hold() {
    let lib = library();
    for (name, src) in stuecke() {
        let n: u32 = name[..2].parse().unwrap();
        let p = parse_with_library(&lib, &src);
        let problems = p.check_headers_typed();
        assert!(problems.is_empty(), "{name}: {problems:?}");
        if n <= 12 {
            let msgs: Vec<_> = p.errors.iter().map(|e| e.render(&src)).collect();
            assert!(p.errors.is_empty(), "{name}:\n{}", msgs.join("\n"));
        }
    }
}

#[test]
fn print_then_read_gives_the_same_tree() {
    let lib = library();
    for (name, src) in stuecke() {
        let p1 = parse_with_library(&lib, &src);
        if !p1.errors.is_empty() {
            continue;
        }
        let text = print_project(&p1.project);
        let p2 = parse_with_library(&lib, &text);
        assert!(p2.errors.is_empty(), "{name}: gedruckter Text nicht lesbar: {:?}\n{text}", p2.errors);
        if canon(&format!("{:?}", p1.project)) != canon(&format!("{:?}", p2.project)) {
            for (a, b) in p1.project.defs.iter().zip(&p2.project.defs) {
                if canon(&format!("{a:?}")) != canon(&format!("{b:?}")) {
                    let cut = |s: String| s.chars().take(1500).collect::<String>();
                    panic!(
                        "{name}: Definition `{}` ändert sich beim Drucken\n{text}\nvorher: {}\nnachher: {}",
                        a.name,
                        cut(format!("{a:?}")),
                        cut(format!("{b:?}"))
                    );
                }
            }
            panic!("{name}: Projekte unterscheiden sich außerhalb der Definitionen");
        }
        assert_eq!(text, print_project(&p2.project), "{name}: Drucker nicht stabil");
    }
}
