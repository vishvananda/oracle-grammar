//! A later instruction can inherit a player, an excluded object or a duration.
use super::*;

#[test]
fn they_create_tokens_for_the_destroyed_targets_controller() {
    let name = "Vraska, the Cutting Glare";
    let oracle = "Deathtouch\n\
        When Vraska enters, if you control six or more lands, destroy target permanent an opponent \
        controls. They create a Treasure token. (It's an artifact with \"{T}, Sacrifice this token: \
        Add one mana of any color.\")";
    let (reading, context) = reported_reader_corrections::exported(
        name,
        "Legendary Creature — Gorgon Assassin",
        "{B}{B}{G}",
        oracle,
    );
    let trigger = &reading.abilities[1]["args"]["ability"];
    let instructions = &trigger["args"]["body"]["instructions"];
    let target = &instructions[0]["args"]["operation"]["args"]["objects"]["args"];
    assert_eq!(target["kind"], "Target");
    let create = &instructions[1]["args"]["operation"];
    assert_eq!(create["kind"], "CreateTokens");
    assert_eq!(
        create["args"]["players"],
        node!({"kind":"One","args":{"kind":"ControllerOf","args":target}})
    );
    assert_eq!(
        engine()
            .print_card_keyed_with_source(name, &reading, &context, &[])
            .unwrap()
            .as_deref(),
        Some(oracle)
    );
}

#[test]
fn a_controller_clause_does_not_force_a_pronoun_in_the_next_sentence() {
    for text in [
        "Tap all creatures target player controls. Those creatures don't untap during that player's next untap step.",
        "Destroy all creatures target player controls. For each creature that died this way, that player creates two 1/1 red Goblin creature tokens.",
    ] {
        assert_eq!(printed_types(&compositional(text), &["Sorcery"]), text);
    }
}

#[test]
fn conditional_counter_placement_excludes_the_original_target() {
    let frame = compositional(
        "Put a +1/+1 counter on target creature you control. If this spell was cast from a \
         graveyard, also put a +1/+1 counter on each other creature you control.",
    );
    let body = &frame[0]["args"]["body"]["instructions"];
    let initial = &body[0]["args"]["operation"]["args"]["placements"][0];
    let target = &initial["recipients"]["args"]["args"];
    assert_eq!(target["kind"], "Target");
    let then = &body[1]["args"]["then"]["instructions"][0]["args"]["operation"];
    let recipients = &then["args"]["placements"][0]["recipients"]["args"];
    let filter = &recipients["args"]["filter"];
    assert!(
        filter["args"]
            .as_array()
            .unwrap()
            .contains(&node!({"kind":"Not","args":{"kind":"SameObject","args":target}}))
    );
    printed_types(&frame, &["Sorcery"]);
}

#[test]
fn leading_duration_extends_through_and_but_stops_at_a_period() {
    for (join, second) in [
        (" and creatures", "EndOfTurn"),
        (". Creatures", "Indefinite"),
    ] {
        let text = format!(
            "Whenever this creature attacks, until end of turn, this creature gets +1/+0{join} you control gain trample."
        );
        let frame = compositional(&text);
        let body = &frame[0]["args"]["body"]["instructions"];
        assert_eq!(body.as_array().unwrap().len(), 2);
        for (index, duration) in ["EndOfTurn", second].iter().enumerate() {
            let op = &body[index]["args"]["operation"];
            assert_eq!(op["kind"], "CreateContinuousEffect");
            assert_eq!(op["args"]["duration"], *duration);
        }
        assert!(
            engine()
                .renders_to("Context example", &frame, &text)
                .unwrap()
        );
        printed_types(&frame, &["Creature"]);
    }
}
