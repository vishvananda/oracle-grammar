//! The exported document says what the engine loads, with every table entry and `@also` form
//! written out. Only a release reads it, so nothing else notices when it cannot be written.
use crate::grammar::{Grammar, RuleId, Sym, terminal};
use std::collections::BTreeMap;
use tabnas_ebnf::{Element, Kind};

fn token(sym: &Sym) -> String {
    match sym {
        Sym::Word(word) => format!("{word:?}"),
        Sym::Mark(mark) => format!("{:?}", mark.to_string()),
        other => panic!("{other:?} is not a token"),
    }
}

fn written(element: &Element) -> String {
    match &element.kind {
        Kind::Term { literal, .. } => {
            let tokens: Vec<String> = terminal(literal).unwrap().iter().map(token).collect();
            tokens.join(" ")
        }
        Kind::Ref { name, .. } => name.clone(),
        Kind::Group { alts } => match alts.as_slice() {
            [alt] if alt.len() == 1 => written(&alt[0]),
            _ => format!("({})", written_all(alts).join("|")),
        },
        Kind::Opt { inner } => format!("(|{})", written(inner)),
        other => panic!("unexpected {other:?}"),
    }
}

fn written_all(alts: &[Vec<Element>]) -> Vec<String> {
    alts.iter()
        .map(|alt| alt.iter().map(written).collect::<Vec<_>>().join(" "))
        .collect()
}

fn class(sym: &Sym) -> String {
    let Sym::Class(class) = sym else {
        panic!("{sym:?} is not a class");
    };
    let mut name = String::new();
    for c in format!("{class:?}").chars() {
        if c.is_uppercase() && !name.is_empty() {
            name.push('_');
        }
        name.push(c.to_ascii_uppercase());
    }
    name
}

fn loaded(grammar: &Grammar, id: RuleId) -> Vec<String> {
    let symbol = |sym: &Sym| match sym {
        Sym::Rule(id) => {
            let name = &grammar.rules[*id as usize].name;
            if !name.contains('#') {
                return name.clone();
            }
            match loaded(grammar, *id).as_slice() {
                // An absent capture is a rule of its own that holds nothing.
                [nothing] if nothing.is_empty() => String::new(),
                [nothing, body] if nothing.is_empty() => format!("(|{body})"),
                alternatives => format!("({})", alternatives.join("|")),
            }
        }
        Sym::Class(_) => class(sym),
        _ => token(sym),
    };
    grammar.rules[id as usize]
        .alternatives
        .iter()
        .map(|alt| alt.syms.iter().map(symbol).collect::<Vec<_>>().join(" "))
        .collect()
}

/// A flavor word can put an accented letter in its rule's name, which standard EBNF refuses.
fn plain(text: &str) -> String {
    let letter = |c: char| match c {
        c if c.is_alphabetic() && !c.is_ascii() => format!("u{:x}", u32::from(c)),
        c => c.to_string(),
    };
    text.chars().map(letter).collect()
}

#[test]
fn the_exported_document_is_the_loaded_grammar() {
    let document = plain(&crate::engine::export());
    let parsed = tabnas_ebnf::parse_ebnf(&document).unwrap();
    let mut exported = BTreeMap::new();
    for production in &parsed.productions {
        let again = exported.insert(production.name.as_str(), &production.alts);
        assert!(again.is_none(), "{} is written twice", production.name);
    }
    let grammar = &crate::test_support::engine().grammar;
    let mut wrong = Vec::new();
    for (id, rule) in (0..).zip(&grammar.rules) {
        let mut expected: Vec<String> = loaded(grammar, id).iter().map(|alt| plain(alt)).collect();
        // A placeholder such as `never_ability` loads with nothing to offer.
        if rule.name.contains('#') || expected.is_empty() {
            continue;
        }
        let mut found = exported
            .get(plain(&rule.name).as_str())
            .map_or_else(Vec::new, |alts| written_all(alts));
        // A list's own entries and its tables' entries are written in another order.
        expected.sort();
        found.sort();
        if expected != found {
            let missing: Vec<_> = expected.iter().filter(|alt| !found.contains(alt)).collect();
            let extra: Vec<_> = found.iter().filter(|alt| !expected.contains(alt)).collect();
            wrong.push(format!("{}: lacks {missing:?}, adds {extra:?}", rule.name));
        }
    }
    let shown = wrong[..wrong.len().min(20)].join("\n");
    assert!(wrong.is_empty(), "{} rules differ:\n{shown}", wrong.len());
    // Forms of rules with groups and optional parts.
    assert_eq!(
        written_all(exported["shuffle_they"]),
        [r#""shuffle" (|("their" "library"))"#]
    );
    assert_eq!(
        written_all(exported["verbs_they_more"]),
        [r#"verb_they ("and"|"," "then") verbs_they"#]
    );
}
