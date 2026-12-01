//! Bounded suggestions for unknown words near a whole-input syntax failure.
use super::Refusal;
use crate::grammar::Grammar;
use crate::model::mtg_types::SubtypeDomain;
use crate::tokens::Token;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VocabularyHint {
    Counter(String),
    Subtype {
        spelling: String,
        domain: Option<SubtypeDomain>,
    },
}

impl fmt::Display for VocabularyHint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Counter(name) => write!(
                f,
                "Possible unknown counter name {name:?}. Declare it with CustomVocabulary::add_counter and use Engine::load_custom"
            ),
            Self::Subtype { spelling, domain } => {
                f.write_str("Possible unknown ")?;
                if let Some(domain) = domain {
                    write!(f, "{domain:?} ")?;
                }
                write!(
                    f,
                    "subtype spelling {spelling:?}. Declare its card-type domain, singular spelling and any plural with CustomVocabulary::add_subtype and use Engine::load_custom"
                )
            }
        }
    }
}

pub(super) fn refusal(grammar: &Grammar, tokens: &[Token], furthest: usize) -> Refusal {
    Refusal::NoParse {
        furthest,
        tokens: tokens.len(),
        vocabulary_hint: suggestion(grammar, tokens, furthest),
    }
}

fn word(token: &Token) -> Option<&str> {
    match token {
        Token::Word(word) => Some(word),
        _ => None,
    }
}

fn suggestion(grammar: &Grammar, tokens: &[Token], furthest: usize) -> Option<VocabularyHint> {
    let unknown = |token: &Token| {
        let text = word(token)?;
        (crate::vocabulary::check_name(text).is_ok()
            && !grammar.vocabulary.contains(text)
            && !grammar.vocabulary.contains(&text.to_lowercase()))
        .then_some(text.to_owned())
    };
    let first = furthest.saturating_sub(2).min(tokens.len());
    let last = furthest.saturating_add(6).min(tokens.len());
    for at in first..last {
        let Some(spelling) = unknown(&tokens[at]) else {
            continue;
        };
        let tail = &tokens[at + 1..];
        if matches!(tail.first().and_then(word), Some("counter" | "counters"))
            && at
                .checked_sub(1)
                .and_then(|i| tokens.get(i))
                .is_some_and(counter_quantity)
        {
            return Some(VocabularyHint::Counter(spelling));
        }
        if !spelling.starts_with(char::is_uppercase) {
            continue;
        }
        let Some(kind) = tail.first().and_then(word) else {
            continue;
        };
        let domain = match kind {
            "creature" | "creatures" => Some(SubtypeDomain::Creature),
            "artifact" | "artifacts" => Some(SubtypeDomain::Artifact),
            "enchantment" | "enchantments" => Some(SubtypeDomain::Enchantment),
            "land" | "lands" => Some(SubtypeDomain::Land),
            "planeswalker" | "planeswalkers" => Some(SubtypeDomain::Planeswalker),
            "battle" | "battles" => Some(SubtypeDomain::Battle),
            "you" if matches!(tail.get(1).and_then(word), Some("control" | "own")) => None,
            _ => continue,
        };
        return Some(VocabularyHint::Subtype { spelling, domain });
    }
    None
}

fn counter_quantity(token: &Token) -> bool {
    matches!(token, Token::Number(_) | Token::Grouped(_))
        || matches!(
            word(token),
            Some(
                "a" | "an"
                    | "one"
                    | "two"
                    | "three"
                    | "four"
                    | "five"
                    | "six"
                    | "seven"
                    | "eight"
                    | "nine"
                    | "ten"
                    | "each"
                    | "all"
                    | "any"
                    | "no"
                    | "many"
                    | "more"
            )
        )
}
