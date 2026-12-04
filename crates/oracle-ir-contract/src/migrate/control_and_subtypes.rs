//! Schema-238 upgrades for literal edits and control conditions.
use super::{entry_payloads::Region, *};
use crate::semantics::subtype_edits;

pub(super) fn variant(owner: &str, value: &mut Value, path: &str) -> Result<Vec<Region>, String> {
    let args = &value["args"];
    let edit = match owner {
        "Condition::Controls" => return controls(value, path),
        "Change::GrantAbility" if args["kind"] == "Keyword" => {
            let keyword = value["args"]["args"].take();
            *value = node!({"kind":"GrantKeyword","args":keyword});
            return Ok(vec![Region {
                source: format!("{path}/args"),
                moves: vec![(format!("{path}/args/args"), format!("{path}/args"))],
            }]);
        }
        "CopyException::AddCreatureTypes"
        | "CopyException::AddArtifactTypes"
        | "CopyException::AddLandTypes" => node!({"Add":args}),
        "CopyException::SetArtifactTypes" => node!({"Replace":{"Artifact":args}}),
        "Change::AddLandType" | "Change::AddArtifactType" => node!({"Add":[args]}),
        "Change::RemoveSubtype" => node!({"Remove":[args]}),
        "Change::RemoveAllLandTypes" => node!({"Clear":"Land"}),
        "Change::SetArtifactType" => node!({"Replace":{"Artifact":[args]}}),
        "Change::SetEnchantmentTypes" => node!({"Replace":{"Enchantment":args}}),
        "Change::SetLandType" | "Change::AddEnchantmentType" => {
            let Ok(operand) = crate::value::from_value::<Operand>(args) else {
                return Ok(vec![]);
            };
            let edit = if owner == "Change::SetLandType" {
                subtype_edits::land_replacement(&operand)
            } else {
                subtype_edits::enchantment_addition(&operand)
            };
            let Some(edit) = edit else { return Ok(vec![]) };
            crate::value::to_value(edit).map_err(|e| e.to_string())?
        }
        _ => return Ok(vec![]),
    };
    *value = node!({"kind":"Subtypes","args":edit});
    Ok(vec![])
}

fn controls(value: &mut Value, path: &str) -> Result<Vec<Region>, String> {
    let args = &value["args"];
    let minimum = args["minimum"]
        .as_u64()
        .filter(|&n| u32::try_from(n).is_ok())
        .ok_or("minimum control count must be a u32")?;
    *value = node!({"kind":"Compare","args":{
        "left":{"kind":"CountObjects","args":{"kind":"Zone","args":{
            "scope":{"Players":{"zone":"Battlefield",
                "players":{"kind":"One","args":args["player"]}}},
            "kind":"Permanent","filter":args["filter"]
        }}},
        "test":{"kind":"Compare","args":{"comparison":"GreaterOrEqual",
            "value":{"kind":"Constant","args":minimum}}}
    }});
    let source = format!("{path}/args");
    let query = format!("{path}/args/left/args/args");
    Ok(vec![Region {
        moves: vec![
            (
                format!("{source}/player"),
                format!("{query}/scope/Players/players/args"),
            ),
            (format!("{source}/filter"), format!("{query}/filter")),
        ],
        source,
    }])
}
