//! Verbs and possessives in the person of the player who acts.
use super::*;

fn read(text: &str) -> Vec<Value> {
    engine()
        .parse("Context example", text)
        .map(|parsed| parsed.readings)
        .unwrap_or_default()
}

/// Each verb is offered in every person, so a sentence that reads of "each player" reads of
/// "they" as well.
#[test]
fn they_take_every_verb_that_a_single_player_does() {
    for (one, they) in [
        ("discovers 3", "discover 3"),
        ("discards their hand", "discard their hand"),
        (
            "discards all the cards in their hand",
            "discard all the cards in their hand",
        ),
        (
            "sacrifices a creature of their choice",
            "sacrifice a creature of their choice",
        ),
        ("shuffles their library", "shuffle their library"),
        ("chooses a number", "choose a number"),
        ("loses all but 1 life", "lose all but 1 life"),
    ] {
        let first = "Target player draws a card.";
        let named = read(&format!("{first} Then that player {one}."));
        assert_eq!(named.len(), 1, "{one}");
        assert_eq!(read(&format!("{first} Then they {they}.")), named, "{they}");
        // The verb of one person is never read of the other.
        assert!(
            read(&format!("{first} Then they {one}.")).is_empty(),
            "{one}"
        );
        assert!(
            read(&format!("{first} Then that player {they}.")).is_empty(),
            "{they}"
        );
    }
}

/// "Their" is not "your", whichever of them the verb form would allow.
#[test]
fn a_possessive_agrees_with_its_subject() {
    for text in [
        "Target player draws a card. Then they discard your hand.",
        "Target player draws a card. Then they discard all the cards in your hand.",
        "Discard their hand.",
        "Sacrifice a creature of their choice.",
        "You shuffle their library.",
        "Target player may discard your hand.",
    ] {
        assert!(read(text).is_empty(), "{text}");
    }
    assert_eq!(read("Discard your hand.").len(), 1);
}

/// They keep acting until another subject is named, so "then draw a card" can be theirs.
#[test]
fn they_keep_acting_in_the_next_verb() {
    let one =
        read("Target player draws a card. Then that player mills two cards, then draws a card.");
    assert_eq!(one.len(), 1);
    let they = read("Target player draws a card. Then they mill two cards, then draw a card.");
    assert!(they.contains(&one[0]), "{they:?}");
}

#[test]
fn an_event_verb_agrees_with_its_player() {
    for (you, they) in [
        ("win a clash", "wins a clash"),
        (
            "claim the prize of an Attraction",
            "claims the prize of an Attraction",
        ),
        ("search your library", "searches their library"),
    ] {
        let event = |who: &str, verb: &str| read(&format!("Whenever {who} {verb}, draw a card."));
        assert_eq!(event("you", you).len(), 1, "{you}");
        assert_eq!(event("an opponent", they).len(), 1, "{they}");
        assert!(event("you", they).is_empty(), "{they}");
        assert!(event("an opponent", you).is_empty(), "{you}");
    }
}

/// What a player may do takes their verbs, but a sacrifice they may make is one payment.
#[test]
fn a_player_may_shuffle_their_library_or_pay_with_a_sacrifice() {
    assert_eq!(read("Target player may shuffle their library.").len(), 1);
    let offer = "That creature's controller may sacrifice a land of their choice.";
    let read = read(&format!(
        "Target creature gains shroud until end of turn. {offer}"
    ));
    assert_eq!(read.len(), 1);
    assert!(read[0].to_string().contains("PayCost"), "{}", read[0]);
}

/// An Aura names its host's stats as Equipment does.
#[test]
fn an_attached_creature_has_a_possessive() {
    for host in ["enchanted", "equipped"] {
        let text = format!("{{1}}: You gain life equal to {host} creature's power.");
        assert_eq!(read(&text).len(), 1, "{text}");
    }
}
