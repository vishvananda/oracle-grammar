//! “If you don't” tests a payment decision. A hand arrival can fail even
//! when the player chose to move the card.
use super::*;

fn instructions(reading: &Value) -> &Value {
    &reading[0]["args"]["body"]["instructions"]
}

#[test]
fn a_declined_payment_guards_what_follows() {
    let text = "You may pay {2}. If you don't, you lose 3 life.";
    let reading = compositional(text);
    let items = instructions(&reading);
    assert_eq!(items[0]["args"]["operation"]["kind"], "PayCost");
    assert_eq!(items[1]["args"]["condition"]["kind"], "Not");
    // `You lose 3 life unless you pay {2}` is the same choice.
    printed_types(&reading, &["Sorcery"]);
    let both = "You may pay {2}. If you do, draw a card. If you don't, you lose 3 life.";
    let reading = compositional(both);
    let branch = &instructions(&reading)[1]["args"];
    assert_eq!(branch["condition"]["kind"], "PaymentChosen");
    assert_eq!(
        branch["otherwise"]["instructions"][0]["args"]["operation"]["kind"],
        "LoseLife"
    );
    printed_types(&reading, &["Sorcery"]);
}

#[test]
fn a_graveyard_exile_payment_uses_an_exact_choice() {
    let text = "When this creature enters, you may exile a creature card from your graveyard. \
                If you do, exile target artifact or enchantment an opponent controls.";
    let reading = compositional(text);
    let items = instructions(&reading);
    let movement = &items[0]["args"]["operation"]["args"]["cost"]["parts"][0]["Move"];
    assert_eq!(
        movement["selections"][0]["choose"],
        node!({"Exactly":{"kind":"Constant","args":1}})
    );
    assert_eq!(items[1]["args"]["condition"]["kind"], "PaymentChosen");
    printed(&reading);
}

#[test]
fn a_top_card_reveal_tests_the_optional_moves_actual_destination() {
    let plain = "Look at the top card of your library. If it's a land card, you may reveal it \
                 and put it into your hand.";
    let reading = compositional(plain);
    assert_eq!(instructions(&reading)[1]["kind"], "Optional");
    assert_eq!(printed_types(&reading, &["Sorcery"]), plain);
    let taken = "Look at the top card of your library. If it's a creature card, you may reveal \
                 it and put it into your hand. If you put a card into your hand this way, you \
                 gain 2 life.";
    let reading = compositional(taken);
    let items = instructions(&reading);
    assert_eq!(items[1]["kind"], "Optional");
    let action = &items[1]["args"]["body"]["instructions"][0]["args"];
    assert_eq!(action["operation"]["kind"], "MoveTopCard");
    let condition = &items[2]["args"]["condition"]["args"];
    assert_eq!(condition["left"]["kind"], "CountObjects");
    assert_eq!(
        condition["left"]["args"],
        node!({"kind":"TransitionWhere",
        "args":{"result":action["result"], "phase":"After", "from":null, "to":"Hand"}})
    );
    assert_eq!(condition["test"]["args"]["comparison"], "Greater");
    printed_types(&reading, &["Sorcery"]);
}
