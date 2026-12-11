//! A Saga's explanatory sacrifice clause repeats the final chapter number.
use crate::model::value::Value;
use crate::pattern::{Bindings, Pattern};
use crate::semantic_values::{OwnedValues, SemanticValues};

fn last_chapter<S: SemanticValues>(values: &S, chapters: &S::Item) -> Option<u64> {
    let chapters = values.items(chapters)?;
    if chapters.is_empty() || chapters.len() > 256 {
        return None;
    }
    let mut last = 0;
    for chapter in chapters {
        let chapter = if values
            .field(chapter, "$sym")
            .and_then(|tag| values.str(tag))
            == Some("scope")
        {
            values.items(values.field(chapter, "args")?)?.first()?
        } else {
            chapter
        };
        if values
            .field(chapter, "kind")
            .and_then(|tag| values.str(tag))
            != Some("Triggered")
        {
            return None;
        }
        let args = values.field(chapter, "args")?;
        let event = values.field(args, "event")?;
        let number = values
            .unsigned(values.field(event, "SagaChapter")?)
            .filter(|n| *n != 0 && u32::try_from(*n).is_ok())?;
        last = last.max(number);
    }
    Some(last)
}

pub(crate) fn agree<S: SemanticValues>(
    values: &S,
    chapters: &S::Item,
    printed: &S::Item,
) -> Result<S::Item, S::Error> {
    if last_chapter(values, chapters).is_some_and(|last| values.unsigned(printed) == Some(last)) {
        Ok(chapters.clone())
    } else {
        Err(S::refused("Saga reminder disagrees with the final chapter"))
    }
}

pub(crate) fn unify<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let ([chapters, printed], Some(last)) = (args, last_chapter(&OwnedValues, value)) else {
        return Vec::new();
    };
    chapters
        .unify(value, bindings)
        .into_iter()
        .flat_map(|binding| printed.unify_made(&Value::from(last), &binding))
        .collect()
}
