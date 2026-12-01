use crate::engine::{Engine, Refusal, VocabularyHint};
use crate::export;
use crate::model::mtg_types::{SubType, SubtypeDomain};
use crate::model::value::node;
use crate::vocabulary::CustomVocabulary;

#[test]
fn custom_names_parse_and_print_in_their_declared_scope() {
    let mut vocabulary = CustomVocabulary::new();
    vocabulary
        .add_subtype(
            SubtypeDomain::Creature,
            "Aetherwright",
            Some("Aetherwrights"),
        )
        .unwrap();
    vocabulary.add_counter("lumen").unwrap();
    let custom = Engine::load_custom(&vocabulary).unwrap();
    let strict = crate::test_support::engine();
    for (text, spelling, hint) in [
        (
            "At the beginning of your upkeep, put a lumen counter on this artifact.",
            "lumen",
            VocabularyHint::Counter("lumen".into()),
        ),
        (
            "Create a 1/1 white Aetherwright creature token.",
            "Aetherwright",
            VocabularyHint::Subtype {
                spelling: "Aetherwright".into(),
                domain: Some(SubtypeDomain::Creature),
            },
        ),
        (
            "Aetherwrights you control get +1/+1.",
            "Aetherwrights",
            VocabularyHint::Subtype {
                spelling: "Aetherwrights".into(),
                domain: None,
            },
        ),
    ] {
        let name = "Custom vocabulary probe";
        let refusal = strict.parse(name, text).unwrap_err();
        assert!(refusal.to_string().contains(spelling), "{refusal}");
        assert!(
            matches!(refusal, Refusal::NoParse { vocabulary_hint: Some(actual), .. } if actual == hint)
        );
        let parsed = custom.parse(name, text).unwrap();
        assert_eq!(parsed.readings.len(), 1, "{text}");
        let printed = custom
            .print_keyed(name, &parsed.readings[0], &[], &[])
            .unwrap()
            .unwrap();
        assert!(printed.contains(spelling), "{printed}");
        assert_eq!(
            custom.parse(name, &printed).unwrap().readings,
            parsed.readings
        );
        assert!(
            custom
                .parse(name, &format!("{text} Nonsense outside the grammar."))
                .is_err()
        );
    }

    let source = |type_line: &str| {
        node!({"oracle_id":"custom-fixture","name":"Aetherwright example",
               "layout":"normal","type_line":type_line,"power":"1","toughness":"1"})
    };
    let creature = [source("Creature — Human Aetherwright")];
    let strict_source = export::scryfall(&creature).unwrap();
    let diagnostic = strict_source[0].context.as_ref().err().unwrap();
    assert!(diagnostic.contains("Aetherwright") && diagnostic.contains("add_subtype"));
    let faces = export::scryfall_with_vocabulary(&creature, &vocabulary).unwrap();
    let (context, _) = faces[0].context.as_ref().unwrap();
    assert!(
        matches!(&context.subtypes[..], [SubType::Human, SubType::Custom(value)]
                     if value.name == "Aetherwright" && value.domain == SubtypeDomain::Creature)
    );
    let artifact = [source("Artifact — Aetherwright")];
    assert!(
        export::scryfall_with_vocabulary(&artifact, &vocabulary).unwrap()[0]
            .context
            .is_err()
    );
}

#[test]
fn custom_vocabulary_rejects_shadowing_and_unsafe_spellings() {
    let mut vocabulary = CustomVocabulary::new();
    assert!(vocabulary.add_counter("some\"rule").is_err());
    vocabulary.add_counter("charge").unwrap();
    assert!(
        Engine::load_custom(&vocabulary)
            .err()
            .unwrap()
            .contains("shadows")
    );
}

#[test]
fn type_lines_infer_only_a_unique_custom_subtype() {
    let mut vocabulary = CustomVocabulary::new();
    assert!(
        vocabulary
            .infer_type_line("Artifact Creature — Aetherwright")
            .is_err()
    );
    vocabulary
        .infer_type_line("Creature — Human Aetherwright")
        .unwrap();
    let parsed = export::scryfall_with_vocabulary(
        &[
            node!({"oracle_id":"custom-fixture","name":"Probe","layout":"normal",
                 "type_line":"Creature — Aetherwright","power":"1","toughness":"1"}),
        ],
        &vocabulary,
    )
    .unwrap();
    assert!(
        matches!(&parsed[0].context.as_ref().unwrap().0.subtypes[..],
                     [SubType::Custom(subtype)] if subtype.name == "Aetherwright")
    );
    assert!(CustomVocabulary::from_json(&br#"{"counters":["lumen"]}"#[..]).is_ok());
}
