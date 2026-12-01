//! The IR's shape, read from its Rust source, for tools that walk serialized cards
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use syn::{Fields as SynFields, GenericArgument, Item, PathArguments, Type};

#[cfg(test)]
mod contract;

/// Descriptor for the legacy movement notation accepted by the grammar author.
pub fn frozen_authoring_json() -> &'static str {
    include_str!("../schema/185.json")
}

/// Descriptor for the current IR, independent of historical migration data.
pub fn frozen_current_json() -> &'static str {
    include_str!("../schema/232.json")
}

/// Immutable historical wire descriptors used by portable migration tooling.
/// Unknown epochs return `None`; callers must not substitute the current schema.
pub fn frozen_json(version: u32) -> Option<&'static str> {
    Some(match version {
        180 => include_str!("../schema/180.json"),
        181 => include_str!("../schema/181.json"),
        182 => include_str!("../schema/182.json"),
        183 => include_str!("../schema/183.json"),
        184 => include_str!("../schema/184.json"),
        185 => frozen_authoring_json(),
        186 => include_str!("../schema/186.json"),
        187 => include_str!("../schema/187.json"),
        188 => include_str!("../schema/188.json"),
        189 => include_str!("../schema/189.json"),
        190 => include_str!("../schema/190.json"),
        191 => include_str!("../schema/191.json"),
        192 => include_str!("../schema/192.json"),
        193 => include_str!("../schema/193.json"),
        194 => include_str!("../schema/194.json"),
        195 => include_str!("../schema/195.json"),
        196 => include_str!("../schema/196.json"),
        197 => include_str!("../schema/197.json"),
        198 => include_str!("../schema/198.json"),
        199 => include_str!("../schema/199.json"),
        200 => include_str!("../schema/200.json"),
        201 => include_str!("../schema/201.json"),
        202 => include_str!("../schema/202.json"),
        203 => include_str!("../schema/203.json"),
        204 => include_str!("../schema/204.json"),
        205 => include_str!("../schema/205.json"),
        206 => include_str!("../schema/206.json"),
        207 => include_str!("../schema/207.json"),
        208 => include_str!("../schema/208.json"),
        209 => include_str!("../schema/209.json"),
        210 => include_str!("../schema/210.json"),
        211 => include_str!("../schema/211.json"),
        212 => include_str!("../schema/212.json"),
        213 => include_str!("../schema/213.json"),
        214 => include_str!("../schema/214.json"),
        215 => include_str!("../schema/215.json"),
        216 => include_str!("../schema/216.json"),
        217 => include_str!("../schema/217.json"),
        218 => include_str!("../schema/218.json"),
        219 => include_str!("../schema/219.json"),
        220 => include_str!("../schema/220.json"),
        221 => include_str!("../schema/221.json"),
        222 => include_str!("../schema/222.json"),
        223 => include_str!("../schema/223.json"),
        224 => include_str!("../schema/224.json"),
        225 => include_str!("../schema/225.json"),
        226 => include_str!("../schema/226.json"),
        227 => include_str!("../schema/227.json"),
        228 => include_str!("../schema/228.json"),
        229 => include_str!("../schema/229.json"),
        230 => include_str!("../schema/230.json"),
        231 => include_str!("../schema/231.json"),
        232 => frozen_current_json(),
        _ => return None,
    })
}

/// Frozen signatures retained for contract verification.
pub fn frozen_signature(version: u32) -> Option<&'static str> {
    Some(match version {
        177 => include_str!("../schema/177.txt"),
        178 => include_str!("../schema/178.txt"),
        179 => include_str!("../schema/179.txt"),
        180 => include_str!("../schema/180.txt"),
        181 => include_str!("../schema/181.txt"),
        182 => include_str!("../schema/182.txt"),
        183 => include_str!("../schema/183.txt"),
        184 => include_str!("../schema/184.txt"),
        185 => include_str!("../schema/185.txt"),
        186 => include_str!("../schema/186.txt"),
        187 => include_str!("../schema/187.txt"),
        188 => include_str!("../schema/188.txt"),
        189 => include_str!("../schema/189.txt"),
        190 => include_str!("../schema/190.txt"),
        191 => include_str!("../schema/191.txt"),
        192 => include_str!("../schema/192.txt"),
        193 => include_str!("../schema/193.txt"),
        194 => include_str!("../schema/194.txt"),
        195 => include_str!("../schema/195.txt"),
        196 => include_str!("../schema/196.txt"),
        197 => include_str!("../schema/197.txt"),
        198 => include_str!("../schema/198.txt"),
        199 => include_str!("../schema/199.txt"),
        200 => include_str!("../schema/200.txt"),
        201 => include_str!("../schema/201.txt"),
        202 => include_str!("../schema/202.txt"),
        203 => include_str!("../schema/203.txt"),
        204 => include_str!("../schema/204.txt"),
        205 => include_str!("../schema/205.txt"),
        206 => include_str!("../schema/206.txt"),
        207 => include_str!("../schema/207.txt"),
        208 => include_str!("../schema/208.txt"),
        209 => include_str!("../schema/209.txt"),
        210 => include_str!("../schema/210.txt"),
        211 => include_str!("../schema/211.txt"),
        212 => include_str!("../schema/212.txt"),
        213 => include_str!("../schema/213.txt"),
        214 => include_str!("../schema/214.txt"),
        215 => include_str!("../schema/215.txt"),
        216 => include_str!("../schema/216.txt"),
        217 => include_str!("../schema/217.txt"),
        218 => include_str!("../schema/218.txt"),
        219 => include_str!("../schema/219.txt"),
        220 => include_str!("../schema/220.txt"),
        221 => include_str!("../schema/221.txt"),
        222 => include_str!("../schema/222.txt"),
        223 => include_str!("../schema/223.txt"),
        224 => include_str!("../schema/224.txt"),
        225 => include_str!("../schema/225.txt"),
        226 => include_str!("../schema/226.txt"),
        227 => include_str!("../schema/227.txt"),
        228 => include_str!("../schema/228.txt"),
        229 => include_str!("../schema/229.txt"),
        230 => include_str!("../schema/230.txt"),
        231 => include_str!("../schema/231.txt"),
        232 => include_str!("../schema/232.txt"),
        _ => return None,
    })
}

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

impl Schema {
    /// The table for this crate's own IR source.
    pub fn of_ir() -> Result<Self, String> {
        Self::from_sources(&crate::declarations::wire_texts())
    }

    pub fn from_sources(sources: &[&str]) -> Result<Self, String> {
        let mut schema = Self::default();
        for source in sources {
            let file = syn::parse_file(source).map_err(|e| e.to_string())?;
            for item in file.items {
                schema.add(&item);
            }
        }
        Ok(schema)
    }

    fn add(&mut self, item: &Item) {
        match item {
            Item::Struct(item) => {
                self.types.insert(
                    item.ident.to_string(),
                    TypeDef::Struct(fields(&item.fields)),
                );
            }
            Item::Enum(item) => {
                let adjacent = item
                    .attrs
                    .iter()
                    .any(|a| a.path().is_ident("serde") && attribute_has_tag(a));
                let variants = item
                    .variants
                    .iter()
                    .map(|v| (v.ident.to_string(), fields(&v.fields)))
                    .collect();
                self.types
                    .insert(item.ident.to_string(), TypeDef::Enum { adjacent, variants });
            }
            _ => {}
        }
    }

    pub fn variant(&self, ty: &str, name: &str) -> Option<(bool, &Fields)> {
        match self.types.get(ty)? {
            TypeDef::Enum { adjacent, variants } => variants
                .iter()
                .find(|(variant, _)| variant == name)
                .map(|(_, fields)| (*adjacent, fields)),
            TypeDef::Struct(_) => None,
        }
    }
}

fn attribute_has_tag(attribute: &syn::Attribute) -> bool {
    let mut found = false;
    let _ = attribute.parse_nested_meta(|meta| {
        found |= meta.path.is_ident("tag");
        if meta.input.peek(syn::Token![=]) {
            let value = meta.value()?;
            let _: syn::Lit = value.parse()?;
        }
        Ok(())
    });
    found
}

fn fields(fields: &SynFields) -> Fields {
    match fields {
        SynFields::Unit => Fields::Unit,
        SynFields::Unnamed(items) => {
            Fields::Tuple(items.unnamed.iter().map(|f| ty(&f.ty)).collect())
        }
        SynFields::Named(items) => Fields::Named(
            items
                .named
                .iter()
                .filter_map(|f| Some((f.ident.as_ref()?.to_string(), ty(&f.ty))))
                .collect(),
        ),
    }
}

fn generic(segment: &syn::PathSegment) -> Option<&Type> {
    let PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return None;
    };
    arguments.args.iter().find_map(|a| match a {
        GenericArgument::Type(ty) => Some(ty),
        _ => None,
    })
}

fn ty(value: &Type) -> Ty {
    match value {
        Type::Path(path) => {
            let Some(segment) = path.path.segments.last() else {
                return Ty::Opaque;
            };
            match (segment.ident.to_string().as_str(), generic(segment)) {
                ("Vec", Some(inner)) => Ty::Vec(Box::new(ty(inner))),
                ("Option", Some(inner)) => Ty::Option(Box::new(ty(inner))),
                ("Box", Some(inner)) => ty(inner),
                (name, None) => Ty::Named(name.to_string()),
                _ => Ty::Opaque,
            }
        }
        Type::Tuple(items) => Ty::Tuple(items.elems.iter().map(ty).collect()),
        _ => Ty::Opaque,
    }
}
