//! The reference context a filter operand establishes. Resolve it after pattern
//! functions (notably `@where`) have substituted their expressions.
use super::symbol_name;
use crate::model::value::Value;
use crate::semantic_values::SemanticValues;

/// A closed operand needs no marker. Keep the marker around unresolved pronouns
/// and X, which a surrounding `@where` can still replace with such a pronoun.
pub(crate) fn operand<S: SemanticValues>(
    values: &mut S,
    value: &S::Item,
) -> Result<S::Item, S::Error> {
    if needs_context(values, value) {
        let symbol = values.text("in_filter")?;
        let args = values.list([value.clone()])?;
        values.object([("$sym", symbol), ("args", args)])
    } else {
        Ok(value.clone())
    }
}

fn needs_context<S: SemanticValues>(values: &S, value: &S::Item) -> bool {
    let text = |field| values.str(values.field(value, field)?);
    match text("$sym") {
        Some("it") => return true,
        Some("in_filter" | "holder" | "scope" | "reflexive") => return false,
        _ => {}
    }
    if text("kind") == Some("AnnouncedX") {
        return true;
    }
    values
        .fields(value)
        .is_some_and(|mut fields| fields.any(|(_, child)| needs_context(values, child)))
        || values
            .items(value)
            .is_some_and(|items| items.iter().any(|child| needs_context(values, child)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Context {
    Outside,
    Scalar,
    Query,
}

impl Context {
    pub(super) fn enter(self, value: &Value, symbol: Option<&str>) -> Self {
        match symbol {
            Some("in_filter") => return Self::Scalar,
            Some("holder" | "scope" | "reflexive") => return Self::Outside,
            Some("target") => return Self::Outside,
            _ => {}
        }
        if self == Self::Outside {
            return self;
        }
        let ability = matches!(
            value["kind"].as_str(),
            Some("Spell" | "Activated" | "Triggered" | "ReflexiveTrigger")
        ) && value["args"].get("announcement").is_some();
        if ability {
            return Self::Outside;
        }
        self
    }

    /// A query's domain is evaluated before its predicate introduces a new
    /// candidate. Its zone owner can still name the enclosing candidate.
    pub(super) fn child(self, _parent: &Value, field: &str) -> Self {
        if self == Self::Scalar && field == "filter" {
            return Self::Query;
        }
        self
    }
}

/// Context markers carry no game meaning or spelling in the final IR.
pub(super) fn strip(value: &mut Value) {
    while matches!(
        symbol_name(value),
        Some(
            "member_count_it"
                | "implicit_control_change"
                | "independent_sentence"
                | "literal_damage_itself"
                | "literal_damage_itself_objects"
                | "indefinite_opponent_controller"
                | "in_filter"
                | "damage_actor_value"
                | "its_stat"
                | "fight_prior_counterpart"
                | "reflexive_moved_fight_object"
                | "move_after_current_type"
                | "move_after_actor"
                | "move_after_property"
                | "move_after_other"
                | "distributive_pump_subject"
                | "pump_other_ref"
                | "pump_name_ref"
                | "recipient_value"
                | "remember_object"
                | "remember_operand"
                | "owner_return"
                | "sacrificed_result"
                | "manifest_result"
                | "created_result"
                | "selected_result"
                | "drafted_result"
                | "exiled_card_result"
                | "search_move_result"
                | "seek_move_result"
                | "choice_move_result"
        )
    ) {
        let index = usize::from(symbol_name(value) == Some("recipient_value"));
        *value = value["args"][index].take();
    }
    match value {
        Value::Object(items) => items.values_mut().for_each(strip),
        Value::Array(items) => items.iter_mut().for_each(strip),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::value::node;

    #[test]
    fn queries_capture_an_outer_candidate_and_inner_filters_start_fresh() {
        let scalar = Context::Outside.enter(&Value::Null, Some("in_filter"));
        assert_eq!(scalar, Context::Scalar);
        let query = scalar.enter(&node!({"kind":"CountObjects"}), None);
        assert_eq!(query, Context::Scalar);
        assert_eq!(query.child(&node!({}), "scope"), Context::Scalar);
        let query = query.child(&node!({}), "filter");
        assert_eq!(query, Context::Query);
        assert_eq!(
            query.enter(&Value::Null, Some("in_filter")),
            Context::Scalar
        );
    }

    #[test]
    fn embedded_abilities_keep_their_own_reference_context() {
        assert_eq!(
            Context::Scalar.enter(&Value::Null, Some("holder")),
            Context::Outside
        );
        let ability = node!({"kind":"Activated","args":{"announcement":{}}});
        assert_eq!(Context::Query.enter(&ability, None), Context::Outside);
    }

    #[test]
    fn stripping_contexts_keeps_the_bound_expression() {
        let expr = node!({"kind":"ObjectProperty","args":{"object":{"kind":"Candidate"},"property":"Power"}});
        let mut wrapped = node!({"$sym":"in_filter","at":5,"args":[expr]});
        strip(&mut wrapped);
        assert_eq!(wrapped, expr);
    }

    #[test]
    fn closed_operands_are_shared_but_x_waits_for_substitution() {
        let mut values = crate::semantic_values::OwnedValues;
        let constant = node!({"kind":"Constant","args":3});
        assert_eq!(operand(&mut values, &constant).unwrap(), constant);
        let x = node!({"kind":"AnnouncedX"});
        let annotated = operand(&mut values, &x).unwrap();
        assert_eq!(annotated["$sym"], "in_filter");
        assert_eq!(annotated["args"][0], x);
    }
}
