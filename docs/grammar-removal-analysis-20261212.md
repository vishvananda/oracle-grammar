# Removing rules and simplifying the grammar

Review of `d5d3638b`, 2026-12-12. The original experiments below used
isolated grammar copies. See [implementation and validation](grammar-cleanup.md#ordered-choices-and-shared-constructions)
for the combined results and the rules retained after testing.

## Recommendation

Start with **45 redundant alternatives in 35 parents**. Each one repeats a
route to a production available through an earlier choice. The full trial
preserved every source reading, gained three exact default prints and lost
none. It left 14 parents with a single child. Inlining those passed a
focused trial. I recommend combining the two edits in one implementation
batch, then checking that batch across the whole population.

For a larger simplification, share the construction of families with the
same typed meaning and a single changing operand. Preserve each original
choice position. For print speed, measure complete verified searches before
discarding specialized routes. Removing one such route on River's Grasp
increased the total work.

| Order | Work | Decision |
| --- | --- | --- |
| 1 | Remove the [45 repeated routes](#trial-manifest) | Take the measured batch together. Regenerate grammar-bound keys and trails. |
| 2 | Inline the 14 new aliases | Update the 41 captured references and check the combined result on the full snapshot. |
| 3 | Factor two contiguous groups of three wrappers | Keep the same legal operands and test the inverse on edited IR. |
| 4 | Share the 93 spell constructions | Leave the alternatives in place. Check the expanded grammar before extending this approach. |
| 5 | Review the 716 unseen and 206 individually avoidable candidates by family | Require a replacement path or a reason to retire the supported language. Keep useful special cases. |

These figures overlap. They measure alternatives, declarations and shared
patterns at different stages. Adding them would overstate the reduction.

## Where removal is defensible

The current grammar has 34,441 named phrase rules, 1,186 anonymous groups
and 63,786 alternatives. The [previous passes](grammar-cleanup.md)
removed the disconnected declarations, most identical rules and many
simple aliases. A fresh check found zero identical compiled alternatives
within a named rule. Comparing ordered compiled alternatives, capture
positions, elaborated semantics, types and preferences to a fixed point
left just two equivalent named pairs. Keep both pairs.

* `st_room` and `noun_room` have different responsibilities in generated
  subtype vocabulary and display.
* `keyword_nonmana_mined_cost` and `mined_cost` are distinct extension
  points whose current constituents happen to coincide.

Ignoring order in unannotated choices would give 89 groups with 96 extra
names. Order affects the printer even when it leaves the same set of
readings. For the 913 extra equivalent anonymous groups, sharing immutable
compiled data can preserve the source occurrences. Measure load and memory
before changing the table layout.

### Repeated paths through an ordered choice

Follow only named, preference-free choices with no semantic annotation
where each alternative is exactly one uncaptured rule reference. Stop at
every other rule. Treat that rule's identity as the endpoint, including
its entire meaning. The graph of these simple choices was acyclic.

For each parent, walk left to right. Keep a branch if it contributes any
new endpoint. Otherwise record the earlier paths covering every endpoint
and remove the later branch. Keep the first occurrence of each endpoint
in its original order. This preserves the ordered list of distinct
endpoints. I verified this order for all 4,010 simple choices and
reconstructed the trial grammar byte for byte from the manifest below.
Changes to beam selection, work bounds and named derivations still need
separate tests.

For example, `event_damage_kind` offers `prevent_damage` followed by
`damage_kind_noncombat`. The former already includes the latter.
Removing the direct branch retains the noncombat rule. In
`mana_spell_filter`, the earlier choices already cover `quality` and
`mana_kicked`. The trial touched 14 modules and retained every endpoint in each
edited choice. No named child lost its last incoming reference. No rule
definition was deleted.

| Full trial | Current | 45 branches removed |
| --- | ---: | ---: |
| Named rules | 34,441 | 34,441 |
| Alternatives | 63,786 | 63,741 |
| Faces with matching native outcomes apart from counters | 34,896 | 34,896 |
| Parser steps | 22,797,871 | 22,795,215 |
| Rule calls | 11,879,529 | 11,879,529 |
| Exact keyed or ordered-trail readings | 34,933 | 34,933 |
| Exact default readings | 22,830 | 22,833 |
| Verified alternate defaults | 12,103 | 12,100 |

Parser steps and memo hits each fell by 2,656. Of the faces with work counters,
2,392 improved and 32,456 tied. All 43,807 family cases passed. Display
templates matched after substituting the fingerprint. Refusal details
matched for 754 truncated texts and three vocabulary probes.

Removing the direct `change_pump_for_each` path under
`static_pump_change` caused all six default wording changes. It remains
available through `static_change`. Removing just this path reproduced
all six changes, and restoring it in the trial reversed them on those
six faces.

* Necrosquito, Trawler Drake and Earthen Goo gained exact Oracle text.
* Rose Tyler, Mirror Box and Evolving Adaptive changed between verified
  alternatives. Rose Tyler still prints “for each time counters”. Keep
  singular agreement after “each” as a separate wording fix.

The 128-face width-eight sample kept its ordered spellings and derivation
counts. Joins fell from 917,971 to 917,969. The four expensive retry
cases kept identical work counts. This cleanup alone will have little
effect on release time.

## Why frequency alone fails

The [incidence map](grammar-cleanup.md#current-source-rule-map) includes
all successful derivations. A face requires a rule if **any** supported
reading would be lost without it. An avoidable rule can appear in a valid
derivation even when each reading has another derivation.

| Use in the original source | Named rules |
| --- | ---: |
| Required on multiple faces | 10,233 |
| Required on exactly one face | 18,020 |
| Observed but individually avoidable everywhere | 2,701 |
| Absent from successful source parses | 3,487 |

### Alternative paths can depend on one another

Disabling all 2,701 individually avoidable rules together affected 10,630
source records. Of 10,610 card faces, 9,734 kept every reading, 856 lost
syntax coverage and 20 failed binding. Of 20 sticker sheets, five lost at
least one rules-bearing row. The other 15 retained every row. No limit
refusal was counted as a grammar failure.

For 43 of the failures, including Redcap Raiders, the only two avoidable
rules observed were `cost_tap_controlled_untapped` and `cost_tap_untapped`.
One path handles “you control” explicitly. The other can absorb it into the
filter. Keep the specific production available to compound costs such as
`cost_tap_controlled_and_sacrifice` even if a direct alternative can later
be removed from `cost_words_activation`.

The 881 failures involve 1,227 distinct avoidable rules. The other 1,474
make a better initial screen. A more precise follow-up would retain at
least one complete derivation **per reading** across source and synthetic
cases. A cheap conservative implementation can start with all required
rules, then add the lowest-cost compatible path for each uncovered reading
and rescan the affected records. Charge for additional declarations and
ambiguity. Reward shared coverage and verified printing. Recheck the whole
batch because work limits and ranking depend on the active alternatives.

### Rules the source snapshot misses

I traced all 36,631 positive family cases, checking their bound readings,
and all 12,103 verified alternate defaults, including 29 sticker sheet
prints. The other 7,176 family cases test refusal. The default audit
checked the printed digest and the requested reading before tracing all
accepted readings of each alternate text.

Of the 3,487 absent rules, 1,088 were required by family inputs and
190 by alternate texts. Those sets overlap by 97 rules. For example,
`explicit_object_controller` was required on 110 alternate texts and
`hybrid_either_reversed` on 47. A printer can legitimately express a
controller as “the controller of” or reverse the order of hybrid colors.
Keep that support until a replacement proves sufficient.

The table below applies exclusions in order. Each declaration counts in
one row. “Observed elsewhere” means at least one successful derivation
on those inputs used the rule, even when another path existed.

| Reason to set a rule aside | Absent | Individually avoidable |
| --- | ---: | ---: |
| Empty extension hooks and dependent wrappers | 76 | 0 |
| Generated subtype vocabulary | 1,288 | 3 |
| Required by positive family cases | 1,080 | 219 |
| Required by alternate default texts | 86 | 119 |
| Observed elsewhere in families or default texts | 136 | 2,058 |
| Reserved names or references outside phrase EBNF | 10 | 9 |
| Involved in a joint failure above | 0 | 87 |
| Required by new synthetic examples | 95 | 0 |
| **Remaining for review** | **716** | **206** |

The 76 inactive declarations comprise 37 `never_` placeholders, 37
empty hooks and two dependent wrappers. Check productivity by admitting a
rule when every child of at least one alternative is productive. No
disconnected component remained after allowing the external roots and
reserved names. Starting only from `card` and `abilities` misses 179 names,
including other entry points such as `card_text` and `station_source`.

### Generate a counterexample before deleting a rare production

Before the synthetic check, 811 absent rules remained. I looked for
literal word sequences with a sibling that was required by an existing
family input. Swapping the sibling's words in **new test inputs** yielded
698 proposals for 110 rules. Of those, 470 inputs required the substituted
rule, covering 95 rules. Two examples are “If you would learn, proliferate
twice instead.” and “Skip your untap step if you have no cards in hand.”
Only successful, fully bound inputs count as positive evidence. This test
establishes language support, without asserting that these texts are
published cards.

Of the remaining 716, 550 take operands. Extend this test to typed slots
and edited ASTs before broadening deletion. Start with actions (132),
continuous effects (62) and card structure (48). Review alternatives
inside their parent and check direct callers, notes, entry points,
vocabulary, agreement and existing print keys.

The 206 remaining avoidable rules touch 261 source records, including
two sticker sheets. Disabling them together with the 811 absent rules
preserved all readings on those 261 records. That only tests source
acceptance. For instance, `cascade_reminded_text` occurs on 31 source
faces and could still affect how its reminder is recovered. Forty-eight
of the 206 carry a preference. Require print and family checks for the
proposed batch.

## Reducing the authoring burden

### Keep singletons with their semantic families

The 18,020 rules required by exactly one face are spread across 8,443
faces. Of them, 12,944 have captured operands and 656 occur on multiple
source faces. Synthetic inputs require 14,160 of those same 18,020 rules.
A singleton label says little about generality.

Keep declarations in the module for the operation, event or condition.
Use the generated `singletons.tsv` as the card index, with a short source
comment only for an unusual interpretation or an intentional exception.
A separate card-by-card file would split shared operand types from their
callers and drift whenever a new face uses the same rule.

### Share typed constructions while preserving placement

Grouping by ordered terminals, operand positions, type, elaborated meaning
and preferences, while allowing different child rules, finds 1,283
groups covering 5,160 declarations with operands. That is a search index.

A narrower screen requires one alternative, one direct use by an
unannotated choice, no anonymous child or preference, no protected name
and exactly one varying captured rule position. Taking disjoint groups of
three or more, largest first, yields 105 groups covering 666 rules. Of
these, 421 are required singletons. A shared wrapper plus a child choice
would theoretically save 456 names. **Only two groups are contiguous**
in their parent, so that figure substantially overstates straightforward
inlining opportunities.

1. Try the `return_greatest_owned_card` group first. Its three adjacent
   alternatives in `instructions` share a move and differ in their
   graveyard selection. Keep the power, toughness and ordinary criteria,
   including the tie qualifier.
2. Try the three recursive `backup_mixed_tail` alternatives next. Keep
   the separate stopping case and test line order, keyword grouping and
   nesting limits. Each of these first two consolidations saves one name
   if implemented with a new wrapper and a new choice.
3. For the largest group, 93 spells under `ability` combine an instruction
   list with a period and the same spell construction. They span 1,576
   positions in a 2,412-way choice. Moving them together would reorder
   unrelated abilities. Share the typed construction in the declaration
   loader only if it expands to the existing ordered symbols, named
   captures, elaborated `@sem`, types and preferences, with original
   source locations. Keep one semantic definition serving both directions.
   First measure the reduction in authored text against the loader and
   tooling changes. The number of runtime choices can stay the same.

Avoid independently widening two operands. An event and a body may only
be legal together in the listed pairs. The same constraint applies to
pronouns, agreement, targets, owner and controller, shared X and result
receipts. Retain the [print-shape restrictions](print-shapes.md).
A representation that expands exactly to the original pairs is preferable
to relying on validation to reject newly invented combinations.

### Follow-up on simple choices

The trial creates 14 aliases with no semantic annotation or preference.
I simulated the redirects together after the cuts. The 46 callers include
41 that capture the child. I found no new duplicate alternatives, capture
collisions, numbered uses of these names or references to them outside
the phrase grammar in the checked repository.

* `ability_cost_note_head`, `cast_bound_value`, `chosen_prevention_recipient`,
  `conjured_duplicate_target`, `damage_event_source`
* `defender_other_rule_pl`, `defender_other_rule_sg`,
  `entry_continuing_changes`, `event_damage_kind`, `hexproof_object_filter`
* `own_reveal_partition_destination`, `return_member_filter`,
  `return_next_step`, `returned_count_noun`

The focused trial inlined all 14 in a second copy of the 45-cut grammar.
It produced fingerprint `769a46ad8bdabb5c`. The test covered 186 source
faces using the aliases and 44 further faces using them in alternate
default text. All 230 retained their complete readings, exact keyed or
trail prints and previous default spellings relative to the 45-cut trial.
The 202 synthetic cases observed using the aliases came from 47 families.
All 432 cases in those families passed. Only the 45-cut grammar has had
the full population check so far. A changed rule can still influence a
failed attempt elsewhere in the printer.

There are also 229 multi-way choices used once by another simple choice
after excluding protected names. Flattening those would obscure some useful
families and increase the width of large parents. Review small, local
choice chains first. Retain the [four previous ranking exceptions and
special entry points](grammar-cleanup.md#pass-through-rules-and-verified-trigger-printing).

## When fewer rules cost more

I also tested two narrower changes against the current grammar, separately
from the 45-branch trial. One variant removed the dedicated River's Grasp
spell alternative and the direct `event_becomes_monstrous` alternative.
The other kept the direct event and removed `singular_becomes_monstrous`
from the general event's kind choice. These trials removed incoming
alternatives and kept the declarations for measurement.

The union of the observed dependencies covered 18 source faces. Both trials
preserved the full reading sets, 18 exact keyed or trail prints and all 18
default spellings. Their effects on the search were different.

* **River's Grasp.** Keep `spell_spent_return_and_discard` and its helper
  `spent_return_owner_hand`. Removing the dedicated path reduced width-eight
  wordings from 66 to 56 and joins from 29,367 to 27,417. A complete verified
  print still had to search beyond that narrow pass. It took more time
  and allocated more memory. This card combines two conditional instructions,
  separate targets, hand observation, choice, discard and a reminder.
* **Polukranos, World Eater.** With either event path, width eight produced
  the same 16 wordings. Expanded nodes fell from 27,391 by just one or two.
  Check the difference between `object_ref` and `event_singular_subject`
  on edited inputs before choosing one route. Keep both for now. The first
  performance investigation should follow the shared X and distribution
  references across the activated and triggered abilities.

| Verified print | Median wall ms | Median CPU ms | Allocations | Allocated bytes |
| --- | ---: | ---: | ---: | ---: |
| River's Grasp, current | 3,071 | 3,065 | 4,360,223 | 400,234,779 |
| River's Grasp, general | 3,440 | 3,438 | 5,091,504 | 471,575,057 |
| Polukranos, current | 2,410 | 2,408 | 7,526,607 | 536,859,731 |
| Polukranos, general | 2,398 | 2,398 | 7,523,484 | 536,411,119 |
| Polukranos, direct | 2,290 | 2,288 | 7,507,283 | 535,496,639 |

These are medians of six rotated single-threaded passes after warm-up with
immutable grammar copies and one optimized binary. Each print used an
empty key, original context and whole-card verification. CPU time uses
the worker thread's scheduled time. Grammar load (4.84–5.15 seconds)
and input (0.47–0.66 ms) were outside the timed loops. Allocation counts
come from separate instrumented runs. The host was busy. The first six-pass
run during a load spike put River's Grasp at 1,742 and 3,201 ms and
Polukranos at 2,272, 2,511 and 2,541 ms respectively. The direction
for Polukranos changed, so there is no reliable speed winner there.
For both cards the final default spelling fell outside the width-eight
list in every variant. Profile rejected candidates and wider searches
before optimizing the narrow list.

## Validation plan for subsequent batches

1. Pin the source and build the [rule-to-face map](grammar-cleanup.md#current-source-rule-map).
   Separate observed, required, alternative-text and synthetic uses.
   Check vocabulary generators, extension points, entry points, special
   parsers, style keys and captured references outside the edited module.
2. Compare compiled semantics, operands and permitted choices first.
   Test proposed substitutions on edited operands and negative examples.
   Use focused source replays to investigate overlap failures. A changed
   rule can also enable new readings on previously unrelated inputs.
3. Validate the proposed changes together on the frozen population. Compare
   whole reading sets and notes, semantic roundtrips, exact keyed or trail
   wording, individual empty-key outputs, display and refusal diagnostics.
   Run the family suite. Investigate any loss even if aggregate counts
   improve. Bisect on the changed records before another full run.
4. Recompute incidence and regenerate keys, trails, compiled tables and
   reuse evidence for the resulting fingerprint. Check the compiled and
   source grammars agree before publishing.

### Evidence scope

The allowed population was the same [pinned snapshot](grammar-optimization-20261212.md#validation-and-measurement)
as the previous cleanup. Native outcomes had SHA-256
`234bb29afa279bf93375f1cfd13b2fa9adb874b4e3e3c36d993f77d2ee2c93ed`.
The grammar fingerprint was `a7d27e9507837002` before the 45 cuts and
`f00cd8a6fa9200d5` in the trial. The timing variants used
`ee8aab40435ae345` and `1de47dff834eb4e3`. The trials used the existing
source grammar loader with locked dependencies and rustc 1.98.0,
optimization level 3 and 128 codegen units. The family suite used the
repository's release helper. The experiments did not publish a table,
change the AST or evaluate a new upstream reference.

## Trial manifest

Remove only the indicated direct alternatives from the parent. Retain
the child definitions and the order of all other alternatives. The
`static_pump_change` row is the wording-sensitive edit.

| Parent | Direct alternatives removed in the trial |
| --- | --- |
| `abilities` | `abilities_last_other_kind` |
| `instructions` | `return_up_to_graveyard_hand`, `flip_coin_win_or_lose`, `clause_search_three_reveal_hand`, `instead_destroy_postcondition`, `clause_hand_bottom_draw_plus`, `instructions_mana_spent_active_event` |
| `clause_immediate` | `graveyard_return_required` |
| `cast_bound_value` | `cast_bound_spell_value` |
| `returned_count_noun` | `subtype` |
| `conjured_sacrifice_battlefield_name` | `card_name_bear_cub` |
| `mana_spell_filter` | `quality`, `mana_kicked` |
| `ability_cost_note_head` | `keyword_equip`, `keyword_equip_once_word`, `keyword_flashback` |
| `resolution_ordinal` | `library_depth_fourth` |
| `static_pump_change` | `change_pump_for_each` |
| `static_change` | `change_skip_controllers_untap` |
| `entry_continuing_changes` | `entry_self_skip_untap` |
| `hexproof_object_filter` | `contextual_other_filter` |
| `lost_list_keyword` | `lost_hexproof` |
| `defender_other_rule_sg` | `defender_damage_sg` |
| `defender_other_rule_pl` | `defender_damage_pl` |
| `graveyard_target_count` | `graveyard_one_or_two` |
| `library_depth` | `library_depth_fourth` |
| `look_where_value` | `value_distinct_creature_types` |
| `own_reveal_partition_destination` | `until_battlefield_tapped_attacking` |
| `event_damage_kind` | `damage_kind_noncombat` |
| `mana_plural_sources` | `st_plains` |
| `chosen_prevention_recipient` | `prevent_to_player_or_noun` |
| `operation_plain` | `double_each_counter_kind`, `flip_counted_coins`, `conjure_named_battlefield` |
| `planeswalk_turn` | `turn_first_main` |
| `damage_event_source` | `source_another_yours` |
| `return_next_step` | `delayed_move_any_upkeep` |
| `activation_condition_program` | `program_paid_activation_continuation` |
| `filter_plural` | `plural_outlaw` |
| `return_member_filter` | `subtype` |
| `token_recipe` | `token_recipe_explicit_name` |
| `token_ability_body` | `activated_ability` |
| `program_sentence` | `hand_exile_draw_play_program` |
| `token_ability_sentence` | `static_ordinary_ability` |
| `conjured_duplicate_target` | `target_card_opponent_graveyard` |
