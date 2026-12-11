use crate::style::Model;
use crate::tokens::Token;

fn assert_exact_default(name: &str, oracle: &str, card_type: crate::model::mtg_types::CardType) {
    use crate::engine::{PrintedPowerToughness, empty_card_characteristics};

    let engine = crate::test_support::engine();
    let mut characteristics = empty_card_characteristics();
    characteristics.card_types.push(card_type);
    let context = engine
        .card_input_context(
            name,
            oracle,
            &characteristics,
            PrintedPowerToughness::Absent,
        )
        .unwrap();
    let parsed = engine
        .parse_card_with_source(name, oracle, &context)
        .unwrap();
    let [reading] = parsed.readings.as_slice() else {
        panic!("expected one reading for {name}");
    };
    assert_eq!(
        engine
            .print_card_keyed_with_source(name, reading, &context, &[])
            .unwrap()
            .as_deref(),
        Some(oracle),
        "{name}"
    );
}

#[test]
fn default_print_prefers_the_crew_payment_reminder() {
    assert_exact_default(
        "Skybox Ferry",
        "Flying\n\
         Crew 2 (Tap any number of creatures you control with total power 2 or more: \
         This Vehicle becomes an artifact creature until end of turn.)\n\
         Cycling {2} ({2}, Discard this card: Draw a card.)",
        crate::model::mtg_types::CardType::Artifact,
    );
}

#[test]
fn default_print_shares_the_verb_for_controlled_entry_triggers() {
    assert_exact_default(
        "Murasa Pyromancer",
        "Whenever this creature or another Ally you control enters, you may have this creature \
         deal damage to target creature equal to the number of Allies you control.",
        crate::model::mtg_types::CardType::Creature,
    );
}

#[test]
fn default_print_uses_the_full_name_in_commander_eligibility() {
    assert_exact_default(
        "Freyalise, Llanowar's Fury",
        "Freyalise, Llanowar's Fury can be your commander.",
        crate::model::mtg_types::CardType::Planeswalker,
    );
}

#[test]
fn default_print_includes_one_colorless_mana_explanation() {
    assert_exact_default(
        "Hedron Crawler",
        "{T}: Add {C}. ({C} represents colorless mana.)",
        crate::model::mtg_types::CardType::Creature,
    );
}

#[test]
fn default_print_includes_haste_in_the_unearth_reminder() {
    assert_exact_default(
        "Combat Courier",
        "{2}, Sacrifice this creature: Draw a card.\n\
         Unearth {U} ({U}: Return this card from your graveyard to the battlefield. \
         It gains haste. Exile it at the beginning of the next end step or if it would leave \
         the battlefield. Unearth only as a sorcery.)",
        crate::model::mtg_types::CardType::Creature,
    );
}

#[test]
fn default_print_omits_the_haste_sentence_for_noncreature_artifacts() {
    assert_exact_default(
        "Mask of the Jadecrafter",
        "Unearth {2}{G} ({2}{G}: Return this card from your graveyard to the battlefield. \
         Exile it at the beginning of the next end step or if it would leave the battlefield. \
         Unearth only as a sorcery.)",
        crate::model::mtg_types::CardType::Artifact,
    );
}

#[test]
fn default_print_includes_the_full_improvise_reminder() {
    assert_exact_default(
        "Metallic Rebuke",
        "Improvise (Your artifacts can help cast this spell. Each artifact you tap after \
         you're done activating mana abilities pays for {1}.)\n\
         Counter target spell unless its controller pays {3}.",
        crate::model::mtg_types::CardType::Instant,
    );
}

#[test]
fn planeswalker_defaults_use_bare_loyalty_headings_and_replay_bracketed_keys() {
    use crate::display::DisplayPrintLimits;
    use crate::engine::{PrintedPowerToughness, empty_card_characteristics};
    use crate::model::mtg_types::CardType;

    let engine = crate::test_support::engine();
    let name = "Example";
    let bare = "+2: Draw a card.\n−1: You gain 2 life.";
    let bracketed = "[+2]: Draw a card.\n[−1]: You gain 2 life.";
    let mut characteristics = empty_card_characteristics();
    characteristics.card_types.push(CardType::Planeswalker);
    let context = engine
        .card_input_context(name, bare, &characteristics, PrintedPowerToughness::Absent)
        .unwrap();
    let parsed = engine.parse_card_with_source(name, bare, &context).unwrap();
    let reading = &parsed.readings[0];

    assert_eq!(
        engine
            .print_card_keyed_with_source(name, reading, &context, &[])
            .unwrap()
            .as_deref(),
        Some(bare),
    );
    assert_eq!(
        engine
            .print_card_keyed(name, reading, &characteristics, &[])
            .unwrap()
            .as_deref(),
        Some(bare),
    );
    let template = engine
        .print_display(name, reading, &context, &[], DisplayPrintLimits::default())
        .unwrap();
    assert_eq!(template.text, bare);

    let trail = engine
        .card_key_of_with_source(name, reading, &context, bracketed, true)
        .unwrap()
        .unwrap();
    assert_eq!(
        engine
            .print_card_trail_with_source(name, reading, &context, &trail)
            .unwrap()
            .as_deref(),
        Some(bracketed)
    );
}

#[test]
fn default_print_combines_effects_on_the_same_attachment() {
    use crate::engine::{PrintedPowerToughness, empty_card_characteristics};
    use crate::model::mtg_types::CardType;

    let engine = crate::test_support::engine();
    let name = "Sky Tether";
    let oracle = "Enchant creature\nEnchanted creature has defender and loses flying.";
    let split =
        "Enchant creature\nEnchanted creature has defender.\nEnchanted creature loses flying.";
    let mut characteristics = empty_card_characteristics();
    characteristics.card_types.push(CardType::Enchantment);
    let context = engine
        .card_input_context(
            name,
            oracle,
            &characteristics,
            PrintedPowerToughness::Absent,
        )
        .unwrap();
    let parsed = engine
        .parse_card_with_source(name, oracle, &context)
        .unwrap();
    let reading = &parsed.readings[0];

    assert_eq!(
        engine
            .print_card_keyed_with_source(name, reading, &context, &[])
            .unwrap()
            .as_deref(),
        Some(oracle),
    );
    let key = engine
        .card_key_of_with_source(name, reading, &context, split, true)
        .unwrap()
        .unwrap();
    assert_eq!(
        engine
            .print_card_trail_with_source(name, reading, &context, &key)
            .unwrap()
            .as_deref(),
        Some(split),
    );
}

#[test]
fn default_print_verifies_a_kicked_modal_spell_with_a_quantity_clause() {
    use crate::engine::{PrintedPowerToughness, empty_card_characteristics};
    use crate::model::mtg_types::CardType;

    let engine = crate::test_support::engine();
    let name = "Inscription of Abundance";
    let oracle = "Kicker {2}{G}\n\
        Choose one. If this spell was kicked, choose any number instead.\n\
        • Put two +1/+1 counters on target creature.\n\
        • Target player gains X life, where X is the greatest power among creatures they control.\n\
        • Target creature you control fights target creature you don't control.";
    let mut characteristics = empty_card_characteristics();
    characteristics.card_types.push(CardType::Instant);
    let context = engine
        .card_input_context(
            name,
            oracle,
            &characteristics,
            PrintedPowerToughness::Absent,
        )
        .unwrap();
    let parsed = engine
        .parse_card_with_source(name, oracle, &context)
        .unwrap();
    let reading = &parsed.readings[0];
    let printed = engine
        .print_card_keyed_with_source(name, reading, &context, &[])
        .unwrap()
        .unwrap();
    let reparsed = engine
        .parse_card_with_source(name, &printed, &context)
        .unwrap();
    assert!(reparsed.readings.contains(reading));
}

#[test]
fn precomputed_print_weights_keep_backoff_and_learned_scores() {
    let mut model = Model::parse("$ $ x 2\n$ $ x 4\n$ $ y 6\nq x z 8\nq x x 2\n");
    let x = Token::Word("x".into());
    let start = (4.0f32 / 12.0).ln();
    assert_eq!(
        model.score(std::slice::from_ref(&x), true).to_bits(),
        start.to_bits()
    );

    let x_unigram = 2.0 * 0.4f32.ln() + (8.0f32 / 22.0).ln();
    let z_bigram = 0.4f32.ln() + (8.0f32 / 10.0).ln();
    let unseen_then_known = [Token::Mark('!'), x.clone(), Token::Word("z".into())];
    assert_eq!(
        model.score(&unseen_then_known, false).to_bits(),
        (-14.0 + x_unigram + z_bigram).to_bits()
    );

    let tokens = [x];
    let correction = "$ $ x 0.25\n! ! x 0.75\n";
    model.learn_defaults(correction);
    assert_eq!(
        model.score(&tokens, true).to_bits(),
        (start + 0.25).to_bits()
    );
    assert_eq!(
        model.score_for_print(&tokens, true, false).to_bits(),
        start.to_bits()
    );
    let backed_off = [Token::Mark('!'), Token::Mark('!'), tokens[0].clone()];
    assert_eq!(
        model.score(&backed_off, false).to_bits(),
        (-28.0 + (x_unigram + 0.75)).to_bits()
    );

    model.learn(correction);
    assert_eq!(
        model.score_for_print(&tokens, true, false).to_bits(),
        (start + 0.25).to_bits()
    );
}
