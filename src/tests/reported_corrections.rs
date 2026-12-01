//! Reported reference corrections and normalizations (#20, #23-#30) parse to their
//! corrected meaning alone.
use super::*;
use crate::engine::semantic_abilities;

fn cases() -> Vec<Value> {
    [
        include_str!("../../tests/fixtures/reported-corrections-20261114.json"),
        include_str!("../../tests/fixtures/reported-corrections-20261115.json"),
    ]
    .iter()
    .flat_map(|text| {
        let value: Value = serde_json::from_str(text).unwrap();
        value["cases"].as_array().unwrap().clone()
    })
    .collect()
}

/// The only reading of a fixture face, after checking it means the expected IR
/// (presentation erased, as the corpus score compares references) and prints
/// back to the written text.
fn reading(name: &str) -> Value {
    let case = cases().into_iter().find(|c| c["name"] == name).unwrap();
    let text = case["text"].as_str().unwrap();
    validate_abilities(&case["expected"]).unwrap();
    let expected = semantic_abilities(&case["expected"]).unwrap();
    let context = crate::model::value::from_value(&case["characteristics"]).unwrap();
    let parsed = engine().parse_card(name, text, &context).unwrap();
    assert_eq!(parsed.readings.len(), 1, "{name}");
    let reading = &parsed.readings[0];
    assert_eq!(
        semantic_abilities(&reading.abilities).unwrap(),
        expected,
        "{name}"
    );
    // As the corpus score does: the default print, the derivation key, then its order.
    let abilities = &reading.abilities;
    let types = crate::corpus::print_context(&case);
    let first = engine().print_keyed(name, abilities, &types, &[]).unwrap();
    if first.as_deref() != Some(text) {
        let key = engine().derivation_of(name, abilities, text).unwrap();
        let key = key.unwrap_or_else(|| panic!("{name}: {first:?} and no derivation"));
        let keyed = engine().print_keyed(name, abilities, &types, &key);
        if keyed.unwrap().as_deref() != Some(text) {
            let trail = engine().trail_of(name, abilities, text).unwrap().unwrap();
            let printed = engine().print_trail(name, abilities, &trail).unwrap();
            assert_eq!(printed.as_deref(), Some(text), "{name}");
        }
    }
    abilities.clone()
}

fn operations(value: &Value, name: &str, out: &mut Vec<Value>) {
    if value["kind"] == name {
        out.push(value["args"].clone());
    }
    match value {
        Value::Object(fields) => fields.values().for_each(|v| operations(v, name, out)),
        Value::Array(items) => items.iter().for_each(|v| operations(v, name, out)),
        _ => {}
    }
}

fn found(value: &Value, name: &str) -> Vec<Value> {
    let mut out = Vec::new();
    operations(value, name, &mut out);
    out
}

fn lands(player: Value) -> Value {
    node!({"kind":"CountObjects","args":{"kind":"Zone","args":{
        "scope":{"Shared":"Battlefield"},"kind":"Permanent","filter":{"kind":"AllOf","args":[
            {"kind":"CardType","args":"Land"},
            {"kind":"ControlledBy","args":{"kind":"One","args":player}}]}}}})
}

/// The operands of the subtraction bounding a face's only Search.
fn search_count(value: &Value) -> Value {
    let searches = found(value, "Search");
    assert_eq!(searches.len(), 1);
    let count = &searches[0]["choices"][0]["count"]["UpTo"];
    assert_eq!(count["kind"], "Subtract");
    count["args"].clone()
}

#[test]
fn snowfall_offers_one_or_two_blue_for_a_snow_island() {
    let reading = reading("Snowfall");
    let mana: Vec<_> = found(&reading, "AddMana")
        .into_iter()
        .map(|op| op["mana"].clone())
        .collect();
    let blue = |n: u32| node!({"Amount":{"color":"Blue","amount":{"kind":"Constant","args":n}}});
    assert_eq!(mana, [node!({"ChooseOne":[blue(1), blue(2)]}), blue(1)]);
}

#[test]
fn aladdins_lamp_leaves_the_kept_card_in_place() {
    let reading = reading("Aladdin's Lamp");
    let reorders = found(&reading, "ReorderLibrary");
    assert_eq!(reorders.len(), 1);
    assert_eq!(reorders[0]["end"], "Bottom");
    let excluding = &reorders[0]["objects"]["args"]["objects"]["args"]["excluding"];
    assert_eq!(excluding["args"][0]["kind"], "Selected");
}

#[test]
fn bison_whistle_offers_the_graveyard_for_any_looked_at_card() {
    let reading = reading("Bison Whistle");
    assert!(found(&reading, "If").is_empty());
    let choices = found(&reading, "ChooseOne");
    assert_eq!(choices.len(), 1);
    let options = choices[0]["options"].as_array().unwrap();
    assert_eq!(options.len(), 4);
    let graveyard = &options[2]["instructions"][0]["args"]["operation"]["args"];
    assert_eq!(
        graveyard["objects"]["args"]["objects"]["args"]["filter"],
        node!({"kind":"Any"})
    );
}

#[test]
fn land_differences_subtract_the_smaller_count() {
    for name in ["Scholarship Sponsor", "Enigma Ridges"] {
        let count = search_count(&reading(name));
        assert_eq!(
            count,
            node!([{"kind":"BoundValue","args":0}, lands(node!({"kind":"Bound","args":0}))]),
            "{name}"
        );
    }
    let count = search_count(&reading("Boreas Charger"));
    assert_eq!(
        count,
        node!([
            lands(node!({"kind":"Chosen"})),
            lands(node!({"kind":"AbilityController"}))
        ])
    );
}

#[test]
fn heroism_pays_for_each_attacking_creature_as_it_resolves() {
    let reading = reading("Heroism");
    let loops = found(&reading, "ForEachObject");
    assert_eq!(loops.len(), 1);
    let body = &loops[0]["body"]["instructions"];
    let pay = &body[0]["args"]["operation"];
    assert_eq!(pay["kind"], "PayCost");
    let bound = node!({"kind":"Bound","args":0});
    assert_eq!(
        pay["args"]["player"],
        node!({"kind":"ControllerOf","args":bound})
    );
    let shields = found(&body[1], "CreateReplacement");
    assert_eq!(shields.len(), 1);
    assert_eq!(
        shields[0]["event"]["Damage"]["sources"],
        node!({"kind":"SameObject","args":bound})
    );
    assert!(found(&shields[0]["body"], "PayCost").is_empty());
}

#[test]
fn infernal_denizen_pays_both_swamps_or_none() {
    // "Sacrifice two Swamps. If you can't, ..." is a cost paid as the trigger
    // resolves, in full or not at all (CR 118.12, 118.3).
    let reading = reading("Infernal Denizen");
    let trigger = node!([reading[0].clone()]);
    let payments = found(&trigger, "PayCost");
    assert_eq!(payments.len(), 1);
    assert_eq!(payments[0]["optional"], false);
    let part = &payments[0]["cost"]["parts"][0]["Sacrifice"];
    assert_eq!(
        part["choose"],
        node!({"Exactly":{"kind":"Constant","args":2}})
    );
    let test = &found(&trigger, "If")[0]["condition"];
    assert_eq!(test["kind"], "Not");
    assert_eq!(test["args"]["kind"], "PaymentChosen");
    assert!(found(&trigger, "Earlier").is_empty());
}

#[test]
fn tetravus_exiles_only_tokens_from_its_linked_creating_ability() {
    let reading = reading("Tetravus");
    let made = node!({"kind":"CreatedWith","args":{"kind":"Source"}});
    let conjunctions: Vec<_> = found(&reading, "AllOf")
        .into_iter()
        .filter(|parts| parts.as_array().unwrap().contains(&made))
        .collect();
    assert_eq!(conjunctions.len(), 1);
    let parts = conjunctions[0].as_array().unwrap();
    assert_eq!(parts.len(), 2);
    assert!(parts.contains(&node!({"kind":"Token"})));
    let text = reading.to_string();
    assert_eq!(text.matches(&made.to_string()).count(), 1, "{text}");
}

/// The body of a face's only `PlayersDo`, in its only reading.
fn players_do_body(name: &str) -> Value {
    let reading = reading(name);
    let wrappers = found(&reading, "PlayersDo");
    assert_eq!(wrappers.len(), 1, "{name}");
    wrappers[0]["body"].clone()
}

fn one(player: &Value) -> Value {
    node!({"kind":"One","args":player})
}

#[test]
fn players_do_names_the_acting_player_acting() {
    let acting = node!({"kind":"Acting"});
    let mastery = players_do_body("Ingenious Mastery");
    assert_eq!(found(&mastery, "CreateTokens")[0]["players"], one(&acting));
    assert_eq!(found(&mastery, "Scry")[0]["players"], one(&acting));
    // "That player may pay life": the opponent whose turn of the process it is.
    let racket = players_do_body("Protection Racket");
    assert_eq!(found(&racket, "PayCost")[0]["player"], acting);
    let valley = players_do_body("Stardew Valley");
    assert_eq!(found(&valley, "SetController"), vec![acting]);
}

#[test]
fn players_do_keeps_the_ability_controller_apart_from_the_actor() {
    let acting = node!({"kind":"Acting"});
    let controller = node!({"kind":"AbilityController"});
    // The opponent chooses and gains control of a creature the controller controls.
    let denizen = players_do_body("Infernal Denizen");
    let choice = &found(&denizen, "ChooseObjects")[0];
    assert_eq!(choice["player"], acting);
    assert_eq!(
        found(&choice["objects"], "ControlledBy"),
        vec![one(&controller)]
    );
    assert_eq!(found(&denizen, "SetController"), vec![acting.clone()]);
    // Each opponent may pay, but "your library" stays the controller's.
    let racket = players_do_body("Protection Racket");
    let libraries = found(&racket, "Take");
    assert_eq!(libraries.len(), 3);
    for take in libraries {
        let scope = &take["objects"]["args"]["scope"]["Players"];
        assert_eq!(scope["players"], one(&controller));
    }
}

#[test]
fn the_controller_decides_whether_a_target_player_acts() {
    let target = one(&node!({"kind":"Target","args":{"slot":0,"index":0}}));
    let controller = node!({"kind":"AbilityController"});
    for (name, action) in [
        ("Cloudhoof Kirin", "Mill"),
        ("Natural Selection", "Shuffle"),
        ("Visions", "Shuffle"),
        ("Thought Prison", "Reveal"),
    ] {
        let reading = reading(name);
        assert!(found(&reading, "PlayersDo").is_empty(), "{name}");
        let offers = found(&reading, "Optional");
        assert_eq!(offers.len(), 1, "{name}");
        assert_eq!(offers[0]["decider"], controller, "{name}");
        let acts = found(&offers[0]["body"], action);
        assert_eq!(acts.len(), 1, "{name}");
        assert!(!acts[0].to_string().contains("Acting"), "{name}");
        assert!(acts[0].to_string().contains(&target.to_string()), "{name}");
    }
    // The controller still chooses the card from Thought Prison's revealed hand.
    let prison = reading("Thought Prison");
    assert_eq!(found(&prison, "ChooseObjects")[0]["player"], controller);
}

#[test]
fn drach_nyen_counts_the_power_of_every_card_exiled_with_it() {
    let reading = reading("Drach'Nyen");
    let sums = found(&reading, "Aggregate");
    assert_eq!(sums.len(), 1);
    assert_eq!(sums[0]["property"], "Power");
    assert_eq!(sums[0]["aggregation"], "Sum");
    let exiled = node!({"kind":"ExiledWith","args":{"kind":"Source"}});
    assert_eq!(found(&sums[0]["objects"], "Zone")[0]["filter"], exiled);
    assert!(found(&reading, "Query").is_empty());
}

#[test]
fn graveyard_exile_chooses_the_cards_then_moves_the_selection() {
    for name in ["Frankenstein's Monster", "Mimeoplasm, Revered One"] {
        let reading = reading(name);
        assert!(found(&reading, "WithSelections").is_empty(), "{name}");
        let body = &reading[0]["args"]["body"]["instructions"];
        let choice = &body[0]["args"];
        assert_eq!(choice["operation"]["kind"], "ChooseObjects", "{name}");
        let moved = &body[1]["args"]["operation"]["args"];
        assert_eq!(
            moved["objects"],
            node!({"kind":"Selected","args":choice["result"]}),
            "{name}"
        );
        let receipt = node!({"kind":"Transition","args":{"result":body[1]["args"]["result"],"phase":"After"}});
        assert!(reading.to_string().contains(&receipt.to_string()), "{name}");
    }
}

/// Swap one `Condition(Not(c))` object filter for `Not(Condition(c))`.
fn negate_outside(value: &mut Value) -> bool {
    if value["kind"] == "Condition" && value["args"]["kind"] == "Not" {
        let condition = value["args"]["args"].take();
        *value = node!({"kind":"Not","args":{"kind":"Condition","args":condition}});
        return true;
    }
    match value {
        Value::Object(fields) => fields.values_mut().any(negate_outside),
        Value::Array(items) => items.iter_mut().any(negate_outside),
        _ => false,
    }
}

#[test]
fn total_war_means_the_same_with_the_negation_outside_the_condition() {
    let reading = reading("Total War");
    let mut outside = reading.clone();
    assert!(negate_outside(&mut outside));
    validate_abilities(&outside).unwrap();
    assert_eq!(
        semantic_abilities(&outside).unwrap(),
        semantic_abilities(&reading).unwrap()
    );
}

#[test]
fn vexing_arcanix_moves_the_revealed_card_itself() {
    let reading = reading("Vexing Arcanix");
    let moves = found(&reading, "Move");
    assert_eq!(moves.len(), 2);
    for moved in moves {
        assert_eq!(moved["objects"]["kind"], "Observed");
    }
}

#[test]
fn a_color_or_colors_requires_a_nonempty_choice() {
    let choices = [
        (
            "Dream Coat",
            "Enchant creature\n{0}: Enchanted creature becomes the color or colors of your choice. Activate only once each turn.",
            "/1/args/body/instructions/0/args/operation/args/terms/count",
            &["Enchantment"][..],
        ),
        (
            "Shyft",
            "At the beginning of your upkeep, you may have this creature become the color or colors of your choice.",
            "/0/args/body/instructions/0/args/operation/args/cost/parts/0/PlayerAction/body/instructions/0/args/operation/args/terms/count",
            &["Creature"][..],
        ),
    ];
    for (name, text, path, types) in choices {
        let parsed = engine().parse(name, text).unwrap();
        let [original] = parsed.readings.as_slice() else {
            panic!("{name} must have one reading");
        };
        let trail = engine().trail_of(name, original, text).unwrap().unwrap();
        assert_eq!(
            engine()
                .print_trail(name, original, &trail)
                .unwrap()
                .as_deref(),
            Some(text)
        );
        let mut edited = original.clone();
        let count = edited.pointer_mut(path).unwrap();
        assert_eq!(*count, node!({"AtLeast":{"kind":"Constant","args":1}}));
        *count = node!("AnyNumber");
        let types = types.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        if let Some(printed) = engine().print_keyed(name, &edited, &types, &[]).unwrap() {
            assert!(
                !printed.contains("the color or colors of your choice"),
                "{name}"
            );
        }
    }
}

#[test]
fn delayed_group_exile_returns_the_named_departure_and_only_then_reattaches() {
    let faces = [
        (
            "Tawnos's Coffin",
            "You may choose not to untap this artifact during your untap step.\n{3}, {T}: Exile target creature and all Auras attached to it. Note the number and kind of counters that were on that creature. When this artifact leaves the battlefield or becomes untapped, return that exiled card to the battlefield under its owner's control tapped with the noted number and kind of counters on it. If you do, return the other exiled cards to the battlefield under their owner's control attached to that permanent.",
        ),
        (
            "Flickerform",
            "Enchant creature\n{2}{W}{W}: Exile enchanted creature and all Auras attached to it. At the beginning of the next end step, return that card to the battlefield under its owner's control. If you do, return the other cards exiled this way to the battlefield under their owners' control attached to that creature.",
        ),
    ];
    for (name, text) in faces {
        let parsed = engine().parse(name, text).unwrap();
        let [reading] = parsed.readings.as_slice() else {
            panic!("{name} must have one reading");
        };
        let program = reading[1]["args"]["body"]["instructions"]
            .as_array()
            .unwrap();
        let (departure, exile) = if name == "Flickerform" {
            let note = &program[0]["args"];
            assert_eq!(note["operation"]["kind"], "NoteObjects");
            assert_eq!(
                note["operation"]["args"]["objects"]["args"]["kind"],
                "AttachedToCurrentOrLastKnown"
            );
            (
                node!({"kind":"Recorded","args":{"result":note["result"],"by":null}}),
                &program[1],
            )
        } else {
            (
                node!({"kind":"Target","args":{"slot":0,"index":0}}),
                &program[0],
            )
        };
        let group = &exile["args"]["operation"]["args"]["objects"];
        let includes_host = match group["kind"].as_str() {
            Some("Union") => group["args"]
                .as_array()
                .unwrap()
                .contains(&node!({"kind":"One","args":departure})),
            Some("Zone") => group["args"]["filter"]["args"]
                .as_array()
                .unwrap()
                .contains(&node!({"kind":"SameObject","args":departure})),
            _ => false,
        };
        assert!(includes_host, "{name}");
        let returned = node!({"kind":"One","args":{"kind":"MoveArrivalFrom","args":{
            "result":exile["args"]["result"],"departure":departure,"zone":"Exile"
        }}});
        let delayed = found(reading, "CreateDelayedTrigger");
        let steps = &delayed[0]["body"]["instructions"];
        let primary = &steps[0]["args"]["operation"]["args"]["cost"]["parts"][0]["PlayerAction"]["body"]
            ["instructions"][0]["args"];
        assert_eq!(
            primary["operation"]["args"]["objects"]["args"]["objects"], returned,
            "{name}"
        );
        let other = &steps[1]["args"]["then"]["instructions"][0]["args"]["operation"]["args"];
        assert_eq!(
            other["objects"]["args"]["objects"]["args"]["excluding"], returned,
            "{name}"
        );
        assert_eq!(
            other["destination"]["Battlefield"]["arrival"]["states"][0]["AttachedTo"],
            node!({"kind":"MoveArrivalAt","args":{"result":primary["result"],"zone":"Battlefield"}}),
            "{name}"
        );
        let trail = engine().trail_of(name, reading, text).unwrap().unwrap();
        assert_eq!(
            engine()
                .print_trail(name, reading, &trail)
                .unwrap()
                .as_deref(),
            Some(text)
        );
    }
}
