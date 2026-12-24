//! Whether a noun that refers back, as "that creature" does, suits what it refers to.
//!
//! Printing cannot see the words around a value, so the ability that introduces an object
//! leaves its kind in the print context. A noun of another kind still prints, behind every
//! other spelling: "that creature's mana value" for a spell can read back, but misleads.
use crate::bind::qualified::{Introduced, introduced};
use crate::grammar::{Alternative, Rule, Sym};
use crate::model::value::Value;
use crate::pattern::Pattern;

const HINT: &str = "Introduced:";
/// A result of this ability that no sacrifice makes.
const KEPT: &str = "Kept:";
const SPELL: &str = "Spell";
const SUBJECT: &str = "EventSubject";

/// Nouns that say a card type.
const TYPES: [(&str, &str); 8] = [
    ("artifact", "Artifact"),
    ("creature", "Creature"),
    ("enchantment", "Enchantment"),
    ("land", "Land"),
    ("planeswalker", "Planeswalker"),
    ("Aura", "Enchantment"),
    ("Equipment", "Artifact"),
    ("Vehicle", "Artifact"),
];

/// The noun a spelling calls an earlier object by.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Noun {
    spell: bool,
    /// The card types it says, any of which suits. "That permanent" says none.
    types: Vec<&'static str>,
}

impl Noun {
    /// The noun one alternative of a rule says, when the rule means only an object named
    /// before.
    pub(super) fn of(rules: &[Rule], rule: &Rule, alternative: &Alternative) -> Option<Self> {
        if !names_earlier_object(rule.sem.as_ref()?) {
            return None;
        }
        let mut noun = Self {
            spell: false,
            types: Vec::new(),
        };
        let mut said = false;
        for sym in &alternative.syms {
            let word = match sym {
                Sym::Word(word) => word.strip_suffix("'s").unwrap_or(word),
                Sym::Rule(group) if is_determiner(&rules[*group as usize]) => continue,
                _ => return None,
            };
            said |= matches!(word, "spell" | "permanent");
            noun.spell |= word == "spell";
            if let Some((_, kind)) = TYPES.iter().find(|(name, _)| *name == word) {
                noun.types.push(kind);
                said = true;
            }
        }
        said.then_some(noun)
    }

    /// Whether it misnames the object of this value, by what `context` says introduced it.
    pub(super) fn misnames(&self, value: &Value, context: &[String]) -> bool {
        let Some(hint) = key(value).and_then(|key| {
            context.iter().find_map(|name| {
                name.strip_prefix(HINT)?
                    .strip_prefix(&key)?
                    .strip_prefix('=')
            })
        }) else {
            return false;
        };
        let mut said = hint.split(',');
        let spell = said.next() == Some(SPELL);
        let types: Vec<&str> = said.collect();
        let shares = self.types.iter().any(|kind| types.contains(kind));
        if spell != self.spell {
            // "Whenever you cast a creature spell, that creature enters with ..."
            return !shares;
        }
        !self.types.is_empty() && !types.is_empty() && !shares
    }
}

/// Whether a value is an ability or a mode, which announce targets of their own.
fn introduces(value: &Value) -> bool {
    crate::bind::opens_scope(value) || value["announcement"]["targets"].is_array()
}

/// The context a value prints in, unless that is `current`: what it sets for itself, the
/// objects it introduces, and of those introduced around it the ones it mentions. A piece
/// that mentions none then prints once for every ability, not once for each.
pub(super) fn inside(value: &Value, current: &[String]) -> Option<Vec<String>> {
    let own = super::context::own(value);
    let outer = own.as_deref().unwrap_or(current);
    let named = context(value, outer);
    let mut inside = named.or(own).unwrap_or_else(|| current.to_vec());
    if inside.iter().any(|name| is_hint(name)) {
        let mut mentioned = Vec::new();
        mentions(value, &mut mentioned);
        inside.retain(|name| !is_hint(name) || mentioned.iter().any(|key| names(name, key)));
    }
    (inside != current).then_some(inside)
}

fn is_hint(name: &str) -> bool {
    name.starts_with(HINT) || name.starts_with(KEPT)
}

/// Whether a hint is about the object or the result this key stands for.
fn names(hint: &str, key: &str) -> bool {
    match hint.strip_prefix(HINT) {
        Some(object) => object
            .strip_prefix(key)
            .is_some_and(|rest| rest.starts_with('=')),
        None => hint == key,
    }
}

/// The keys of every earlier object and result a value refers to.
fn mentions(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            let keys = key(value).into_iter();
            let keys = keys.chain(before(value).map(|result| format!("{KEPT}{result}")));
            for key in keys {
                if !found.contains(&key) {
                    found.push(key);
                }
            }
            fields.values().for_each(|field| mentions(field, found));
        }
        Value::Array(items) => items.iter().for_each(|item| mentions(item, found)),
        _ => {}
    }
}

/// Where a rule's meaning holds "the sacrificed creature", which only a sacrifice supplies.
pub(super) fn sacrificed(pattern: &Pattern) -> Option<Vec<String>> {
    match pattern {
        Pattern::Symbol(name, _) if name == "sacrificed_object" => Some(Vec::new()),
        Pattern::Object(fields) => fields.iter().find_map(|(name, field)| {
            let mut path = sacrificed(field)?;
            path.insert(0, name.clone());
            Some(path)
        }),
        _ => None,
    }
}

/// Whether the object at `path` comes from a result `context` says no sacrifice made.
pub(super) fn kept(value: &Value, path: &[String], context: &[String]) -> bool {
    let object = path.iter().fold(value, |value, name| &value[name.as_str()]);
    before(object).is_some_and(|result| {
        context.iter().any(|name| {
            name.strip_prefix(KEPT)
                .is_some_and(|kept| kept.parse() == Ok(result))
        })
    })
}

/// The result whose earlier state holds this object.
fn before(object: &Value) -> Option<u64> {
    let objects = &object["args"]["objects"];
    (object["kind"] == "Query"
        && objects["kind"] == "Transition"
        && objects["args"]["phase"] == "Before")
        .then(|| objects["args"]["result"].as_u64())?
}

/// The results an ability looks back at, and those its sacrifices make. A reflexive
/// trigger shares the results of the ability that creates it.
#[derive(Default)]
struct Results {
    named: Vec<u64>,
    sacrificed: Vec<u64>,
}

impl Results {
    fn read(&mut self, value: &Value) {
        self.named.extend(before(value));
        if value["operation"]["kind"] == "Sacrifice" {
            self.sacrificed.extend(value["result"].as_u64());
        }
        match value {
            Value::Object(fields) => fields.values().for_each(|field| self.inside(field)),
            Value::Array(items) => items.iter().for_each(|item| self.inside(item)),
            _ => {}
        }
    }

    fn inside(&mut self, value: &Value) {
        if !crate::bind::opens_scope(value) || value["kind"] == "ReflexiveTrigger" {
            self.read(value);
        }
    }

    fn kept(mut self) -> Vec<u64> {
        self.named
            .retain(|result| !self.sacrificed.contains(result));
        self.named.sort_unstable();
        self.named.dedup();
        self.named
    }
}

/// The context inside an ability or a mode, by the objects it introduces, unless that is
/// `current`. A mode keeps the event of the ability it belongs to.
pub(super) fn context(value: &Value, current: &[String]) -> Option<Vec<String>> {
    if !introduces(value) {
        return None;
    }
    let ability = crate::bind::opens_scope(value);
    let owns_results = ability && value["kind"] != "ReflexiveTrigger";
    let mut context: Vec<String> = current
        .iter()
        .filter(|name| match name.strip_prefix(HINT) {
            Some(hint) => !ability && hint.starts_with(SUBJECT),
            None => !(owns_results && name.starts_with(KEPT)),
        })
        .cloned()
        .collect();
    context.extend(introduced(value).iter().filter_map(hint));
    if owns_results {
        let mut results = Results::default();
        results.read(value);
        let kept = results.kept();
        context.extend(kept.iter().map(|result| format!("{KEPT}{result}")));
    }
    (context != current).then_some(context)
}

fn hint(object: &Introduced) -> Option<String> {
    let kind = if object.spell { SPELL } else { "Object" };
    let mut hint = format!("{HINT}{}={kind}", key(&object.reference)?);
    for name in &object.types {
        hint.push(',');
        hint.push_str(name);
    }
    Some(hint)
}

fn key(reference: &Value) -> Option<String> {
    match reference["kind"].as_str()? {
        SUBJECT => Some(SUBJECT.into()),
        "Target" if reference["args"]["index"] == 0 => reference["args"]["slot"]
            .as_u64()
            .map(|slot| format!("Target{slot}")),
        _ => None,
    }
}

/// A group such as `("that" | "the" "other")`, which says no noun.
fn is_determiner(rule: &Rule) -> bool {
    rule.alternatives.iter().all(|alternative| {
        alternative.syms.iter().all(
            |sym| matches!(sym, Sym::Word(word) if ["that", "the", "other"].contains(&word.as_str())),
        )
    })
}

/// Whether a rule's meaning is only a reference that its words must name.
fn names_earlier_object(pattern: &Pattern) -> bool {
    match pattern {
        Pattern::Symbol(name, args) => match name.as_str() {
            "remember_operand" | "activation_creature_property" => {
                args.first().is_some_and(names_earlier_object)
            }
            "qualified_object" | "named_object" | "current_named_object" => true,
            _ => false,
        },
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::value::node;

    /// What a value prints in, inside an ability that introduces its event's creature and
    /// keeps the object of result 3.
    fn inside_ability(value: &Value) -> Vec<String> {
        let ability = [
            "Artifact",
            "Introduced:EventSubject=Object,Creature",
            "Kept:3",
        ];
        let ability = ability.map(str::to_string);
        inside(value, &ability).unwrap_or_else(|| ability.to_vec())
    }

    #[test]
    fn a_value_keeps_only_the_hints_about_what_it_mentions() {
        let plain = node!({"kind":"Constant","args":1});
        assert_eq!(inside_ability(&plain), ["Artifact"]);
        let subject = node!([{"kind":"EventSubject"}]);
        assert_eq!(
            inside_ability(&subject),
            ["Artifact", "Introduced:EventSubject=Object,Creature"]
        );
        let earlier = |result: u64| {
            node!({"kind":"Query","args":{"objects":
                {"kind":"Transition","args":{"phase":"Before","result":result}}}})
        };
        assert_eq!(inside_ability(&earlier(3)), ["Artifact", "Kept:3"]);
        assert_eq!(inside_ability(&earlier(31)), ["Artifact"]);
    }
}
