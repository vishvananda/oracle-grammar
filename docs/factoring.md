# Keeping the grammar general

A rule written for one card reads that card and no other. The measure of a general grammar
is not how many rules it has but how many faces need a rule that no other face needs.
`tools/rule_incidence.py` reports them as `distinct_faces_needing_singletons`. These habits
keep the number down.

## Before adding a rule

1. **Look for the construction.** If a rule already puts the same words and meaning around
   another child, add the new child to that rule's category. `special_spell_program`,
   `special_trigger_program` and `special_turn_program` take whole programs.
   `python3 tools/factor.py copies RULE` lists the rules that share a construction.
2. **Use the widest category that reads correctly.** Write a narrower one only for a text that
   must be refused or a print that would change, and say which in a comment.
   `python3 tools/factor.py categories` lists each choice that a larger one contains.
3. **Declare an inflection as a form** of the rule it inflects.
4. **Refer to a thing by the word the text uses.** Write the pronoun as its category and bind
   the category's capture. Do not write the word and count a position:

   | Text | Child | Not |
   | --- | --- | --- |
   | "it", "that creature" | `it_ref` | `"it"` with `Target{slot:0, index:0}` or `Result{result:@prior, ...}` |
   | "that card" | `current_card_ref` | `Result{result:@marked, ...}` |
   | "that player" | `that_player_word` | `EventSubject` |
   | "they", one player | `they_player` | `Bound(0)` or `EventSubject` |
   | "them", "those creatures" | `group_pronoun`, `those_creatures` | `Selected(@prior)` |
   | "its", "that creature's" | `condition_property_it`, `creature_possessive` | |

   A clause that counts positions reads only after the clause it was written for.
   `@group_reference` finds a plural target, an event's objects, or the population that an
   earlier effect or mass return settled (`src/bind/acted.rs`), so do not write a rule for
   "creatures you control gain X. Untap those creatures". Count a position only where the
   category gives another reading, a worse print, or no antecedent.
   A tap is the exception: its result is what became tapped, but "those creatures" are all it
   tried to tap. `clause_tap_noted_group` notes the group, and `@noted_group` names it.
5. **Offer a phrase where its type is offered.** A phrase that names nothing outside itself
   belongs in the general category of its type (`clause`, `operation_plain`, `program`, `event`,
   `condition`, `changes`), not in a rule that wraps it for one card. Keep it out if it depends
   on its neighbour, by a pronoun or by a description such as "the discarded card", "this way"
   or "those results". The general category would then accept it where no such card exists.

`tools/hygiene.py` refuses a new copy of any construction that three rules already share.
`tools/copy_baseline.json` records how many copies each may have, and the counts only fall.
When a copy is right, because folding it changes a print or a refusal, say why beside it and
record it with `python3 tools/factor.py baseline`.

## Forms

`@also` declares a sibling of the production after it, with some words and children replaced:

```ebnf
/* @also energy_reminded_gets_value: "get"="gets" */
/* @sem Operation::Keyword{actor:@subject, action:KeywordAction::GainEnergy{amount:$value}} */
energy_reminded_value ::= "get" "an" "amount" "of" "{E}" "equal" "to" value
```

Both are ordinary productions, so nothing offers two inflections at once
([print shapes](print-shapes.md)), and the body and meaning are written once. Replacing a child
renames its captures. Each change must occur in the body, and a new child must not already be
there. Several `@also` lines declare several forms. `@prefer` carries over.
`python3 tools/factor.py forms` lists the rules that could be declared this way, and
`declare RULE=BASE` rewrites one.

### Person and number of a category

Never write the same list of verbs once for each person. The lists drift, and no released card
need show it: "each player discards their hand" read while "they discard their hand" did not.
Declare the second list as a form of the first instead:

```ebnf
/* @also verb_own_they: @third=@they */
verb_own_third ::= shuffle_third | sacrifice_choice_third | turn_keyword_third
```

`@third=@they` takes the form of every member: `shuffle_third` gives `shuffle_they`. A member
whose name has no such part must be changed by name (`a=b`), and a member without the form stops
the grammar from loading. So a new verb is offered in every person or in none.

A possessive agrees as well as the verb, so there are more than two:

| Subject | Verb and possessive | Category |
| --- | --- | --- |
| "each player", "that player" | "shuffles their library" | `verb_operation_third` |
| "they" | "shuffle their library" | `verb_operation_they` |
| "that player may" | the same, without the sacrifices, which are payments | `verb_operation_may` |
| "you", an instruction | "shuffle" | `verb_operation_base` |

Verbs with no possessive are in `verb_plain_third`, whose bare form serves both others.

## Folding and merging

```sh
python3 tools/factor.py fold COPY=GENERAL
python3 tools/factor.py merge SMALL=LARGE
```

Neither is safe by construction. A larger choice can read a text twice, read a text that
should be refused, or change which spelling prints first. Most narrow categories that could
not be merged say which earlier result a phrase may name, as in "the sacrificed creature".
Check every edit in this order, cheapest first:

1. `native-export reading-changes outcomes.jsonl changes.jsonl` compares every saved reading
   with the edited grammar in seconds, on faces and sticker sheets. The file must be empty.
   Also try sentences that no card has: a narrower category can refuse them without changing
   any saved reading.
2. `python3 tools/dev.py families` and `python3 tools/dev.py test`.
3. `native-export print-quality outcomes.jsonl quality.jsonl` for the whole population, against
   the same file from before the edit. Compare each reading's `status`.
4. Export the release population again and compare each row's `status`. A release needs one
   reading for every row, and a comparison of saved readings cannot show what it skips.

When many edits go together and one check fails, repeat the check with each edit alone, then
with each left out. That is how the edits of
[the 2026-12-23 review](grammar-factoring-analysis-20261223.md) were settled.
