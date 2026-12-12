use crate::{
    grammar,
    model::{
        ir_schema::Schema,
        value::{Value, node},
    },
    test_support::engine,
};

#[test]
fn shared_constructions_expand_simultaneously_and_preserve_captures() {
    let source = r#"
        /* @sem-template join($first, $second) = Instruction::[...$second, ...$first] */
        /* @sem %join($second, $first) */
        shared ::= first second
        /* @sem Instruction::[...$first, ...$second] */
        explicit ::= first second
        /* @sem Instruction::[] */
        first ::= "one"
        /* @sem Instruction::[] */
        second ::= "two"
    "#;
    let schema = Schema::of_ir().unwrap();
    let grammar = grammar::load(
        include_str!("../../grammar/lexical.ebnf"),
        &[("test", source)],
        &schema,
    )
    .unwrap();
    let lookup = |name: &str| &grammar.rules[grammar.names[name] as usize];
    let (a, b) = (lookup("shared"), lookup("explicit"));
    assert_eq!(a.ty, b.ty);
    assert_eq!(a.sem, b.sem);
    assert_eq!(a.alternatives[0].syms, b.alternatives[0].syms);
    assert_eq!(a.alternatives[0].holes, b.alternatives[0].holes);
}

#[test]
fn reject_invalid_templates_before_installing_the_grammar() {
    let schema = Schema::of_ir().unwrap();
    let def = "/* @sem-template join($a, $b) = Instruction::[...$a, ...$b] */";
    for (extra, call, expected) in [
        (def, "join($one, $two)", "duplicate semantic template"),
        ("", "absent($one)", "unknown semantic template"),
        ("", "join($one)", "expected 2 captures"),
        ("", "join($one, $one)", "duplicate template capture"),
        ("", "join($one, 1)", "must be captures"),
        ("", "join($one, $missing)", "missing"),
        (
            "/* @sem-template hidden($x) = Instruction::[...$y] */",
            "join($one, $two)",
            "parameters must match",
        ),
        (
            "/* @sem-template untyped($x) = $x */",
            "join($one, $two)",
            "typed semantic pattern",
        ),
    ] {
        let source = format!(
            r#"{def}
{extra}
/* @sem %{call} */
root ::= one two
/* @sem Instruction::[] */
one ::= "one"
/* @sem Instruction::[] */
two ::= "two""#
        );
        let msg = grammar::load(
            include_str!("../../grammar/lexical.ebnf"),
            &[("test", &source)],
            &schema,
        )
        .expect_err("invalid template accepted");
        assert!(msg.contains(expected), "{expected:?} in {msg:?}");
    }
}

const NAME: &str = "Veteran Patrol";

fn exact(text: &str) -> Value {
    let e = engine();
    let types = ["Creature".to_owned()];
    let mut parsed = e.parse_types(NAME, text, &types).unwrap();
    assert_eq!(parsed.readings.len(), 1);
    let ir = parsed.readings.pop().unwrap();
    let trail = e.trail_of_types(NAME, &types, &ir, text).unwrap().unwrap();
    assert_eq!(
        e.print_trail_types(NAME, &types, &ir, &trail)
            .unwrap()
            .as_deref(),
        Some(text)
    );
    ir
}

fn verify_edit(edited: &Value, expected: &str) {
    let types = ["Creature".to_owned()];
    let text = engine()
        .print_keyed(NAME, edited, &types, &[])
        .unwrap()
        .unwrap();
    assert!(text.contains(expected), "{text}");
    assert_eq!(&exact(&text), edited);
}

#[test]
fn greatest_card_keeps_the_comparison_and_tie_qualifier_together() {
    let text = "When this creature enters, return to your hand the creature card in your graveyard with the greatest power.";
    let tied =
        format!("{text} If two or more cards are tied for greatest power, you choose one of them.");
    let mut edited = exact(&tied);
    assert_eq!(edited, exact(text));
    let choose = &mut edited[0]["args"]["body"]["instructions"][0]["args"]["operation"]["args"];
    let test = &mut choose["objects"]["args"]["filter"]["args"][1]["args"];
    test["property"] = node!("Toughness");
    test["test"]["args"]["value"]["args"]["property"] = node!("Toughness");
    assert_eq!(edited, exact(&tied.replace("power", "toughness")));
    verify_edit(&edited, "greatest toughness");
    let mismatch = tied.replace("tied for greatest power", "tied for greatest toughness");
    assert!(
        engine()
            .parse_types(NAME, &mismatch, &["Creature".to_owned()])
            .is_err()
    );
}

#[test]
fn mixed_backup_preserves_line_order_and_the_stopping_case() {
    let mut edited = exact("Backup 1\nHaste\nFlying, trample\nBackup 2\nVigilance");
    assert_eq!(
        edited[0]["args"]["abilities"],
        node!([edited[1], edited[2], edited[3], edited[5]])
    );
    assert_eq!(edited[4]["args"]["abilities"], node!([edited[5]]));
    edited[4]["args"]["amount"] = node!(3);
    verify_edit(&edited, "Backup 3");
    let text = "Backup 1\nThis creature can't block.\nBackup 2\nVigilance";
    assert_eq!(exact(text)[2]["kind"], "Backup");
}

#[test]
fn nested_backup_lines_respect_the_parser_depth_limit() {
    use crate::{
        parse::{Limits, Parser},
        tokens::{self, Names},
    };
    let g = &engine().grammar;
    let text = format!("{}Backup 2\nVigilance", "Haste\n".repeat(24));
    let tokens = tokens::tokenize(&text, &Names::of(NAME), &g.vocabulary).unwrap();
    let tail = g.names["backup_mixed_tail"];
    assert!(
        !Parser::new(g, &tokens, Limits::default())
            .whole(tail)
            .unwrap()
            .is_empty()
    );
    let limits = Limits {
        depth: 32,
        ..Limits::default()
    };
    assert_eq!(
        Parser::new(g, &tokens, limits).whole(tail).unwrap_err(),
        "depth limit"
    );
}

#[test]
fn each_takes_a_singular_counter_in_default_prints() {
    for (text, counter) in [
        (
            "This creature gets +1/+1 for each time counter on it.",
            "time",
        ),
        (
            "Enchanted creature gets +1/+1 for each +1/+1 counter on other creatures you control.",
            "+1/+1",
        ),
    ] {
        let reading = exact(text);
        let types = ["Creature".to_owned()];
        let plural = text.replace(" counter on ", " counters on ");
        assert!(engine().parse_types(NAME, &plural, &types).is_err());
        let printed = engine()
            .print_keyed(NAME, &reading, &types, &[])
            .unwrap()
            .unwrap();
        assert!(
            printed.contains(&format!("for each {counter} counter ")),
            "{printed}"
        );
        assert!(
            engine()
                .parse_types(NAME, &printed, &types)
                .unwrap()
                .readings
                .contains(&reading)
        );
    }
}

#[test]
fn earlier_amounts_do_not_count_the_noun_after_for_each() {
    use crate::{
        style,
        tokens::{self, Names},
    };
    let wrong_number = |text| {
        let tokens =
            tokens::tokenize(text, &Names::of(NAME), &engine().grammar.vocabulary).unwrap();
        style::breaches(&tokens, &[])
            .iter()
            .any(|(rule, _, _)| *rule == "counted noun")
    };
    for text in [
        "You may pay {2} for each wage counter on it.",
        "You lose 2 life for each time counter on it.",
        "You gain 3 life for each Treasure token you control.",
        "For each opponent, create two Treasure tokens.",
    ] {
        assert!(!wrong_number(text), "{text}");
    }
    assert!(wrong_number("Put two time counter on it."));
    assert!(wrong_number("Create a Treasure tokens."));
}
