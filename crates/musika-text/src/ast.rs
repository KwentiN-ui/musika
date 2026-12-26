//! Oberflächenbaum: noch mit Namen. Die Auflösung macht daraus den Ausdrucksbaum mit IDs.
use musika_core::{Time, Unit};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
    pub len: usize,
}

#[derive(Clone, Debug)]
pub struct A {
    pub pos: Pos,
    /// Zeile und Spalte hinter dem letzten Zeichen des Ausdrucks
    pub end: (usize, usize),
    pub kind: AK,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}

#[derive(Clone, Debug)]
pub enum AK {
    Int(i64),
    Num(f64, Unit),
    Takt(Time),
    /// Notenwert und der Name, wie er geschrieben steht (ein eigener Name gleichen Wortlauts hat Vorrang).
    Note(i32, String),
    Bool(bool),
    Str(String),
    Name(String),
    List(Vec<(Option<(String, Pos)>, A)>),
    Bundle(Vec<(String, Pos, A)>),
    Call(Box<A>, Vec<AArg>),
    /// `lhs | rhs`, rhs ist ein Name oder ein Aufruf
    Chain(Box<A>, Box<A>),
    Binary(Op, Box<A>, Box<A>),
    Neg(Box<A>),
    Field(Box<A>, String, Pos),
    Lambda(Vec<AParam>, Box<A>),
    Block(Vec<ALet>, Box<A>),
}

#[derive(Clone, Debug)]
pub struct AArg {
    pub name: Option<(String, Pos)>,
    pub value: A,
}

#[derive(Clone, Debug)]
pub struct AParam {
    pub name: String,
    pub pos: Pos,
    pub default: Option<A>,
}

#[derive(Clone, Debug)]
pub struct ALet {
    pub name: String,
    pub pos: Pos,
    pub params: Option<Vec<AParam>>,
    pub value: A,
}

#[derive(Clone, Debug)]
pub struct ADef {
    pub file: u8,
    pub name: String,
    pub pos: Pos,
    pub params: Option<Vec<AParam>>,
    pub body: Result<A, crate::error::ParseError>,
}
