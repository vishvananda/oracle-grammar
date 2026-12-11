use crate::{engine::Engine, tokens::Token};

#[test]
fn rule_usage_intersects_equal_derivations_and_preserves_each_reading() {
    let engine = Engine::load_with(&[(
        "rule_usage_test".into(),
        r#"usage_root ::= usage_red_one | usage_red_two | usage_blue

/* @sem ManaColor::Red */
usage_red_one ::= "blue"

/* @sem ManaColor::Red */
usage_red_two ::= "blue"

/* @sem ManaColor::Blue */
usage_blue ::= "blue""#
            .into(),
    )])
    .unwrap();
    let grammar = &engine.grammar;
    let source = [Token::Word("blue".into())];
    let (readings, usage, _, _) = engine
        .trace_rule_usage(
            grammar.names["usage_root"],
            &source,
            &Default::default(),
            1000,
            |value, _| Ok(vec![value.clone()]),
        )
        .unwrap();
    assert_eq!(readings.len(), 2);
    let usage = usage.names(grammar);
    assert_eq!(
        usage.observed,
        ["usage_blue", "usage_red_one", "usage_red_two", "usage_root"]
    );
    assert_eq!(usage.required, ["usage_blue", "usage_root"]);
}
