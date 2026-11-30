//! A trigger that returns this card from your graveyard works from the graveyard,
//! unless its event is this object or its host leaving the battlefield: those look
//! back and work on the battlefield.
use super::*;

/// The zones each scoped ability of `reading` works in.
fn scoped_zones(reading: &Value) -> Vec<Value> {
    let mut found = Vec::new();
    visit(reading, "Scoped", &mut found);
    found
        .into_iter()
        .map(|args| args["zones"].clone())
        .collect()
}

#[test]
fn a_return_from_the_graveyard_works_there() {
    for text in [
        "Whenever a Demon you control enters, return this card from your graveyard to your \
         hand.",
        "Whenever you cast a multicolored spell, you may return this card from your \
         graveyard to the battlefield.",
        "Whenever a creature you control dies, you may pay {1}{B}. If you do, return this \
         card from your graveyard to the battlefield.",
    ] {
        let reading = compositional(text);
        assert_eq!(scoped_zones(&reading), [json!(["Graveyard"])], "{text}");
        printed(&reading);
    }
}

#[test]
fn a_departure_trigger_never_works_from_the_graveyard() {
    for text in [
        "When this creature dies, return this card from your graveyard to the battlefield.",
        "Enchant creature\nWhen enchanted creature dies, return this card from your \
         graveyard to the battlefield.",
    ] {
        let readings = engine()
            .parse("Context example", text)
            .map(|parsed| parsed.readings)
            .unwrap_or_default();
        assert!(
            readings
                .iter()
                .all(|reading| !scoped_zones(reading).contains(&json!(["Graveyard"]))),
            "{text}: {readings:#?}"
        );
    }
}

#[test]
fn the_dying_creatures_controller_chooses_targets_and_allocates_counters() {
    let text = "Whenever a creature dies, its controller distributes a number of +1/+1 \
                counters equal to its power among any number of target creatures they control.";
    let reading = compositional(text);
    let target = &reading[0]["args"]["announcement"]["targets"][0];
    let controller = json!({"kind": "ControllerOf", "args": {"kind": "EventSubject"}});
    assert_eq!(target["chooser"], controller);
    assert_eq!(
        target["distribute"],
        json!({"kind": "ObjectProperty", "args": {
            "object": {"kind": "EventSubject"}, "property": "Power",
            "information": "CurrentOrLastKnown"
        }})
    );
    assert_eq!(target["count"]["UpTo"], target["distribute"]);
    assert_eq!(
        reading[0]["args"]["body"]["instructions"][0]["args"]["operation"]["args"]["placements"][0]
            ["amount"],
        json!({"kind": "DistributedShare", "args": target["slot"]})
    );
    assert_eq!(printed_types(&reading, &[]), text);

    let mut edited = reading;
    edited[0]["args"]["announcement"]["targets"][0]["chooser"] = Value::Null;
    assert_ne!(
        engine()
            .print_keyed("Context example", &edited, &[], &[])
            .unwrap()
            .as_deref(),
        Some(text)
    );
}
