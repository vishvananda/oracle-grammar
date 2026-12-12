# Grammar optimization analysis, 2026-12-12

At `b29d64f4`, the best first change for speed is to check required tokens
in whole-card verification. For maintainability, start with repeated
alternatives and identical declarations. The two changes solve different
problems. All 675 members of the duplicate groups together accounted for
0.62% of completed parser evaluations and 0.19% of expanded printer
nodes in the instrumented sample.

These experiments used isolated builds of the original grammar. The
[implementation results](grammar-cleanup.md#shared-declarations-and-search-pruning)
cover the subsequent runtime changes and combined duplicate removal.

## Recommended order

1. Enable required-token checks in [verification](#parser-experiment).
   Handle public failure diagnostics before extending them to every parse.
2. [Filter impossible printer candidates](#printer-experiments) earlier.
   Memoize repeated failures only within a single print request.
3. [Batch the four duplicate alternatives and 332 candidate redirects](#first-cleanup-batch)
   after reviewing stored names and captures. Validate the batch together.
4. [Share typed templates](#next-cleanup-batch) while preserving choice
   order. Start with the 95 spell wrappers. Measure the effect on authoring
   size separately from the effect on search work.
5. [Improve wording](#improve-empty-key-wording-independently) on cases
   where the correct text is already available. Track both gains and losses.

## What can be shared

The current grammar loads 34,968 named rules, 1,188 anonymous groups and
65,060 alternatives in total. The [source incidence map](grammar-cleanup.md)
classifies the named rules as follows.

| Source use | Rules |
| --- | ---: |
| Required by more than one face | 10,261 |
| Required by one face | 18,359 |
| Observed, individually avoidable on every face | 2,811 |
| Absent from all successful source derivations | 3,537 |

A rule is required for a face if at least one reading of that face has no
derivation avoiding the rule. Of the 18,359 singletons, 12,958 take captured
operands. Another useful distinction is that 666 singletons occur on more
than one face. For example, `static_pump_self` occurs on 826 faces and only
one requires it. Keep these rules with their semantic families. The largest
places to review are actions (4,783 singletons), continuous effects (2,165),
library operations (1,876) and events (1,450).

### First cleanup batch

1. Remove the second occurrence of each of these four branches. Check the
   effect on alternative indices, saved keys and replay trails.

   | Parent | Repeated branch |
   | --- | --- |
   | `extreme_return_noun` | `noun_planeswalker` |
   | `hand_entry_loop_players` | `hand_entry_unqualified` |
   | `duration` | `until_next_end_step` |
   | `plural_atomic` | `subtype_plural` |

2. Compare the ordered compiled alternatives, capture positions and names,
   elaborated `@sem`, type and preferences. This finds 220 groups of 636
   named declarations, or 416 extra copies. Normalizing capture names by
   position and iterating equivalent child references to a fixed point
   raises the total to 238 groups with 437 extra copies. Those totals overlap.
   Anonymous groups have 873 direct and 927 recursively equivalent extra
   copies. Intern their payloads while retaining the source occurrence,
   parent rule and alternative number.

3. Start with direct matches. Prefer a public or widely used representative.
   Exclude reserved names, references outside EBNF, shared callers within a
   group and anonymous dependencies. This leaves 351 possible redirects.
   Set aside 19 with a numbered capture or potential name collision. The
   remaining **332 candidates in 163 groups** include 323 pass-throughs and
   210 required singletons. They would change 433 compiled callers. A
   simulated substitution created no new repeated alternatives. This is a
   review queue. Loader success, printing, rule names in stored keys and
   callers outside the repository still need checking.

For example, 19 rules including `chosen_player`, `target_player_ref` and
`callback_hand_player` all say `target_player | target_opponent`. Use a
shared generic name and change the corresponding capture in each caller's
`@sem`. The caller still decides what happens to that target.
`emblem_target_player` has the opposite alternative order and belongs to
a separate group.

### Next cleanup batch

Grouping by identical semantics, type, preferences, terminals and capture
positions, while allowing child rules to differ, finds 1,307 groups covering
5,224 declarations with operands. Only some admit a simple factorization.

For a narrower screen, require a single pass-through parent, one alternative
per member, no preferences or anonymous children, and exactly one varying
captured child. Exclude external references and keep disjoint groups of at
least three, largest first. That gives 103 families with 648 members,
including 405 required singletons. One wrapper and one child choice per
family would save 442 declarations **if** they could all be factored.
Only two families occupy contiguous parent alternatives. Preserve each
original position and rule identity when sharing a compiled template.
Moving every member under one parent alternative changes ranking and branch
representation in the printer.

* 95 spell wrappers under `ability` have the same instruction-list capture
  followed by a period. They span 1,749 alternative positions. Examples
  include `spell_mill_optional_return` and `spell_damage_target_life_followup`.
  Share the typed spell construction while retaining the permitted bodies.
* 31 triggered wrappers have the same `event_clause`, comma and variable
  program. In the broader group of 56 similar triggers, 20 event rules occur
  with 55 body rules. Independent choices would admit up to 1,100 pairings.
  Retain the explicit pairs. Apply the same check to replacement effects,
  controller references, delayed actions and result bindings.

Keep the [print-shape restrictions](print-shapes.md) on agreement and
pronouns. The [previous list review](grammar-repetition-review.md) also
records why some fixed arities must be preserved.

### Why zero source uses is insufficient

The previous batch removed 25 disconnected rules. Among the 3,537
remaining unobserved declarations, 1,288 belong to the generated subtype
vocabulary. The reverse search returned nonempty partial derivations from
245 unobserved declarations on the sample, including `named_aura` and
`program_where_sentence`. Partial derivations alone establish neither a
successful print nor a requirement for a rule.

A separate fixed-point check seeded rules with terminal-only alternatives
and admitted a rule once every child of some alternative was admitted.
It left 76 syntactically unproductive names. These are 37 `never_`
placeholders, 37 empty mined or tail hooks, `keyword_nonmana_mined_cost`
and `retained_animation_existing`. Both wrappers depend on empty hooks.
They are candidates for exclusion from compiled search when the hooks are
empty. They incurred zero completed parser evaluations in the sample, so
this has low priority. The 2,811 individually avoidable rules also cannot
be deleted as a group on that evidence. Two equivalent paths can each
provide the other's only fallback.

## Parser experiment

[Whole-card parsing](../src/engine/card.rs) disables `line_station_explicit`
through `without`. [The parser](../src/parse.rs) enables its existing
[required-token masks](../src/grammar/read_requirements.rs) only with no
disabled-rule set and at least two period-then-`if` sequences. The first
condition alone prevents ordinary card parses from taking this path.
The [terminal-prefix index](../src/parse/prefix.rs) has a similar guard.

The trial computed a mask for the remaining input at every position on
non-audit, non-diagnostic parses. A sequence requires the union of its
children's requirements. A choice requires only their intersection.
Missing a required bit proves the branch cannot match. A collision can
keep extra branches alive. Keep the exceptions for numeric words and
other terminals with multiple token representations. The Station rule
remained disabled throughout.

| Full source comparison | Current | Masks and prefixes |
| --- | ---: | ---: |
| Steps | 259,302,110 | 23,030,241 |
| Rule calls | 93,065,903 | 12,075,799 |
| Median steps | 6,904 | 568 |
| 99th percentile steps | 19,761 | 2,005 |
| Beza, the Bounding Spring | 11,235 | 1,062 |

All 34,896 outcome records matched field for field after excluding `work`.
Of the 34,848 records with work counters, 34,487 took fewer steps and 361
tied. The 48 sticker sheets have no comparable counters. The most expensive
1% of faces accounted for only 3.06% of baseline steps.

| Median elapsed ms per face | Current | Masks | Prefixes | Both |
| --- | ---: | ---: | ---: | ---: |
| Parse, random 768 | 3.79 | 2.30 | 4.01 | 2.42 |
| Parse, highest 32 by baseline steps | 123.92 | 121.38 | 130.25 | 121.98 |

The mask alone produced the same step and call counts as the combination
on both timing samples. Prefix sharing showed no convincing gain. The
largest cases by steps barely improved in elapsed time. Profile binding,
semantic construction and materialization separately before addressing
that group. In a separate allocation build on 128 faces, the combined
trial reduced parse allocations per face from 18,095 to 15,489 and bytes
allocated from 1,287,144 to 841,949.

**Failure reporting needs a separate path.** Removing the final space and
everything after it from the 768-face sample gave 754 truncated probes.
Both parsers refused all 754. The mask-only trial changed the reported
failure position for 638, including Forbidden Crypt (43 to 30). Three
custom-vocabulary probes retained the expected hints. Use the fast path
first where verification needs only a boolean. For public parse failures,
recover the ordinary failure frontier under the same total work budget.
Preserve explicit limits, diagnostic and audit modes, disabled-rule
experiments, meld retries and the through-EOF memo dependency of a negative
token check. Update the [recognition contract](../SPEC.md) with that change.

## Printer experiments

### Reject impossible lists before walking up to parent rules

In 1,536 first-reading enumerations at width 8, the renderer expanded
15,112,855 nodes. Of 13,931,903 pattern attempts, 3,181,481 produced
bindings. List patterns accounted for 6,349,915 attempts and only 321,167
matches. This includes early failures of the existing list-shape check.

[The index](../src/heads.rs) finds potential matches and follows parent
edges. [Guided unification](../src/grammar.rs) checks the existing
[list constraints](../src/list_shapes.rs) later. The prototype computed
the element tags once per array lookup and filtered the candidate seeds
before following parent edges. On 128 faces this reduced expansions from
1,686,384 to 888,032 and pattern attempts from 1,561,937 to 790,346.
All 288,181 matches and 923,683 joins remained. The ordered texts,
derivation trees and truncation flags at width 8 matched on every face.
The verified empty-key outputs also matched.

| Median ms per face, masks enabled in both modes | Existing list check | Earlier check |
| --- | ---: | ---: |
| Width-8 enumeration, 128 faces | 40.67 | 34.13 |
| Verified empty-key print, 128 faces | 57.85 | 50.91 |
| Beza enumeration | 86.26 | 78.21 |
| Beza verified print | 140.43 | 133.24 |

Verified printing went from 260,024 to 253,316 allocations and 17.41 to
15.98 MB allocated per face. In production, share the shape table, retain
the complete lookup dependencies for print reuse and keep unguided lookup
available for diagnostics. The experiment built a second table and kept
both modes' cache entries. It cannot establish a production memory saving.

### Reduce repeated verification on difficult faces

[Source-aware printing](../src/engine/card/source_printing.rs) tries
candidate spellings and may widen the search or try a different layout.
In the 1,536-face sample, 1,386 faces passed the first verification.
Of 4,579 checks at this call site, 964 repeated a string in the same
request. Only eight faces had any repeats. *Vincent Valentine*, *Polukranos,
World Eater*, *Hidden Stag* and *River's Grasp* accounted for 879 of them.

On those four deliberately selected faces, skipping duplicate verification
attempts reduced the median verified print from 2.244 s to 1.396 s per face.
The selected strings matched on all passes. Both modes used token masks
and early list filtering. This is a result for unusually expensive retries.
The sample gives little reason to expect a benefit on a typical face.

Use a bounded set of rejected strings local to one immutable request.
Allocate it only after a failure. Compare the full text on hash matches
and stop caching when the byte or entry budget is exhausted. Never carry a
rejection across a change in target reading, name, source context or limits.
A broader follow-up is to reuse the existing face memo across compatible
surface attempts, retaining ranking, native inverse, width and key guards.

For the common first-success path, investigate the cost of ranking and
keeping distinct producers. The sample read 45,875,535 tokens for ranking
and visited 24,860,604 derivation nodes for [branch selection](../src/render/branches.rs).
Beza alone read 103,694 tokens and visited 66,824 branch nodes even at
width 8. Cache reusable summaries of immutable derivations while preserving
the nested condition and ability identities, fallback on overflow and trace
dependencies. This is an unmeasured next step. The experiments still leave
Beza well above 20 ms.

### Improve empty-key wording independently

The audited baseline has one semantic reading per face. Presentation notes
give 34,933 printable readings. All 34,933 match Oracle with a key or trail.
The empty key matches 22,828 exactly. Different wording and extra derivations
do not imply an extra semantic reading.

Of the 560 default misses in the 1,536-face sample, **248 already included
the source text** in the first width-8 enumeration. Investigate ranking
on that group before adding productions. For the other 312, compare wider
search, presentation spellings and the keyed derivation to locate where
the desired wording disappears. Ten default hits also missed the raw
enumeration, which precedes such steps as bare loyalty headings. Multiple
derivations produced the same text on 711 faces. Group equal text for
verification while retaining its trees for explicit keys and provenance.
Never choose semantic readings by print rank.

## Validation and measurement

For each coherent proposed batch, screen changed callers and run focused
tests first. Include refusals, low work and reading limits, custom vocabulary,
edited operands, role and result bindings, notes and ambiguity. Compare
compiled and source grammars, keys, trails and reuse invalidation. Then run
one combined full audit across the pinned population. Compare complete
reading sets and notes, verified semantic roundtrips, exact keyed text and
the individual empty-key outputs separately. Investigate any changed
reading, refusal or spelling. Bisect a failing batch on affected cases.

The baseline grammar fingerprint is `5f7d2aea4c3667c2`. The incidence
map predates the 25 disconnected removals. It was restricted to the
remaining names after confirming identical native outcomes. The sample
used Python `Random(1212).sample` without replacement on the 34,848 rows
with a card context, preserving outcome order before sampling. The parser
and printer timing sets are prefixes of that sample. The other parse set
is sorted by descending baseline steps with stable ties. Timed printing
uses the first presentation reading and the original source context.

The standalone harnesses used rustc 1.98.0, frontend optimization level 3,
16 codegen units and the locked release dependencies. Each single-thread
timing comparison alternated or rotated modes, discarded one warm-up and
took the median of the mean time per face across seven parse passes, nine
heavy passes, five print passes or seven Beza passes. The host was shared.
Compare modes within a run. Avoid combining percentage gains from separate
runs. Allocation counts came from separate instrumented builds.

For phase separation, the original 128-face trial took 2.90 s to load
and 8.96 ms for input. Baseline per-face medians were 3.94 ms for parsing,
34.46 ms for standalone enumeration, 76.68 ms for complete verified printing
and 4.89 ms for one separate reparse of the chosen text. With masks and
prefixes the verified print took 51.69 ms and the separate reparse 2.76 ms.
These phases overlap. The full trial used 149.16 s of user CPU and peaked
at 797,836 KiB RSS. The separate early-list trial loaded in 3.91 s, read
input in 11.09 ms, used 158.29 s of user CPU and peaked at 1,104,700 KiB
RSS across both modes. Only the parser trial compared the full source
population. Printer trials used samples.

| Immutable input | SHA-256 |
| --- | --- |
| Oracle source | `2741bf02cb8fffedd18940dbc17b65dde4ba253e118ebabc70937d0a18bec975` |
| Native outcomes | `25de57920c50a07385f6fd3f01723fd0d910098d22f341c006431c90454919d0` |
| Empty-key audit | `210dbe25dd149cf3d783367ec37027a93e898ea9639133468ae83f2edd9e620a` |
| Keyed audit | `8588a58677e6d4a9e1350a488df1aef467f6eb90ac83f96781d7fd89a9a560ac` |
| Profile 1,536 | `fdb57a5328e79431acc959e743bc9ec9b8e435d53f4c5fa38e8677a8d47bb114` |
| Parse 768 | `bc94a7d87c37d5e0d883044e78d308d5d25f65a79946c4e9467073332d61dc1a` |
| Print 128 | `3cdb5b69d0a344563f48cbdbcdd04b75c234fc03cb1e50473db198a737a0868e` |
| Highest 32 | `948eaf6029148a23d22490eb0d8cf02ac05fce44a1ccb4be736f3493722286ee` |
| Beza | `72b385a8e683623e53b8b1dc29c48fe60c59036aca359706b21fe8bb2e8273f5` |
| Four most repeated | `40fb849b8c3e600d730a73a7df15697cb82a54b7d9c8ac677e37e8bbc6d80a93` |
