//! Pack-build spelling forms derived from the same validated grammar as the
//! parser. Loading the engine does not build this table until it is requested.
use super::{DisplayRole, FaceTemplate, WordForm};
use crate::grammar::{Grammar, Sym};
use crate::model::value::Value;
use crate::pattern::Bindings;
use crate::tokens::Token;
use serde::{Deserialize, Serialize};
use smallvec::SmallVec;
use std::collections::BTreeMap;
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VocabularyKind {
    Color,
    BasicLandType,
    CreatureType,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VocabularyEntry {
    pub kind: VocabularyKind,
    pub value: String,
    pub forms: BTreeMap<WordForm, String>,
}

impl VocabularyEntry {
    pub fn spelling(&self, form: WordForm) -> Option<&str> {
        self.forms.get(&form).map(String::as_str)
    }
}

#[derive(Debug)]
pub(crate) struct Vocabulary {
    pub(crate) entries: Vec<VocabularyEntry>,
    heads: rustc_hash::FxHashSet<String>,
}

impl Vocabulary {
    pub(crate) fn build(grammar: &Grammar) -> Self {
        use VocabularyKind::{BasicLandType, Color};
        use WordForm::{Invariant, Non, Plural, Singular, Walk};
        let mut map = BTreeMap::<(VocabularyKind, String), BTreeMap<WordForm, String>>::new();
        for name in ["White", "Blue", "Black", "Red", "Green"] {
            let form = name.to_ascii_lowercase();
            map.insert(
                (Color, name.into()),
                BTreeMap::from([(Invariant, form.clone()), (Non, format!("non{form}"))]),
            );
        }
        let plural_rules: rustc_hash::FxHashSet<_> = grammar
            .names
            .get("subtype_plural")
            .into_iter()
            .flat_map(|id| &grammar.rules[*id as usize].alternatives)
            .filter_map(|alternative| match alternative.syms.as_slice() {
                [Sym::Rule(rule)] => Some(*rule as usize),
                _ => None,
            })
            .collect();
        for (index, rule) in grammar.rules.iter().enumerate() {
            if !rule.name.starts_with("st_") && !rule.name.starts_with("custom_vocabulary_") {
                continue;
            }
            let Some(value) = rule
                .sem
                .as_ref()
                .and_then(|pattern| pattern.fill(&Bindings::new(), 0).ok())
            else {
                continue;
            };
            let negated = value["kind"] == "Not";
            let value = if negated { &value["args"] } else { &value };
            if value["kind"] != "Subtype" {
                continue;
            }
            let Some((kind, name)) = identity("SubType", &value["args"]) else {
                continue;
            };
            for alternative in &rule.alternatives {
                let spelling: Option<Vec<_>> = alternative
                    .syms
                    .iter()
                    .map(|sym| match sym {
                        Sym::Word(word) => Some(word.as_str()),
                        _ => None,
                    })
                    .collect();
                let Some(spelling) = spelling else { continue };
                let spelling = spelling.join(" ");
                let form = if negated {
                    Non
                } else if rule.name.ends_with("_pl")
                    || rule.name.starts_with("custom_vocabulary_") && spelling != name
                {
                    Plural
                } else {
                    Singular
                };
                let forms = map.entry((kind, name.into())).or_default();
                if form == Singular && plural_rules.contains(&index) {
                    forms.entry(Plural).or_insert_with(|| spelling.clone());
                }
                forms.entry(form).or_insert(spelling);
            }
        }
        for ((kind, name), forms) in &mut map {
            if *kind == BasicLandType {
                forms.insert(Walk, format!("{}walk", name.to_ascii_lowercase()));
            }
            if forms
                .get(&Plural)
                .is_some_and(|plural| forms.get(&Singular) == Some(plural))
            {
                forms.insert(Invariant, forms[&Plural].clone());
            }
        }
        let entries: Vec<_> = map
            .into_iter()
            .map(|((kind, value), forms)| VocabularyEntry { kind, value, forms })
            .collect();
        let mut heads = rustc_hash::FxHashSet::default();
        for word in entries
            .iter()
            .flat_map(|entry| entry.forms.values())
            .filter_map(|form| form.split(' ').next())
        {
            heads.insert(word.to_owned());
            heads.insert(word.to_lowercase());
        }
        Self { entries, heads }
    }

    pub(super) fn in_plural_context(role: &mut DisplayRole) {
        match role {
            DisplayRole::BasicLandType { form, .. } | DisplayRole::CreatureType { form, .. }
                if matches!(form, WordForm::Singular | WordForm::Invariant) =>
            {
                *form = WordForm::Plural;
            }
            _ => {}
        }
    }

    pub(super) fn refines(stronger: &DisplayRole, weaker: &DisplayRole) -> bool {
        use DisplayRole::{BasicLandType, CreatureType};
        stronger == weaker
            || matches!(
                (stronger, weaker),
                (
                    BasicLandType { value: a, form: WordForm::Singular | WordForm::Plural },
                    BasicLandType { value: b, form: WordForm::Invariant }
                ) | (
                    CreatureType { value: a, form: WordForm::Singular | WordForm::Plural },
                    CreatureType { value: b, form: WordForm::Invariant }
                ) if a == b
            )
    }

    pub(super) fn matches_role(ty: &str, value: &Value, role: &DisplayRole) -> bool {
        let identity = identity(ty, value);
        match role {
            DisplayRole::Color { value, .. } => identity == Some((VocabularyKind::Color, value)),
            DisplayRole::BasicLandType { value, .. } => {
                identity == Some((VocabularyKind::BasicLandType, value))
            }
            DisplayRole::CreatureType { value, .. } => {
                identity == Some((VocabularyKind::CreatureType, value))
            }
            DisplayRole::ProtectedName => ty == "String",
            DisplayRole::SourceName | DisplayRole::GrantingName => source_role(ty, value),
            DisplayRole::Label | DisplayRole::Reminder => false,
        }
    }

    pub(super) fn display_operand(ty: &str, value: &Value) -> bool {
        identity(ty, value).is_some() || source_role(ty, value)
    }

    pub(super) fn could_spell(&self, word: &str) -> bool {
        self.heads.contains(word)
            || word.chars().next().is_some_and(char::is_uppercase)
                && self.heads.contains(&word.to_lowercase())
    }

    pub(crate) fn marks(
        &self,
        ty: &str,
        value: &Value,
        (rule, direct, tokens): (&str, &[usize], &[Token]),
    ) -> SmallVec<[(Range<usize>, DisplayRole); 1]> {
        let mut found = SmallVec::new();
        let Some((kind, name)) = identity(ty, value) else {
            return found;
        };
        let Ok(index) = self
            .entries
            .binary_search_by(|entry| (entry.kind, entry.value.as_str()).cmp(&(kind, name)))
        else {
            return found;
        };
        // The modal rows repeat one activation restriction. The two noun
        // occurrences in the replacement refer to one filtered mana source.
        let repeated = matches!(
            rule,
            "activated_white_x_two_modes" | "parity_mountain_replacement"
        );
        for (&form, spelling) in &self.entries[index].forms {
            if form == WordForm::Invariant && kind != VocabularyKind::Color
                || rule.ends_with("_pl") && form == WordForm::Singular
            {
                continue;
            }
            for window in direct.windows(spelling.split(' ').count()) {
                if !window.windows(2).all(|pair| pair[0] + 1 == pair[1])
                    || !window.iter().zip(spelling.split(' ')).all(|(&index, word)| {
                        matches!(tokens.get(index), Some(Token::Word(token)) if token.eq_ignore_ascii_case(word)
                            || !token.is_ascii() && token.to_lowercase() == word.to_lowercase())
                    }) {
                    continue;
                }
                let span = window[0]..window[window.len() - 1] + 1;
                if found.iter().any(|(previous, _)| previous == &span) {
                    continue;
                }
                if !repeated && !found.is_empty() {
                    return SmallVec::new();
                }
                let form = if kind != VocabularyKind::Color
                    && form == WordForm::Singular
                    && self.entries[index].spelling(WordForm::Invariant) == Some(spelling)
                {
                    // The word itself cannot prove number. A contextual
                    // plural production can refine this occurrence later.
                    WordForm::Invariant
                } else {
                    form
                };
                let role = match kind {
                    VocabularyKind::Color => DisplayRole::Color {
                        value: name.into(),
                        form,
                    },
                    VocabularyKind::BasicLandType => DisplayRole::BasicLandType {
                        value: name.into(),
                        form,
                    },
                    VocabularyKind::CreatureType => DisplayRole::CreatureType {
                        value: name.into(),
                        form,
                    },
                };
                found.push((span, role));
            }
        }
        found
    }
}

pub(crate) fn finish_word_forms(template: &mut FaceTemplate) {
    for span in &mut template.spans {
        if let DisplayRole::CreatureType { form, .. } | DisplayRole::BasicLandType { form, .. } =
            &mut span.role
            && *form == WordForm::Invariant
        {
            *form = WordForm::Singular;
        }
    }
}

fn source_role(ty: &str, value: &Value) -> bool {
    ty == "ObjectRef"
        && matches!(
            value["kind"].as_str(),
            Some("GrantingObject" | "Source" | "EventSubject" | "AbilityHolder")
        )
}

pub(super) fn identity<'a>(ty: &str, value: &'a Value) -> Option<(VocabularyKind, &'a str)> {
    use VocabularyKind::*;
    match (ty, value.as_str()) {
        ("ManaColor", Some(name @ ("White" | "Blue" | "Black" | "Red" | "Green"))) => {
            Some((Color, name))
        }
        (
            "SubType" | "LandType",
            Some(name @ ("Plains" | "Island" | "Swamp" | "Mountain" | "Forest")),
        ) => Some((BasicLandType, name)),
        ("SubType" | "CreatureType", _)
            if value["Custom"]["domain"] == "Creature"
                || value.as_str().is_some_and(|name| {
                    super::path::schema()
                        .variant("CreatureType", name)
                        .is_some()
                }) =>
        {
            Some((
                CreatureType,
                value
                    .as_str()
                    .or_else(|| value["Custom"]["name"].as_str())?,
            ))
        }
        _ => None,
    }
}
