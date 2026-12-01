use crate::engine::validate_abilities;
use crate::model::value::{Value, node};
use crate::test_support::engine;

const CHAOS_ORB: &str = concat!(
    "{1}, {T}: If this artifact is on the battlefield, flip it onto the battlefield ",
    "from a height of at least one foot. If this artifact turns over completely ",
    "at least once during the flip, destroy all nontoken permanents it touches. ",
    "Then destroy this artifact."
);

const FALLING_STAR: &str = concat!(
    "Flip Falling Star onto the playing area from a height of at least one foot. ",
    "Falling Star deals 3 damage to each creature it lands on. ",
    "Tap all creatures dealt damage by Falling Star. ",
    "If Falling Star doesn't turn completely over at least once during the flip, it has no effect."
);

const PARATROOPERS: &str = concat!(
    "When this creature enters, flip it from a height of at least one foot. ",
    "Sacrifice this creature unless it turns over completely at least once during the flip ",
    "and lands face up."
);

const CHAOS_CONFETTI: &str = concat!(
    "{4}, {T}: Tear this artifact into pieces. Throw the pieces onto the battlefield ",
    "from a distance of at least five feet. Destroy each permanent that a piece touches. ",
    "Remove the pieces from the game."
);

const BLACKER_LOTUS: &str = concat!(
    "{T}: Tear this artifact into pieces. Add four mana of any one color. ",
    "Remove the pieces from the game."
);

const TRAPEZE_ARTIST: &str = concat!(
    "Flying\nThis creature enters by being flipped from a height of at least one foot ",
    "(about 0.3 meters). If it lands face down or didn't turn over completely at least once ",
    "during the flip, return it to its owner's hand."
);

const SLAYING_MANTIS: &str = concat!(
    "Just a second (As long as this spell is on the stack, players can't move permanents.)\n",
    "This creature enters by being thrown from a distance of at least three feet.\n",
    "When this creature enters, it fights each creature an opponent controls ",
    "that it touched as it entered."
);

fn single_reading(name: &str, text: &str) -> Value {
    let parsed = engine().parse(name, text).unwrap_or_else(|error| {
        panic!("{name}: {error:?}");
    });
    let [reading] = parsed.readings.as_slice() else {
        panic!(
            "{name}: expected a single reading, got {:?}",
            parsed.readings
        );
    };
    validate_abilities(reading).unwrap();
    reading.clone()
}

#[test]
fn physical_cards_roundtrip_from_the_ast() {
    for (name, text, card_type) in [
        ("Chaos Orb", CHAOS_ORB, "Artifact"),
        ("Falling Star", FALLING_STAR, "Sorcery"),
        ("Orcish Paratroopers", PARATROOPERS, "Creature"),
        ("Chaos Confetti", CHAOS_CONFETTI, "Artifact"),
        ("Blacker Lotus", BLACKER_LOTUS, "Artifact"),
        ("Trapeze Artist", TRAPEZE_ARTIST, "Creature"),
        ("Slaying Mantis", SLAYING_MANTIS, "Creature"),
    ] {
        let reading = single_reading(name, text);
        let printed = engine()
            .print_keyed(name, &reading, &[card_type.to_owned()], &[])
            .unwrap();
        assert_eq!(printed.as_deref(), Some(text), "{name}");
    }
}

#[test]
fn trapeze_artist_returns_the_entrant_immediately_after_entry() {
    let reading = single_reading("Trapeze Artist", TRAPEZE_ARTIST);
    assert_eq!(reading[1]["kind"], "Replacement");
    let steps = &reading[1]["args"]["body"]["instructions"];
    let flip = &steps[0]["args"]["operation"]["args"]["change"]["PhysicalEntry"];
    assert_eq!(flip["action"]["FlipCard"]["card"]["kind"], "EventSubject");
    let branch =
        &steps[1]["args"]["operation"]["args"]["change"]["Then"]["instructions"][0]["args"];
    let movement = &branch["then"]["instructions"][0]["args"]["operation"]["args"];
    assert_eq!(movement["objects"]["args"]["kind"], "Source");
    assert!(movement["destination"].get("OwnersHand").is_some());
    let conditions = branch["condition"]["args"].as_array().unwrap();
    assert!(
        conditions
            .iter()
            .any(|test| test["args"]["result"] == steps[0]["args"]["result"])
    );
}

#[test]
fn slaying_mantis_reads_contacts_from_the_triggering_entry() {
    let reading = single_reading("Slaying Mantis", SLAYING_MANTIS);
    let trigger = &reading[2];
    let fight = &trigger["args"]["body"]["instructions"][0]["args"]["operation"];
    assert_eq!(fight["kind"], "FightEach");
    assert_eq!(
        fight["args"]["others"]["args"]["objects"]["kind"],
        "EntryPhysicalContacts"
    );

    let mut unrelated = reading;
    unrelated[2]["args"]["event"]["ZoneChange"]["to"] = node!("Graveyard");
    assert!(
        validate_abilities(&unrelated)
            .unwrap_err()
            .contains("completed battlefield entry")
    );
}

#[test]
fn chaos_orb_self_destruction_is_outside_both_checks() {
    let reading = single_reading("Chaos Orb", CHAOS_ORB);
    let instructions = reading[0]["args"]["body"]["instructions"]
        .as_array()
        .unwrap();
    let [on_battlefield, final_effect] = instructions.as_slice() else {
        panic!("expected independent self-destruction: {instructions:?}");
    };
    let branch = on_battlefield["args"]["then"]["instructions"]
        .as_array()
        .unwrap();
    let [flip, on_turnover] = branch.as_slice() else {
        panic!("expected a flip and its conditional effect: {branch:?}");
    };
    assert_eq!(flip["args"]["operation"]["kind"], "PerformPhysicalAction");
    assert_eq!(
        on_turnover["args"]["condition"]["args"]["result"],
        flip["args"]["result"]
    );
    let destroyed =
        &on_turnover["args"]["then"]["instructions"][0]["args"]["operation"]["args"]["objects"];
    assert_eq!(
        destroyed["args"]["objects"]["args"]["result"],
        flip["args"]["result"]
    );
    assert_eq!(destroyed["args"]["objects"]["args"]["relation"], "Touches");
    assert_eq!(
        destroyed["args"]["filter"],
        node!({"kind":"Not","args":{"kind":"Token"}})
    );
    assert_eq!(
        final_effect["args"]["operation"]["args"]["objects"],
        node!({"kind":"One","args":{"kind":"Source"}})
    );
}

#[test]
fn falling_star_taps_damage_recipients_and_prints_edited_damage() {
    let mut reading = single_reading("Falling Star", FALLING_STAR);
    let branch = &mut reading[0]["args"]["body"]["instructions"][1]["args"];
    let effects = branch["then"]["instructions"].as_array_mut().unwrap();
    let [damage, tap] = effects.as_mut_slice() else {
        panic!("expected damage and tap: {effects:?}");
    };
    let filter = tap["args"]["operation"]["args"]["objects"]["args"]["filter"]["args"]
        .as_array()
        .unwrap();
    assert!(filter.contains(&node!({"kind":"DamagedBy","args":damage["args"]["result"]})));
    damage["args"]["operation"]["args"]["amount"]["args"] = node!(5);
    let printed = engine()
        .print_keyed("Falling Star", &reading, &["Sorcery".into()], &[])
        .unwrap();
    assert_eq!(
        printed.as_deref(),
        Some(FALLING_STAR.replace("deals 3", "deals 5").as_str())
    );
}

#[test]
fn a_card_tear_is_not_a_contact_receipt() {
    let mut reading = single_reading("Chaos Confetti", CHAOS_CONFETTI);
    let effects = reading[0]["args"]["body"]["instructions"]
        .as_array_mut()
        .unwrap();
    let tear = effects[0]["args"]["result"].clone();
    let contacts = &mut effects[2]["args"]["operation"]["args"]["objects"]["args"];
    contacts["result"] = tear;
    assert!(validate_abilities(&reading).is_err());
}
