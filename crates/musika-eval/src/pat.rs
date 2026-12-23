//! Muster: träge abfragbare Ereignisse. `query` liefert alle Ereignisse, deren Beginn in der
//! Zeitspanne liegt, geordnet nach Beginn.
use crate::value::{Event, Value};
use musika_core::{Span, Tiles, Time};
use num_rational::Ratio;
use std::cell::RefCell;
use std::rc::Rc;

pub type Query = dyn Fn(Span, &mut Vec<Event>);

#[derive(Clone)]
/// Dritter Teil: Zahl der Schritte der obersten Ebene eines Musterliterals (für `step`), wenn bekannt.
pub struct Pat(pub Rc<Query>, Rc<RefCell<HeldCache>>, pub Option<i64>);

/// Zuletzt abgefragtes Fenster `[von, bis)` samt Ereignissen; `held_at` liest daraus, solange es passt
/// (aufeinanderfolgende Abtastwerte fragen sonst Tausende Male dasselbe Muster ab).
#[derive(Default)]
struct HeldCache {
    from: Time,
    to: Time,
    /// Ereignis, das bei `from` galt
    base: Option<Event>,
    /// Ereignisse mit Beginn in `[from, to)`
    events: Vec<Event>,
}

pub fn floor_t(t: Time) -> i64 {
    t.floor().to_integer()
}

pub fn ceil_t(t: Time) -> i64 {
    t.ceil().to_integer()
}

pub fn one() -> Time {
    Ratio::from_integer(1)
}

/// Zufallswert in [0, 1) aus Saat, Zeit und Salz (reine Funktion).
pub fn hash01(seed: u64, t: Time, salt: u64) -> f64 {
    let mut x = seed
        ^ (*t.numer() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (*t.denom() as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ salt.wrapping_mul(0x1656_67B1_9E37_79F9);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x >> 11) as f64 / (1u64 << 53) as f64
}

impl Pat {
    pub fn new(f: impl Fn(Span, &mut Vec<Event>) + 'static) -> Pat {
        Pat(Rc::new(f), Rc::default(), None)
    }

    pub fn empty() -> Pat {
        Pat::new(|_, _| {})
    }

    pub fn query(&self, span: Span) -> Vec<Event> {
        let mut out = vec![];
        if !span.is_empty() {
            (self.0)(span, &mut out);
        }
        out.sort_by_key(|e| e.start);
        out
    }

    /// Wert des letzten Ereignisses, das bis `t` begonnen hat (Halten, Regel 2).
    pub fn held_at(&self, t: Time) -> Option<Event> {
        let eps = Ratio::new(1, 1 << 20);
        {
            let c = self.1.borrow();
            if t >= c.from && t + eps <= c.to {
                return c.events.iter().rfind(|e| e.start <= t).or(c.base.as_ref()).cloned();
            }
        }
        let mut base = None;
        for back in [1i64, 4, 32] {
            let ev = self.query(Span::new(t - Ratio::from_integer(back), t + eps));
            if let Some(e) = ev.into_iter().rfind(|e| e.start <= t) {
                base = Some(e);
                break;
            }
        }
        let to = t + Ratio::from_integer(2);
        let events: Vec<Event> = self.query(Span::new(t, to)).into_iter().filter(|e| e.start > t).collect();
        *self.1.borrow_mut() = HeldCache { from: t, to, base: base.clone(), events };
        base
    }

    pub fn map_events(self, f: impl Fn(Event) -> Option<Event> + 'static) -> Pat {
        let steps = self.steps();
        Pat::new(move |span, out| {
            let mut tmp = vec![];
            (self.0)(span, &mut tmp);
            out.extend(tmp.into_iter().filter_map(&f));
        })
        .with_steps(steps)
    }

    /// Zahl der Schritte der obersten Ebene, wenn das Muster ein Literal ist (oder Ereignis für Ereignis daraus entsteht).
    pub fn steps(&self) -> Option<i64> {
        self.2
    }

    pub fn with_steps(mut self, steps: Option<i64>) -> Pat {
        self.2 = steps;
        self
    }

    /// Langsamer um den Faktor `f` (> 0).
    pub fn slow(self, f: Time) -> Pat {
        Pat::new(move |span, out| {
            let mut tmp = vec![];
            (self.0)(Span::new(span.start / f, span.end / f), &mut tmp);
            out.extend(tmp.into_iter().map(|e| Event { start: e.start * f, dur: e.dur * f, ..e }));
        })
    }

    /// Schneller um den Faktor `f` (> 0).
    pub fn fast(self, f: Time) -> Pat {
        if f == one() {
            return self;
        }
        Pat::new(move |span, out| {
            let mut tmp = vec![];
            (self.0)(Span::new(span.start * f, span.end * f), &mut tmp);
            out.extend(tmp.into_iter().map(|e| Event { start: e.start / f, dur: e.dur / f, ..e }));
        })
    }

    pub fn shift(self, by: Time) -> Pat {
        Pat::new(move |span, out| {
            let mut tmp = vec![];
            (self.0)(Span::new(span.start - by, span.end - by), &mut tmp);
            out.extend(tmp.into_iter().map(|e| Event { start: e.start + by, ..e }));
        })
    }

    pub fn stack(parts: Vec<Pat>) -> Pat {
        Pat::new(move |span, out| {
            for p in &parts {
                (p.0)(span, out);
            }
        })
    }

    /// Jeder Durchlauf rückwärts.
    pub fn reverse(self) -> Pat {
        Pat::new(move |span, out| {
            for c in floor_t(span.start)..ceil_t(span.end) {
                let (a, b) = (Ratio::from_integer(c), Ratio::from_integer(c + 1));
                let mut tmp = vec![];
                (self.0)(Span::new(a, b), &mut tmp);
                for e in tmp {
                    // Der Beginn spiegelt sich an der Mitte des Durchlaufs; die Dauer bleibt.
                    let end = e.start + e.dur;
                    let start = a + (b - end);
                    if span.contains(start) {
                        out.push(Event { start, ..e });
                    }
                }
            }
        })
    }

    /// Ein Wert je Durchlauf als ganzer Durchlauf (Blatt der Kurzschreibweise).
    pub fn atom(v: Value) -> Pat {
        // Stufe mit Vorzeichen (`3#`): Wert und Feld `offset`
        let (v, fields) = match &v {
            Value::Bundle(b)
                if b.len() == 2
                    && b.iter()
                        .any(|(k, _)| *k == musika_core::FieldKey::Builtin(musika_core::BuiltinField::Versatz)) =>
            {
                (b[0].1.clone(), vec![b[1].clone()])
            }
            _ => (v, vec![]),
        };
        Pat::new(move |span, out| {
            for c in floor_t(span.start)..ceil_t(span.end) {
                let a = Ratio::from_integer(c);
                if span.contains(a) {
                    out.push(Event { start: a, dur: one(), value: v.clone(), fields: fields.clone() });
                }
            }
        })
    }

    pub fn from_tiles(t: &Tiles<Value>) -> Pat {
        let mut salt = 0u64;
        let p = tiles(t, &mut salt);
        p.with_steps(match t {
            Tiles::Seq(steps) => {
                let total: Time = steps.iter().map(|s| s.weight).sum();
                (*total.denom() == 1).then(|| *total.numer())
            }
            Tiles::Rest(_) | Tiles::Atom(_) => Some(1),
            _ => None,
        })
    }
}

fn tiles(t: &Tiles<Value>, salt: &mut u64) -> Pat {
    match t {
        Tiles::Rest(_) => Pat::empty(),
        Tiles::Atom(v) => Pat::atom(v.clone()),
        Tiles::Seq(steps) => {
            let total: Time = steps.iter().map(|s| s.weight).sum();
            let mut off = Ratio::from_integer(0);
            let mut parts: Vec<(Time, Time, Pat)> = vec![];
            for s in steps {
                let w = s.weight / total;
                parts.push((off, w, tiles(&s.tile, salt)));
                off += w;
            }
            Pat::new(move |span, out| {
                for c in floor_t(span.start)..ceil_t(span.end) {
                    let cyc = Ratio::from_integer(c);
                    for (o, w, p) in &parts {
                        let (wa, wb) = (cyc + *o, cyc + *o + *w);
                        let lo = span.start.max(wa);
                        let hi = span.end.min(wb);
                        if hi <= lo {
                            continue;
                        }
                        // Der Durchlauf `c` des Kindes wird in das Fenster gestaucht.
                        let map_in = |t: Time| cyc + (t - wa) / *w;
                        let mut tmp = vec![];
                        (p.0)(Span::new(map_in(lo), map_in(hi)), &mut tmp);
                        for e in tmp {
                            out.push(Event { start: wa + (e.start - cyc) * *w, dur: e.dur * *w, ..e });
                        }
                    }
                }
            })
        }
        Tiles::Stack(v) => Pat::stack(v.iter().map(|t| tiles(t, salt)).collect()),
        Tiles::Alt(v) => {
            let items: Vec<Pat> = v.iter().map(|t| tiles(t, salt)).collect();
            Pat::new(move |span, out| {
                for c in floor_t(span.start)..ceil_t(span.end) {
                    let lo = span.start.max(Ratio::from_integer(c));
                    let hi = span.end.min(Ratio::from_integer(c + 1));
                    if hi > lo {
                        (items[c.rem_euclid(items.len() as i64) as usize].0)(Span::new(lo, hi), out);
                    }
                }
            })
        }
        Tiles::Fast(t, n) => tiles(t, salt).fast(*n),
        Tiles::Slow(t, n) => tiles(t, salt).fast(one() / *n),
        Tiles::Euclid { tile, k, n } => {
            let inner = tiles(tile, salt);
            let hits = euclid(*k as usize, *n as usize);
            // Eine Folge aus `n` gleichen Schritten, in der nur die Treffer das Element spielen.
            let parts: Vec<Pat> = hits.iter().map(|h| if *h { inner.clone() } else { Pat::empty() }).collect();
            let n = *n;
            Pat::new(move |span, out| {
                for c in floor_t(span.start)..ceil_t(span.end) {
                    let cyc = Ratio::from_integer(c);
                    for (i, p) in parts.iter().enumerate() {
                        let w = Ratio::new(1, n);
                        let (wa, wb) =
                            (cyc + w * Ratio::from_integer(i as i64), cyc + w * Ratio::from_integer(i as i64 + 1));
                        let lo = span.start.max(wa);
                        let hi = span.end.min(wb);
                        if hi <= lo {
                            continue;
                        }
                        let map_in = |t: Time| cyc + (t - wa) / w;
                        let mut tmp = vec![];
                        (p.0)(Span::new(map_in(lo), map_in(hi)), &mut tmp);
                        for e in tmp {
                            out.push(Event { start: wa + (e.start - cyc) * w, dur: e.dur * w, ..e });
                        }
                    }
                }
            })
        }
        Tiles::Maybe(t, p) => {
            let inner = tiles(t, salt);
            *salt += 1;
            let my = *salt;
            let p = *p.numer() as f64 / *p.denom() as f64;
            inner.map_events(move |e| (hash01(0, e.start, my) >= p).then_some(e))
        }
        Tiles::Bars(v) => {
            let n = v.len() as i64;
            let steps: Vec<musika_core::Step<Value>> =
                v.iter().map(|t| musika_core::Step { weight: one(), tile: t.clone() }).collect();
            tiles(&Tiles::Seq(steps), salt).fast(Ratio::new(1, n))
        }
    }
}

/// Euklidische Verteilung (Bjorklund): `k` Treffer auf `n` Schritte.
pub fn euclid(k: usize, n: usize) -> Vec<bool> {
    if k == 0 {
        return vec![false; n];
    }
    let mut a: Vec<Vec<bool>> = vec![vec![true]; k];
    let mut b: Vec<Vec<bool>> = vec![vec![false]; n - k];
    while b.len() > 1 {
        let m = a.len().min(b.len());
        let mut merged: Vec<Vec<bool>> = (0..m)
            .map(|i| {
                let mut x = a[i].clone();
                x.extend(&b[i]);
                x
            })
            .collect();
        let rest: Vec<Vec<bool>> = if a.len() > m { a[m..].to_vec() } else { b[m..].to_vec() };
        std::mem::swap(&mut a, &mut merged);
        b = rest;
    }
    a.into_iter().chain(b).flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(v: &[bool]) -> String {
        v.iter().map(|b| if *b { 'x' } else { '.' }).collect()
    }

    #[test]
    fn euclid_matches_the_classics() {
        assert_eq!(show(&euclid(3, 8)), "x..x..x.");
        assert_eq!(show(&euclid(5, 8)), "x.xx.xx.");
        assert_eq!(show(&euclid(2, 5)), "x.x..");
        assert_eq!(show(&euclid(4, 4)), "xxxx");
        assert_eq!(show(&euclid(0, 4)), "....");
    }
}
