//! Source presentation ranges come from matched grammar productions, not
//! from a rule that strips every parenthesis in Oracle text.
use super::DisplayRole;
use crate::grammar::Rule;
use crate::pattern::{Item, Pattern};
use crate::tokens::Token;
use std::ops::Range;

pub(super) fn decorative_rule(name: &str) -> bool {
    label(name) || name.starts_with("reminder_") || proper_name(name)
}

fn label(name: &str) -> bool {
    matches!(name, "ability_label" | "modal_flavor_words")
}

pub(super) fn proper_name(name: &str) -> bool {
    name.starts_with("card_name_")
        || name.starts_with("conjure_name_")
        || name.starts_with("created_name_")
        || name.starts_with("tn_")
        || matches!(name, "referenced_card_name" | "referenced_other_card_name")
}

pub(super) fn decorations(
    rule: &Rule,
    tokens: &[Token],
    extent: &Range<usize>,
    direct: &[usize],
    mut emit: impl FnMut(Range<usize>, DisplayRole),
) {
    if label(&rule.name) && tokens.get(extent.end) == Some(&Token::Mark('—')) {
        emit(extent.start..extent.end + 1, DisplayRole::Label);
    }
    if proper_name(&rule.name) {
        emit(extent.clone(), DisplayRole::ProtectedName);
    }
    for &index in direct {
        if matches!(
            tokens.get(index),
            Some(Token::SelfName(_) | Token::MeldName(_))
        ) {
            // This is protection until a typed reference proves the role.
            emit(index..index + 1, DisplayRole::ProtectedName);
        }
    }
    if rule.name.starts_with("reminder_")
        && extent.start > 0
        && tokens.get(extent.start - 1) == Some(&Token::Mark('('))
        && tokens.get(extent.end) == Some(&Token::Mark(')'))
    {
        emit(extent.start - 1..extent.end + 1, DisplayRole::Reminder);
    }
    if !direct
        .iter()
        .any(|&index| tokens[index] == Token::Mark('('))
    {
        return;
    }
    let grammatical_reminder = rule.name.contains("remind")
        || rule.name.ends_with("_explained")
        || rule.name.ends_with("_example")
        || matches!(
            rule.name.as_str(),
            "cumulative_upkeep_repeated_payment"
                | "card_text_deck_identity_color"
                | "flashback_behold_group_agreement"
                | "amass_goblins_variable_definition"
                | "instructions_damage_target_excess_empower"
        )
        || rule.sem.as_ref().is_some_and(declares_reminder);
    if !grammatical_reminder {
        return;
    }
    // Only parentheses opened and closed by this production count here.
    // A child that parses a separately meaningful parenthesis owns it.
    let mut depth = 0usize;
    let mut start = None;
    for &index in direct {
        match tokens.get(index) {
            Some(Token::Mark('(')) => {
                if depth == 0 {
                    start = Some(index);
                }
                depth += 1;
            }
            Some(Token::Mark(')')) if depth > 0 => {
                depth -= 1;
                if depth == 0
                    && let Some(start) = start.take()
                {
                    emit(start..index + 1, DisplayRole::Reminder);
                }
            }
            _ => {}
        }
    }
}

fn declares_reminder(pattern: &Pattern) -> bool {
    match pattern {
        Pattern::Symbol(name, args) => {
            crate::functions::contextual_reminder::is_symbol(name)
                || matches!(
                    name.as_str(),
                    "optional_ability_reminder" | "optional_cost_reminder"
                )
                || args.iter().any(declares_reminder)
        }
        Pattern::Object(fields) => fields.iter().any(|(key, value)| {
            key == "reminder" && matches!(value, Pattern::Value(value) if value == true)
                || declares_reminder(value)
        }),
        Pattern::List(items) => items
            .iter()
            .any(|item| matches!(item, Item::One(child) if declares_reminder(child))),
        Pattern::Value(value) => {
            value
                .get("reminder")
                .and_then(crate::model::value::Value::as_bool)
                == Some(true)
        }
        Pattern::Hole(..) => false,
    }
}
