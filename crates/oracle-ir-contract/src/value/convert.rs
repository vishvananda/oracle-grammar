use super::{Value, encode::Encoder};
use serde::{Serialize, de::DeserializeOwned};
use std::fmt;

#[derive(Debug)]
pub struct Error(String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Error {}
impl serde::de::Error for Error {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}
impl serde::ser::Error for Error {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

/// Project a typed node into the in-memory semantic representation.
pub fn to_value<T: Serialize>(value: T) -> Result<Value, Error> {
    value.serialize(Encoder)
}

/// Read a typed node directly from its in-memory semantic representation.
pub fn from_value<T: DeserializeOwned>(value: impl AsRef<Value>) -> Result<T, Error> {
    T::deserialize(value.as_ref())
}

/// Macro dispatch for already lowered operands.
#[doc(hidden)]
pub struct Operand<'a, T: ?Sized>(pub &'a T);

#[doc(hidden)]
pub trait LowerOperand {
    fn lower(self) -> Value;
}

impl<T: ?Sized + Serialize> LowerOperand for &Operand<'_, T> {
    fn lower(self) -> Value {
        to_value(self.0).expect("semantic operand serializes")
    }
}

impl LowerOperand for &&Operand<'_, Value> {
    fn lower(self) -> Value {
        self.0.clone()
    }
}

impl LowerOperand for &&Operand<'_, &Value> {
    fn lower(self) -> Value {
        (*self.0).clone()
    }
}

impl LowerOperand for &&Operand<'_, Vec<Value>> {
    fn lower(self) -> Value {
        Value::Array(self.0.clone())
    }
}
