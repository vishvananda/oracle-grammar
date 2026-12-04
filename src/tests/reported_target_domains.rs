//! Target, source, zone, and receipt distinctions reported in GitHub issues.
use super::*;
use crate::{
    engine::CardReading,
    model::{ir::Characteristics, mtg_types::CardType},
};

fn characteristics(card_type: CardType) -> Characteristics {
    Characteristics {
        card_types: vec![card_type],
        supertypes: Vec::new(),
        subtypes: Vec::new(),
        mana_cost: None,
        color_indicator: Vec::new(),
        power_toughness: None,
        loyalty: None,
        defense: None,
    }
}

#[test]
fn alloy_golem_defines_its_own_color() {
    let mut context = characteristics(CardType::Creature);
    context.card_types.push(CardType::Artifact);
    let reading = exact(
        "Alloy Golem",
        "As this creature enters, choose a color.\nThis creature is the chosen color. (It's still an artifact.)",
        &context,
    );
    let definition = tagged(&reading.abilities, "Static").unwrap();
    assert_eq!(
        definition["kind"],
        node!({"CharacteristicDefining":{"contributes_to_color_identity":true,"keyword":null}})
    );
    assert_eq!(
        definition["affected"],
        node!({"Objects":{"kind":"One","args":{"kind":"Source"}}})
    );
    assert_eq!(
        definition["changes"],
        node!([{"kind":"ChosenColor","args":{"mode":"Set"}}])
    );
}

#[test]
fn kroxa_tests_each_opponents_share_of_one_discard_batch() {
    let reading = exact(
        "Kroxa, Titan of Death's Hunger",
        "Whenever Kroxa enters or attacks, each opponent discards a card, then each opponent who didn't discard a nonland card this way loses 3 life.",
        &characteristics(CardType::Creature),
    );
    let body = reading.abilities[0]["args"]["body"]["instructions"]
        .as_array()
        .unwrap();
    assert_eq!(body.len(), 2);
    let discard = &body[0]["args"];
    assert_eq!(discard["operation"]["kind"], "Discard");
    let lose = &body[1]["args"]["operation"];
    assert_eq!(lose["kind"], "LoseLife");
    assert_eq!(
        tagged(lose, "MovedBy"),
        Some(&node!({
            "result":discard["result"],"phase":"After","player":{"kind":"Bound","args":0}
        }))
    );
    let filter = &tagged(lose, "CountObjects").unwrap()["args"]["filter"];
    let terms = filter["args"].as_array().unwrap();
    assert!(terms.contains(&node!({"kind":"HasDefinedCharacteristics"})));
    assert!(terms.contains(&node!({"kind":"Not","args":{"kind":"CardType","args":"Land"}})));
}

#[test]
fn duplicant_reads_one_latest_linked_creature_for_all_three_characteristics() {
    let mut context = characteristics(CardType::Creature);
    context.card_types.push(CardType::Artifact);
    context
        .subtypes
        .push(crate::model::mtg_types::SubType::Shapeshifter);
    let reading = exact(
        "Duplicant",
        "Imprint — When this creature enters, you may exile target nontoken creature.\nAs long as a card exiled with this creature is a creature card, this creature has the power, toughness, and creature types of the last creature card exiled with it. It's still a Shapeshifter.",
        &context,
    );
    let conditional = tagged(&reading.abilities, "Conditional").unwrap();
    let exiled = tagged(&conditional["condition"], "Zone").unwrap();
    assert_eq!(exiled["scope"], node!({"Shared":"Exile"}));
    let filters = exiled["filter"]["args"].as_array().unwrap();
    assert!(filters.contains(&node!({"kind":"ExiledWith","args":{"kind":"Source"}})));
    assert!(filters.contains(&node!({"kind":"CardType","args":"Creature"})));
    let changes = conditional["then"][0]["args"]["changes"]
        .as_array()
        .unwrap();
    assert_eq!(changes.len(), 3);
    let selected =
        node!({"source":{"kind":"Source"},"filter":{"kind":"CardType","args":"Creature"}});
    for change in changes {
        assert_eq!(tagged(change, "LastLinkedExile"), Some(&selected));
    }
}

#[test]
fn quarum_trench_gnomes_replaces_only_the_matching_mana_type() {
    let name = "Quarum Trench Gnomes";
    let context = characteristics(CardType::Creature);
    let reading = exact(
        name,
        "{T}: If target Plains is tapped for mana, it produces colorless mana instead of white mana. (This effect lasts indefinitely.)",
        &context,
    );
    let replacement = tagged(&reading.abilities, "CreateReplacement").unwrap();
    assert_eq!(replacement["event"]["ProduceColor"]["color"], "White");
    let instructions = replacement["body"]["instructions"].as_array().unwrap();
    assert_eq!(instructions.len(), 1);
    let edit = tagged(&instructions[0], "ModifyEvent").unwrap();
    assert_eq!(
        edit["change"],
        node!({"ReplaceMana":{"units":{"Color":"White"},"replacement":{"Color":"Colorless"}}})
    );
    let mut edited = reading.clone();
    let path = "/0/args/ability/args/body/instructions/0/args/operation/args/body/instructions/0/args/operation/args/change/ReplaceMana/replacement/Color";
    *edited.abilities.pointer_mut(path).unwrap() = node!("Blue");
    let printed = engine()
        .print_card_keyed(name, &edited, &context, &[])
        .unwrap()
        .unwrap();
    assert!(
        printed.contains("blue mana instead of white mana"),
        "{printed}"
    );
}

fn exact(name: &str, text: &str, context: &Characteristics) -> CardReading {
    let mut readings = engine().parse_card(name, text, context).unwrap().readings;
    assert_eq!(readings.len(), 1, "{name}");
    let reading = readings.pop().unwrap();
    let key = engine()
        .card_key_of(name, &reading, context, text, true)
        .unwrap()
        .unwrap_or_else(|| panic!("no exact print key for {name}"));
    assert_eq!(
        engine()
            .print_card_trail(name, &reading, context, &key)
            .unwrap()
            .as_deref(),
        Some(text)
    );
    reading
}

fn tagged<'a>(value: &'a Value, kind: &str) -> Option<&'a Value> {
    if value["kind"] == kind {
        return Some(&value["args"]);
    }
    match value {
        Value::Array(items) => items.iter().find_map(|item| tagged(item, kind)),
        Value::Object(fields) => fields.values().find_map(|item| tagged(item, kind)),
        _ => None,
    }
}

#[test]
fn psychic_battle_suppresses_triggers_only_on_its_own_target_changes() {
    let name = "Psychic Battle";
    let text = "Whenever a player chooses one or more targets, each player reveals the top card of their library. The player who reveals the card with the greatest mana value may change the target or targets. If two or more cards are tied for greatest, the target or targets remain unchanged. Changing targets this way doesn't trigger abilities of permanents named Psychic Battle.";
    let context = characteristics(CardType::Enchantment);
    let reading = exact(name, text, &context);
    assert_eq!(
        reading.abilities[0]["args"]["event"]["TargetsChosen"],
        node!({"players":{"kind":"All"},"objects":{"kind":"Any"}})
    );
    let retarget = tagged(&reading.abilities, "Retarget").unwrap();
    assert_eq!(retarget["object"], node!({"kind":"EventStackObject"}));
    let suppression = &retarget["suppress_triggers"];
    assert_eq!(suppression["kind"], "AbilityOf");
    assert_eq!(suppression["args"]["kind"], "AllOf");
    let filters = suppression["args"]["args"].as_array().unwrap();
    assert!(filters.contains(&node!({"kind":"InZone","args":{"Shared":"Battlefield"}})));
    assert!(filters.contains(&node!({"kind":"Name","args":name})));
    assert_eq!(filters.len(), 2);

    let alternate = text.replace("named Psychic Battle", "named Mind Stone");
    let changed = exact(name, &alternate, &context);
    let printed = engine()
        .print_card_keyed(name, &changed, &context, &[])
        .unwrap()
        .unwrap();
    assert!(printed.contains("named Mind Stone"));
}

#[test]
fn ordinary_retarget_migrates_without_trigger_suppression() {
    let name = "Deflecting Swat";
    let context = characteristics(CardType::Instant);
    let reading = exact(
        name,
        "You may choose new targets for target spell or ability.",
        &context,
    );
    let retarget = tagged(&reading.abilities, "Retarget").unwrap();
    assert_eq!(retarget.get("suppress_triggers"), Some(&Value::Null));

    let current = node!({"schema_version":crate::model::ir::SCHEMA_VERSION,
    "layout":"Card","data":[],"faces":[{
        "schema_version":crate::model::ir::SCHEMA_VERSION,
        "name":name,"characteristics":crate::model::value::to_value(&context).unwrap(),
        "abilities":reading.abilities
    }]});
    let mut legacy = current.clone();
    legacy["schema_version"] = node!(235);
    legacy["faces"][0]["schema_version"] = node!(235);
    let abilities = &mut legacy["faces"][0]["abilities"];
    crate::traverse::rewrite(abilities, &mut |node| {
        if node["kind"] == "Retarget" {
            node["args"]
                .as_object_mut()
                .unwrap()
                .remove("suppress_triggers");
        }
        crate::traverse::Visit::Children
    });
    let migrated = crate::model::migrate::read_json(&legacy.to_string()).unwrap();
    assert_eq!(crate::model::value::to_value(migrated).unwrap(), current);
}

#[test]
fn abilities_of_a_permanent_read_its_battlefield_source() {
    for (name, text, ty, card_types) in [
        (
            "Immolation Shaman",
            "Whenever an opponent activates an ability of an artifact, creature, or land that isn't a mana ability, this creature deals 1 damage to that player.",
            CardType::Creature,
            &["Artifact", "Creature", "Land"][..],
        ),
        (
            "Kurkesh, Onakke Ancient",
            "Whenever you activate an ability of an artifact, if it isn't a mana ability, you may pay {R}. If you do, copy that ability. You may choose new targets for the copy.",
            CardType::Creature,
            &["Artifact"],
        ),
        (
            "Elrond, Moon-Reader",
            "Whenever you activate an ability of a creature, draw a card. This ability triggers only once each turn.",
            CardType::Creature,
            &["Creature"],
        ),
        (
            "Heartstone",
            "Activated abilities of creatures cost {1} less to activate. This effect can't reduce the mana in that cost to less than one mana.",
            CardType::Artifact,
            &["Creature"],
        ),
    ] {
        let reading = exact(name, text, &characteristics(ty));
        let source = tagged(&reading.abilities, "AbilityOf").unwrap();
        let parts = source["args"].as_array().unwrap();
        assert_eq!(source["kind"], "AllOf", "{name}");
        assert!(
            parts.contains(&node!({"kind":"InZone","args":{"Shared":"Battlefield"}})),
            "{name}"
        );
        let types = card_types
            .iter()
            .map(|ty| node!({"kind":"CardType","args":ty}))
            .collect::<Vec<_>>();
        let filter = if let [ty] = types.as_slice() {
            ty.clone()
        } else {
            node!({"kind":"AnyOf","args":types})
        };
        assert_eq!(parts.len(), 2, "{name}");
        assert!(parts.contains(&filter), "{name}");
    }

    let text = "Activated abilities of cards in your graveyard cost {1} less to activate.";
    let graveyard = exact("Example", text, &characteristics(CardType::Artifact));
    assert_eq!(
        tagged(&graveyard.abilities, "AbilityOf").unwrap(),
        &node!({"kind":"InZone","args":{"Players":{"zone":"Graveyard","players":{"kind":"One","args":{"kind":"AbilityController"}}}}})
    );
}

#[test]
fn ownership_clauses_distinguish_card_spells_and_explicit_stack_exclusions() {
    let cases = [
        (
            "Arcane Adaptation",
            CardType::Enchantment,
            "As this enchantment enters, choose a creature type.\nCreatures you control are the chosen type in addition to their other types. The same is true for creature spells you control and creature cards you own that aren't on the battlefield.",
            false,
        ),
        (
            "Maskwood Nexus",
            CardType::Artifact,
            "Creatures you control are every creature type. The same is true for creature spells you control and creature cards you own that aren't on the battlefield.",
            false,
        ),
        (
            "Seshiro the Anointed Avatar",
            CardType::Vanguard,
            "At the beginning of the game, choose a creature type. Creatures you control, creature spells you control, and creature cards you own in any zone other than the battlefield or the stack have the chosen type in addition to their other types.",
            true,
        ),
        (
            "The Muckslinger Gang",
            CardType::Creature,
            "Creature spells you control and creature cards you own in any zone other than the battlefield or the stack get +3/+3.",
            true,
        ),
    ];
    for (name, ty, text, excludes_stack) in cases {
        let reading = exact(name, text, &characteristics(ty));
        let abilities = reading.abilities.as_array().unwrap();
        let owned = tagged(&reading.abilities, "AnyZone").unwrap();
        let terms = owned["args"].as_array().unwrap();
        assert!(terms.contains(&node!({"kind":"IsCard"})), "{name}");
        assert!(
            terms.contains(
                &node!({"kind":"OwnedBy","args":{"kind":"One","args":{"kind":"AbilityController"}}})
            ),
            "{name}"
        );
        assert!(
            terms.contains(
                &node!({"kind":"Not","args":{"kind":"InZone","args":{"Shared":"Battlefield"}}})
            ),
            "{name}"
        );
        assert_eq!(
            terms.contains(
                &node!({"kind":"Not","args":{"kind":"InZone","args":{"Shared":"Stack"}}})
            ),
            excludes_stack,
            "{name}"
        );
        let spell = abilities
            .iter()
            .find_map(|ability| {
                let objects = &ability["args"]["affected"]["Objects"];
                let args = &objects["args"];
                (objects["kind"] == "Zone" && args["kind"] == "Spell").then_some(args)
            })
            .unwrap();
        assert_eq!(spell["scope"], node!({"Shared":"Stack"}), "{name}");
        let filter = spell["filter"]["args"].as_array().unwrap();
        assert!(filter.contains(&node!({"kind":"ControlledBy","args":{"kind":"One","args":{"kind":"AbilityController"}}})), "{name}");
        assert!(!filter.contains(&node!({"kind":"IsCard"})), "{name}");
    }
}
