//! "Exile the top two cards of your library. Until end of turn, you may cast red spells from
//! among them without paying their mana costs" is read from its choices: how long, what may be
//! done, with which cards, and at what cost. Most sentences here are on no card.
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

/// The permission that follows "Exile the top two cards of your library."
fn permission(text: &str) -> Value {
    let read = readings(&format!("Exile the top two cards of your library. {text}"));
    assert_eq!(read.len(), 1, "{text}");
    read[0][0]["args"]["body"]["instructions"][1]["args"]["operation"]["args"].clone()
}

fn rule(changes: &Value, at: usize) -> &Value {
    &changes[at]["args"]["PlayPermission"]
}

/// What the text says, the action it allows, and whether lands come apart from spells.
const USES: [(&str, &str, bool); 4] = [
    ("play those cards", "Either", false),
    ("play cards exiled this way", "Either", false),
    ("cast red spells from among them", "CastSpell", false),
    (
        "play lands and cast red spells from among those cards",
        "CastSpell",
        true,
    ),
];

#[test]
fn how_long_what_and_at_what_cost_are_chosen_apart() {
    for (said, action, lands) in USES {
        for (after, cost, spend) in [
            ("", Value::Null, Value::Null),
            (
                " without paying their mana costs",
                node!("Free"),
                Value::Null,
            ),
            (
                ", and mana of any type can be spent to cast those spells",
                node!("Normal"),
                node!("AnyType"),
            ),
        ] {
            let first = permission(&format!("Until end of turn, you may {said}{after}."));
            let last = permission(&format!("You may {said} until end of turn{after}."));
            assert_eq!(first, last, "{said}{after}");
            let used = rule(&first["changes"], usize::from(lands));
            assert_eq!(used["action"], action, "{said}{after}");
            assert_eq!(used["terms"]["cost"], cost, "{said}{after}");
            assert_eq!(used["terms"]["spend_as"], spend, "{said}{after}");
            if lands {
                let land = rule(&first["changes"], 0);
                assert_eq!(land["action"], "PlayLand");
                assert_eq!(land["terms"], Value::Null, "a land has no mana cost");
            }
        }
    }
}

#[test]
fn a_permission_can_last_while_the_cards_stay_exiled() {
    let whole = permission("You may play them for as long as they remain exiled.");
    assert!(whole["duration"].to_string().contains("WhileAnyExiled"));
}

#[test]
fn a_closing_condition_holds_for_as_long_as_the_permission_does() {
    let text = "Look at the top two cards of your library and exile them face down. For as long \
                as they remain exiled, you may play them if you control a Wizard.";
    let read = readings(text);
    assert_eq!(read.len(), 1);
    assert!(!read[0].to_string().contains("\"If\""));
}

#[test]
fn cards_left_elsewhere_are_not_played_from_exile() {
    let said = "You may play those cards this turn.";
    for step in [
        "Put the top two cards of your library into your graveyard",
        "Discard two cards",
        "Return two target creature cards from your graveyard to your hand",
    ] {
        assert!(readings(&format!("{step}. {said}")).is_empty(), "{step}");
    }
    // The emblem's ability counts its own steps, so its first is not the spell's first.
    let emblem = "You get an emblem with \"Whenever you cast a red spell, this emblem deals 2 \
                  damage to any target.\"";
    let step = "Put the top two cards of your library into your graveyard";
    assert!(readings(&format!("{step}. {said} {emblem}")).is_empty());
    assert_eq!(
        readings(&format!("Exile two target creatures. {said}")).len(),
        1
    );
}

#[test]
fn one_card_is_not_them() {
    let text = "Exile the top two cards of your library. Until end of turn, you may play that \
                cards.";
    assert!(readings(text).is_empty());
}

#[test]
fn sentences_print_and_read_back() {
    let types = ["Sorcery".to_string()];
    let engine = crate::test_support::engine();
    for (said, ..) in USES {
        for after in ["", " without paying their mana costs"] {
            let text = format!(
                "Exile the top two cards of your library. Until end of turn, you may {said}{after}."
            );
            let read = engine.parse_types("Test Search", &text, &types).unwrap();
            let printed = engine
                .render("Test Search", &read.readings[0], &types, 8)
                .unwrap();
            assert!(!printed.is_empty(), "{text}");
        }
    }
}
