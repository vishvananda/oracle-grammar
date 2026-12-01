use crate::engine::Engine;
use crate::test_support::engine;

#[test]
fn full_table_preserves_rule_ids_and_verified_printing() {
    let source = engine();
    let table = source.compile_full().expect("compile full grammar");
    let compiled = Engine::from_compiled_reader(table.as_slice()).expect("load full table");

    assert_eq!(compiled.rule_count(), source.rule_count());
    assert_eq!(compiled.grammar.names, source.grammar.names);
    assert_eq!(compiled.grammar.fingerprint, source.grammar.fingerprint);
    assert_eq!(
        compiled.grammar.presentation_labels,
        source.grammar.presentation_labels,
    );
    #[cfg(feature = "cli")]
    assert_eq!(compiled.grammar.input_sha256, source.grammar.input_sha256);

    let name = "Compiled Draw";
    let text = "Draw a card.";
    let original = source.parse(name, text).expect("source reading");
    let parsed = compiled.parse(name, text).expect("compiled reading");
    assert_eq!(parsed.readings, original.readings);
    assert_eq!(
        compiled
            .parse(name, "Draw two cards.")
            .expect("edited reading")
            .readings,
        source
            .parse(name, "Draw two cards.")
            .expect("source edited reading")
            .readings,
    );
    for reading in &original.readings {
        let trail = source
            .trail_of(name, reading, text)
            .expect("generate spelling trail")
            .expect("source spelling trail");
        assert_eq!(
            compiled
                .trail_of(name, reading, text)
                .expect("replay trail"),
            Some(trail),
        );
        assert_eq!(
            compiled
                .print_keyed(name, reading, &[], &[])
                .expect("verified print"),
            Some(text.to_owned()),
        );
    }
}
