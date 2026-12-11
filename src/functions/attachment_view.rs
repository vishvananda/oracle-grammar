//! Resolve the source's attachment operand in a rules-text resolution program.
use crate::model::value::Value;
use crate::traverse::{Boundary, boundary};

const LIVE: &str = "AttachedTo";
const RESOLUTION: &str = "AttachedToCurrentOrLastKnown";

/// Keep the grammatical object and its anaphoric introductions intact. An
/// outer relation, such as the creature equipped by an enchanted Equipment,
/// remains live. The same view is used for every direct reference to the host.
pub(crate) fn resolution(ability: &mut Value) -> Result<(), String> {
    if matches!(ability["kind"].as_str(), Some("Activated" | "Triggered"))
        && let Some(body) = ability.pointer_mut("/args/body")
    {
        change_view(body, LIVE, RESOLUTION, 0, &mut 131_072)?;
    }
    Ok(())
}

/// Expose attachment words to the phrase printer. Its verified reparse
/// must recover the resolution view of the supplied ability.
pub(crate) fn projection(ability: &Value) -> Result<Option<Value>, String> {
    use crate::bind::presentation::{core, core_mut};
    if !matches!(
        core(ability)["kind"].as_str(),
        Some("Activated" | "Triggered")
    ) {
        return Ok(None);
    }
    let mut surface = ability.clone();
    if let Some(body) = core_mut(&mut surface).pointer_mut("/args/body")
        && change_view(body, RESOLUTION, LIVE, 0, &mut 131_072)?
    {
        return Ok(Some(surface));
    }
    Ok(None)
}

fn change_view(
    node: &mut Value,
    from: &str,
    to: &str,
    depth: usize,
    work: &mut usize,
) -> Result<bool, String> {
    if depth > 128 || *work == 0 {
        return Err("attachment resolution view exceeds work or depth bound".into());
    }
    *work -= 1;
    if matches!(
        boundary(node),
        Boundary::Ability | Boundary::Holder | Boundary::Target
    ) {
        return Ok(false);
    }
    let mut changed = false;
    match node {
        Value::Object(fields) => {
            if fields.get("kind").and_then(Value::as_str) == Some(from)
                && fields
                    .get("args")
                    .is_some_and(|host| host["kind"] == "Source")
            {
                fields.insert("kind".into(), Value::String(to.into()));
                return Ok(true);
            }
            for child in fields.values_mut() {
                changed |= change_view(child, from, to, depth + 1, work)?;
            }
        }
        Value::Array(items) => {
            for child in items {
                changed |= change_view(child, from, to, depth + 1, work)?;
            }
        }
        _ => {}
    }
    Ok(changed)
}
