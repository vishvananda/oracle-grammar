//! Data types shared by schema inspection and frozen snapshot generation.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ty {
    Named(String),
    Vec(Box<Ty>),
    Option(Box<Ty>),
    Tuple(Vec<Ty>),
    /// A type the table does not hold, such as a source enum. Only its serialized
    /// form is checked, by the final deserialization into the real IR type.
    Opaque,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Fields {
    Unit,
    Tuple(Vec<Ty>),
    Named(Vec<(String, Ty)>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TypeDef {
    Struct(Fields),
    Enum {
        /// `#[serde(tag = "kind", content = "args")]`
        adjacent: bool,
        variants: Vec<(String, Fields)>,
    },
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schema {
    pub types: HashMap<String, TypeDef>,
}
