//! Shared, typed semantic constructions. The only arguments are capture
//! names. The ordinary grammar builder validates the resulting holes on
//! every alternative. Parsing, printing and compiled tables see the same
//! patterns they would see from explicit declarations.
use super::{HashMap, Pattern, Schema, Ty, declared};
use crate::pattern::{self, Item, Syntax};

const MAX_BODY_BYTES: usize = 16 * 1024;
const MAX_SIGNATURE_BYTES: usize = 1024;
const MAX_TEMPLATES: usize = 1024;
const MAX_ARGUMENTS: usize = 16;
const MAX_EXPANDED_BYTES: usize = 16 * 1024 * 1024;

struct Template {
    parameters: Vec<String>,
    body: Pattern,
    ty: Ty,
    bytes: usize,
    references: usize,
}

pub(super) struct Templates {
    definitions: HashMap<String, Template>,
    remaining: usize,
}

// Reuse the pattern reader's identifier, delimiter and depth checks.
fn signature(text: &str) -> Result<(String, Vec<String>), String> {
    if text.len() > MAX_SIGNATURE_BYTES {
        return Err("semantic template signature too long".into());
    }
    let (None, Syntax::Symbol(name, args)) = pattern::parse(&format!("@{text}"))? else {
        return Err("expected a semantic template name and captures".into());
    };
    if !(1..=MAX_ARGUMENTS).contains(&args.len()) {
        return Err(format!("{name}: expected 1 to {MAX_ARGUMENTS} captures"));
    }
    let mut names = Vec::with_capacity(args.len());
    for arg in args {
        let Syntax::Hole(hole) = arg else {
            return Err(format!("{name}: template arguments must be captures"));
        };
        if names.contains(&hole) {
            return Err(format!("{name}: duplicate template capture ${hole}"));
        }
        names.push(hole);
    }
    Ok((name, names))
}

impl Templates {
    pub(super) fn compile(sources: &[&str], schema: &Schema) -> Result<Self, String> {
        if sources.len() > MAX_TEMPLATES {
            return Err("semantic template count limit".into());
        }
        let mut definitions = HashMap::default();
        for source in sources {
            let (header, text) = source
                .split_once('=')
                .ok_or("template needs = and a body")?;
            let (name, parameters) = signature(header.trim())?;
            if definitions.contains_key(&name) {
                return Err(format!("duplicate semantic template {name}"));
            }
            if text.len() > MAX_BODY_BYTES {
                return Err(format!("{name}: semantic template body too long"));
            }
            // Only ordinary declarations can be bodies. Templates cannot
            // call one another or introduce new productions.
            let (Some(body), Some(ty)) = declared(text.trim(), schema)
                .map_err(|why| format!("semantic template {name}: {why}"))?
            else {
                return Err(format!("{name}: expected a typed semantic pattern"));
            };
            if matches!(ty, Ty::Opaque) {
                return Err(format!("{name}: expected a typed semantic pattern"));
            }
            let mut holes = Vec::new();
            body.holes(&mut holes);
            if holes.iter().any(|(hole, _)| !parameters.contains(hole))
                || parameters
                    .iter()
                    .any(|p| !holes.iter().any(|(h, _)| h == p))
            {
                return Err(format!("{name}: template parameters must match its holes"));
            }
            definitions.insert(
                name,
                Template {
                    parameters,
                    body,
                    ty,
                    bytes: text.len(),
                    references: holes.len(),
                },
            );
        }
        Ok(Self {
            definitions,
            remaining: MAX_EXPANDED_BYTES,
        })
    }

    pub(super) fn instantiate(&mut self, call: &str) -> Result<(Pattern, Ty), String> {
        let (name, arguments) = signature(call)?;
        let def = self
            .definitions
            .get(&name)
            .ok_or_else(|| format!("unknown semantic template {name}"))?;
        if arguments.len() != def.parameters.len() {
            return Err(format!(
                "{name}: expected {} captures",
                def.parameters.len()
            ));
        }
        let longest = arguments.iter().map(String::len).max().unwrap_or(0);
        self.remaining = self
            .remaining
            .checked_sub(def.bytes + def.references * longest)
            .ok_or("semantic template expansion limit")?;
        let mut body = def.body.clone();
        rename(&mut body, &|hole| {
            let index = def
                .parameters
                .iter()
                .position(|p| p == hole)
                .expect("template holes checked during compilation");
            arguments[index].clone()
        });
        Ok((body, def.ty.clone()))
    }
}

fn rename(pattern: &mut Pattern, argument: &impl Fn(&str) -> String) {
    match pattern {
        Pattern::Hole(hole, _) => *hole = argument(hole),
        Pattern::Object(fields) => {
            for (_, field) in fields {
                rename(field, argument);
            }
        }
        Pattern::List(items) => {
            for item in items {
                match item {
                    Item::One(p) => rename(p, argument),
                    Item::Splice(hole, _) => *hole = argument(hole),
                }
            }
        }
        Pattern::Symbol(_, args) => {
            for arg in args {
                rename(arg, argument);
            }
        }
        Pattern::Value(_) => {}
    }
}
