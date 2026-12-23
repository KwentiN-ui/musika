//! Rechnen mit Werten: Dimensionen, Listen, Vergleiche. Form (Signal, Ereignisse) regelt der Aufrufer.
use crate::audio::{Au, AuV};
use crate::value::{ListV, Value};
use musika_core::{BuiltinId, Dim};
use num_rational::Ratio;
use std::rc::Rc;

pub type R<T = Value> = Result<T, String>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

pub fn op_of(b: BuiltinId) -> Option<Op> {
    Some(match b {
        BuiltinId::Add => Op::Add,
        BuiltinId::Sub => Op::Sub,
        BuiltinId::Mul => Op::Mul,
        BuiltinId::Div => Op::Div,
        BuiltinId::Eq => Op::Eq,
        BuiltinId::Ne => Op::Ne,
        BuiltinId::Lt => Op::Lt,
        BuiltinId::Gt => Op::Gt,
        BuiltinId::Le => Op::Le,
        BuiltinId::Ge => Op::Ge,
        _ => return None,
    })
}

fn num_dim(v: &Value) -> Option<(f64, Dim)> {
    match v {
        Value::Int(i) => Some((*i as f64, Dim::NONE)),
        Value::Num(x, d) => Some((*x, *d)),
        _ => None,
    }
}

/// number without unit, ganzzahlig wenn möglich.
pub fn plain(x: f64) -> Value {
    Value::Num(x, Dim::NONE)
}

pub fn arith(op: Op, a: &Value, b: &Value) -> R {
    // Listen: Zeit außen, Liste innen; elementweise
    match (a, b) {
        (Value::List(l), Value::List(m)) => {
            let n = l.items.len().max(m.items.len()) as i64;
            let mut out = vec![];
            for i in 1..=n {
                out.push(arith(op, &l.get(i).ok_or("empty list")?, &m.get(i).ok_or("empty list")?)?);
            }
            return Ok(Value::List(Rc::new(ListV { items: out, step_semitones: l.step_semitones })));
        }
        (Value::List(l), y) => {
            let items: R<Vec<Value>> = l.items.iter().map(|x| arith(op, x, y)).collect();
            return Ok(Value::List(Rc::new(ListV { items: items?, step_semitones: l.step_semitones })));
        }
        (x, Value::List(m)) => {
            let items: R<Vec<Value>> = m.items.iter().map(|y| arith(op, x, y)).collect();
            return Ok(Value::List(Rc::new(ListV { items: items?, step_semitones: None })));
        }
        _ => {}
    }
    use Op::*;
    match (a, b) {
        (Value::Bool(x), Value::Bool(y)) => match op {
            Eq => Ok(Value::Bool(x == y)),
            Ne => Ok(Value::Bool(x != y)),
            _ => Err("Truth values cannot be used in arithmetic".into()),
        },
        (Value::Text(x), Value::Text(y)) => match op {
            Eq => Ok(Value::Bool(x == y)),
            Ne => Ok(Value::Bool(x != y)),
            _ => Err("Texts cannot be used in arithmetic".into()),
        },
        (Value::Takt(x), Value::Takt(y)) => Ok(match op {
            Add => Value::Takt(x + y),
            Sub => Value::Takt(x - y),
            Div => plain(x.to_f64() / y.to_f64()),
            Eq => Value::Bool(x == y),
            Ne => Value::Bool(x != y),
            Lt => Value::Bool(x < y),
            Gt => Value::Bool(x > y),
            Le => Value::Bool(x <= y),
            Ge => Value::Bool(x >= y),
            Mul => return Err("Musical time times musical time is not defined".into()),
        }),
        (Value::Takt(x), y) if num_dim(y).is_some_and(|(_, d)| d == Dim::NONE) && matches!(op, Mul | Div) => {
            let k = to_ratio(num_dim(y).unwrap().0);
            Ok(Value::Takt(if op == Mul { x * k } else { x / k }))
        }
        (x, Value::Takt(y)) if num_dim(x).is_some_and(|(_, d)| d == Dim::NONE) && op == Mul => {
            Ok(Value::Takt(y * to_ratio(num_dim(x).unwrap().0)))
        }
        _ => {
            let ((x, dx), (y, dy)) = (
                num_dim(a).ok_or_else(|| format!("{} cannot be used in arithmetic", a.kind()))?,
                num_dim(b).ok_or_else(|| format!("{} cannot be used in arithmetic", b.kind()))?,
            );
            let both_int = matches!((a, b), (Value::Int(_), Value::Int(_)));
            match op {
                Eq | Ne | Lt | Gt | Le | Ge => {
                    if dx != dy {
                        return Err(format!("Comparison of {} and {}", dx.name(), dy.name()));
                    }
                    Ok(Value::Bool(match op {
                        Eq => x == y,
                        Ne => x != y,
                        Lt => x < y,
                        Gt => x > y,
                        Le => x <= y,
                        _ => x >= y,
                    }))
                }
                Add | Sub => {
                    let add = op == Add;
                    let d = Dim::add(dx, dy, add)
                        .ok_or_else(|| format!("{} and {} cannot be added", dx.name(), dy.name()))?;
                    let s = if add { 1.0 } else { -1.0 };
                    let v = match (dx, dy) {
                        (Dim::FREQ, Dim::Interval) => x * 2f64.powf(s * y / 12.0),
                        (Dim::Interval, Dim::FREQ) => y * 2f64.powf(x / 12.0),
                        _ => x + s * y,
                    };
                    if both_int {
                        Ok(Value::Int(v as i64))
                    } else {
                        Ok(Value::Num(v, d))
                    }
                }
                Mul => {
                    let d = Dim::times(dx, dy)
                        .ok_or_else(|| format!("{} times {} is not defined", dx.name(), dy.name()))?;
                    let v = match (dx, dy) {
                        (Dim::Level, Dim::NONE) => 10f64.powf(x / 20.0) * y,
                        (Dim::NONE, Dim::Level) => 10f64.powf(y / 20.0) * x,
                        _ => x * y,
                    };
                    if both_int {
                        Ok(Value::Int(v as i64))
                    } else {
                        Ok(Value::Num(v, d))
                    }
                }
                Div => {
                    let d =
                        Dim::over(dx, dy).ok_or_else(|| format!("{} over {} is not defined", dx.name(), dy.name()))?;
                    if y == 0.0 {
                        return Err("Teilung durch null".into());
                    }
                    let v = x / y;
                    if both_int && v.fract() == 0.0 {
                        Ok(Value::Int(v as i64))
                    } else {
                        Ok(Value::Num(v, d))
                    }
                }
            }
        }
    }
}

trait ToF {
    fn to_f64(&self) -> f64;
}
impl ToF for Ratio<i64> {
    fn to_f64(&self) -> f64 {
        *self.numer() as f64 / *self.denom() as f64
    }
}

pub fn to_ratio(x: f64) -> Ratio<i64> {
    if x.fract() == 0.0 {
        Ratio::from_integer(x as i64)
    } else {
        Ratio::approximate_float(x).unwrap_or_else(|| Ratio::from_integer(0))
    }
}

pub fn neg(a: &Value) -> R {
    match a {
        Value::Int(i) => Ok(Value::Int(-i)),
        Value::Num(x, d) => Ok(Value::Num(-x, *d)),
        Value::Takt(t) => Ok(Value::Takt(-t)),
        Value::List(l) => {
            let items: R<Vec<Value>> = l.items.iter().map(neg).collect();
            Ok(Value::list(items?))
        }
        Value::Audio(a) => Ok(Value::Audio(AuV { node: Rc::new(Au::Neg(a.node.clone())), dim: a.dim })),
        v => Err(format!("Sign on {} is not defined", v.kind())),
    }
}
