use crate::model::*;
use serde::{Deserialize, Serialize};
use std::marker::PhantomData;

/// Stabile ID, die die *Art* ihres Ziels im Typ trägt.
pub struct Id<T>(pub u64, PhantomData<fn() -> T>);

impl<T> Id<T> {
    pub const fn new(n: u64) -> Self {
        Id(n, PhantomData)
    }
    pub fn raw(self) -> u64 {
        self.0
    }
}
impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Id<T> {}
impl<T> PartialEq for Id<T> {
    fn eq(&self, o: &Self) -> bool {
        self.0 == o.0
    }
}
impl<T> Eq for Id<T> {}
impl<T> std::hash::Hash for Id<T> {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.0.hash(h)
    }
}
impl<T> PartialOrd for Id<T> {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl<T> Ord for Id<T> {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.0.cmp(&o.0)
    }
}
impl<T> std::fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{}", self.0)
    }
}
impl<T> Serialize for Id<T> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}
impl<'de, T> Deserialize<'de> for Id<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Id::new(u64::deserialize(d)?))
    }
}

/// Nur dort, wo Verschiedenartiges gemeint ist: Auswahl, Diagnosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnyId {
    Binding(Id<Binding>),
    Source(Id<SourceNode>),
    Call(Id<CallNode>),
    Ref(Id<RefNode>),
    Tile(Id<Tile>),
    Entry(Id<Entry>),
}
