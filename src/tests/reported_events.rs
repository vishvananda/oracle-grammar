//! An event's participants and timing are independent of its effects.
use super::reported_reader_corrections::{found, read};
use super::{compositional, node, validate_abilities};

#[test]
fn the_exit_replacement_outlasts_the_turn_and_tracks_the_arrival() {
    let a = read(
        "From the Catacombs",
        "Sorcery",
        "{3}{B}{B}",
        "Put target creature card from a graveyard onto the battlefield under your control with a corpse counter on it. You take the initiative. If that creature would leave the battlefield, exile it instead of putting it anywhere else.\nEscape—{3}{B}{B}, Exile five other cards from your graveyard. (You may cast this card from your graveyard for its escape cost.)",
    );
    let replacement = found(&a, "CreateReplacement")[0];
    let arrival = &replacement["event"]["Object"]["objects"]["args"];
    let effect = found(&a, "Effect")[0];
    assert_eq!(effect["operation"]["kind"], "Move");
    assert_eq!(
        arrival,
        &node!({"kind":"Result","args":{"result":effect["result"],"phase":"After","index":0}})
    );
    assert_eq!(&replacement["duration"]["WhileOnBattlefield"], arrival);
    assert_eq!(replacement["limit"], "UntilExpired");
}

#[test]
fn shuffle_participants_can_refer_to_the_causing_stack_object_only_in_scope() {
    let mut a = compositional(
        "Whenever a spell or ability causes its controller to shuffle their library, that player puts a card from their hand on top of their library.",
    );
    let event = &mut a[0]["args"]["event"];
    let shuffle = &event["Caused"]["event"];
    assert_eq!(
        shuffle["Player"]["players"],
        node!({"kind":"One","args":{"kind":"ControllerOf","args":{"kind":"EventStackObject"}}})
    );
    *event = shuffle.clone();
    assert!(validate_abilities(&a).is_err());

    let b = compositional(
        "Whenever a spell or ability causes a player to shuffle their library, this artifact deals 2 damage to that player.",
    );
    assert_eq!(
        b[0]["args"]["event"]["Caused"]["event"]["Player"]["players"]["kind"],
        "All"
    );
}

#[test]
fn a_creature_that_was_blocked_is_the_attacker() {
    let a = compositional("When this creature dies, if it was blocked this turn, you gain 4 life.");
    let test = &a[0]["args"]["intervening_if"]["args"];
    assert_eq!(test["object"]["kind"], "Source");
    let history = found(&test["filter"], "EventHistory")[0];
    assert_eq!(history["event"]["Object"]["event"], "BecomesBlocked");
    assert_eq!(
        history["event"]["Object"]["objects"]["args"]["kind"],
        "Candidate"
    );
    assert_eq!(history["window"], "ThisTurn");

    let b = compositional(
        "When this creature blocks, at end of combat, destroy it and all creatures it blocked this turn.",
    );
    let history = found(&b, "EventHistory")[0];
    let pair = &history["event"]["Pair"];
    assert_eq!(pair["event"], "BecomesBlockedBy");
    assert_eq!(pair["objects"]["args"]["kind"], "Candidate");
    assert_eq!(pair["others"]["args"]["kind"], "EventSubject");
    assert_eq!(history["window"], "ThisTurn");
}

#[test]
fn an_enchantment_becomes_only_the_named_creature() {
    let mut a = compositional(
        "When an opponent has 10 or less life, if this permanent is an enchantment, it becomes a 3/2 Jackal creature.",
    );
    assert_eq!(found(&a, "SetCardTypes"), [&node!(["Creature"])]);
    let types = &mut a[0]["args"]["body"]["instructions"][0]["args"]["operation"]["args"]["changes"]
        [1]["args"]["Replace"]["Creature"];
    assert_eq!(*types, node!(["Jackal"]));
    *types = node!(["Beast"]);
    let text = super::printed_types(&a, &["Enchantment"]);
    assert!(text.contains("3/2 Beast creature"), "{text}");
}

#[test]
fn the_copy_checks_for_a_planeswalker_before_triggering() {
    let a = read(
        "Face Yourself",
        "Sorcery",
        "{5}{R}{R}",
        "For each creature target player controls, create a token that's a copy of that creature, except it has haste and \"At the beginning of the end step, if you don't control a planeswalker, sacrifice this token.\"",
    );
    let trigger = found(&a, "Triggered")[0];
    assert_eq!(trigger["intervening_if"]["kind"], "Not");
    assert_eq!(
        found(&trigger["intervening_if"], "CardType")[0],
        "Planeswalker"
    );
    let body = &trigger["body"]["instructions"];
    assert_eq!(body.as_array().unwrap().len(), 1);
    assert_eq!(body[0]["kind"], "Effect");
    let sacrifice = found(body, "Sacrifice")[0];
    assert_eq!(sacrifice["objects"]["args"]["kind"], "Source");
    assert_eq!(sacrifice["players"]["args"]["kind"], "AbilityController");
}
