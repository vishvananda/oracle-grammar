//! A continuing permission identifies its population, uses and per-use effects.
use super::reported_reader_corrections::{found, read};
use super::{compositional, node, printed_types, validate_abilities};

#[test]
fn cast_and_play_have_different_events_even_with_the_same_permission() {
    let a = read(
        "The Ruinous Powers",
        "Enchantment",
        "{2}{B}{R}",
        "At the beginning of your upkeep, choose an opponent at random. Exile the top card of that player's library. Until end of turn, you may play that card and you may spend mana as though it were mana of any color to cast it. When you cast a spell this way, its owner loses life equal to its mana value.",
    );
    let b = read(
        "Fires of Mount Doom",
        "Legendary Enchantment",
        "{2}{R}",
        "When Fires of Mount Doom enters, it deals 2 damage to target creature an opponent controls. Destroy all Equipment attached to that creature.\n{2}{R}: Exile the top card of your library. You may play that card this turn. When you play a card this way, Fires of Mount Doom deals 2 damage to each player.",
    );
    let cast = found(&a, "PlayPermission")[0];
    let play = found(&b, "PlayPermission")[0];
    assert_eq!(cast["action"], "Either");
    assert_eq!(play["action"], "Either");
    let trigger = &cast["terms"]["effects"];
    assert_eq!(trigger[0]["kind"], "Event");
    assert_eq!(trigger[0]["args"]["Spell"]["event"], "Cast");
    assert_eq!(trigger[1]["kind"], "Program");
    assert_eq!(found(&trigger[1], "OwnerOf")[0]["kind"], "EventSubject");
    assert_eq!(
        found(&trigger[1], "ObjectProperty")[0]["object"]["kind"],
        "EventSubject"
    );
    let either = &play["terms"]["effects"];
    assert_eq!(either[0]["args"]["Player"]["event"], "PlaysCard");
    assert_eq!(either[1]["kind"], "Program");
    assert_eq!(
        found(&either[1], "DealDamage")[0]["source"]["kind"],
        "Source"
    );
}

#[test]
fn a_cast_trigger_requires_a_cast_and_uses_the_announced_spell_filter() {
    let mut a = read(
        "Galea, Kindler of Hope",
        "Legendary Creature — Elf Knight",
        "{1}{G}{W}{U}",
        "Vigilance\nYou may look at the top card of your library any time.\nYou may cast Aura and Equipment spells from the top of your library. When you cast an Equipment spell this way, it gains \"When this Equipment enters, attach it to target creature you control.\"",
    );
    let permission = found(&a, "PlayPermission")[0];
    let trigger = &permission["terms"]["effects"];
    assert_eq!(
        trigger[0]["args"]["Spell"]["spells"],
        node!({"kind":"Subtype","args":"Equipment"})
    );
    assert_eq!(found(&trigger[1], "ChangeSpell").len(), 1);
    let mut invalid = permission.clone();
    invalid["terms"]["effects"][0]["args"] = node!({"Player":{"event":"PlaysLand","players":{"kind":"One","args":{"kind":"AbilityController"}},"objects":null}});
    let original = permission.clone();
    crate::traverse::replace(&mut a, &original, &invalid);
    assert!(validate_abilities(&a).is_err());
}

#[test]
fn a_plural_cast_permission_has_no_total_and_keeps_the_entry_counter() {
    let a = read(
        "Intrepid Paleontologist",
        "Creature — Human Druid",
        "{1}{G}",
        "{T}: Add one mana of any color.\n{2}: Exile target card from a graveyard.\nYou may cast Dinosaur creature spells from among cards you own exiled with this creature. If you cast a spell this way, that creature enters with a finality counter on it. (If a creature with a finality counter on it would die, exile it instead.)",
    );
    let p = found(&a, "PlayPermission")[0];
    assert_eq!(p["action"], "CastSpell");
    assert!(p["terms"]["limit"].is_null());
    assert_eq!(
        found(&p["terms"]["effects"], "Vocabulary")[0]["form"],
        "FinalityCounter"
    );
}

#[test]
fn kotose_grants_one_play_across_both_exile_arrivals() {
    let a = read(
        "Kotose, the Silent Spider",
        "Legendary Creature — Human Ninja",
        "{3}{U}{B}",
        "When Kotose enters, exile target card other than a basic land card from an opponent's graveyard. Search that player's graveyard, hand, and library for any number of cards with the same name as that card and exile them. Then that player shuffles. For as long as you control Kotose, you may play one of the exiled cards, and you may spend mana as though it were mana of any color to cast it.",
    );
    let steps = &a[0]["args"]["body"]["instructions"];
    let permissions = found(steps, "PlayPermission");
    assert_eq!(permissions.len(), 1);
    let p = permissions[0];
    assert_eq!(p["terms"]["limit"], node!({"Total":1}));
    assert_eq!(p["cards"]["kind"], "Union");
    for (index, step) in [0usize, 2].into_iter().enumerate() {
        let effect = &steps[step]["args"];
        assert_eq!(effect["operation"]["kind"], "Move");
        assert_eq!(
            p["cards"]["args"][index],
            node!({"kind":"Transition","args":{"result":effect["result"],"phase":"After"}})
        );
    }
}

#[test]
fn the_opponent_named_at_announcement_survives_a_control_change() {
    let a = read(
        "Rules of Acquisition",
        "Sorcery",
        "{3}{U}{U}",
        "Choose one —\n• Follow the 3rd Rule — Gain control of target nonland permanent an opponent controls. That opponent draws three cards.\n• Follow the 98th Rule — Target opponent gains control of target nonland permanent you control. If they do, you draw three cards.",
    );
    let options = &a[0]["args"]["announcement"]["modes"]["options"];
    let steps = &options[0]["body"]["instructions"];
    let target = &steps[0]["args"]["operation"]["args"]["affected"]["Objects"]["args"];
    assert_eq!(
        found(steps, "Draw")[0]["players"]["args"],
        node!({"kind":"AsOf","args":{"moment":"ThisSpellCast","player":{"kind":"ControllerOf","args":target}}})
    );
    assert!(found(&options[1], "AsOf").is_empty());
    let mut spell = compositional(
        "Gain control of target nonland permanent an opponent controls. That opponent draws three cards.",
    );
    spell[0]["args"]["body"]["instructions"][1]["args"]["operation"]["args"]["amount"]["args"] =
        node!(2);
    let text = printed_types(&spell, &["Sorcery"]);
    assert!(text.contains("That opponent draws two cards."), "{text}");
}
