use super::{Value, repeated};
use std::borrow::Cow;

/// What holes hold: values borrowed from the one being matched wherever that can be, so
/// that matching copies nothing. `'p` is the pattern's life, `'v` the values'.
#[derive(Debug, Clone, Default)]
pub struct Bindings<'p, 'v>(Vec<(&'p str, Bound<'v>)>);

/// A splice often represents an entire prefix or suffix. Most proposed
/// splits fail before all of their holes are visited. Keep those ranges
/// borrowed and only build an array if a consumer actually needs it.
#[derive(Debug, Clone)]
enum Bound<'v> {
    Value(Cow<'v, Value>),
    Slice(&'v [Value], std::sync::OnceLock<Value>),
}

impl Bound<'_> {
    fn value(&self) -> &Value {
        match self {
            Self::Value(value) => value.as_ref(),
            Self::Slice(items, held) => held.get_or_init(|| Value::Array(items.to_vec())),
        }
    }

    fn into_owned(self) -> Value {
        match self {
            Self::Value(value) => value.into_owned(),
            Self::Slice(items, held) => held
                .into_inner()
                .unwrap_or_else(|| Value::Array(items.to_vec())),
        }
    }
}

impl<'p, 'v> Bindings<'p, 'v> {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        let found = self.0.iter().find(|(hole, _)| *hole == name);
        found.map(|(_, value)| value.value())
    }

    pub(super) fn bind_slice(self, name: &'p str, items: &'v [Value]) -> Option<Self> {
        bind_part(name, Bound::Slice(items, std::sync::OnceLock::new()), self)
    }

    pub(crate) fn splice_len(&self, name: &str) -> usize {
        match self.0.iter().find(|(hole, _)| *hole == name) {
            Some((_, Bound::Slice(items, _))) => items.len(),
            Some((_, Bound::Value(value))) => value.as_array().map_or(0, Vec::len),
            None => 0,
        }
    }

    /// Set a hole, replacing what it held.
    pub fn insert(&mut self, name: &'p str, value: Cow<'v, Value>) {
        let value = Bound::Value(value);
        match self.0.iter_mut().find(|(hole, _)| *hole == name) {
            Some(held) => held.1 = value,
            None => self.0.push((name, value)),
        }
    }

    /// Borrow every bound value with a shorter lifetime, avoiding deep clones during
    /// temporary `unify_made` calls.
    pub(super) fn reborrow<'b>(&'b self) -> Bindings<'p, 'b> {
        Bindings(
            self.0
                .iter()
                .map(|(name, value)| (*name, Bound::Value(Cow::Borrowed(value.value()))))
                .collect(),
        )
    }

    /// The same bindings, holding their own values, for a match that outlives what it read.
    pub(super) fn owned<'o>(self) -> Bindings<'p, 'o> {
        let held = self.0.into_iter();
        Bindings(
            held.map(|(name, value)| (name, Bound::Value(Cow::Owned(value.into_owned()))))
                .collect(),
        )
    }
}

pub(crate) fn bind<'p, 'v>(
    name: &'p str,
    value: Cow<'v, Value>,
    bindings: Bindings<'p, 'v>,
) -> Option<Bindings<'p, 'v>> {
    bind_part(name, Bound::Value(value), bindings)
}

fn bind_part<'p, 'v>(
    name: &'p str,
    value: Bound<'v>,
    mut bindings: Bindings<'p, 'v>,
) -> Option<Bindings<'p, 'v>> {
    match bindings.get(name) {
        Some(previous) => {
            let value = value.value();
            (previous == value || repeated::same(previous, value)).then_some(bindings)
        }
        None => {
            bindings.0.push((name, value));
            Some(bindings)
        }
    }
}
