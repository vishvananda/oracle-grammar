//! Productions that declare sibling forms of themselves with `@also`.
use crate::{grammar, model::ir_schema::Schema};

fn load(source: &str) -> Result<grammar::Grammar, String> {
    let schema = Schema::of_ir().unwrap();
    let lexical = include_str!("../../grammar/lexical.ebnf");
    grammar::load(lexical, &[("test", source)], &schema)
}

const CHILDREN: &str = r#"
    root ::= third | base
    /* @sem PlayerRef::EventSubject */
    they ::= "they"
    /* @sem PlayerRef::AbilityController */
    you ::= "you"
    /* @sem Operation::Shuffle{players:One(AbilityController)} */
    rest ::= "shuffle"
"#;

#[test]
fn a_form_is_the_production_it_stands_for() {
    let body = r#""exiles" "," ("their" | "the") "hand" rest"#;
    let meaning = "Instruction::[Effect{result:@next, operation:$rest}, \
                   Effect{result:@next, operation:Draw{players:One($they), amount:Constant(1)}}]";
    let formed = load(&format!(
        r#"{CHILDREN}
        /* @also base: "exiles"="exile", "their"="your", ","="and", they=you */
        /* @prefer always */
        /* @sem {meaning} */
        third ::= they {body}"#
    ))
    .unwrap();
    let written = load(&format!(
        r#"{CHILDREN}
        /* @prefer always */
        /* @sem {meaning} */
        third ::= they {body}
        /* @prefer always */
        /* @sem {} */
        base ::= you "exile" "and" ("your" | "the") "hand" rest"#,
        meaning.replace("$they", "$you")
    ))
    .unwrap();
    let names = |g: &grammar::Grammar| -> Vec<String> {
        g.rules.iter().map(|rule| rule.name.clone()).collect()
    };
    assert_eq!(names(&formed), names(&written));
    for (a, b) in formed.rules.iter().zip(&written.rules) {
        assert_eq!((&a.sem, &a.ty, &a.prefer), (&b.sem, &b.ty, &b.prefer));
        assert_eq!(a.alternatives.len(), b.alternatives.len(), "{}", a.name);
        for (a, b) in a.alternatives.iter().zip(&b.alternatives) {
            assert_eq!((&a.syms, &a.holes), (&b.syms, &b.holes));
        }
    }
}

#[test]
fn a_form_that_does_not_fit_its_production_is_refused() {
    for (form, expected) in [
        ("base", "needs NAME: changes"),
        ("two words: \"a\"=\"b\"", "cannot declare a rule named"),
        ("base: \"exiles\"", "expected FROM=TO"),
        ("base: \"exiles\"=you", "mixes a word and a rule"),
        ("base: \"exiles\"=\"exiles\"", "must change once"),
        (
            "base: \"exiles\"=\"a\", \"exiles\"=\"b\"",
            "must change once",
        ),
        ("base: \"draws\"=\"draw\"", "does not say draws"),
        ("base: they=rest", "already takes rest"),
        ("they: \"exiles\"=\"exile\"", "declared twice"),
        ("base: they=missing", "missing"),
    ] {
        let source = format!(
            r#"{CHILDREN}
            /* @also {form} */
            /* @sem Instruction::[Effect{{result:@next, operation:$rest}}, Effect{{result:@next, operation:Draw{{players:One($they), amount:Constant(1)}}}}] */
            third ::= they "exiles" rest"#
        );
        let message = load(&source).expect_err(form);
        assert!(message.contains(expected), "{form}: {message}");
    }
}
