//! Bottom-up destination migration with explicit origins for every old ID leaf.
use super::{entry_payloads::Region, *};
pub(super) fn variant(owner: &str, value: &mut Value, path: &str) -> Result<Vec<Region>, String> {
    if owner == "EventChange::Entry" {
        let state: EntryState =
            crate::value::from_value(&value["Entry"]).map_err(|e| e.to_string())?;
        value["Entry"] =
            crate::value::to_value(crate::movement::battlefield_state_from_parts(&state)?)
                .map_err(|e| e.to_string())?;
        return Ok(vec![]);
    }
    if matches!(
        owner,
        "Operation::CreateTokens"
            | "Operation::Manifest"
            | "Operation::Meld"
            | "Operation::Populate"
    ) {
        let entry: EntrySpec =
            crate::value::from_value(&value["args"]["entry"]).map_err(|e| e.to_string())?;
        value["args"]["entry"] =
            crate::value::to_value(crate::movement::battlefield_from_parts(&entry)?)
                .map_err(|e| e.to_string())?;
        return Ok(vec![]);
    }
    let fields: &[&str] = match owner {
        "Operation::Move" => &["objects"],
        "Operation::MoveTopCard" => &["actor", "cards", "reveal"],
        "Operation::CounterWith" => &["object", "when"],
        "Operation::Conjure" => &["actor", "card", "count", "owner"],
        "CostPart::Move" => &["selections"],
        "SelectionConstraint::CanMoveTo" => &[],
        _ => return Ok(vec![]),
    };
    let key = if owner.starts_with("Operation::") {
        "args"
    } else {
        owner.split("::").nth(1).unwrap()
    };
    let args = &value[key];
    let entry: EntrySpec = crate::value::from_value(&args["entry"]).map_err(|e| e.to_string())?;
    let at = format!("{path}/{key}");
    let dest_path = format!("{at}/destination");
    let entry_path = format!("{at}/entry");
    let terms_path = format!("{at}/terms");
    let qualifiers_path = format!("{at}/qualifiers");
    let mut output = crate::value::Map::new();
    let mut moves = vec![];
    for field in fields {
        output.insert((*field).into(), args[*field].clone());
        moves.push((format!("{at}/{field}"), format!("{at}/{field}")));
    }
    if owner == "Operation::Conjure" {
        let zone: EventZone = crate::value::from_value(&args["zone"]).map_err(|e| e.to_string())?;
        let spot: Option<ConjureSpot> =
            crate::value::from_value(&args["spot"]).map_err(|e| e.to_string())?;
        let transfer = crate::movement::conjure_from_parts(
            &zone,
            &spot,
            &entry,
            Some((&entry_path, &format!("{at}/spot"), &dest_path)),
        )?;
        output.insert(
            "destination".into(),
            crate::value::to_value(transfer.destination).map_err(|e| e.to_string())?,
        );
        moves.extend(transfer.moves);
    } else {
        let destination: Destination =
            crate::value::from_value(&args["destination"]).map_err(|e| e.to_string())?;
        let ordinary = owner == "Operation::Move";
        let terms: MovementTerms = if ordinary {
            crate::value::from_value(&args["terms"]).map_err(|e| e.to_string())?
        } else {
            MovementTerms::default()
        };
        let hidden =
            if ordinary || matches!(owner, "CostPart::Move" | "SelectionConstraint::CanMoveTo") {
                args["face_down"]
                    .as_bool()
                    .ok_or("movement visibility requires Boolean")?
            } else {
                false
            };
        let transfer = crate::movement::destination_from_parts(
            &destination,
            &entry,
            hidden,
            &terms,
            Some((
                &dest_path,
                &entry_path,
                &terms_path,
                &dest_path,
                &qualifiers_path,
            )),
        )?;
        output.insert(
            "destination".into(),
            crate::value::to_value(transfer.destination).map_err(|e| e.to_string())?,
        );
        if ordinary {
            output.insert(
                "qualifiers".into(),
                crate::value::to_value(transfer.qualifiers).map_err(|e| e.to_string())?,
            );
        }
        moves.extend(transfer.moves);
    }
    value[key] = Value::Object(output);
    Ok(vec![Region { source: at, moves }])
}
