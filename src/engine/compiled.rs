//! Build and load bounded tables of the elaborated bidirectional grammar.
use super::{Engine, LEXICAL, PRINT_MODEL, PRINT_WEIGHTS};
use crate::grammar::{self, Grammar, Rule, RuleId, Sym};
use crate::model::ir::SCHEMA_VERSION;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read};

const FORMAT: u16 = 1;
const FULL_FORMAT: u16 = 2;
const FULL_MAGIC: &[u8] = b"ORACLE-GRAMMAR-2\n";
const FULL_BYTES: usize = 40 * 1024 * 1024;
const FULL_RULES: usize = 49152;
const FULL_ALTERNATIVES: usize = 131072;
const LABELS: usize = 4096;
const LABEL_BYTES: usize = 1024;
const BYTES: usize = 8 * 1024 * 1024;
const RULES: usize = 4096;
const ALTERNATIVES: usize = 32768;
const WIDTH: usize = 256;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Table<'a> {
    format: u16,
    schema: u32,
    lexical: String,
    fingerprint: String,
    rules: Cow<'a, [Rule]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    full: Option<FullMetadata<'a>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FullMetadata<'a> {
    schema_descriptor: String,
    print_model: String,
    print_weights: String,
    input_sha256: Option<[u8; 32]>,
    presentation_labels: Cow<'a, [String]>,
}

fn schema_descriptor() -> &'static str {
    crate::model::ir_schema::frozen_current_sha256()
}

type Selection = BTreeMap<RuleId, BTreeSet<usize>>;

impl Engine {
    /// Serialize the selected productions, with their already elaborated
    /// meanings. `complete_rules` keeps every alternative of its named rules.
    /// Each remaining multi-alternative dependency must be selected explicitly.
    pub fn compile_slice(
        &self,
        steps: &[String],
        complete_rules: &[&str],
    ) -> Result<Vec<u8>, String> {
        if steps.len() > ALTERNATIVES || complete_rules.len() > RULES {
            return Err("compiled grammar selection exceeds limit".into());
        }
        let mut selected = Selection::new();
        for step in steps {
            if step.starts_with('@') {
                continue;
            }
            let (name, offset) = step.rsplit_once('.').ok_or("invalid production step")?;
            let rule = self.compiled_rule(name)?;
            let offset = offset.parse::<usize>().map_err(|error| error.to_string())?;
            selected.entry(rule).or_default().insert(offset);
        }
        for name in complete_rules {
            let id = self.compiled_rule(name)?;
            selected
                .entry(id)
                .or_default()
                .extend(0..self.grammar.rules[id as usize].alternatives.len());
        }
        self.close_selection(&mut selected)?;
        let index = selected
            .keys()
            .copied()
            .enumerate()
            .map(|(next, old)| {
                Ok((
                    old,
                    RuleId::try_from(next).map_err(|error| error.to_string())?,
                ))
            })
            .collect::<Result<BTreeMap<_, _>, String>>()?;
        let mut rules = Vec::with_capacity(index.len());
        for (id, chosen) in selected {
            let rule = &self.grammar.rules[id as usize];
            let alternatives = chosen
                .into_iter()
                .map(|offset| {
                    let mut alternative = rule.alternatives[offset].clone();
                    for sym in &mut alternative.syms {
                        if let Sym::Rule(old) = sym {
                            *old = index[old];
                        }
                    }
                    alternative
                })
                .collect();
            rules.push(Rule {
                name: rule.name.clone(),
                alternatives,
                sem: rule.sem.clone(),
                ty: rule.ty.clone(),
                prefer: rule.prefer.clone(),
            });
        }
        Table {
            format: FORMAT,
            schema: SCHEMA_VERSION,
            lexical: grammar::fingerprint(LEXICAL),
            fingerprint: self.grammar.fingerprint.clone(),
            rules: Cow::Owned(rules),
            full: None,
        }
        .encode()
    }

    /// Serialize the entire loaded grammar, preserving rule IDs, alternative
    /// order, print preferences and presentation metadata. The loaded engine
    /// uses the bundled print style and normal runtime limits by default.
    pub fn compile_full(&self) -> Result<Vec<u8>, String> {
        Table {
            format: FULL_FORMAT,
            schema: SCHEMA_VERSION,
            lexical: grammar::fingerprint(LEXICAL),
            fingerprint: self.grammar.fingerprint.clone(),
            rules: Cow::Borrowed(&self.grammar.rules),
            full: Some(FullMetadata {
                schema_descriptor: schema_descriptor().into(),
                print_model: grammar::fingerprint(PRINT_MODEL),
                print_weights: grammar::fingerprint(PRINT_WEIGHTS),
                #[cfg(feature = "cli")]
                input_sha256: self.grammar.input_sha256,
                #[cfg(not(feature = "cli"))]
                input_sha256: None,
                presentation_labels: Cow::Borrowed(&self.grammar.presentation_labels),
            }),
        }
        .encode()
    }

    fn compiled_rule(&self, name: &str) -> Result<RuleId, String> {
        self.grammar
            .names
            .get(name)
            .copied()
            .ok_or_else(|| format!("unknown rule {name}"))
    }

    fn close_selection(&self, selected: &mut Selection) -> Result<(), String> {
        let mut pending: Vec<_> = selected.keys().copied().collect();
        let mut alternatives = 0;
        while let Some(id) = pending.pop() {
            let rule = &self.grammar.rules[id as usize];
            let offsets = &selected[&id];
            alternatives += offsets.len();
            if selected.len() > RULES || alternatives > ALTERNATIVES {
                return Err("compiled grammar exceeds rule or alternative limit".into());
            }
            let mut children = Vec::new();
            for offset in offsets {
                let alternative = rule
                    .alternatives
                    .get(*offset)
                    .ok_or_else(|| format!("unknown alternative {}.{offset}", rule.name))?;
                for sym in &alternative.syms {
                    let Sym::Rule(child) = sym else { continue };
                    if !selected.contains_key(child) {
                        children.push(*child);
                    }
                }
            }
            for child in children {
                if selected.contains_key(&child) {
                    continue;
                }
                let dependency = &self.grammar.rules[child as usize];
                let alternatives = match dependency.alternatives.len() {
                    0 => BTreeSet::new(),
                    1 => BTreeSet::from([0]),
                    _ => return Err(format!("select alternatives of {}", dependency.name)),
                };
                selected.insert(child, alternatives);
                pending.push(child);
            }
        }
        if !selected.contains_key(&self.root) {
            return Err("select the card rule".into());
        }
        Ok(())
    }

    /// Read a compiler-produced table, bounding its decoded size.
    pub fn from_compiled_reader(reader: impl Read) -> Result<Self, String> {
        let mut bytes = Vec::new();
        reader
            .take(FULL_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        Self::from_compiled(&bytes)
    }

    /// Load a compiler-produced table without reading EBNF. The Wasm build
    /// uses frozen schema descriptors. Native validation checks constructed IR.
    pub fn from_compiled(bytes: &[u8]) -> Result<Self, String> {
        let (format, limit, payload) = match bytes.strip_prefix(FULL_MAGIC) {
            Some(payload) => (FULL_FORMAT, FULL_BYTES, payload),
            None => (FORMAT, BYTES, bytes),
        };
        if bytes.len() > limit {
            return Err("compiled grammar exceeds byte limit".into());
        }
        let table: Table<'_> =
            serde_json::from_slice(payload).map_err(|error| error.to_string())?;
        if table.format != format
            || table.schema != SCHEMA_VERSION
            || table.lexical != grammar::fingerprint(LEXICAL)
            || table.full.is_some() != (format == FULL_FORMAT)
        {
            return Err("compiled grammar version, schema or lexical mismatch".into());
        }
        table.validate()?;
        let mut grammar = Grammar {
            rules: table.rules.into_owned(),
            ..Grammar::default()
        };
        if let Some(metadata) = table.full {
            if metadata.schema_descriptor != schema_descriptor()
                || metadata.print_model != grammar::fingerprint(PRINT_MODEL)
                || metadata.print_weights != grammar::fingerprint(PRINT_WEIGHTS)
            {
                return Err("compiled grammar schema descriptor or print style mismatch".into());
            }
            grammar.fingerprint = table.fingerprint;
            grammar.presentation_labels = metadata.presentation_labels.into_owned();
            #[cfg(feature = "cli")]
            {
                grammar.input_sha256 = metadata.input_sha256;
            }
        } else {
            let source = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
            grammar.fingerprint = format!("compiled-{}", grammar::fingerprint(source));
        }
        for (id, rule) in grammar.rules.iter().enumerate() {
            let id = RuleId::try_from(id).map_err(|error| error.to_string())?;
            if let Some(previous) = grammar.names.insert(rule.name.clone(), id) {
                // Source loading reserves empty slots for earlier declarations
                // of a name. Keep the slots and the final lookup unchanged.
                let shadowed = &grammar.rules[previous as usize];
                if format != FULL_FORMAT
                    || !shadowed.alternatives.is_empty()
                    || shadowed.sem.is_some()
                    || shadowed.ty.is_some()
                    || !shadowed.prefer.is_empty()
                {
                    return Err(format!("duplicate compiled rule {}", rule.name));
                }
            }
        }
        grammar::initialize(&mut grammar)?;
        crate::model::canonical::schema()?;
        Self::from_grammar(grammar)
    }
}

impl Table<'_> {
    fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let (prefix, limit) = if self.format == FULL_FORMAT {
            (FULL_MAGIC.to_vec(), FULL_BYTES)
        } else {
            (Vec::new(), BYTES)
        };
        let mut encoded = TableBytes {
            bytes: prefix,
            limit,
        };
        serde_json::to_writer(&mut encoded, self).map_err(|error| error.to_string())?;
        Ok(encoded.bytes)
    }

    fn validate(&self) -> Result<(), String> {
        let (rule_limit, alternative_limit) = if self.format == FULL_FORMAT {
            (FULL_RULES, FULL_ALTERNATIVES)
        } else {
            (RULES, ALTERNATIVES)
        };
        if self.rules.len() > rule_limit
            || self
                .rules
                .iter()
                .map(|rule| rule.alternatives.len())
                .sum::<usize>()
                > alternative_limit
        {
            return Err("compiled grammar exceeds rule or alternative limit".into());
        }
        if self.full.as_ref().is_some_and(|metadata| {
            metadata.presentation_labels.len() > LABELS
                || metadata
                    .presentation_labels
                    .iter()
                    .any(|label| label.len() > LABEL_BYTES)
        }) {
            return Err("compiled grammar exceeds presentation label limit".into());
        }
        for rule in self.rules.iter() {
            for alternative in &rule.alternatives {
                if alternative.syms.len() > WIDTH
                    || alternative.syms.len() != alternative.holes.len()
                {
                    return Err(format!("invalid compiled alternative in {}", rule.name));
                }
                if alternative
                    .syms
                    .iter()
                    .any(|sym| matches!(sym, Sym::Rule(id) if *id as usize >= self.rules.len()))
                {
                    return Err(format!("invalid compiled rule reference in {}", rule.name));
                }
            }
        }
        Ok(())
    }
}

struct TableBytes {
    bytes: Vec<u8>,
    limit: usize,
}

impl io::Write for TableBytes {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > self.limit - self.bytes.len() {
            return Err(io::Error::other("compiled grammar exceeds byte limit"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
