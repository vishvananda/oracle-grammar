//! Targets, choices and destinations keep the scope of the written instruction.
use super::reported_reader_corrections::{found, read};
use super::{compositional, node, printed_types};

#[test]
fn milled_cards_are_chosen_together_and_leave_together() {
    let mut a = compositional(
        "Whenever this creature enters or attacks, mill five cards. You may put a creature card and/or a land card from among them into your hand.",
    );
    let steps = &mut a[0]["args"]["body"]["instructions"];
    assert_eq!(steps.as_array().unwrap().len(), 3);
    let choice = &steps[1]["args"]["operation"];
    assert_eq!(choice["kind"], "ChooseObjects");
    assert_eq!(
        choice["args"]["objects"],
        node!({"kind":"Transition","args":{"result":steps[0]["args"]["result"],"phase":"After"}})
    );
    assert_eq!(
        choice["args"]["count"],
        node!({"UpTo":{"kind":"Constant","args":2}})
    );
    assert_eq!(
        choice["args"]["constraints"],
        node!([{"OneForEach":[{"kind":"CardType","args":"Creature"},{"kind":"CardType","args":"Land"}]}])
    );
    let movement = found(steps, "Move");
    assert_eq!(movement.len(), 1);
    assert_eq!(
        movement[0]["objects"],
        node!({"kind":"Selected","args":steps[1]["args"]["result"]})
    );
    steps[1]["args"]["operation"]["args"]["constraints"][0]["OneForEach"][1]["args"] =
        node!("Battle");
    let text = printed_types(&a, &["Creature"]);
    assert!(text.contains("and/or a battle card"), "{text}");
}

#[test]
fn required_targets_apply_separately_to_each_eligible_controller() {
    for (text, players, quantity) in [
        (
            "For each opponent, gain control of target permanent that player controls.",
            "OpponentsOf",
            "Exactly",
        ),
        (
            "When this enchantment enters, for each player, put a contested counter on target land that player controls.",
            "All",
            "Exactly",
        ),
        (
            "For each opponent, gain control of up to one target creature that player controls until end of turn. Untap those creatures. They gain haste until end of turn.",
            "OpponentsOf",
            "UpTo",
        ),
    ] {
        let a = compositional(text);
        let slot = &a[0]["args"]["announcement"]["targets"][0];
        let count = &slot["count"]["PerPlayer"];
        assert_eq!(count["players"]["kind"], players, "{text}");
        assert_eq!(
            count["each"][quantity],
            node!({"kind":"Constant","args":1}),
            "{text}"
        );
    }
}

#[test]
fn the_hand_fallback_applies_to_any_card_still_in_exile() {
    let a = read(
        "The Creation of Avacyn",
        "Enchantment — Saga",
        "{1}{B}{B}",
        "(As this Saga enters and after your draw step, add a lore counter. Sacrifice after III.)\nI — Search your library for a card, exile it face down, then shuffle.\nII — Turn the exiled card face up. If it's a creature card, you lose life equal to its mana value.\nIII — You may put the exiled card onto the battlefield if it's a creature card. If you don't put it onto the battlefield, put it into its owner's hand.",
    );
    let steps = &found(&a, "Triggered")[2]["body"]["instructions"];
    assert_eq!(steps[0]["kind"], "If");
    assert_eq!(
        steps[0]["args"]["condition"]["args"]["filter"]["args"],
        "Creature"
    );
    assert_eq!(
        steps[0]["args"]["then"]["instructions"][0]["kind"],
        "Optional"
    );
    let first = found(&steps[0], "Move");
    assert_eq!(first.len(), 1);
    assert_eq!(steps[1]["kind"], "Effect");
    let fallback = found(&steps[1], "Move")[0];
    assert!(fallback["destination"].get("OwnersHand").is_some());
    assert_eq!(fallback["objects"], first[0]["objects"]);
    assert_eq!(fallback["objects"]["args"]["zone"], "Exile");
}

#[test]
fn choosing_zero_artifacts_keeps_the_tap_and_reflexive_trigger() {
    let a = read(
        "Yotia Declares War",
        "Enchantment — Saga",
        "{1}{R}",
        "Read ahead (Choose a chapter and start with that many lore counters. Add one after your draw step. Skipped chapters don't trigger. Sacrifice after III.)\nI — Create a 0/2 colorless Thopter artifact creature token with flying named Ornithopter.\nII — Tap any number of untapped artifacts you control. When you do, this Saga deals that much damage to target creature or planeswalker.\nIII — Up to one target artifact you control becomes an artifact creature with base power and toughness 4/4 until end of turn.",
    );
    let steps = &found(&a, "Triggered")[1]["body"]["instructions"];
    assert_eq!(steps.as_array().unwrap().len(), 3);
    assert!(found(steps, "Optional").is_empty());
    assert_eq!(found(&steps[0], "ChooseObjects")[0]["count"], "AnyNumber");
    let tap = &steps[1]["args"];
    assert_eq!(tap["operation"]["kind"], "SetTapped");
    let trigger = found(&steps[2], "ReflexiveTrigger")[0];
    assert_eq!(trigger["performed"], tap["result"]);
    assert_eq!(found(trigger, "Transition")[0]["result"], tap["result"]);
}

#[test]
fn up_to_preserves_the_upper_bound_without_requiring_available_cards() {
    let search = read(
        "Fervent Mastery",
        "Sorcery",
        "{3}{R}{R}",
        "You may pay {2}{R}{R} rather than pay this spell's mana cost.\nIf the {2}{R}{R} cost was paid, an opponent discards any number of cards, then draws that many cards.\nSearch your library for up to three cards, put them into your hand, shuffle, then discard three cards at random.",
    );
    let reveal = read(
        "Reap Intellect",
        "Sorcery",
        "{X}{2}{U}{B}",
        "Target opponent reveals their hand. You choose up to X nonland cards from it and exile them. For each card exiled this way, search that player's graveyard, hand, and library for any number of cards with the same name as that card and exile them. Then that player shuffles.",
    );
    let look = read(
        "Discordant Dirge",
        "Enchantment",
        "{3}{B}{B}",
        "At the beginning of your upkeep, you may put a verse counter on this enchantment.\n{B}, Sacrifice this enchantment: Look at target opponent's hand and choose up to X cards from it, where X is the number of verse counters on this enchantment. That player discards those cards.",
    );
    assert_eq!(
        found(&search, "Search")[0]["choices"][0]["count"]["UpTo"],
        node!({"kind":"Constant","args":3})
    );
    assert_eq!(
        found(&reveal, "ChooseObjects")[0]["count"]["UpTo"]["kind"],
        "AnnouncedX"
    );
    assert_eq!(
        found(&look, "ChooseObjects")[0]["count"]["UpTo"]["kind"],
        "CountCounters"
    );
}
