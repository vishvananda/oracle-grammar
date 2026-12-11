//! In an explicit @agree($first, $repeated), both written occurrences
//! describe one operand. The parser has already proved shape and equality.
use crate::pattern::{Item, Pattern};

pub(super) fn repeat_bindings<'a>(pattern: &'a Pattern, emit: &mut impl FnMut(&'a str, &'a str)) {
    match pattern {
        Pattern::Symbol(name, args) => {
            if name == "agree"
                && let [first, repeated] = args.as_slice()
                && let Some((first, repeated)) = first_hole(first).zip(first_hole(repeated))
            {
                emit(first, repeated);
            }
            for arg in args {
                repeat_bindings(arg, emit);
            }
        }
        Pattern::Object(fields) => {
            for (_, field) in fields {
                repeat_bindings(field, emit);
            }
        }
        Pattern::List(items) => {
            for item in items {
                if let Item::One(child) = item {
                    repeat_bindings(child, emit);
                }
            }
        }
        Pattern::Value(_) | Pattern::Hole(_, _) => {}
    }
}

fn first_hole(pattern: &Pattern) -> Option<&str> {
    match pattern {
        Pattern::Hole(name, _) => Some(name),
        Pattern::Symbol(name, args) if name == "agree" => first_hole(args.first()?),
        _ => None,
    }
}
