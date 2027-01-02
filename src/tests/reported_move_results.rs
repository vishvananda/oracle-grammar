//! Follow the move or decision that the continuation actually names.
use super::reported_reader_corrections::{found, read};
use crate::model::value::node;

#[test]
fn a_hand_miss_and_the_library_remainder_use_different_views_of_one_move() {
    let a = read(
        "Adventure Awaits",
        "Sorcery",
        "{1}{G}",
        "Look at the top five cards of your library. You may reveal a creature card from among them and put it into your hand. Put the rest on the bottom of your library in a random order. If you didn't put a card into your hand this way, draw a card.",
    );
    let moved = found(&a, "Effect")
        .into_iter()
        .find(|e| e["operation"]["kind"] == "Move")
        .unwrap();
    let excluded = &found(&a, "Difference")[0]["excluding"];
    assert_eq!(
        found(excluded, "Transition")[0],
        &node!({"result":moved["result"], "phase":"Before"})
    );
    let miss = &found(&a, "If")[0]["condition"];
    assert_eq!(
        found(miss, "TransitionWhere")[0],
        &node!({
            "result":moved["result"], "phase":"After", "from":null, "to":"Hand"
        })
    );
    assert_eq!(miss["args"]["test"]["args"]["comparison"], "Equal");
    assert_eq!(miss["args"]["test"]["args"]["value"]["args"], 0);
}

#[test]
fn delayed_haste_applies_to_the_whole_returned_group() {
    let a = read(
        "Legion's Initiative",
        "Enchantment",
        "{R}{W}",
        "Red creatures you control get +1/+0.\nWhite creatures you control get +0/+1.\n{R}{W}, Exile this enchantment: Exile all creatures you control. At the beginning of the next combat, return those cards to the battlefield under their owner's control and those creatures gain haste until end of turn.",
    );
    let delayed = found(&a, "CreateDelayedTrigger")[0];
    let steps = &delayed["body"]["instructions"];
    let returned = &steps[0]["args"];
    assert_eq!(returned["operation"]["kind"], "Move");
    let grant = found(&steps[1], "CreateContinuousEffect")[0];
    assert_eq!(
        grant["affected"],
        node!({"Objects":{"kind":"Transition",
        "args":{"result":returned["result"],"phase":"After"}}})
    );
}

#[test]
fn the_target_opponent_can_decline_the_revealed_hand_payment() {
    let a = read(
        "Covenant of Minds",
        "Sorcery",
        "{4}{U}",
        "Reveal the top three cards of your library. Target opponent may choose to put those cards into your hand. If they don't, put those cards into your graveyard and draw five cards.",
    );
    let spell = &a[0]["args"];
    let targets = spell["announcement"]["targets"].as_array().unwrap();
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0]["players"]["kind"], "OpponentsOf");
    let steps = &spell["body"]["instructions"];
    let offer = &steps[1]["args"];
    let pay = found(offer, "PayCost")[0];
    assert_eq!(pay["optional"], true);
    assert_eq!(
        pay["player"],
        node!({"kind":"Target","args":{"slot":0,"index":0}})
    );
    let action = found(pay, "PlayerAction")[0];
    assert_eq!(action["player"], pay["player"]);
    let hand = found(action, "Move")[0];
    assert!(hand["destination"].get("OwnersHand").is_some());
    assert_eq!(found(hand, "Observed")[0], &steps[0]["args"]["result"]);
    let fallback = found(&steps[2], "If")[0];
    assert_eq!(
        fallback["condition"],
        node!({"kind":"Not",
        "args":{"kind":"PaymentChosen","args":offer["result"]}})
    );
    let graveyard = found(&fallback["then"], "Move")[0];
    assert_eq!(graveyard["objects"], hand["objects"]);
    assert!(graveyard["destination"].get("OwnersGraveyard").is_some());
    let draw = found(&fallback["then"], "Draw")[0];
    assert_eq!(draw["players"]["args"]["kind"], "AbilityController");
    assert_eq!(draw["amount"], node!({"kind":"Constant","args":5}));
}
