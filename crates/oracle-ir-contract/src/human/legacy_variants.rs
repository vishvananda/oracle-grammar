//! Input-only compatibility for earlier spellings of typed constructors.
use super::syntax::Node;
use crate::ir_schema::{Fields, TypeDef};

pub(super) fn legacy_fields(
    ty: &str,
    variant: &str,
    node: &Node,
) -> Option<(u32, &'static Fields)> {
    let epoch = match (ty, variant) {
        ("Operation", "PlayWith")
        | (
            "PlayerRule",
            "PlayPermissionWith"
            | "PlayPermissionWithCastEffects"
            | "PlayPermissionWithCounterPayment"
            | "LifeForManaAbility",
        )
        | ("EventChange", "ReplaceColoredMana" | "ReplaceManaColor") => 238,
        ("Operation", "PlayCards") if matches!(node, Node::Record(_, fields) if !fields.iter().any(|(k, _)| k == "terms")) => {
            238
        }
        ("Operation", "AllocateObjectPayments") if matches!(node, Node::Record(_, fields) if !fields.iter().any(|(k, _)| k == "controllers_only")) => {
            238
        }
        ("EventChange", "ReplaceMana") if matches!(node, Node::Call(..)) => 238,
        ("EventChange", "PreventDamage") if matches!(node, Node::Name(_) | Node::Scalar(_)) => 238,
        ("EventChange", "RedirectDamage") if matches!(node, Node::Call(..)) => 238,
        ("EventChange", "PreventSomeDamage" | "PreventAllButDamage" | "RedirectSomeDamage")
        | ("Operation", "DealDamageParts" | "DealDamageWith")
        | (
            "CopyException",
            "AddCreatureTypes" | "AddArtifactTypes" | "AddLandTypes" | "SetArtifactTypes",
        )
        | ("Condition", "Controls")
        | (
            "Change",
            "GrantAbility"
            | "AddLandType"
            | "AddArtifactType"
            | "SetArtifactType"
            | "SetEnchantmentTypes"
            | "RemoveAllLandTypes"
            | "RemoveSubtype"
            | "SetLandType"
            | "AddEnchantmentType"
            | "CreatureTypes"
            | "SetPower"
            | "SetToughness",
        ) => 238,
        _ => return None,
    };
    let TypeDef::Enum { variants, .. } = crate::migrate::legacy_variant_type(epoch, ty)? else {
        return None;
    };
    variants
        .iter()
        .find_map(|(name, fields)| (name == variant).then_some((epoch, fields)))
}
