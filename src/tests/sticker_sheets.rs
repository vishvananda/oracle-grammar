//! Sticker sheets have no ordinary face, so a comparison of faces does not cover them. Each of
//! these sheets needs a rule that no card uses.
use super::reported_reader_corrections::found;
use crate::export::{outcome, scryfall};
use crate::model::value::{Value, from_value, node};

/// The one reading of a sheet, after proving that its own spelling prints back.
fn sheet(name: &str, text: &str) -> Value {
    let engine = crate::test_support::engine();
    let faces = scryfall(&[node!({
        "oracle_id": name, "layout": "normal", "name": name,
        "type_line": "Stickers", "oracle_text": text
    })])
    .unwrap();
    let row = outcome(engine, &faces[0]);
    assert_eq!(row["status"], "unique", "{name}: {row}");
    let card = from_value(&row["readings"][0]["card"]).unwrap();
    let trail = engine
        .sticker_sheet_trail_of(&card, name, text)
        .unwrap()
        .unwrap_or_else(|| panic!("no print for {name}"));
    assert_eq!(
        engine.print_sticker_sheet_trail(&card, &trail).unwrap(),
        Some((name.into(), text.into()))
    );
    row["readings"][0]["card"]["data"].clone()
}

#[test]
fn a_generic_mana_symbol_produces_colorless_mana() {
    let data = sheet(
        "Unglued Pea-Brained Dinosaur",
        "{TK}{TK} — {T}: Add {2}. Spend this mana only to cast creature spells.\n{TK}{TK} — 2/4",
    );
    let added = found(&data, "AddMana");
    assert_eq!(
        added[0]["mana"],
        node!({"Amount": {"color": "Colorless", "amount": {"kind": "Constant", "args": 2}}})
    );
}

#[test]
fn two_exalted_instances_share_one_reminder() {
    let data = sheet(
        "Urza's Dark Cannonball",
        "{TK}{TK} — Exalted, exalted (Whenever a creature you control attacks alone, it gets +1/+1 until end of turn for each instance of exalted among permanents you control.)\n{TK}{TK}{TK} — Shadow (This creature can block or be blocked only by creatures with shadow.)",
    );
    let mechanics = found(&data, "Mechanic");
    assert_eq!(mechanics.len(), 2, "{data}");
    assert!(mechanics.iter().all(|m| m["mechanic"] == "Exalted"));
}

#[test]
fn persist_is_explained_for_a_permanent() {
    let data = sheet(
        "Night Brushwagg Ringmaster",
        "{TK}{TK}{TK} — Persist (When this permanent dies, if it had no -1/-1 counters on it, return it to the battlefield under its owner's control with a -1/-1 counter on it.)",
    );
    assert_eq!(found(&data, "Mechanic")[0]["mechanic"], "Persist");
}

#[test]
fn a_player_rolls_an_extra_die_and_you_ignore_one() {
    let data = sheet(
        "Squid Fire Knight",
        "{TK}{TK} — {T}: The next time target player would roll one or more dice this turn, instead they roll that many dice plus one, then you choose one of those rolls to ignore.",
    );
    assert_eq!(
        found(&data, "ModifyEvent")[0]["change"]["RollExtraDie"],
        node!({"ChosenBy": {"kind": "AbilityController"}})
    );
}

#[test]
fn a_sacrificed_source_divides_its_power_as_damage() {
    let data = sheet(
        "Vampire Champion Fury",
        "{TK}{TK}{TK}{TK} — {2}, Sacrifice this creature: It deals X damage divided as you choose among any number of target creatures, where X is its power.",
    );
    let damage = found(&data, "DealDamage");
    assert_eq!(damage.len(), 1, "{data}");
    assert_eq!(damage[0]["amount"]["kind"], "DistributedShare");
}
