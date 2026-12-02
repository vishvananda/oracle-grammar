//! Native readings and exact print trails for reusable card mechanics.
use super::*;
use crate::engine::empty_card_characteristics;
use crate::model::mtg_types::CardType;

fn roundtrip(name: &str, text: &str, kind: CardType) -> Value {
    let engine = engine();
    let mut context = empty_card_characteristics();
    context.card_types = vec![kind];
    let parsed = engine
        .parse_card(name, text, &context)
        .unwrap_or_else(|error| panic!("{text}: {error:?}"));
    let [reading] = parsed.readings.as_slice() else {
        panic!("expected a unique reading for {text}: {parsed:?}");
    };
    let trail = engine
        .card_key_of(name, reading, &context, text, true)
        .unwrap()
        .unwrap_or_else(|| panic!("missing print trail for {text}"));
    assert_eq!(
        engine
            .print_card_trail(name, reading, &context, &trail)
            .unwrap()
            .as_deref(),
        Some(text)
    );
    reading.abilities.clone()
}

fn counter_payment_reward(abilities: &Value) -> (&Value, Value) {
    let trigger = &abilities[1];
    assert_eq!(trigger["kind"], "Triggered");
    let instructions = trigger["args"]["body"]["instructions"].as_array().unwrap();
    let [payment, branch] = instructions.as_slice() else {
        panic!("expected one optional payment and its reward: {trigger}");
    };
    let receipt = &payment["args"]["result"];
    let operation = &payment["args"]["operation"];
    assert_eq!(operation["kind"], "PayCost");
    assert_eq!(operation["args"]["optional"], true);
    let parts = operation["args"]["cost"]["parts"].as_array().unwrap();
    let [part] = parts.as_slice() else {
        panic!("expected a single removal component: {operation}");
    };
    let removal = &part["RemoveCounters"]["removals"][0];
    assert_eq!(removal["amount"], node!({"Count":"AnyNumber"}));
    assert_eq!(removal["kind"], node!({"PowerToughness":[1,1]}));
    assert_eq!(removal["recipients"]["args"]["args"]["kind"], "Source");
    assert_eq!(branch["kind"], "If");
    assert_eq!(
        branch["args"]["condition"],
        node!({"kind":"PaymentChosen","args":receipt})
    );
    assert_eq!(branch["args"]["otherwise"]["instructions"], node!([]));
    let reward = &branch["args"]["then"]["instructions"][0]["args"]["operation"];
    let count = node!({"kind":"PaidCountersRemoved","args":{
        "payment":{"Resolution":receipt},"component":[0]
    }});
    (reward, count)
}

#[test]
fn upkeep_counter_placement_uses_the_quantity_actually_paid() {
    let name = "Counter Renewal";
    let text = "This creature enters with three +1/+1 counters on it.\nAt the beginning of your upkeep, you may remove any number of +1/+1 counters from this creature. If you do, put that many +1/+1 counters on this creature.";
    let mut abilities = roundtrip(name, text, CardType::Creature);
    let (reward, count) = counter_payment_reward(&abilities);
    assert_eq!(reward["kind"], "PutCounters");
    assert_eq!(reward["args"]["placements"][0]["amount"], count);

    let operation = &mut abilities[1]["args"]["body"]["instructions"][1]["args"]["then"]["instructions"]
        [0]["args"]["operation"];
    operation["args"]["placements"][0]["kind"] = node!({"Named":"ChargeCounter"});
    let reading = crate::engine::CardReading {
        abilities,
        notes: Vec::new(),
    };
    let mut context = empty_card_characteristics();
    context.card_types = vec![CardType::Creature];
    let printed = engine()
        .print_card_keyed(name, &reading, &context, &[])
        .unwrap()
        .unwrap();
    assert!(
        printed.contains("put that many charge counters on"),
        "{printed}"
    );
}

#[test]
fn upkeep_token_creation_uses_the_quantity_actually_paid() {
    let prefix = "This artifact enters with three +1/+1 counters on it.\nAt the beginning of your upkeep, you may remove any number of +1/+1 counters from this artifact. If you do, create that many 1/1 colorless Insect artifact creature tokens";
    for (tail, abilities) in [
        (".", 0),
        (" with flying.", 1),
        (" with flying and \"This token can't be enchanted.\"", 2),
        (
            ". They each have flying and \"This token can't be enchanted.\"",
            2,
        ),
    ] {
        let text = format!("{prefix}{tail}");
        let reading = roundtrip("Counter Foundry", &text, CardType::Artifact);
        let (reward, count) = counter_payment_reward(&reading);
        assert_eq!(reward["kind"], "CreateTokens");
        let token = &reward["args"]["tokens"][0];
        assert_eq!(token["amount"], count);
        assert_eq!(
            token["recipe"]["Defined"]["abilities"]
                .as_array()
                .map(Vec::len),
            Some(abilities)
        );
    }
}

#[test]
fn cleave_pump_omits_each_printed_bracket_in_the_paid_branch() {
    for (target, grant) in [
        (" [you control]", ""),
        ("", " [and gains flying]"),
        (" [you control]", " [and gains flying]"),
    ] {
        let text = format!(
            "Cleave {{3}}{{G}}\nTarget creature{target} gets +3/-1{grant} until end of turn."
        );
        let abilities = roundtrip("Veteran's Resolve", &text, CardType::Instant);
        let branch = &abilities[0]["args"];
        assert_eq!(abilities[0]["kind"], "CostBranch");
        let mut paid = Vec::new();
        visit(&branch["paid"], "GrantKeyword", &mut paid);
        visit(&branch["paid"], "ControlledBy", &mut paid);
        assert!(paid.is_empty());
        let mut unpaid = Vec::new();
        visit(&branch["unpaid"], "GrantKeyword", &mut unpaid);
        assert_eq!(unpaid.len(), usize::from(!grant.is_empty()));
        unpaid.clear();
        visit(&branch["unpaid"], "ControlledBy", &mut unpaid);
        assert_eq!(unpaid.len(), usize::from(!target.is_empty()));
    }
}

#[test]
fn printed_backup_suffix_excludes_backup_itself() {
    let name = "Veteran Patrol";
    let abilities = roundtrip(
        name,
        "Backup 2\nFlying\nBackup 1\nVigilance",
        CardType::Creature,
    );
    assert_eq!(
        abilities[0]["args"]["abilities"],
        node!([abilities[1], abilities[3]])
    );
    assert_eq!(abilities[2]["args"]["abilities"], node!([abilities[3]]));
    let abilities = roundtrip(name, "Flying\nBackup 2", CardType::Creature);
    assert_eq!(abilities[1]["args"]["abilities"], node!([]));
}

#[test]
fn convert_followup_uses_a_successful_conversion_and_an_introduced_name() {
    let text = "Whenever you cast a spell with an odd mana value, convert this permanent. If you do, create Harbor Sentry, a legendary 4/1 red Robot artifact creature token with menace.";
    let abilities = roundtrip("Patrol Station", text, CardType::Artifact);
    use crate::model::ir;
    let abilities: Vec<ir::Ability> = crate::model::value::from_value(&abilities).unwrap();
    let [ir::Ability::Triggered { body, .. }] = abilities.as_slice() else {
        panic!("expected the cast trigger: {abilities:?}");
    };
    let [
        ir::Instruction::Effect {
            result,
            operation:
                ir::Operation::PayCost {
                    cost,
                    optional: false,
                    ..
                },
        },
        ir::Instruction::If {
            condition: ir::Condition::PaymentChosen(receipt),
            then,
            ..
        },
    ] = body.instructions.as_slice()
    else {
        panic!("expected a mandatory successful conversion: {body:?}");
    };
    assert_eq!(result.0, receipt.0);
    let [ir::CostPart::PlayerAction { body, .. }] = cost.parts.as_slice() else {
        panic!("expected the conversion action: {cost:?}");
    };
    assert!(matches!(
        body.instructions.as_slice(),
        [ir::Instruction::Effect {
            operation: ir::Operation::Keyword {
                action: ir::KeywordAction::Convert {
                    object: ir::ObjectRef::Source
                },
                ..
            },
            ..
        }]
    ));
    let [
        ir::Instruction::Effect {
            operation: ir::Operation::CreateTokens { tokens, .. },
            ..
        },
    ] = then.instructions.as_slice()
    else {
        panic!("expected token creation after success: {then:?}");
    };
    let [
        ir::TokenSpec {
            recipe: ir::TokenRecipe::Defined(definition),
            ..
        },
    ] = tokens.as_slice()
    else {
        panic!("expected one token recipe: {tokens:?}");
    };
    assert!(matches!(&definition.name, ir::TokenName::Explicit(name) if name == "Harbor Sentry"));
}

#[test]
fn shortened_names_in_ordinary_titles_bind_to_the_source() {
    let text = "At the beginning of your second main phase, if Harbor Rescue is tapped, you may put a permanent card from your hand onto the battlefield.";
    let abilities = roundtrip("Harbor Rescue, Friend", text, CardType::Creature);
    let mut conditions = Vec::new();
    visit(&abilities, "ObjectMatches", &mut conditions);
    assert_eq!(conditions[0]["object"]["kind"], "Source");
}

#[test]
fn distinct_craft_retains_the_group_requirement() {
    let abilities = roundtrip(
        "Diverse Workshop",
        "Craft with four creatures with different creature types {0}",
        CardType::Artifact,
    );
    assert_eq!(abilities[0]["kind"], "Craft");
    assert_eq!(
        abilities[0]["args"]["materials"]["args"]["form"],
        "DistinctCreatureTypes"
    );
}

#[test]
fn token_description_binds_the_literal_name_cost_and_cda() {
    let text = r#"Enchant land
Enchanted land has "{1}{G}, {T}: Create a Harbor Beast token." (It's a {1}{G} Lhurgoyf creature with "Harbor Beast's power is equal to the number of card types among cards in all graveyards and its toughness is equal to that number plus 1.")"#;
    let reading = roundtrip("Harbor Lodge", text, CardType::Enchantment);
    let mut created = Vec::new();
    visit(&reading, "CreateTokens", &mut created);
    let [creation] = created.as_slice() else {
        panic!("expected one token creation: {reading:?}");
    };
    let recipe = &creation["tokens"][0]["recipe"]["DefinedWithMana"];
    assert_eq!(recipe["definition"]["name"]["Explicit"], "Harbor Beast");
    assert_eq!(recipe["mana_cost"].as_array().map(Vec::len), Some(2));
    let mut definitions = Vec::new();
    visit(
        &recipe["definition"]["abilities"],
        "SetBasePowerToughness",
        &mut definitions,
    );
    assert_eq!(definitions.len(), 1);
    let mismatched = text.replace("Harbor Beast's", "Harbor Chief's");
    let mut context = empty_card_characteristics();
    context.card_types = vec![CardType::Enchantment];
    assert!(
        engine()
            .parse_card("Harbor Lodge", &mismatched, &context)
            .is_err()
    );
}
