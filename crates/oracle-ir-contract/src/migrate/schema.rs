//! Immutable input descriptors, independent of whichever IR compiles today.
use crate::ir_schema::{Fields, Schema, Ty, TypeDef};
use std::sync::OnceLock;

fn load_180() -> Schema {
    let value: serde_json::Value =
        serde_json::from_str(crate::ir_schema::frozen_json(180).expect("frozen descriptor exists"))
            .expect("frozen schema-180 descriptors");
    assert_eq!(value["schema_version"], 180);
    serde_json::from_value(value["schema"].clone()).expect("typed schema-180 descriptors")
}
const FIRST_FROZEN_EPOCH: u32 = 194;
const FROZEN_EPOCH_COUNT: usize = (crate::ir::SCHEMA_VERSION - FIRST_FROZEN_EPOCH) as usize;

fn frozen_input(version: u32) -> &'static Schema {
    static INPUTS: [OnceLock<Schema>; FROZEN_EPOCH_COUNT] =
        [const { OnceLock::new() }; FROZEN_EPOCH_COUNT];
    INPUTS[(version - FIRST_FROZEN_EPOCH) as usize].get_or_init(|| {
        let text = crate::ir_schema::frozen_json(version).expect("frozen descriptor exists");
        decode_frozen(text, version).expect("typed frozen schema descriptor")
    })
}

pub(crate) fn decode_frozen(source: &str, version: u32) -> Result<Schema, String> {
    #[derive(serde::Deserialize)]
    struct Descriptor {
        schema_version: u32,
        schema: Schema,
    }
    let descriptor: Descriptor = serde_json::from_str(source).map_err(|error| error.to_string())?;
    if descriptor.schema_version != version {
        return Err("frozen schema version mismatch".into());
    }
    Ok(descriptor.schema)
}

pub(super) fn legacy_authoring() -> &'static Schema {
    static AUTHORING: OnceLock<Schema> = OnceLock::new();
    AUTHORING.get_or_init(|| {
        decode_frozen(crate::ir_schema::frozen_authoring_json(), 185)
            .expect("frozen schema-185 descriptors")
    })
}

pub(super) fn input(version: u32) -> Result<&'static Schema, String> {
    static OLD: OnceLock<Schema> = OnceLock::new();
    static NAMED_TURNS: OnceLock<Schema> = OnceLock::new();
    static LINKED_HISTORY: OnceLock<Schema> = OnceLock::new();
    static ENTRY: OnceLock<Schema> = OnceLock::new();
    static COPY: OnceLock<Schema> = OnceLock::new();
    static PAYLOAD: OnceLock<Schema> = OnceLock::new();
    static KEYWORD: OnceLock<Schema> = OnceLock::new();
    static MODES: OnceLock<Schema> = OnceLock::new();
    static MOVEMENT: OnceLock<Schema> = OnceLock::new();
    static FACTS: OnceLock<Schema> = OnceLock::new();
    static PREDICATES: OnceLock<Schema> = OnceLock::new();
    static CAPTURE: OnceLock<Schema> = OnceLock::new();
    static CURRENT: OnceLock<Schema> = OnceLock::new();
    static RECEIPTS_192: OnceLock<Schema> = OnceLock::new();
    static MANA_REPLACEMENTS_193: OnceLock<Schema> = OnceLock::new();
    match version {
        180 => Ok(OLD.get_or_init(load_180)),
        181 => Ok(COPY.get_or_init(|| {
            let value: serde_json::Value = serde_json::from_str(
                crate::ir_schema::frozen_json(181).expect("frozen descriptor exists"),
            )
            .expect("frozen schema-181 descriptors");
            assert_eq!(value["schema_version"], 181);
            serde_json::from_value(value["schema"].clone()).expect("typed schema-181 descriptors")
        })),
        182 => Ok(PAYLOAD.get_or_init(|| {
            let value: serde_json::Value = serde_json::from_str(
                crate::ir_schema::frozen_json(182).expect("frozen descriptor exists"),
            )
            .expect("frozen schema-182 descriptors");
            assert_eq!(value["schema_version"], 182);
            serde_json::from_value(value["schema"].clone()).expect("typed schema-182 descriptors")
        })),
        183 => Ok(KEYWORD.get_or_init(|| {
            let value: serde_json::Value = serde_json::from_str(
                crate::ir_schema::frozen_json(183).expect("frozen descriptor exists"),
            )
            .expect("frozen schema-183 descriptors");
            assert_eq!(value["schema_version"], 183);
            serde_json::from_value(value["schema"].clone()).expect("typed schema-183 descriptors")
        })),
        184 => Ok(MODES.get_or_init(|| {
            let value: serde_json::Value = serde_json::from_str(
                crate::ir_schema::frozen_json(184).expect("frozen descriptor exists"),
            )
            .expect("frozen schema-184 descriptors");
            assert_eq!(value["schema_version"], 184);
            serde_json::from_value(value["schema"].clone()).expect("typed schema-184 descriptors")
        })),
        185 => Ok(legacy_authoring()),
        186 => Ok(MOVEMENT.get_or_init(|| {
            let value: serde_json::Value = serde_json::from_str(
                crate::ir_schema::frozen_json(186).expect("frozen descriptor exists"),
            )
            .expect("frozen schema-186 descriptors");
            assert_eq!(value["schema_version"], 186);
            serde_json::from_value(value["schema"].clone()).expect("typed schema-186 descriptors")
        })),
        187 => Ok(FACTS.get_or_init(|| {
            let value: serde_json::Value = serde_json::from_str(
                crate::ir_schema::frozen_json(187).expect("frozen descriptor exists"),
            )
            .expect("frozen schema-187 descriptors");
            assert_eq!(value["schema_version"], 187);
            serde_json::from_value(value["schema"].clone()).expect("typed schema-187 descriptors")
        })),
        188 => Ok(PREDICATES.get_or_init(|| {
            let value: serde_json::Value = serde_json::from_str(
                crate::ir_schema::frozen_json(188).expect("frozen descriptor exists"),
            )
            .expect("frozen schema-188 descriptors");
            serde_json::from_value(value["schema"].clone()).expect("typed schema-188 descriptors")
        })),
        189 => Ok(CAPTURE.get_or_init(|| {
            let value: serde_json::Value = serde_json::from_str(
                crate::ir_schema::frozen_json(189).expect("frozen descriptor exists"),
            )
            .expect("frozen schema-189 descriptors");
            serde_json::from_value(value["schema"].clone()).expect("typed schema-189 descriptors")
        })),
        179 => Ok(ENTRY.get_or_init(|| {
            // This is the exact reviewed 179->180 delta applied to an immutable
            // snapshot, not a reconstruction from the current compiled model.
            let mut schema = load_180();
            let TypeDef::Enum { variants, .. } = schema.types.get_mut("Operation").unwrap() else {
                unreachable!()
            };
            for (name, fields) in variants {
                if super::ENTRY_OPERATIONS.contains(&name.as_str()) {
                    let Fields::Named(fields) = fields else {
                        unreachable!()
                    };
                    fields
                        .iter_mut()
                        .find(|(name, _)| name == "entry")
                        .unwrap()
                        .1 = Ty::Vec(Box::new(Ty::Named("Operand".into())));
                }
            }
            let TypeDef::Struct(Fields::Named(fields)) = schema.types.get_mut("EntrySpec").unwrap()
            else {
                unreachable!()
            };
            fields.retain(|(name, _)| name != "controller");
            schema.types.remove("EntryController");
            schema
        })),
        190 => Ok(NAMED_TURNS.get_or_init(|| {
            let value: serde_json::Value = serde_json::from_str(
                crate::ir_schema::frozen_json(190).expect("frozen descriptor exists"),
            )
            .expect("frozen schema-190 descriptors");
            assert_eq!(value["schema_version"], 190);
            serde_json::from_value(value["schema"].clone()).expect("typed schema-190 descriptors")
        })),
        191 => Ok(LINKED_HISTORY.get_or_init(|| {
            let value: serde_json::Value = serde_json::from_str(
                crate::ir_schema::frozen_json(191).expect("frozen descriptor exists"),
            )
            .expect("frozen schema-191 descriptors");
            assert_eq!(value["schema_version"], 191);
            serde_json::from_value(value["schema"].clone()).expect("typed schema-191 descriptors")
        })),
        192 => Ok(RECEIPTS_192.get_or_init(|| {
            let value: serde_json::Value = serde_json::from_str(
                crate::ir_schema::frozen_json(192).expect("frozen descriptor exists"),
            )
            .expect("frozen schema-192 descriptors");
            serde_json::from_value(value["schema"].clone()).expect("typed schema-192 descriptors")
        })),
        193 => Ok(MANA_REPLACEMENTS_193.get_or_init(|| {
            let value: serde_json::Value = serde_json::from_str(
                crate::ir_schema::frozen_json(193).expect("frozen descriptor exists"),
            )
            .expect("frozen schema-193 descriptors");
            serde_json::from_value(value["schema"].clone()).expect("typed schema-193 descriptors")
        })),
        FIRST_FROZEN_EPOCH.. if version < crate::ir::SCHEMA_VERSION => Ok(frozen_input(version)),
        version if version == crate::ir::SCHEMA_VERSION => {
            Ok(CURRENT.get_or_init(|| Schema::of_ir().expect("current IR descriptors")))
        }
        _ => Err("unsupported schema epoch for typed migration origins".into()),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn historical_entry_descriptors_match_the_frozen_179_contract() {
        let schema = super::input(179).unwrap();
        let mut names: Vec<_> = schema.types.keys().collect();
        names.sort();
        let mut signature = String::from("schema_version=179\n");
        for name in names {
            signature.push_str(&format!("{name}: {:?}\n", schema.types[name]));
        }
        assert_eq!(
            signature,
            crate::ir_schema::frozen_signature(179).expect("frozen signature exists")
        );
    }
}
