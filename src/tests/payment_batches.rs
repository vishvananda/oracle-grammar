use super::*;

fn reading(name: &str, text: &str) -> Value {
    let mut readings = engine().parse(name, text).unwrap().readings;
    assert_eq!(readings.len(), 1, "{name}: {readings:#?}");
    let reading = readings.pop().unwrap();
    validate_abilities(&reading).unwrap();
    assert!(engine().renders_to(name, &reading, text).unwrap(), "{name}");
    reading
}

fn only(reading: &Value, kind: &str) -> Value {
    let mut found = Vec::new();
    visit(reading, kind, &mut found);
    assert_eq!(found.len(), 1, "{kind}: {reading:#}");
    found.pop().unwrap()
}

#[test]
fn each_player_can_accept_damage_before_the_enchantment_or_creature_is_removed() {
    for (name, text, scope) in [
        (
            "Vexing Devil",
            "When this creature enters, any opponent may have it deal 4 damage to them. \
             If a player does, sacrifice this creature.",
            "OpponentsOf",
        ),
        (
            "Longhorn Firebeast",
            "When this creature enters, any opponent may have it deal 5 damage to them. \
             If a player does, sacrifice this creature.",
            "OpponentsOf",
        ),
        (
            "Worms of the Earth",
            "At the beginning of each upkeep, any player may sacrifice two lands of their \
             choice or have this enchantment deal 5 damage to that player. \
             If a player does either, destroy this enchantment.",
            "All",
        ),
    ] {
        let reading = reading(name, text);
        let batch = only(&reading, "BatchOptionalPayments");
        let damage = only(&reading, "DealDamage");
        let continuation = only(&reading, "If");
        let bound = node!({"kind":"Bound","args":batch["binding"]});
        assert_eq!(batch["players"]["kind"], scope);
        assert_eq!(batch["opportunities"], node!({"kind":"Constant","args":1}));
        assert_eq!(damage["recipients"]["args"]["args"], bound);
        assert_eq!(continuation["condition"]["kind"], "PaymentChosen");
        if scope == "All" {
            let alternatives = batch["cost"]["parts"][0]["Choice"].as_array().unwrap();
            assert_eq!(alternatives.len(), 2);
            assert!(alternatives[0]["parts"][0]["Sacrifice"].is_object());
            assert_eq!(alternatives[1]["parts"][0]["PlayerAction"]["player"], bound);
        }
    }
}

#[test]
fn counted_offers_batch_and_explicit_repeat_resolves_one_round_at_a_time() {
    let viper = reading(
        "Rottenmouth Viper",
        "Whenever this creature enters or attacks, put a blight counter on it. Then for each \
         blight counter on it, each opponent loses 4 life unless that player sacrifices a \
         nonland permanent of their choice or discards a card.",
    );
    let batch = only(&viper, "BatchOptionalPayments");
    assert_eq!(batch["players"]["kind"], "OpponentsOf");
    assert_eq!(batch["opportunities"]["kind"], "CountCounters");
    assert_eq!(batch["declined"]["kind"], "LoseLife");
    assert_eq!(batch["declined"]["args"]["amount"]["args"], 4);

    let torment = reading(
        "Torment of Hailfire",
        "Repeat the following process X times. Each opponent loses 3 life unless that \
         player sacrifices a nonland permanent of their choice or discards a card.",
    );
    let repeat = only(&torment, "RepeatableWithLimit");
    only(&repeat, "ForEachPlayer");
    only(&repeat, "PayCost");
    only(&repeat, "RepeatProcess");
}

#[test]
fn destroyed_land_payments_finish_before_the_grouped_damage() {
    let stench = reading(
        "Stench of Evil",
        "Destroy all Plains. For each land destroyed this way, Stench of Evil deals 1 damage \
         to that land's controller unless they pay {2}.",
    );
    let allocation = only(&stench, "AllocateObjectPayments");
    assert_eq!(allocation["controllers_only"], true);
    assert_eq!(only(&allocation, "Transition")["phase"], "Before");
    let damage = only(&only(&stench, "ForEachPlayer"), "DealDamage");
    let count = only(&damage["amount"], "CountObjects");
    only(&count, "Unpaid");
    only(&count, "ControlledBy");
}

#[test]
fn channel_retains_its_source_and_grants_a_special_action() {
    let channel = reading(
        "Channel",
        "Until end of turn, any time you could activate a mana ability, you may pay 1 life. \
         If you do, add {C}.",
    );
    let effect = only(&channel, "CreateContinuousEffect");
    assert_eq!(effect["source"]["kind"], "Source");
    let action = &only(&effect, "PlayerRule")["LifeForManaAction"];
    assert_eq!(action["life"], node!({"kind":"Constant","args":1}));
}
