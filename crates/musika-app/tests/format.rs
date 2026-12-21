//! Autoformat: Stücke Zelle für Zelle formatieren, stabil und ohne Verlust von Kommentaren.
use musika_app::doc::{join_cells, split_cells};
use musika_text::format::format_cell;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn format_all(lib: &str, src: &str) -> (Vec<String>, usize) {
    let mut cells = split_cells(src);
    let mut done = 0;
    for k in 0..cells.len() {
        let first = musika_app::doc::first_line(&cells, k);
        if let Ok(new) = format_cell(lib, &join_cells(&cells), first, &cells[k]) {
            cells[k] = new;
            done += 1;
        }
    }
    (cells, done)
}

#[test]
fn pieces_format_stably_and_keep_comments() {
    let lib = std::fs::read_to_string(root().join("bibliothek/standard.mus")).unwrap();
    for e in std::fs::read_dir(root().join("stuecke")).unwrap() {
        let path = e.unwrap().path();
        let src = std::fs::read_to_string(&path).unwrap();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if musika_text::parse_with_library(&lib, &src).errors.iter().any(|e| e.file == 0) {
            continue;
        }
        let (once, done) = format_all(&lib, &src);
        assert!(done > 0, "{name}: nothing formatted");
        let _ = name.len();
        let text = join_cells(&once);
        let (twice, _) = format_all(&lib, &text);
        assert_eq!(text, join_cells(&twice), "{name}: formatting is not stable");
        let count = |s: &str| s.matches('#').count();
        assert_eq!(count(&src), count(&text), "{name}: comments lost or duplicated");
        let p = musika_text::parse_with_library(&lib, &text);
        assert!(p.errors.iter().all(|e| e.file != 0), "{name}: formatted text not readable: {:?}", p.errors);
    }
}

#[test]
fn messy_cell_is_laid_out_and_comments_stay() {
    let src = "# bass line\nbass  =   riff|lowpass(  300 Hz )   # warm\n\nriff = \"1 ~ 3 ~\"\n";
    let (cells, _) = format_all("", src);
    assert_eq!(cells[0], "# bass line\nbass = riff | lowpass(300 Hz)  # warm");
}

#[test]
fn long_chain_breaks_before_each_bar_and_blocks_keep_inner_comments() {
    let src = "a = \"1 2 3 4\" | slow(2) | every(2, reverse) | every(3, reverse) | every(5, reverse) | every(7, reverse) | every(9, reverse)\n\nf(x) =\n    # first\n    y = x   # why\n    y\n";
    let (cells, _) = format_all("", src);
    assert!(cells[0].contains("\n    | every(2"), "{}", cells[0]);
    assert_eq!(cells[1], "f(x) =\n    # first\n    y = x  # why\n    y");
}

#[test]
fn comment_inside_a_multi_line_statement_blocks_formatting() {
    let src = "a = f([\n    1,   # one\n    2,\n])\n\nf(x) = x\n";
    let cells = split_cells(src);
    let r = format_cell("", &join_cells(&cells), 1, &cells[0]);
    assert!(r.is_err(), "{r:?}");
}
