use num_rational::Ratio;
use serde::{Deserialize, Serialize};

/// Musikzeit in Takten, exakt. Nie Gleitkomma für Musikzeit.
pub type Time = Ratio<i64>;

/// Halboffenes Zeitintervall `[start, end)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub start: Time,
    pub end: Time,
}

impl Span {
    pub fn new(start: Time, end: Time) -> Self {
        Span { start, end }
    }
    pub fn len(&self) -> Time {
        self.end - self.start
    }
    pub fn is_empty(&self) -> bool {
        self.end <= self.start
    }
    /// Beginn liegt im Intervall.
    pub fn contains(&self, t: Time) -> bool {
        self.start <= t && t < self.end
    }
}

pub fn t(n: i64, d: i64) -> Time {
    Ratio::new(n, d)
}
