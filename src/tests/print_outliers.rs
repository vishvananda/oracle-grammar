//! What kept a few cards printing for seconds: drafts that name an earlier object as what
//! it is not.
use crate::engine::{Engine, PrintedPowerToughness};
use crate::model::value::{from_value, node};

fn engine() -> &'static Engine {
    crate::test_support::engine()
}

fn drafts(name: &str, types: &[&str], text: &str, beam: usize) -> Vec<String> {
    let types: Vec<String> = types.iter().map(ToString::to_string).collect();
    let parsed = engine().parse_types(name, text, &types).unwrap();
    assert_eq!(parsed.readings.len(), 1, "{text}");
    engine()
        .render(name, &parsed.readings[0], &types, beam)
        .unwrap()
}

#[test]
fn a_spell_is_called_a_spell_before_any_other_noun() {
    let drafts = drafts(
        "Test Whelk",
        &["Creature"],
        "When this creature enters, counter target spell. Put X +1/+1 counters on this creature, where X is that spell's mana value.",
        8,
    );
    let first = |words: &str| drafts.iter().position(|text| text.contains(words));
    let spell = first("that spell's mana value").expect("the spell's own noun prints");
    for other in ["that creature's mana value", "that permanent's mana value"] {
        assert!(first(other).is_none_or(|at| at > spell), "{drafts:#?}");
    }
}

#[test]
fn a_creature_spell_can_still_be_called_that_creature() {
    let drafts = drafts(
        "Test Archaic",
        &["Creature"],
        "Whenever you cast a creature spell, that creature enters with X additional +1/+1 counters on it, where X is the number of colors of mana spent to cast it.",
        8,
    );
    let first = |words: &str| drafts.iter().position(|text| text.contains(words));
    let creature = first("spell, that creature enters with").expect("a creature spell's noun");
    assert!(
        first("spell, that permanent enters with").is_none_or(|at| at > creature),
        "{drafts:#?}"
    );
}

#[test]
fn an_event_subject_goes_by_its_own_type() {
    let drafts = drafts(
        "Test Smith",
        &["Creature"],
        "Whenever an artifact is put into a graveyard from the battlefield, put X +1/+1 counters on this creature, where X is that artifact's mana value.",
        8,
    );
    let named = drafts
        .iter()
        .find(|text| text.contains("where X is that "))
        .expect("a draft names the artifact");
    assert!(named.contains("that artifact's mana value"), "{drafts:#?}");
}

#[test]
fn only_a_sacrifice_makes_a_sacrificed_object() {
    let discard = "Whenever this creature attacks, draw a card, then discard a card. This creature gets +X/+0 until end of turn, where X is the discarded card's mana value.";
    let found = drafts("Test Dragon", &["Creature"], discard, 32);
    assert!(!found.is_empty());
    assert!(
        found.iter().all(|text| !text.contains("sacrificed")),
        "{found:#?}"
    );
    let types = ["Enchantment"];
    let sacrifice = "When this enchantment enters, you may sacrifice a creature. When you do, this enchantment deals damage equal to the sacrificed creature's power to any target.";
    let found = drafts("Test Rite", &types, sacrifice, 32);
    assert!(
        found
            .iter()
            .any(|text| text.contains("the sacrificed creature's power")),
        "{found:#?}"
    );
}

#[test]
fn a_property_is_never_of_it() {
    let found = drafts(
        "Test Shambler",
        &["Creature"],
        "When this creature dies, create X tapped 1/1 green Squirrel creature tokens, where X is this creature's power.",
        32,
    );
    assert!(!found.is_empty());
    assert!(
        found.iter().all(|text| !text.contains("the power of it")),
        "{found:#?}"
    );
}

/// No tree of the draft that prints this card binds, though its text reads back: the tree
/// calls the exiled card by a result that is not in scope.
#[test]
fn a_draft_whose_tree_does_not_bind_is_still_read() {
    let name = "Daredevil, Fearless Fighter";
    let text = "Whenever a source you control deals damage to you, Daredevil deals that much damage to target opponent.\nWhenever Daredevil attacks, exile the top card of your library. Daredevil deals damage to you equal to that card's mana value. You may play it this turn.";
    let creature = from_value(
        &node!({"supertypes":["Legendary"],"card_types":["Creature"],"subtypes":["Human","Hero"],"mana_cost":[{"Generic":2},{"Color":"Red"}],"color_indicator":[],"power_toughness":[3,3],"loyalty":null,"defense":null}),
    )
    .unwrap();
    let context = engine()
        .card_input_context(name, text, &creature, PrintedPowerToughness::Absent)
        .unwrap();
    let parsed = engine().parse_card_with_source(name, text, &context);
    let readings = parsed.unwrap().readings;
    assert_eq!(readings.len(), 1);
    let printed = engine()
        .print_card_keyed_with_source(name, &readings[0], &context, &[])
        .unwrap();
    assert_eq!(printed.as_deref(), Some(text));
}
