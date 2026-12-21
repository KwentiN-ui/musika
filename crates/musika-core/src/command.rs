//! Jede Änderung ist ein `Command`; `apply` ist rein und liefert ein neues Projekt.

use crate::id::{AnyId, Id};
use crate::model::*;
use crate::time::Time;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container {
    Seq,
    Alt,
    Stack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundParam {
    Level,
    Tune,
    Decay,
}

#[derive(Clone, Debug)]
pub enum Command {
    SetNumber {
        source: Id<SourceNode>,
        value: f64,
    },
    /// Tonart einer `List::Scale` ändern.
    SetScale {
        source: Id<SourceNode>,
        key: Key,
    },
    /// Eintrag einer `Values`- oder `Kit`-Liste ersetzen; `at == Länge` hängt an.
    SetListItem {
        source: Id<SourceNode>,
        at: usize,
        value: Value,
    },
    SetSoundParam {
        source: Id<SourceNode>,
        at: usize,
        param: SoundParam,
        value: f32,
    },
    /// Eingang `from` von `pick` auf ein anderes Binding richten.
    SetPickSource {
        call: Id<CallNode>,
        target: Id<Binding>,
    },
    AddTrack {
        template: TrackTemplate,
    },
    SetInput {
        call: Id<CallNode>,
        input: InputId,
        expr: Arc<Expr>,
    },
    SetTilesLength {
        source: Id<SourceNode>,
        length: Time,
    },
    /// `None` macht die Kachel zur Pause.
    SetTileValue {
        tile: Id<Tile>,
        index: Option<i32>,
    },
    SetTileStrength {
        tile: Id<Tile>,
        strength: f32,
    },
    SetTileWeight {
        tile: Id<Tile>,
        weight: u32,
    },
    /// Kachel in `parts` gleich lange Teile teilen (erster behält den Inhalt).
    SplitTile {
        tile: Id<Tile>,
        parts: u32,
    },
    /// Pause hinter der Kachel anfügen.
    AppendTile {
        tile: Id<Tile>,
    },
    /// Kachel entfernen (letzte Kachel einer Folge wird zur Pause).
    DeleteTile {
        tile: Id<Tile>,
    },
    /// Kachel in Wechsel oder Stapel einpacken, mit einer Pause als Partner.
    WrapTile {
        tile: Id<Tile>,
        container: Container,
    },
    AddEntry {
        arrangement: Id<SourceNode>,
        start: Time,
        length: Time,
    },
    MoveEntry {
        entry: Id<Entry>,
        start: Time,
    },
    SetEntryLength {
        entry: Id<Entry>,
        length: Time,
    },
    DeleteEntry {
        entry: Id<Entry>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandError {
    NotFound(&'static str),
    Invalid(&'static str),
}

pub fn apply(project: &Project, cmd: &Command) -> Result<Project, CommandError> {
    let mut p = project.clone();
    match cmd {
        Command::AddTrack { template } => {
            p.add_track(*template);
            return Ok(p);
        }
        Command::SetPickSource { target, .. } if p.binding(*target).is_none() => {
            return Err(CommandError::NotFound("Liste existiert nicht"));
        }
        _ => {}
    }
    let mut next = p.next_id;
    let done = run(&mut p.bindings, cmd, &mut next)?;
    if !done {
        return Err(CommandError::NotFound("Ziel existiert nicht"));
    }
    if p.bindings.iter().any(|b| expr_denominator(&b.expr) > MAX_DENOMINATOR) {
        return Err(CommandError::Invalid("Zu feine Unterteilung"));
    }
    p.next_id = next;
    Ok(p)
}

/// Obergrenze für den gemeinsamen Nenner verschachtelter Unterteilungen. Hält die exakte
/// Zeit (`Ratio<i64>`) im Audio-Thread vor Überlauf sicher.
pub const MAX_DENOMINATOR: u64 = 1 << 20;

fn tile_denominator(t: &Tile) -> u64 {
    match &t.kind {
        TileKind::Seq(k) => {
            let total: u64 = k.iter().map(|c| c.weight as u64).sum::<u64>().max(1);
            total.saturating_mul(k.iter().map(tile_denominator).max().unwrap_or(1))
        }
        TileKind::Alt(k) | TileKind::Stack(k) => k.iter().map(tile_denominator).max().unwrap_or(1),
        _ => 1,
    }
}

fn expr_denominator(e: &Expr) -> u64 {
    match e {
        Expr::Source { source: Source::Tiles(t), .. } => tile_denominator(&t.root),
        Expr::Source { source: Source::Arrangement(a), .. } => {
            a.entries.iter().map(|x| expr_denominator(&x.content)).max().unwrap_or(1)
        }
        Expr::Call { inputs, .. } => inputs.iter().map(|(_, x)| expr_denominator(x)).max().unwrap_or(1),
        _ => 1,
    }
}

fn run(bindings: &mut [Arc<Binding>], cmd: &Command, next: &mut u64) -> Result<bool, CommandError> {
    let mut result = Ok(());
    let mut found = false;
    for b in bindings.iter_mut() {
        let b = Arc::make_mut(b);
        if visit(&mut b.expr, &mut |e| match edit_expr(e, cmd, next) {
            Ok(hit) => hit,
            Err(err) => {
                result = Err(err);
                true
            }
        }) {
            found = true;
            break;
        }
    }
    result.map(|_| found)
}

/// Pre-order-Besuch; bricht ab, sobald `f` `true` liefert.
fn visit(e: &mut Arc<Expr>, f: &mut dyn FnMut(&mut Expr) -> bool) -> bool {
    let e = Arc::make_mut(e);
    if f(e) {
        return true;
    }
    match e {
        Expr::Source { source: Source::Arrangement(a), .. } => a.entries.iter_mut().any(|en| visit(&mut en.content, f)),
        Expr::Call { inputs, .. } => inputs.iter_mut().any(|(_, x)| visit(x, f)),
        _ => false,
    }
}

fn pos_len(t: Time) -> Result<(), CommandError> {
    if t > Time::from_integer(0) {
        Ok(())
    } else {
        Err(CommandError::Invalid("Länge muss positiv sein"))
    }
}

fn edit_expr(e: &mut Expr, cmd: &Command, next: &mut u64) -> Result<bool, CommandError> {
    let mut fresh = || {
        let n = *next;
        *next += 1;
        n
    };
    match (cmd, e) {
        (Command::SetNumber { source, value }, Expr::Source { id, source: Source::Number(v, _) }) if id == source => {
            *v = *value;
            Ok(true)
        }
        (Command::SetScale { source, key }, Expr::Source { id, source: Source::List(List::Scale(k)) })
            if id == source =>
        {
            *k = *key;
            Ok(true)
        }
        (Command::SetListItem { source, at, value }, Expr::Source { id, source: Source::List(l) }) if id == source => {
            match l {
                List::Values(v) => {
                    if *at > v.len() {
                        return Err(CommandError::Invalid("Position hinter dem Listenende"));
                    }
                    let kind = std::mem::discriminant(value);
                    // Gleichartigkeit mit den *anderen* Einträgen prüfen (Ersetzen des einzigen Eintrags ist erlaubt).
                    let mismatch = v.iter().enumerate().any(|(i, x)| i != *at && std::mem::discriminant(x) != kind);
                    if mismatch {
                        return Err(CommandError::Invalid("Liste mischt verschiedene Arten"));
                    }
                    if *at == v.len() {
                        v.push(*value);
                    } else {
                        v[*at] = *value;
                    }
                }
                List::Kit(k) => {
                    let Value::Sound(snd) = value else {
                        return Err(CommandError::Invalid("Kit enthält nur Klänge"));
                    };
                    if *at > k.sounds.len() {
                        return Err(CommandError::Invalid("Position hinter dem Listenende"));
                    }
                    if *at == k.sounds.len() {
                        k.sounds.push(*snd);
                    } else {
                        k.sounds[*at] = *snd;
                    }
                }
                List::Scale(_) => return Err(CommandError::Invalid("Tonart hat keine Einträge")),
            }
            Ok(true)
        }
        (
            Command::SetSoundParam { source, at, param, value },
            Expr::Source { id, source: Source::List(List::Kit(k)) },
        ) if id == source => {
            if !value.is_finite() {
                return Err(CommandError::Invalid("Ungültiger Wert"));
            }
            let Some(s) = k.sounds.get_mut(*at) else { return Err(CommandError::Invalid("Kein solcher Klang")) };
            match param {
                SoundParam::Level => s.level_db = value.clamp(-60.0, 12.0),
                SoundParam::Tune => s.tune_semitones = value.clamp(-24.0, 24.0),
                SoundParam::Decay => s.decay = value.clamp(0.1, 4.0),
            }
            Ok(true)
        }
        (Command::SetPickSource { call, target }, Expr::Call { id, func: FuncId::Pick, inputs }) if id == call => {
            let new = Arc::new(Expr::Ref { id: Id::new(fresh()), target: *target });
            match inputs.iter_mut().find(|(n, _)| *n == InputId::From) {
                Some(slot) => slot.1 = new,
                None => inputs.push((InputId::From, new)),
            }
            Ok(true)
        }
        (Command::SetInput { call, input, expr }, Expr::Call { id, inputs, func }) if id == call => {
            if !func.sig().inputs.iter().any(|s| s.id == *input) {
                return Err(CommandError::Invalid("Unbekannter Eingang"));
            }
            match inputs.iter_mut().find(|(n, _)| n == input) {
                Some(slot) => slot.1 = expr.clone(),
                None => inputs.push((*input, expr.clone())),
            }
            Ok(true)
        }
        (Command::SetTilesLength { source, length }, Expr::Source { id, source: Source::Tiles(t) }) if id == source => {
            pos_len(*length)?;
            t.length = *length;
            Ok(true)
        }
        (Command::AddEntry { arrangement, start, length }, Expr::Source { id, source: Source::Arrangement(a) })
            if id == arrangement =>
        {
            pos_len(*length)?;
            let mut mk = |kind| Tile { id: Id::new(fresh()), weight: 1, kind };
            let kids = [1, 3, 5, 3]
                .map(|d| mk(TileKind::Value { value: Value::Index(d), strength: 1.0 }))
                .into_iter()
                .collect();
            let root = mk(TileKind::Seq(kids));
            let content = Arc::new(Expr::Source {
                id: Id::new(fresh()),
                source: Source::Tiles(Tiles { root, length: Time::from_integer(1) }),
            });
            a.entries.push(Entry { id: Id::new(fresh()), start: *start, length: *length, content });
            Ok(true)
        }
        (Command::MoveEntry { entry, start }, Expr::Source { source: Source::Arrangement(a), .. }) => {
            Ok(a.entries.iter_mut().find(|x| x.id == *entry).map(|x| x.start = *start).is_some())
        }
        (Command::SetEntryLength { entry, length }, Expr::Source { source: Source::Arrangement(a), .. }) => {
            match a.entries.iter_mut().find(|x| x.id == *entry) {
                Some(x) => {
                    pos_len(*length)?;
                    x.length = *length;
                    Ok(true)
                }
                None => Ok(false),
            }
        }
        (Command::DeleteEntry { entry }, Expr::Source { source: Source::Arrangement(a), .. }) => {
            let n = a.entries.len();
            a.entries.retain(|x| x.id != *entry);
            Ok(a.entries.len() != n)
        }
        (_, Expr::Source { source: Source::Tiles(t), .. }) => {
            let Some(id) = tile_target(cmd) else { return Ok(false) };
            edit_tile(&mut t.root, id, cmd, &mut fresh)
        }
        _ => Ok(false),
    }
}

fn tile_target(cmd: &Command) -> Option<Id<Tile>> {
    match cmd {
        Command::SetTileValue { tile, .. }
        | Command::SetTileStrength { tile, .. }
        | Command::SetTileWeight { tile, .. }
        | Command::SplitTile { tile, .. }
        | Command::AppendTile { tile }
        | Command::DeleteTile { tile }
        | Command::WrapTile { tile, .. } => Some(*tile),
        _ => None,
    }
}

fn rest(fresh: &mut dyn FnMut() -> u64) -> Tile {
    Tile { id: Id::new(fresh()), weight: 1, kind: TileKind::Rest }
}

/// Packt `t` in einen neuen Container; `t` behält seine ID.
fn wrap(t: &mut Tile, kind: Container, extra: Vec<Tile>, fresh: &mut dyn FnMut() -> u64) {
    let weight = std::mem::replace(&mut t.weight, 1);
    let inner = std::mem::replace(t, Tile { id: Id::new(fresh()), weight, kind: TileKind::Rest });
    let mut kids = vec![inner];
    kids.extend(extra);
    t.kind = match kind {
        Container::Seq => TileKind::Seq(kids),
        Container::Alt => TileKind::Alt(kids),
        Container::Stack => TileKind::Stack(kids),
    };
}

fn edit_tile(t: &mut Tile, id: Id<Tile>, cmd: &Command, fresh: &mut dyn FnMut() -> u64) -> Result<bool, CommandError> {
    if t.id == id {
        match cmd {
            Command::SetTileValue { index, .. } => {
                let strength = match &t.kind {
                    TileKind::Value { strength, .. } => *strength,
                    _ => 1.0,
                };
                match &t.kind {
                    TileKind::Rest | TileKind::Value { .. } => {}
                    _ => return Err(CommandError::Invalid("Nur Blatt-Kacheln tragen Werte")),
                }
                t.kind = match index {
                    Some(d) => TileKind::Value { value: Value::Index(*d), strength },
                    None => TileKind::Rest,
                };
            }
            Command::SetTileStrength { strength, .. } => {
                if let TileKind::Value { strength: s, .. } = &mut t.kind {
                    *s = strength.clamp(0.0, 1.0);
                }
            }
            Command::SetTileWeight { weight, .. } => {
                if *weight == 0 {
                    return Err(CommandError::Invalid("Gewicht muss positiv sein"));
                }
                t.weight = *weight;
            }
            Command::SplitTile { parts, .. } => {
                if !(2..=64).contains(parts) {
                    return Err(CommandError::Invalid("Zwei bis 64 Teile"));
                }
                let extra = (1..*parts).map(|_| rest(fresh)).collect();
                wrap(t, Container::Seq, extra, fresh);
            }
            Command::AppendTile { .. } => {
                let extra = vec![rest(fresh)];
                wrap(t, Container::Seq, extra, fresh);
            }
            Command::DeleteTile { .. } => t.kind = TileKind::Rest,
            Command::WrapTile { container, .. } => {
                let extra = vec![rest(fresh)];
                wrap(t, *container, extra, fresh);
            }
            _ => return Ok(false),
        }
        return Ok(true);
    }
    let is_seq = matches!(t.kind, TileKind::Seq(_));
    let (TileKind::Seq(kids) | TileKind::Alt(kids) | TileKind::Stack(kids)) = &mut t.kind else {
        return Ok(false);
    };
    if let Some(i) = kids.iter().position(|k| k.id == id) {
        match cmd {
            Command::AppendTile { .. } if is_seq => {
                kids.insert(i + 1, rest(fresh));
                return Ok(true);
            }
            Command::DeleteTile { .. } if kids.len() > 1 => {
                kids.remove(i);
                return Ok(true);
            }
            _ => {}
        }
    }
    for k in kids.iter_mut() {
        if edit_tile(k, id, cmd, fresh)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Hilfsfunktion für die GUI und Tests: findet eine Kachel.
pub fn find_tile(p: &Project, id: Id<Tile>) -> Option<Tile> {
    fn in_tile(t: &Tile, id: Id<Tile>) -> Option<Tile> {
        if t.id == id {
            return Some(t.clone());
        }
        match &t.kind {
            TileKind::Seq(k) | TileKind::Alt(k) | TileKind::Stack(k) => k.iter().find_map(|c| in_tile(c, id)),
            _ => None,
        }
    }
    fn in_expr(e: &Expr, id: Id<Tile>) -> Option<Tile> {
        match e {
            Expr::Source { source: Source::Tiles(t), .. } => in_tile(&t.root, id),
            Expr::Source { source: Source::Arrangement(a), .. } => {
                a.entries.iter().find_map(|en| in_expr(&en.content, id))
            }
            Expr::Call { inputs, .. } => inputs.iter().find_map(|(_, x)| in_expr(x, id)),
            _ => None,
        }
    }
    p.bindings.iter().find_map(|b| in_expr(&b.expr, id))
}

pub fn any_id_label(id: AnyId) -> &'static str {
    match id {
        AnyId::Binding(_) => "Name",
        AnyId::Source(_) => "Quelle",
        AnyId::Call(_) => "Karte",
        AnyId::Ref(_) => "Verweis",
        AnyId::Tile(_) => "Kachel",
        AnyId::Entry(_) => "Eintrag",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiles_of(p: &Project) -> Vec<Tile> {
        fn first(e: &Expr) -> Option<Tiles> {
            match e {
                Expr::Source { source: Source::Tiles(t), .. } => Some(t.clone()),
                Expr::Source { source: Source::Arrangement(a), .. } => a.entries.iter().find_map(|x| first(&x.content)),
                Expr::Call { inputs, .. } => inputs.iter().find_map(|(_, x)| first(x)),
                _ => None,
            }
        }
        let b = p.binding(p.tracks[0]).unwrap();
        match first(&b.expr).unwrap().root.kind {
            TileKind::Seq(k) => k,
            _ => panic!(),
        }
    }

    #[test]
    fn set_value_and_rest() {
        let p = Project::startup();
        let k = tiles_of(&p);
        let p2 = apply(&p, &Command::SetTileValue { tile: k[1].id, index: Some(6) }).unwrap();
        assert!(matches!(tiles_of(&p2)[1].kind, TileKind::Value { value: Value::Index(6), .. }));
        // Original unverändert
        assert!(matches!(tiles_of(&p)[1].kind, TileKind::Value { value: Value::Index(3), .. }));
        let p3 = apply(&p2, &Command::SetTileValue { tile: k[1].id, index: None }).unwrap();
        assert!(matches!(tiles_of(&p3)[1].kind, TileKind::Rest));
    }

    #[test]
    fn split_append_delete() {
        let p = Project::startup();
        let k = tiles_of(&p);
        let p2 = apply(&p, &Command::SplitTile { tile: k[0].id, parts: 2 }).unwrap();
        let k2 = tiles_of(&p2);
        assert_eq!(k2.len(), 4);
        let TileKind::Seq(sub) = &k2[0].kind else { panic!() };
        assert_eq!(sub.len(), 2);
        assert_eq!(sub[0].id, k[0].id, "Inhalt behält seine ID");
        let p3 = apply(&p2, &Command::AppendTile { tile: k[3].id }).unwrap();
        assert_eq!(tiles_of(&p3).len(), 5);
        let p4 = apply(&p3, &Command::DeleteTile { tile: k[3].id }).unwrap();
        assert_eq!(tiles_of(&p4).len(), 4);
    }

    #[test]
    fn wrap_and_errors() {
        let p = Project::startup();
        let k = tiles_of(&p);
        let p2 = apply(&p, &Command::WrapTile { tile: k[2].id, container: Container::Alt }).unwrap();
        assert!(matches!(tiles_of(&p2)[2].kind, TileKind::Alt(_)));
        assert_eq!(
            apply(&p, &Command::SetTileValue { tile: Id::new(9999), index: None }).unwrap_err(),
            CommandError::NotFound("Ziel existiert nicht")
        );
        assert!(apply(&p, &Command::SetTileWeight { tile: k[0].id, weight: 0 }).is_err());
    }

    #[test]
    fn too_fine_subdivision_is_rejected() {
        let mut p = Project::startup();
        let target = tiles_of(&p)[0].id;
        let mut err = None;
        for _ in 0..40 {
            match apply(&p, &Command::SplitTile { tile: target, parts: 7 }) {
                // Das Blatt behält seine ID und wird immer weiter unterteilt.
                Ok(q) => p = q,
                Err(e) => {
                    err = Some(e);
                    break;
                }
            }
        }
        assert_eq!(err, Some(CommandError::Invalid("Zu feine Unterteilung")));
    }

    fn source_of(p: &Project, id: Id<Binding>) -> Id<SourceNode> {
        match &*p.binding(id).unwrap().expr {
            Expr::Source { id, .. } => *id,
            _ => panic!(),
        }
    }

    fn list_of(p: &Project, id: Id<Binding>) -> List {
        match &*p.binding(id).unwrap().expr {
            Expr::Source { source: Source::List(l), .. } => l.clone(),
            _ => panic!(),
        }
    }

    #[test]
    fn tracks_and_lists() {
        let p = Project::startup();
        let p = apply(&p, &Command::AddTrack { template: TrackTemplate::Drums }).unwrap();
        assert_eq!(p.tracks.len(), 2);
        assert!(crate::check(&Arc::new(p.clone())).diagnostics().is_empty());

        // Tonart ändern
        let key = Key { root: 9, scale: Scale::Minor };
        let p = apply(&p, &Command::SetScale { source: source_of(&p, p.key), key }).unwrap();
        assert_eq!(list_of(&p, p.key), List::Scale(key));

        // Kit: Klang austauschen und Regler setzen, Werte hinten anhängen verweigern
        let ks = source_of(&p, p.kit);
        let p = apply(&p, &Command::SetListItem { source: ks, at: 0, value: Value::Sound(Sound::new(SoundKind::Rim)) })
            .unwrap();
        let p = apply(&p, &Command::SetSoundParam { source: ks, at: 0, param: SoundParam::Tune, value: -3.0 }).unwrap();
        let List::Kit(k) = list_of(&p, p.kit) else { panic!() };
        assert_eq!((k.sounds[0].kind, k.sounds[0].tune_semitones), (SoundKind::Rim, -3.0));
        assert!(apply(&p, &Command::SetListItem { source: ks, at: 0, value: Value::Index(1) }).is_err());
        assert!(apply(
            &p,
            &Command::SetListItem { source: ks, at: 99, value: Value::Sound(Sound::new(SoundKind::Hat)) }
        )
        .is_err());

        // Einelementige Werte-Liste: das einzige Element darf durch ein gleichartiges ersetzt werden
        let mut q = p.clone();
        let vals = q.add_list("v", List::Values(vec![Value::Index(1)]));
        let vs = source_of(&q, vals);
        let q = apply(&q, &Command::SetListItem { source: vs, at: 0, value: Value::Index(5) }).unwrap();
        assert!(
            apply(&q, &Command::SetListItem { source: vs, at: 0, value: Value::Number(1.0) }).is_ok(),
            "einziges Element darf die Art wechseln"
        );
        let q = apply(&q, &Command::SetListItem { source: vs, at: 1, value: Value::Index(6) }).unwrap();
        assert!(apply(&q, &Command::SetListItem { source: vs, at: 1, value: Value::Number(1.0) }).is_err(), "gemischt");
        assert!(apply(&p, &Command::SetSoundParam { source: ks, at: 0, param: SoundParam::Level, value: f32::NAN })
            .is_err());

        // Ziel der Liste ändern und auf fehlende Ziele prüfen
        assert!(apply(&p, &Command::SetPickSource { call: Id::new(1), target: Id::new(9999) }).is_err());
    }

    #[test]
    fn set_pick_source_and_undo() {
        let mut h = crate::History::new(Project::startup());
        let p = h.current().clone();
        let pick = match &**p.binding(p.tracks[0]).unwrap().expr.input(InputId::In).unwrap().input(InputId::In).unwrap()
        {
            Expr::Call { id, .. } => *id,
            _ => panic!(),
        };
        let from_target = |p: &Project| match &**p
            .binding(p.tracks[0])
            .unwrap()
            .expr
            .input(InputId::In)
            .unwrap()
            .input(InputId::In)
            .unwrap()
            .input(InputId::From)
            .unwrap()
        {
            Expr::Ref { target, .. } => *target,
            _ => panic!(),
        };
        assert_eq!(from_target(&p), p.key);
        h.apply(&Command::SetPickSource { call: pick, target: p.kit }, None).unwrap();
        assert_eq!(from_target(h.current()), p.kit);
        assert!(h.undo());
        assert_eq!(from_target(h.current()), p.key);
    }

    #[test]
    fn entries() {
        let p = Project::startup();
        let b = p.binding(p.tracks[0]).unwrap();
        let mut arr = None;
        fn find(e: &Expr, out: &mut Option<(Id<SourceNode>, Id<Entry>)>) {
            match e {
                Expr::Source { id, source: Source::Arrangement(a) } => *out = Some((*id, a.entries[0].id)),
                Expr::Call { inputs, .. } => inputs.iter().for_each(|(_, x)| find(x, out)),
                _ => {}
            }
        }
        find(&b.expr, &mut arr);
        let (aid, eid) = arr.unwrap();
        let t = |n| Time::from_integer(n);
        let p2 = apply(&p, &Command::AddEntry { arrangement: aid, start: t(4), length: t(4) }).unwrap();
        let p3 = apply(&p2, &Command::MoveEntry { entry: eid, start: t(8) }).unwrap();
        let p4 = apply(&p3, &Command::SetEntryLength { entry: eid, length: t(2) }).unwrap();
        assert!(apply(&p4, &Command::SetEntryLength { entry: eid, length: t(0) }).is_err());
        let p5 = apply(&p4, &Command::DeleteEntry { entry: eid }).unwrap();
        let _ = p5;
        assert!(crate::check(&Arc::new(p4)).diagnostics().is_empty());
    }

    #[test]
    fn ids_stay_unique() {
        let mut p = Project::startup();
        let k = tiles_of(&p);
        for i in 0..5 {
            p = apply(&p, &Command::SplitTile { tile: k[i % 4].id, parts: 3 }).unwrap();
        }
        let mut ids = std::collections::HashSet::new();
        fn collect(t: &Tile, ids: &mut std::collections::HashSet<u64>) {
            assert!(ids.insert(t.id.raw()), "doppelte ID");
            if let TileKind::Seq(k) | TileKind::Alt(k) | TileKind::Stack(k) = &t.kind {
                k.iter().for_each(|c| collect(c, ids));
            }
        }
        tiles_of(&p).iter().for_each(|t| collect(t, &mut ids));
    }
}
