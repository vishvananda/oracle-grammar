//! "Reveal cards from the top of your library until you reveal a land card. Put that card onto
//! the battlefield and the rest on the bottom of your library in a random order" is read from its
//! choices: who reveals, what ends it, where the found cards go, and what becomes of the rest.
//! Most sentences here are on no card.
use crate::model::value::{Value, node, to_value};

fn readings(text: &str) -> Vec<Value> {
    let types = ["Sorcery".to_string()];
    let engine = crate::test_support::engine();
    engine
        .parse_types("Test Search", text, &types)
        .map(|parsed| {
            parsed
                .readings
                .iter()
                .map(|r| to_value(r).unwrap())
                .collect()
        })
        .unwrap_or_default()
}

/// The operations of the one reading, inside "each player" when it says so.
fn operations(text: &str) -> Vec<Value> {
    let read = readings(text);
    assert_eq!(read.len(), 1, "{text}");
    let mut body = read[0][0]["args"]["body"]["instructions"].clone();
    if body[0]["kind"] == "ForEachPlayer" {
        body = body[0]["args"]["body"]["instructions"].clone();
    }
    body.as_array()
        .unwrap()
        .iter()
        .map(|step| step["args"]["operation"].clone())
        .collect()
}

/// Who reveals, how they are named, their verbs, and whose library it is.
const WHO: [(&str, &str, &str, &str, &str); 3] = [
    ("AbilityController", "Reveal", "you reveal", "Put", "your"),
    (
        "Target",
        "Target player reveals",
        "they reveal",
        "That player puts",
        "their",
    ),
    (
        "Bound",
        "Each player reveals",
        "they reveal",
        "Each player puts",
        "their",
    ),
];

#[test]
fn who_what_ends_it_and_both_destinations_are_chosen_apart() {
    for (kind, head, until, put, whose) in WHO {
        for (stop, again, count) in [
            ("a land card", "that card", 1),
            ("an artifact card", "that card", 1),
            ("three creature cards", "those cards", 3),
        ] {
            for (to, zone) in [
                ("onto the battlefield tapped".to_string(), "Battlefield"),
                (format!("into {whose} hand"), "OwnersHand"),
            ] {
                for (rest, made) in [
                    (
                        format!("on the bottom of {whose} library in a random order"),
                        "ReorderLibrary",
                    ),
                    (format!("into {whose} graveyard"), "Move"),
                ] {
                    let text = format!(
                        "{head} cards from the top of {whose} library until {until} {stop}. \
                         {put} {again} {to} and the rest {rest}."
                    );
                    let made_of = operations(&text);
                    assert_eq!(made_of.len(), 3, "{text}");
                    let reveal = &made_of[0]["args"];
                    assert_eq!(made_of[0]["kind"], "RevealUntil", "{text}");
                    assert_eq!(reveal["library"]["kind"], *kind, "{text}");
                    assert_eq!(reveal["count"]["args"], node!(count), "{text}");
                    let found = &made_of[1]["args"];
                    assert_eq!(
                        found["objects"]["args"]["filter"], reveal["filter"],
                        "{text}"
                    );
                    assert!(found["destination"].get(zone).is_some(), "{text}");
                    assert_eq!(made_of[2]["kind"], made, "{text}");
                }
            }
        }
    }
}

#[test]
fn the_cards_named_again_are_the_ones_that_ended_the_reveal() {
    let rest = "and the rest on the bottom of your library in a random order.";
    let head = "Reveal cards from the top of your library until you reveal";
    for (stop, again) in [
        ("a land card", "those cards"),
        ("two land cards", "that card"),
        ("two land cards", "those creature cards"),
        ("a creature card", "the land card"),
    ] {
        let text = format!("{head} {stop}. Put {again} into your hand {rest}");
        assert!(readings(&text).is_empty(), "{text}");
    }
    let theirs = "Target player reveals cards from the top of their library until they reveal \
                  a land card. That player puts that card into your hand and the rest into \
                  their graveyard.";
    assert!(readings(theirs).is_empty(), "{theirs}");
}

#[test]
fn a_rest_keeps_its_cards_when_another_sentence_follows() {
    let made_of = operations(
        "Reveal cards from the top of your library until you reveal an artifact card. Put that \
         card onto the battlefield and the rest on the bottom of your library in a random order. \
         Test Search deals damage to you equal to the number of cards revealed this way.",
    );
    let left = &made_of[2]["args"]["objects"]["args"]["objects"]["args"];
    let moved = &left["excluding"]["args"][0]["args"];
    assert_eq!(left["objects"]["args"], node!(0));
    assert_eq!(moved["result"], node!(1));
    assert_eq!(made_of[3]["args"]["amount"]["args"]["args"], node!(0));
}

#[test]
fn a_trigger_on_casting_its_own_spell_uses_that_spells_x() {
    let read = readings(
        "When you cast this spell, reveal cards from the top of your library until you reveal X \
         creature cards. Put those cards into your hand and the rest into your graveyard.",
    );
    assert_eq!(read.len(), 1);
    let ability = &read[0][0]["args"]["ability"]["args"];
    let reveal = &ability["body"]["instructions"][0]["args"]["operation"]["args"];
    assert_eq!(reveal["count"]["args"]["property"], "SpellX");
    assert_eq!(reveal["count"]["args"]["object"]["kind"], "Source");
}

#[test]
fn the_creature_asked_about_is_the_one_that_arrived() {
    let read = readings(
        "When this creature deals combat damage to a player, sacrifice it. If you do, reveal \
         cards from the top of your library until you reveal a creature card. Put that card onto \
         the battlefield, then shuffle the rest into your library. If that creature is a Demon, \
         it deals damage equal to its power to each opponent.",
    );
    assert_eq!(read.len(), 1);
    let body = &read[0][0]["args"]["body"]["instructions"];
    let asked = body[1]["args"]["then"]["instructions"][3]["args"]["condition"].to_string();
    assert!(asked.contains("Transition"), "{asked}");
}

#[test]
fn half_a_spells_x_is_not_written_as_an_x_of_its_own() {
    let text = "When you cast this spell, you gain half X life and draw half X cards. Round down \
                each time.";
    let types = ["Creature".to_string()];
    let engine = crate::test_support::engine();
    let read = engine.parse_types("Test Search", text, &types).unwrap();
    assert_eq!(read.readings.len(), 1);
    let printed = engine
        .render("Test Search", &read.readings[0], &types, 8)
        .unwrap();
    assert!(!printed.is_empty());
    assert!(
        printed.iter().all(|text| !text.contains("X is half X")),
        "{printed:?}"
    );
}

#[test]
fn after_a_reveal_that_card_is_the_one_revealed() {
    let found = "When Test Search enters, reveal cards from the top of your library until you \
                 reveal a creature card. You may put that card onto the battlefield. Then shuffle.";
    let types = ["Creature".to_string()];
    let engine = crate::test_support::engine();
    let read = engine.parse_types("Test Search", found, &types).unwrap();
    assert_eq!(read.readings.len(), 1);
    assert!(
        !to_value(&read.readings[0])
            .unwrap()
            .to_string()
            .contains("EventDestination")
    );
    for text in [
        "Reveal cards from the top of your library until you reveal a land card. Put it into your \
         graveyard, then shuffle.",
        "Reveal cards from the top of your library until you reveal a land card. Put that card \
         onto the battlefield, then shuffle.",
    ] {
        assert_eq!(
            operations(text)[1]["args"]["objects"]["kind"],
            "Matching",
            "{text}"
        );
    }
    // The creature that entered is on the battlefield already.
    let there = "When Test Search enters, mill a card. You may put that card onto the battlefield.";
    assert!(engine.parse_types("Test Search", there, &types).is_err());
}

#[test]
fn a_shared_card_type_needs_a_permanent_to_share_it_with() {
    let rest = "reveal cards from the top of your library until you reveal a card that shares a \
                card type with that permanent. Put that card onto the battlefield and the rest on \
                the bottom of your library in a random order.";
    let capital = rest.replacen('r', "R", 1);
    assert!(readings(&capital).is_empty());
    let named = format!("Put target permanent you own on the bottom of your library. {capital}");
    assert_eq!(readings(&named).len(), 1);
}

#[test]
fn cards_named_again_with_their_own_noun_need_not_be_what_was_looked_for() {
    let text = "Reveal cards from the top of your library until you reveal three nonland cards. \
                Put the noncreature cards revealed this way into your hand, then put the rest of \
                the revealed cards on the bottom of your library in any order.";
    let steps = operations(text);
    assert_ne!(
        steps[0]["args"]["filter"],
        steps[1]["args"]["objects"]["args"]["filter"]
    );
}

#[test]
fn those_lands_are_the_ones_put_onto_the_battlefield_and_not_the_rest() {
    let two = "Reveal cards from the top of your library until you reveal two land cards. Put \
               those land cards onto the battlefield and the rest on the bottom of your library \
               in a random order.";
    let later = "at the beginning of your next end step.";
    let steps = operations(&format!("{two} Sacrifice those lands {later}"));
    let sacrifice = &steps[3]["args"]["body"]["instructions"][0]["args"]["operation"];
    assert_eq!(
        sacrifice["args"]["objects"],
        node!({"kind": "Transition", "args": {"result": 1, "phase": "After"}})
    );
    assert!(readings(&format!("{two} Sacrifice those creatures {later}")).is_empty());
    let one = two
        .replace("two land cards", "a land card")
        .replace("those land cards", "that card");
    assert!(readings(&format!("{one} Sacrifice those lands {later}")).is_empty());
}
