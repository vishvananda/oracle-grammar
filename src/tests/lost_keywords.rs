//! A creature can lose any keyword it can commonly gain, one at a time or in a list.
use crate::model::value::{Value, to_value};

fn readings(text: &str) -> Vec<Value> {
    let types = ["Creature".to_string()];
    crate::test_support::engine()
        .parse_types("Test Choice", text, &types)
        .map(|parsed| {
            parsed
                .readings
                .iter()
                .map(|r| to_value(r).unwrap())
                .collect()
        })
        .unwrap_or_default()
}

fn only(text: &str) -> String {
    let readings = readings(text);
    assert_eq!(readings.len(), 1, "{text}");
    readings[0].to_string()
}

#[test]
fn every_common_keyword_can_be_lost() {
    for (keyword, form) in [
        ("flying", "Flying"),
        ("haste", "Haste"),
        ("vigilance", "Vigilance"),
        ("lifelink", "Lifelink"),
        ("menace", "Menace"),
        ("deathtouch", "Deathtouch"),
        ("reach", "Reach"),
        ("shroud", "Shroud"),
    ] {
        for text in [
            format!("{{T}}: Target creature loses {keyword} until end of turn."),
            format!("{{T}}: Creatures your opponents control lose {keyword} until end of turn."),
        ] {
            let reading = only(&text);
            assert!(reading.contains("LosesAbility"), "{text}");
            assert!(reading.contains(form), "{text}");
        }
    }
    let pair = only("{T}: Target creature loses first strike and vigilance until end of turn.");
    assert_eq!(pair.matches("LosesAbility").count(), 2);
}
