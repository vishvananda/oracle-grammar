use super::Value;
use serde::{Serialize, Serializer};
use std::fmt;

/// The numeric kinds used in the wire schema and semantic templates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number(Repr);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Repr {
    Negative(i64),
    Unsigned(u64),
    Float(f64),
}

impl Number {
    pub fn from_f64(value: f64) -> Option<Self> {
        value.is_finite().then_some(Self(Repr::Float(value)))
    }
    pub fn as_i64(&self) -> Option<i64> {
        match self.0 {
            Repr::Negative(value) => Some(value),
            Repr::Unsigned(value) => i64::try_from(value).ok(),
            Repr::Float(_) => None,
        }
    }
    pub fn as_u64(&self) -> Option<u64> {
        match self.0 {
            Repr::Unsigned(value) => Some(value),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        Some(match self.0 {
            Repr::Negative(value) => value as f64,
            Repr::Unsigned(value) => value as f64,
            Repr::Float(value) => value,
        })
    }
    pub fn is_f64(&self) -> bool {
        matches!(self.0, Repr::Float(_))
    }
}

impl Eq for Number {}

impl std::hash::Hash for Number {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(&self.0).hash(state);
        match self.0 {
            Repr::Negative(value) => value.hash(state),
            Repr::Unsigned(value) => value.hash(state),
            Repr::Float(value) => {
                let bits = if value == 0.0 { 0 } else { value.to_bits() };
                bits.hash(state);
            }
        }
    }
}

impl std::str::FromStr for Number {
    type Err = std::num::ParseIntError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.starts_with('-') {
            value.parse::<i64>().map(Self::from)
        } else {
            value.parse::<u64>().map(Self::from)
        }
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Repr::Negative(value) => value.fmt(f),
            Repr::Unsigned(value) => value.fmt(f),
            Repr::Float(value) => write!(f, "{value:?}"),
        }
    }
}

impl Serialize for Number {
    fn serialize<S: Serializer>(&self, output: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Repr::Negative(value) => output.serialize_i64(value),
            Repr::Unsigned(value) => output.serialize_u64(value),
            Repr::Float(value) => output.serialize_f64(value),
        }
    }
}

macro_rules! integers {
    ($repr:ident, $wide:ty; $($narrow:ty),+) => {$(
        impl From<$narrow> for Number {
            fn from(value: $narrow) -> Self {
                let value = value as $wide;
                if let Ok(unsigned) = u64::try_from(value as i128) {
                    Self(Repr::Unsigned(unsigned))
                } else {
                    Self(Repr::$repr(value))
                }
            }
        }
        impl From<$narrow> for Value {
            fn from(value: $narrow) -> Self { Self::Number(value.into()) }
        }
        impl PartialEq<Value> for $narrow {
            fn eq(&self, value: &Value) -> bool { value == self }
        }
        impl PartialEq<$narrow> for Value {
            fn eq(&self, value: &$narrow) -> bool {
                self.as_number().is_some_and(|number| *number == Number::from(*value))
            }
        }
    )+}
}

integers!(Negative, i64; i8, i16, i32, i64, isize);
integers!(Unsigned, u64; u8, u16, u32, u64, usize);
