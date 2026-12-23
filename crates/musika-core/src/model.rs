//! Ausdrucksbaum und Projekt. Verweise sind IDs; Namen sind Beschriftung (Regel 8).
use crate::builtins::{BuiltinField, BuiltinId, BuiltinParam};
use crate::id::Id;
use crate::time::Time;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Eingeschriebene Einheit einer Zahl. Gespeichert wird, was geschrieben wurde.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit {
    None,
    Percent,
    Ms,
    S,
    Hz,
    KHz,
    Ht,
    Okt,
    Cent,
    Db,
}

impl Unit {
    pub fn label(self) -> &'static str {
        match self {
            Unit::None => "",
            Unit::Percent => "%",
            Unit::Ms => "ms",
            Unit::S => "s",
            Unit::Hz => "Hz",
            Unit::KHz => "kHz",
            Unit::Ht => "ht",
            Unit::Okt => "oct",
            Unit::Cent => "cent",
            Unit::Db => "dB",
        }
    }
    pub fn from_label(s: &str) -> Option<Unit> {
        Some(match s {
            "%" => Unit::Percent,
            "ms" => Unit::Ms,
            "s" => Unit::S,
            "Hz" => Unit::Hz,
            "kHz" => Unit::KHz,
            "ht" => Unit::Ht,
            "oct" => Unit::Okt,
            "cent" => Unit::Cent,
            "dB" => Unit::Db,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Lit {
    Int(i64),
    /// Zahl mit (möglicherweise leerer) Einheit.
    Num(f64, Unit),
    /// Musikzeit in Takten, exakt (`1 T`, `3/16 T`).
    Takt(Time),
    /// Notenname mit Oktave als Halbtöne über `c0` (`a4` = 57).
    Note(i32),
    /// Stufe mit Vorzeichen im Muster (`3#`, `7b`): ganze Zahl und Versatz in Halbtönen
    Signed(i64, i64),
    Bool(bool),
    Text(String),
}

/// Schlüssel eines Feldes: eingebaut oder in der Feldtabelle des Projekts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FieldKey {
    Builtin(BuiltinField),
    User(Id<Field>),
}

/// Eintrag der Feldtabelle: Name ist Beschriftung, die ID zählt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub id: Id<Field>,
    pub name: String,
}

/// Schlüssel eines Arguments, immer aufgelöst. Haupt- und Zweiteingang sind nur Schreibweise.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ParamKey {
    Builtin(BuiltinParam),
    /// Parameter einer eigenen Funktion (Lambda).
    User(Id<Local>),
    /// Benanntes Feld bei `mit`, `ändern`, `am_ende`, ...
    Field(FieldKey),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arg {
    pub key: ParamKey,
    pub value: Arc<Node>,
}

/// Parameter einer Lambda oder lokal Benanntes. Die ID ist die des Lokalen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Param {
    pub id: Id<Local>,
    pub name: String,
    pub default: Option<Arc<Node>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Let {
    pub id: Id<Local>,
    pub name: String,
    pub value: Arc<Node>,
}

/// Marke für `Id<Local>`.
#[derive(Clone, Copy, Debug)]
pub struct Local;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListItem {
    /// Benanntes Element (`s1: strophe`): Feld, über das `ablauf.s1` erreichbar ist.
    pub label: Option<FieldKey>,
    pub value: Arc<Node>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Expr {
    Lit(Lit),
    /// Kurzschreibweise für Muster; Blätter sind Ausdrücke.
    Pattern(Tiles),
    List(Vec<ListItem>),
    Bundle(Vec<(FieldKey, Arc<Node>)>),
    /// Verweis auf eine Definition (als Wert, nicht aufgerufen).
    Def(Id<Def>),
    /// Eingebaute Funktion als Wert.
    Builtin(BuiltinId),
    /// Parameter oder lokale Definition.
    Local(Id<Local>),
    Call {
        func: Arc<Node>,
        args: Vec<Arg>,
    },
    Lambda {
        params: Vec<Param>,
        body: Arc<Node>,
    },
    Block {
        lets: Vec<Let>,
        result: Arc<Node>,
    },
    Field {
        of: Arc<Node>,
        field: FieldKey,
    },
    /// Feld des laufenden Ereignisses (nur in Ausdrücken über Ereignisse).
    EventField(FieldKey),
    /// Bloßer Feldname als Argument (`binden(feld: bindung)`, `nur(akkorde)`).
    FieldName(FieldKey),
    /// Stelle, die nicht gelesen werden konnte. Der Rest des Projekts bleibt benutzbar.
    Invalid(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: Id<Node>,
    pub expr: Expr,
}

/// Kurzschreibweise für Muster (`sprache.md` Abschnitt 5). Zahlen in Gewichten und Faktoren sind
/// feste Zahlen, nur die Blätter sind Ausdrücke.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Tiles<L = Arc<Node>> {
    // Pause; `true`, wenn sie als `-` geschrieben wurde (der Drucker behält das Zeichen)
    Rest(bool),
    Atom(L),
    /// Folge mit Gewichten (`@n`), teilt sich einen Durchlauf.
    Seq(Vec<Step<L>>),
    /// `a, b`: gleichzeitig.
    Stack(Vec<Tiles<L>>),
    /// `< >`: ein Element je Durchlauf.
    Alt(Vec<Tiles<L>>),
    Fast(Box<Tiles<L>>, Time),
    Slow(Box<Tiles<L>>, Time),
    /// `x(k,n)`
    Euclid {
        tile: Box<Tiles<L>>,
        k: i64,
        n: i64,
    },
    /// `x?` oder `x?p`: fällt mit Wahrscheinlichkeit `p` aus.
    Maybe(Box<Tiles<L>>, Time),
    /// `a | b | c`: jeder Teil ein Takt.
    Bars(Vec<Tiles<L>>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step<L = Arc<Node>> {
    pub weight: Time,
    pub tile: Tiles<L>,
}

impl<L> Tiles<L> {
    /// Ersetzt die Blätter, Fehler brechen ab.
    pub fn try_map<M, E>(self, f: &mut impl FnMut(L) -> Result<M, E>) -> Result<Tiles<M>, E> {
        fn boxed<L, M, E>(b: Tiles<L>, f: &mut impl FnMut(L) -> Result<M, E>) -> Result<Box<Tiles<M>>, E> {
            Ok(Box::new(b.try_map(f)?))
        }
        fn all<L, M, E>(v: Vec<Tiles<L>>, f: &mut impl FnMut(L) -> Result<M, E>) -> Result<Vec<Tiles<M>>, E> {
            v.into_iter().map(|t| t.try_map(f)).collect()
        }
        Ok(match self {
            Tiles::Rest(d) => Tiles::Rest(d),
            Tiles::Atom(l) => Tiles::Atom(f(l)?),
            Tiles::Seq(steps) => Tiles::Seq(
                steps
                    .into_iter()
                    .map(|s| Ok(Step { weight: s.weight, tile: s.tile.try_map(f)? }))
                    .collect::<Result<_, E>>()?,
            ),
            Tiles::Stack(v) => Tiles::Stack(all(v, f)?),
            Tiles::Alt(v) => Tiles::Alt(all(v, f)?),
            Tiles::Fast(t, n) => Tiles::Fast(boxed(*t, f)?, n),
            Tiles::Slow(t, n) => Tiles::Slow(boxed(*t, f)?, n),
            Tiles::Euclid { tile, k, n } => Tiles::Euclid { tile: boxed(*tile, f)?, k, n },
            Tiles::Maybe(t, p) => Tiles::Maybe(boxed(*t, f)?, p),
            Tiles::Bars(v) => Tiles::Bars(all(v, f)?),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Def {
    pub id: Id<Def>,
    /// Beschriftung. Doppelte Namen sind erlaubt.
    pub name: String,
    pub body: Arc<Node>,
    /// Zum Ausgang geschaltet (Werkbank "zum Ausgang").
    pub to_output: bool,
    /// Aus der Bibliothek (`standard.mus`); gleichnamige eigene Definitionen haben Vorrang.
    pub library: bool,
}

impl Def {
    /// Definition ohne Namen im Text (`_1`, `_2`, ...): eine Zeile, die nur aus einem Ausdruck besteht.
    pub fn is_unnamed(&self) -> bool {
        is_unnamed(&self.name)
    }
}

/// Ist `name` einer der Namen, die der Leser Definitionen ohne Namen gibt (`_` und Ziffern)?
pub fn is_unnamed(name: &str) -> bool {
    name.strip_prefix('_').is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub defs: Vec<Arc<Def>>,
    pub fields: Vec<Field>,
    pub next_id: u64,
    pub tempo: Option<Id<Def>>,
    pub output: Option<Id<Def>>,
}

impl Default for Project {
    fn default() -> Self {
        Project { defs: vec![], fields: vec![], next_id: 1, tempo: None, output: None }
    }
}

impl Project {
    pub fn fresh<T>(&mut self) -> Id<T> {
        let n = self.next_id;
        self.next_id += 1;
        Id::new(n)
    }

    pub fn def(&self, id: Id<Def>) -> Option<&Arc<Def>> {
        self.defs.iter().find(|d| d.id == id)
    }

    pub fn field(&self, id: Id<Field>) -> Option<&Field> {
        self.fields.iter().find(|f| f.id == id)
    }

    pub fn field_by_name(&self, name: &str) -> Option<Id<Field>> {
        self.fields.iter().find(|f| f.name == name).map(|f| f.id)
    }

    /// Feld mit diesem Namen, wird bei Bedarf angelegt.
    pub fn field_named(&mut self, name: &str) -> FieldKey {
        if let Some(b) = crate::builtins::BuiltinField::from_label(name) {
            return FieldKey::Builtin(b);
        }
        if let Some(id) = self.field_by_name(name) {
            return FieldKey::User(id);
        }
        let id = self.fresh::<Field>();
        self.fields.push(Field { id, name: name.to_string() });
        FieldKey::User(id)
    }

    pub fn defs_named(&self, name: &str) -> Vec<Id<Def>> {
        self.defs.iter().filter(|d| d.name == name).map(|d| d.id).collect()
    }
}

impl Project {
    /// Sucht einen Knoten in allen Definitionen.
    pub fn find_node(&self, id: Id<Node>) -> Option<Arc<Node>> {
        fn walk(n: &Arc<Node>, id: Id<Node>) -> Option<Arc<Node>> {
            if n.id == id {
                return Some(n.clone());
            }
            match &n.expr {
                Expr::List(items) => items.iter().find_map(|i| walk(&i.value, id)),
                Expr::Bundle(fs) => fs.iter().find_map(|(_, v)| walk(v, id)),
                Expr::Call { func, args } => walk(func, id).or_else(|| args.iter().find_map(|a| walk(&a.value, id))),
                Expr::Lambda { params, body } => {
                    params.iter().find_map(|p| p.default.as_ref().and_then(|d| walk(d, id))).or_else(|| walk(body, id))
                }
                Expr::Block { lets, result } => {
                    lets.iter().find_map(|l| walk(&l.value, id)).or_else(|| walk(result, id))
                }
                Expr::Field { of, .. } => walk(of, id),
                Expr::Pattern(t) => walk_tiles(t, id),
                _ => None,
            }
        }
        fn walk_tiles(t: &Tiles, id: Id<Node>) -> Option<Arc<Node>> {
            match t {
                Tiles::Atom(n) => walk(n, id),
                Tiles::Seq(s) => s.iter().find_map(|s| walk_tiles(&s.tile, id)),
                Tiles::Stack(v) | Tiles::Alt(v) | Tiles::Bars(v) => v.iter().find_map(|t| walk_tiles(t, id)),
                Tiles::Fast(t, _) | Tiles::Slow(t, _) | Tiles::Maybe(t, _) => walk_tiles(t, id),
                Tiles::Euclid { tile, .. } => walk_tiles(tile, id),
                Tiles::Rest(_) => None,
            }
        }
        self.defs.iter().find_map(|d| walk(&d.body, id))
    }

    /// Definition, die den Knoten enthält.
    pub fn def_of_node(&self, id: Id<Node>) -> Option<&Arc<Def>> {
        self.defs.iter().find(|d| {
            let mut one = Project::default();
            one.defs.push((*d).clone());
            one.find_node(id).is_some()
        })
    }
}

impl<L> Tiles<L> {
    /// Alle Blätter in Lesereihenfolge.
    pub fn leaves(&self) -> Vec<&L> {
        fn go<'a, L>(t: &'a Tiles<L>, out: &mut Vec<&'a L>) {
            match t {
                Tiles::Atom(n) => out.push(n),
                Tiles::Seq(s) => s.iter().for_each(|s| go(&s.tile, out)),
                Tiles::Stack(v) | Tiles::Alt(v) | Tiles::Bars(v) => v.iter().for_each(|t| go(t, out)),
                Tiles::Fast(t, _) | Tiles::Slow(t, _) | Tiles::Maybe(t, _) => go(t, out),
                Tiles::Euclid { tile, .. } => go(tile, out),
                Tiles::Rest(_) => {}
            }
        }
        let mut out = vec![];
        go(self, &mut out);
        out
    }
}

impl Node {
    /// Direkte Teilausdrücke.
    pub fn children(&self) -> Vec<&Node> {
        match &self.expr {
            Expr::Pattern(t) => t.leaves().into_iter().map(|n| n.as_ref()).collect(),
            Expr::List(v) => v.iter().map(|i| i.value.as_ref()).collect(),
            Expr::Bundle(v) => v.iter().map(|(_, n)| n.as_ref()).collect(),
            Expr::Call { func, args } => {
                std::iter::once(func.as_ref()).chain(args.iter().map(|a| a.value.as_ref())).collect()
            }
            Expr::Lambda { params, body } => {
                params.iter().filter_map(|p| p.default.as_deref()).chain(std::iter::once(body.as_ref())).collect()
            }
            Expr::Block { lets, result } => {
                lets.iter().map(|l| l.value.as_ref()).chain(std::iter::once(result.as_ref())).collect()
            }
            Expr::Field { of, .. } => vec![of.as_ref()],
            _ => vec![],
        }
    }

    /// Alle Definitionen, auf die dieser Ausdruck (auch tief darin) verweist.
    pub fn def_refs(&self, out: &mut Vec<Id<Def>>) {
        if let Expr::Def(id) = &self.expr {
            if !out.contains(id) {
                out.push(*id);
            }
        }
        for c in self.children() {
            c.def_refs(out);
        }
    }
}
