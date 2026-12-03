//! Vizier's custom Oracle spellings and the referents they establish.
use super::*;
use crate::engine::CardReading;
use crate::model::{ir::Characteristics, mtg_types::CardType};

const NAME: &str = "Example";

fn context(card_type: CardType) -> Characteristics {
    Characteristics {
        card_types: vec![card_type],
        supertypes: Vec::new(),
        subtypes: Vec::new(),
        mana_cost: None,
        color_indicator: Vec::new(),
        power_toughness: None,
        loyalty: None,
        defense: None,
    }
}

fn reading(text: &str, context: &Characteristics) -> CardReading {
    let mut readings = engine()
        .parse_card(NAME, text, context)
        .unwrap_or_else(|error| panic!("{text}: {error:?}"))
        .readings;
    assert_eq!(readings.len(), 1, "{text}");
    readings.pop().unwrap()
}

fn exact(text: &str, context: &Characteristics) -> CardReading {
    let reading = reading(text, context);
    let key = engine()
        .card_key_of(NAME, &reading, context, text, true)
        .unwrap()
        .unwrap_or_else(|| panic!("missing print trail for {text}"));
    assert_eq!(
        engine()
            .print_card_trail(NAME, &reading, context, &key)
            .unwrap()
            .as_deref(),
        Some(text)
    );
    reading
}

#[test]
fn title_case_keyword_lists_retain_reminders() {
    let context = context(CardType::Creature);
    let convoke = "Convoke (Your creatures can help cast this spell. Each creature you tap while casting this spell pays for {1} or one mana of that creature's color.)";
    for (joined, lines) in [
        (
            format!("Flash, {convoke}, Double strike"),
            format!("Flash\n{convoke}\nDouble strike"),
        ),
        ("Menace, Daybound".into(), "Menace\nDaybound".into()),
    ] {
        assert_eq!(exact(&joined, &context), reading(&lines, &context));
    }
}

#[test]
fn enchant_and_requires_one_permanent_matching_both_nouns() {
    let context = context(CardType::Enchantment);
    for nouns in [("creature", "Vehicle"), ("artifact", "creature")] {
        for (join, kind) in [("and", "AllOf"), ("or", "AnyOf")] {
            let text = format!("Enchant {} {join} {}", nouns.0, nouns.1);
            let read = exact(&text, &context);
            let filter = &read.abilities[0]["args"]["hosts"]["Permanents"];
            assert_eq!(filter["kind"], kind);
            assert_eq!(filter["args"].as_array().unwrap().len(), 2);
        }
    }
}

#[test]
fn battalion_pronoun_names_the_source_among_the_attackers() {
    let context = context(CardType::Creature);
    let text = "Battalion — Whenever this creature and at least two other creatures attack, put two +1/+1 counters on it.";
    let explicit = text.replace("on it.", "on this creature.");
    let read = exact(text, &context);
    assert_eq!(read, reading(&explicit, &context));
    let placement = &read.abilities[0]["args"]["ability"]["args"]["body"]["instructions"][0]["args"]
        ["operation"]["args"]["placements"][0];
    assert_eq!(
        placement["recipients"],
        node!({"kind":"Objects","args":{"kind":"One","args":{"kind":"Source"}}})
    );
}

#[test]
fn demonstratives_keep_their_antecedents() {
    let sorcery = context(CardType::Sorcery);
    let destroy = "Destroy target artifact with mana value X. It can't be regenerated. Example deals X damage to that artifact's controller.";
    exact(destroy, &sorcery);
    for noun in ["creature", "land"] {
        let text = destroy.replace("that artifact's", &format!("that {noun}'s"));
        assert!(
            engine().parse_card(NAME, &text, &sorcery).is_err(),
            "{text}"
        );
    }

    for (kind, text, accepted, missing) in [
        (
            CardType::Artifact,
            "{1}, Sacrifice this artifact: Target creature gets +2/+2 until end of turn.",
            "this artifact",
            "that artifact",
        ),
        (
            CardType::Creature,
            "At the beginning of your end step, it becomes prepared.",
            "it becomes",
            "that creature becomes",
        ),
    ] {
        let context = context(kind);
        exact(text, &context);
        let missing = text.replace(accepted, missing);
        assert!(
            engine().parse_card(NAME, &missing, &context).is_err(),
            "{missing}"
        );
    }
}

#[test]
fn aura_conversion_checks_the_printed_source_type() {
    let text = "{G}, {T}: This creature loses this ability and becomes an Aura enchantment with enchant creature. Attach it to target creature. You may pay {G} to end this effect.";
    let artifact = text.replace("This creature", "This artifact");
    let creature_type = context(CardType::Creature);
    exact(text, &creature_type);
    exact(&artifact, &context(CardType::Artifact));
    assert!(
        engine()
            .parse_card(NAME, &artifact, &creature_type)
            .is_err()
    );
}

#[test]
fn an_auras_explicit_host_must_be_enchanted_in_each_scope() {
    let context = context(CardType::Enchantment);
    for text in [
        "Enchant creature\nEnchanted creature gets +0/+2 and has flying.",
        "Enchant land\n{1}: Destroy enchanted land.",
        "Enchant artifact or enchantment\nAt the beginning of your upkeep, choose one —\n• Destroy enchanted permanent.\n• You gain 2 life.",
    ] {
        reading(text, &context);
        let equipped = text
            .replace("enchanted", "equipped")
            .replace("Enchanted", "Equipped");
        assert!(
            engine().parse_card(NAME, &equipped, &context).is_err(),
            "{equipped}"
        );
    }
}

#[test]
fn next_step_activations_keep_the_scheduled_boundary() {
    let context = context(CardType::Artifact);
    for (words, point) in [
        ("draw step", "DrawStepBegins"),
        ("end of combat step", "CombatEnds"),
        ("end step", "EndStepBegins"),
    ] {
        let at = format!("at the beginning of the next {words}");
        for clause in [
            format!("Destroy this artifact {at}."),
            format!("At{}, destroy this artifact.", &at[2..]),
        ] {
            let text = format!("{{2}}: This artifact deals 3 damage to any target. {clause}");
            let read = exact(&text, &context);
            let delayed =
                &read.abilities[0]["args"]["body"]["instructions"][1]["args"]["operation"];
            assert_eq!(delayed["kind"], "CreateDelayedTrigger");
            assert_eq!(delayed["args"]["event"]["Turn"]["point"], point);
            assert_eq!(delayed["args"]["event"]["Turn"]["players"]["kind"], "All");
        }
    }
}

#[test]
fn older_dungeon_lists_keep_optional_and_mandatory_payments_distinct() {
    let context = context(CardType::Sorcery);
    let optional = exact(
        "Each player loses 2 life unless they sacrifice an artifact, a creature, or a land.",
        &context,
    );
    assert_eq!(
        optional,
        reading(
            "Each player loses 2 life unless they sacrifice a creature, artifact, or land of their choice.",
            &context,
        )
    );
    for (text, first_type) in [
        (
            "Discard a card and sacrifice an artifact, a creature, and a land.",
            "Artifact",
        ),
        (
            "Discard a card and sacrifice a creature, an artifact, and a land.",
            "Creature",
        ),
    ] {
        let read = exact(text, &context);
        let instructions = &read.abilities[0]["args"]["body"]["instructions"];
        let choice = &instructions[1]["args"]["operation"];
        assert_eq!(choice["kind"], "ChooseObjects");
        let constraints = &choice["args"]["constraints"][0]["OneForEach"];
        assert_eq!(constraints.as_array().unwrap().len(), 3);
        assert_eq!(constraints[0]["args"], first_type);
        assert_eq!(instructions[2]["args"]["operation"]["kind"], "Sacrifice");
    }
}

#[test]
fn an_and_list_still_names_a_union_in_a_graveyard_population() {
    let text = "Return all artifact and enchantment cards from all graveyards to the battlefield under their owners' control. (Auras with nothing to enchant remain in graveyards.)";
    let read = reading(text, &context(CardType::Sorcery));
    let instruction = &read.abilities[0]["args"]["ability"]["args"]["body"]["instructions"][0];
    let filter = &instruction["args"]["operation"]["args"]["objects"]["args"]["filter"];
    assert_eq!(filter["kind"], "AnyOf");
}
