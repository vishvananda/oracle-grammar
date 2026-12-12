# Grammar cleanup and rule incidence

The [December optimization analysis](grammar-optimization-20261212.md)
uses the first retirement pass as its baseline. It measures which declarations
can share structure and which operations dominate parsing and printing.

The [rule removal analysis](grammar-removal-analysis-20261212.md) covers the
remaining choices after those changes, including a trial of 45 redundant
branches, alternate wording dependencies and synthetic counterexamples.
The [combined cleanup](#ordered-choices-and-shared-constructions) includes
the outcome of that review.

## Current source-rule map

Run the incidence audit against native outcomes from the same grammar and an
explicit, pinned Oracle snapshot. The output directory must be new.

```sh
cargo build --locked --release --features cli --bin native-export
target/release/native-export rule-usage .cache/outcomes.jsonl .cache/rule-usage.jsonl
python3 tools/rule_incidence.py .cache/outcomes.jsonl .cache/rule-usage.jsonl .cache/rule-incidence
```

`rule-to-faces.jsonl` includes every loaded phrase rule. Its `observed` and
`required` arrays refer to `faces.jsonl` by row ID, which keeps names, provider
IDs and face indexes available even when names collide. `singletons.tsv`
names the face that requires each singleton and reports how many faces use
the rule. `unobserved.tsv` lists rules with no accepted source derivation.
`summary.json` pins the native outcomes digest and grammar fingerprint and
lists every unmapped face. Source locations refer to the current checkout.

The audit follows whole-input derivations that survive binding and checks
that all source readings, including notes, agree with the native outcomes.
A rule is observed if any accepted derivation uses it. A rule is required
if some reading of that face has no derivation that avoids it. At each
choice it intersects what its alternatives require, and it unions the
requirements of the components that must occur together. Anonymous groups
count against their declaring rule. Dungeon rooms and rules-bearing sticker
rows contribute to their enclosing records.

Review unmapped faces before acting on zero counts. Lexical declarations,
other parser entry points, generated text and custom inputs need separate
validation. Alternate derivations can keep a rule off the required list
even when they share dependencies with other removal candidates. Validate
the entire proposed removal batch with the source outcomes, keyed and
default print audits, and affected family checks.

The first full source-rule map covered 34,896 faces and 34,993 phrase rules,
with zero unresolved faces. It found 3,562 unobserved rules, 19,524 rules
observed on exactly one face, and 18,359 rules required by exactly one face.
The required singletons were spread across 8,442 faces. The
`indefinite_population_changes` report named Chance for Glory and Wargling
as its only source dependencies, matching the independent removal audit.
Disabling the 3,562 unobserved rules together preserved the full reading sets
of all 34,848 card faces supported by the disable-rules entry point. The 48
sticker sheets were traced through their sheet parser. Comparing compiled
alternatives, semantics, types and preferences found 125 identical groups
that span multiple faces and include a required singleton. For example,
Sovereign Okinec Ahau and Giant Oyster use a creature filter with the same
production as the one used by Ram Through and other excess-damage cards.

The first retirement pass removed 25 unobserved declarations from nine
syntax modules. In the loaded grammar graph, each declaration had either
no caller or only callers in that same batch. The batch also had no references
in tracked code, fixtures or style tables. This leaves reachable wording
variants available for separate evaluation and preserves all source outcomes
on the audited snapshot byte for byte. All 34,933 readings still reproduce
their exact Oracle wording with a key or trail, and every empty-key print
matches its baseline.

## Shared declarations and search pruning

The December 12 cleanup merges 435 named declarations across 236 groups.
It removes four repeated pass-through alternatives and another 48 that
became identical after sharing their children. The first occurrence keeps
its place. For example, the 19 declarations for `target_player | target_opponent`
now use `target_player_or_opponent`. The 19 declarations with the opposite
order use `target_opponent_or_player`. Each caller still binds its own
operands, including numbered captures of the same child.

The comparison substituted child names and numbered captures by position
and checked all 36,156 original loaded rules, including anonymous groups.
Ordered symbols, capture positions, elaborated semantics, types and
preferences matched after the redirects and repeated branch removals.
Among named rules with alternatives, two equivalent pairs keep separate names.
The subtype generator and display vocabulary distinguish `noun_room` and
`st_room`. The keyword-specific `keyword_nonmana_mined_cost` and general
`mined_cost` hooks can have different constituents when populated. Empty
extension points and anonymous source occurrences keep their identities.
Regenerate spelling keys and trails for the new grammar because they can
refer to renamed rules and shifted alternative positions.

| Measurement | Before | After |
| --- | ---: | ---: |
| Named rules | 34,968 | 34,533 |
| Loaded rules | 36,156 | 35,719 |
| Alternatives | 65,060 | 63,878 |
| Unobserved named rules | 3,537 | 3,490 |
| Required by one face | 18,359 | 18,077 |
| Required by multiple faces | 10,261 | 10,259 |

The new incidence map for grammar `835e567addccfc42` resolves all 34,896
faces on the [pinned snapshot](grammar-optimization-20261212.md#validation-and-measurement).
It finds 19,213 rules observed on just one face. The 18,077 required
singletons are spread across 8,444 faces.

The same batch enables required-token pruning on ordinary reads and
verification, filters incompatible inverse list shapes before following
their parents, and remembers rejected text within a single print request.
Only work counters changed across the 34,896 native outcomes. Among the
34,848 faces with counters, 34,487 took fewer parser steps and 361 tied.
The 48 sticker sheets have no comparable step counters.

| Parser work | Before | After |
| --- | ---: | ---: |
| Steps | 259,302,110 | 22,969,061 |
| Rule calls | 93,065,903 | 12,050,713 |
| Median steps | 6,904 | 567 |
| 99th percentile steps | 19,761 | 2,000 |
| Beza, the Bounding Spring | 11,235 | 1,062 |

Newly derived keys or trails reproduced Oracle exactly for all 34,933
print readings. Each empty-key print kept its previous spelling, with
22,828 exact matches and 12,105 verified alternate spellings. The
34,885 non-sticker display templates matched byte for byte after accounting
for the grammar fingerprint. The public refusal details matched on all
754 truncated inputs and three vocabulary probes. All 43,807 family
cases passed.

### Combined performance

The comparison used separate immutable builds of `953bf497` and the new
grammar and runtime. Both used rustc 1.98.0, optimization level 3, 16 codegen
units and the same locked release dependencies. The timing samples are
those in the [analysis](grammar-optimization-20261212.md#validation-and-measurement).
Each pair ran single-threaded in alternating order on a shared host. The
table gives the median of the per-pass mean after one warm-up. The ordinary
samples used five measured passes, the four retry cases used three and
Beza used seven. Verified printing includes checking the chosen text.
The separate reparse measures one further read of that spelling.

| Milliseconds per face | Before | After |
| --- | ---: | ---: |
| Parse, 768 faces | 4.62 | 2.54 |
| Enumerate at width 8, 128 faces | 36.94 | 30.75 |
| Verified empty-key print, 128 faces | 69.93 | 43.53 |
| Separate reparse, 128 faces | 4.52 | 2.82 |
| Verified print, four frequent retry cases | 3,422.15 | 1,479.13 |
| Beza, parse | 16.97 | 13.36 |
| Beza, enumerate at width 8 | 85.31 | 76.81 |
| Beza, verified print | 148.01 | 129.75 |
| Beza, separate reparse | 20.18 | 17.18 |

The print runs loaded their grammars in 3.04 and 2.96 seconds and read
the sample in 10.64 and 8.83 ms, outside the timed loops. At width 8,
expanded nodes fell from 1,686,384 to 887,645 and unification attempts
from 1,561,937 to 790,028. The ordered spellings, derivation counts and
truncation flags matched on all 128 faces. Separate instrumented builds
measured allocations on that same sample after warm-up.

| Per face | Allocations before | Allocations after | Bytes before | Bytes after |
| --- | ---: | ---: | ---: | ---: |
| Parse | 18,095 | 15,489 | 1,287,144 | 841,927 |
| Enumerate at width 8 | 164,620 | 157,938 | 11,854,549 | 10,428,395 |
| Verified empty-key print | 287,492 | 225,652 | 21,694,969 | 14,472,466 |
| Separate reparse | 20,183 | 17,484 | 1,407,531 | 947,767 |

## Pass-through rules and verified trigger printing

Starting from `48cbb29a`, this pass inlined 91 single-child rules that
had no semantic annotation or preference. That made two reveal-until
prefixes identical, so their callers now share one definition. The check
compared the compiled symbols, capture positions, meanings, types, branch
order and preferences after applying the substitutions. It found no other
changes or repeated branches.

Equal meanings alone do not preserve print ranking. A trial that inlined
four more rules changed the empty-key wording of three cards. Keep
`opponents_stack_spell_target` for Hope-Ender Coatl, `relative_cast_clause`
for Cabaretti Revels and the two `enchanted_land_*_ref` rules for Orcish
Mine. The first two cards lost exact default matches in that trial. The
third changed an existing alternate spelling. The vocabulary and cost
hooks described above remain separate, as does the explicit Station
entry point.

| Measurement | Before | After |
| --- | ---: | ---: |
| Named rules | 34,533 | 34,441 |
| Loaded rules | 35,719 | 35,627 |
| Alternatives | 63,878 | 63,786 |
| Unobserved named rules | 3,490 | 3,487 |
| Observed on exactly one face | 19,213 | 19,155 |
| Required by exactly one face | 18,077 | 18,020 |
| Faces requiring at least one such rule | 8,444 | 8,443 |
| Parser steps | 22,969,061 | 22,797,871 |
| Parser rule calls | 12,050,713 | 11,879,529 |

Grammar `a7d27e9507837002` mapped all 34,896 faces on the same
[snapshot](grammar-optimization-20261212.md#validation-and-measurement).
All native outcomes matched apart from work counters. Of the faces with
counters, 34,480 took fewer steps and 368 tied. Display templates matched
after accounting for the grammar fingerprint. The same 754 truncated
inputs and three vocabulary probes returned identical refusal details.
Fresh keys or ordered trails reproduced all 34,933 readings exactly. Of
those readings, 22,829 also reproduced Oracle with an empty key and
12,104 had a verified alternate spelling. Only Beza changed its default,
gaining an exact match. Regenerate grammar-bound keys and trails when
moving to this grammar. All 43,807 family cases and the four compiled
grammar checks passed.

### Beza, the Bounding Spring

The source-aware printer used to search across combinations of four
conditional sentences. It can now render the self-entry event once and
each instruction separately, keeping each comparison after the action
it guards. A leading condition in the first clause could turn a check
at resolution into an intervening condition. The printer derives the
clauses from the current operands, using the loaded grammar. It verifies
the entire result with the original source context and can fall back to
the ordinary search. No card-specific key, saved text or prior result is
needed. The guarded render visited 1,501 nodes. Asking for a width-eight
enumeration still visits 11,002 nodes.

Two other changes apply more broadly. Inverse lookup precomputes the
parents of unrestricted root holes and merges alternatives once per
parent. It retains the dependency records used for print reuse. After
complete syntax recognition, card verification can stop binding once
it proves membership for plain surfaces within the reading limit.
Ordinary parsing still binds all readings.

The comparison used separate immutable binaries with rustc 1.98.0,
optimization level 3, 128 codegen units and the same locked release
dependencies. It alternated single-threaded runs on a shared host.
The table reports medians of 21 passes after warm-up. Verified printing
calls `print_card_keyed_with_source` with the first reading, original
context and an empty key. It includes semantic reparse. The last row
measures another complete read of the printed text.

| Milliseconds for Beza | Before | After |
| --- | ---: | ---: |
| Parse Oracle | 13.55 | 14.22 |
| Enumerate at width 8 | 81.57 | 82.25 |
| Verified empty-key print | 136.05 | 11.64 |
| Separate reparse | 17.26 | 12.40 |

The 21 optimized prints ranged from 10.91 to 15.91 ms. With a fresh thread
for each print and one loaded engine, 31 prints took a median of 13.94 ms
and a maximum of 19.55 ms. The first print in seven fresh processes took
a median of 15.97 ms and a maximum of 23.95 ms. Median grammar load
was 3.91 s before and 3.53 s after, and input took 0.47 ms in each build.
These setup costs are outside the print timings. Separate instrumented
builds measured a drop from 771,171 to 61,858 allocations and from
40,751,765 to 3,881,363 allocated bytes per verified Beza print.

On the [128-face sample](grammar-optimization-20261212.md#validation-and-measurement),
all empty-key outputs stayed identical, including 87 exact matches.
Five interleaved passes gave the following median per-face times. Grammar
load took 3.42 and 3.49 seconds and input took 10.13 and 9.93 ms.

| Milliseconds per face | Before | After |
| --- | ---: | ---: |
| Parse Oracle | 2.97 | 3.02 |
| Enumerate at width 8 | 37.02 | 38.93 |
| Verified empty-key print | 53.51 | 48.92 |
| Separate reparse | 3.71 | 3.36 |

Verified printing on this sample used 216,561 allocations and 13,984,259
bytes per face, down from 225,652 allocations and 14,472,466 bytes.
The speedup was largest where the default printer could avoid a search
across several sentences. Standalone enumeration still explores the
alternatives and took slightly longer in these runs.

## Independent choices and verification retries

Starting from `dce814fc`, the printer can compose two to eight simple
conditional instructions in a spell, trigger or activation. It gets the
event or cost, punctuation and clauses from the loaded grammar. It keeps
the first resolution condition after the action in a trigger. Following a
failed narrow search it can also try straight-line effects or a sequence
of compatible triggers or activations before widening the search. Every
shortcut has to reproduce the requested reading on a whole-card reparse.
There is no stored wording or lookup by card name.

Some choices require the surrounding text. For example, Polukranos,
World Eater can refer to the same X across abilities, and City of the
Daleks needs the whole-card ranking to retain its “where X is” wording.
Mixed abilities, targets, modes and notes keep the ordinary ranking in
these cases. Explicit enumeration still returns the alternative wordings.

For independent abilities, sibling modes and nested scopes, compute the
variants of each child once. A vector of indices selects complete rows in
the same order as prefix expansion. Copying the selections for a row of
N children now takes N entries instead of 1 + 2 + … + N. Stop after 64
rows, or eight for a secondary view, without computing the product size.
The regression test asks for 64 rows from 100 binary choices. Related
target references still use the scope-aware binder.

Splice matches borrow slices until a consumer needs an array. Key trimming
and grouped-number lookup use sets. A renderer remembers complete branch
summaries for up to 2,048 immutable nodes, preserving the logical depth,
visit and root limits. Traced and work-limited runs walk the original trees.
After a failed attempt, later searches can reuse compatible subtrees and
verification can reuse unchanged token windows and bindings in the same
request. A different source context or print request starts fresh.

The grammar fingerprint stayed `a7d27e9507837002`. Native outcomes and
parser work matched for the same 34,896 faces. Display templates and all
757 refusal probes matched. All 34,933 readings reproduced Oracle with
a key or trail. With an empty key, 22,830 matched exactly and 12,103 had
a verified alternative spelling. Sunset Revelry gained the only new exact
match. No other default spelling changed. All 43,807 family cases and
four compiled-grammar checks passed.

### Printing measurements

The comparison used the same compiler and settings as the Beza measurement
above, with separate immutable binaries and interleaved, single-threaded
passes. The [samples](grammar-optimization-20261212.md#validation-and-measurement)
used five measured passes for the 128 faces and the four retry cases.
Seven passes covered five other conditional cards, Belladonna Took,
Dominaria's Judgment, Timely Reinforcements, Sunset Revelry and Mayael's
Aria. Their input SHA-256 was
`463bcc1547c3aaed718f6fcdc3ab751acd0ed964bb03f20bcd549c3acea12d72`.
Beza used 21 passes after the family suite finished. Times are medians
of the per-pass mean after warm-up, including whole-card verification.
Allocations and cumulative allocated bytes came from separate instrumented
builds. All columns are per face.

| Sample | Before (ms) | After (ms) | Allocations before | Allocations after | Bytes before | Bytes after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 128 faces | 50.82 | 44.22 | 216,561 | 175,076 | 13,984,259 | 12,058,587 |
| Five conditional faces | 61.23 | 36.58 | 347,812 | 239,510 | 19,834,799 | 13,751,821 |
| Four retry cases | 1,585.72 | 850.10 | 6,630,840 | 3,182,353 | 425,068,279 | 249,425,311 |
| Beza | 10.42 | 10.57 | 61,858 | 61,863 | 3,881,363 | 3,968,463 |

For the 128 faces, grammar load took 5.77 and 3.71 seconds and input
took 16.39 and 10.02 ms outside the loop. Separate per-face measurements
were 3.08 and 3.20 ms for parsing, 39.08 and 39.82 ms for enumeration at
width eight and 3.51 and 3.42 ms for another reparse. Enumeration retained
the ordered spellings, derivation counts and truncation flags. Branch
visits dropped from 2,580,956 to 1,627,388. All 917,971 joins remained.

Host load matters. During the family checks the median for Beza was
19.58 ms before and 18.02 ms after across 15 passes. After those checks,
all 21 warm prints took under 12 ms. With a fresh thread each time, 30
of 31 took under 20 ms, with a median of 14.30 ms and a maximum of 20.47 ms.

In separate five-pass measurements, Vincent Valentine fell from 999 to
105 ms and Hidden Stag from 319 to 49 ms. Polukranos still took 1,436 ms
and River's Grasp 1,774 ms. The printer still explores bounded combinations
when clauses share references or the requested reading needs a lower-ranked
wording. The savings from composing independent clauses do not extend to
all of those joins.

## Earlier incidence census

The first exact-duplicate cleanup shares 797 closed leaf declarations in 455
groups across 28 syntax modules. A group must have identical EBNF tokens and
all semantic and preference annotations. Quoted content is preserved. Callers'
nonterminal references and semantic capture names change together; groups with
capture-ordinal conflicts, reserved loader names or multiple names required by
Rust/tool callers remain separate. Existing ordinary comments remain, with a
pointer to the shared declaration where its local definition was removed.

The cleanup reduces loaded rule entries from 33,655 to 32,854, including four
anonymous helpers. Named declarations fall from 32,572 to 31,775. It preserves
the complete score output on the immutable 32,755-face retirement population;
the supplemental family check passes all 44,106 semantic, refusal and print
cases. The diagnostic allocation run also preserves all 26 sampled parses,
reading sets, printed texts and reparses. Structural cleanup does not establish
an overall speedup; timings and allocation measurements use separate builds.

A second exact pass shares 421 declarations whose child references and all
annotations match. Recursive typed lists replace the nine-name conjure list,
eight creature-type options, and twelve keyword choice classes. List order and
multiplicity remain operands; the keyword count follows the complete list,
including its explicit hexproof-family class. Nineteen list helpers bring the
named declaration total to 31,373.

A new incidence census after both passes unions production provenance across
every accepted syntactic derivation before semantic deduplication. On that
allowed population:

| Measurement | Count |
| --- | ---: |
| Unique face names | 32,749 |
| Rules used by supported readings | 27,582 |
| Rules observed on one unique face name | 17,497 |
| Rules observed on one face occurrence | 17,496 |
| Face names with at least one singleton rule | 7,599 |
| Singleton rules with parameterized semantics | 13,043 |
| Singleton rules in reference-equal readings only | 17,476 |

These are observed dependencies, not proof of universal applicability or original
card authorship. Reusable filters, counts, references, vocabulary and scope
helpers belong with their semantic families even when one observed face uses
them. The singleton population is too large for one card-specific file. Only a
reviewed, manageable subset of specialized clauses should move, each naming
its observed card in a comment. Recount after further deduplication before
using these numbers for additional moves.

The initial card-specific module contains seven complete clauses backed by
explicit `Unique` contracts. Each names its observed card face. Generic
rulebreaker and deck-construction clauses remain in their mechanic modules,
along with reusable references, filters and vocabulary. The move preserves
every production and semantic annotation.

The [repetition review](grammar-repetition-review.md) records the disposition
of all 89 candidates after these passes, including the shared list changes and
the remaining scope-sensitive cases.

## Shared retirement fixtures

The registered retirement cases that repeated verbatim now have one copy in
the authored families or the `retirement-shared-*` suites. The shared suites
group cases by the expected ability family, with a separate refusal suite.
The case comparison covered every field, including source context, expected
IR, compositional mode, and both print requirements. It preserved all 43,789
distinct registered cases and removed 317 repeats. Cases with different
operands or expectations retain their own assertions.

## Ordered choices and shared constructions

The [rule review](grammar-removal-analysis-20261212.md) started at
`a7d27e9507837002`. The combined grammar is `0db68ae29bff3361`.
The AST and schema are unchanged. Regenerate grammar-bound keys, trails,
compiled tables and family receipts when moving between these fingerprints.

| Measure | Before | After |
| --- | ---: | ---: |
| Named phrase rules | 34,441 | 34,407 |
| Rules including anonymous groups | 35,627 | 35,591 |
| Alternatives | 63,786 | 63,685 |
| Bytes in `grammar/syntax/*.ebnf` | 11,141,430 | 11,043,670 |
| Absent from source derivations | 3,487 | 3,482 |
| Required by exactly one face | 18,020 | 18,019 |
| Faces requiring a singleton | 8,443 | 8,443 |
| Parser steps | 22,797,871 | 22,778,139 |
| Parser rule calls | 11,879,529 | 11,862,925 |
| Exact empty-key readings | 22,830 | 22,875 |
| Other verified empty-key readings | 12,103 | 12,058 |

### Changes to the grammar

* Removed the 45 repeated routes in the [manifest](grammar-removal-analysis-20261212.md#trial-manifest)
  and inlined the 14 resulting aliases, including 41 captured references.
* Factored the three greatest-card selections into one choose-and-move
  instruction and the three recursive Backup line shapes into one list
  construction. The stopping case stays separate. Tests cover edited
  operands, tie agreement, keyword groups, order and the depth bound.
* Introduced [typed semantic templates](../grammar/syntax/templates.ebnf).
  First verified the 93 spell wrappers, then expanded the same approach
  to 1,777 declarations using 60 patterns. The calls cover 96 of the 105
  candidate groups. Two groups were factored directly above. For the
  remaining seven, keeping the compact expressions inline used less text.
  In each trial we compared the full name-to-ID map and every rule's ordered
  symbols, capture positions and names, elaborated pattern, type and
  preferences. All 35,611 rules at that stage matched the inline grammar.
* Left singletons in their semantic modules. The [generated index](#current-source-rule-map)
  maps them to cards. Kept multi-way groups such as the Spree and tiered
  lines, companion lists and named possessives. Their children express
  distinct choices and flattening them would widen the caller.
* Restricted the two phrases for counting counters after “each” to the
  singular. Removed their print-shape exceptions. Other contexts can still
  use plural expressions such as “the number of time counters.”
  The agreement check now stops at “for each” before looking back at an
  earlier mana, life or damage amount.
* Prefer “pay its upkeep cost” in the cumulative upkeep reminder. The
  ordinary explanation was required on 77 source faces and the repeated
  payment on one. Both remain printable. Across the 85 texts containing
  “for each age counter”, exact defaults rose from 15 at baseline to 55.
  All 85 kept their source spellings with a key or trail.

### Review of 922 candidate declarations

The review covered 40 modules. Generate short contexts from the card root
through the candidate and vary the sibling phrases and operands. Count
a rule as required only after whole-card acceptance, binding and a
per-reading derivation check. Generated strings are probes of the supported
language and can include ungrammatical text. No source records were edited.

| Disposition | Previously absent | Individually avoidable |
| --- | ---: | ---: |
| Required by a generated input | 506 | 44 |
| Replaced by a broader construction | 1 | 17 |
| Included in the Backup consolidation | 2 | 0 |
| Kept for explicit print preference | 2 | 6 |
| Outside the card-root generation pass | 13 | 0 |
| Requires a caller or context beyond a simple choice | 24 | 33 |
| A sample had another path, general equivalence unproven | 24 | 63 |
| No replacement established | 144 | 43 |
| Total | 716 | 206 |

For an additional removal, treat each operand as an arbitrary symbol
and search for a different derivation from the same choice or its sole
choice parent. Substitute those operands into the candidate construction
and the replacement. Compare the resulting ordered patterns including
literal words, repeated operands, list splices, bindings and notes.
A match still needs a printer check.

Of the 26 matches, removing all of them lost five exact defaults. Stronghold
Arena had no verified default and Tifa's Limit Break also lost exact
reproduction. Summon: Valefor, Lae'zel, Githyanki Warrior and Death in Heaven
changed to alternative defaults. Kept all eight explicitly preferred paths,
including the two without a source witness. Removing the remaining 18
together preserved every affected print.

* Eight pairs of reminder claims use `line_two_contextual_claims`. Both
  claims still apply to the same ability and each is checked.
* The existing condition, window, activation and prevention rules cover
  `condition_own_turn_and_control`, `window_life_margin`,
  `limit_differently_named_controlled` and `creature_combat_damage_you`.
* Existing trigger constructions cover `first_main_paid_impulse`,
  `triggered_battlefield_ability_condition` and `triggered_planar_coin_flip`.
* Existing spell filters, plural land filters and paired targets cover
  `mana_kicked_spells`, `mana_unmarked_plains_modified` and
  `objects_target_and_up_to`.

Comparing 27,767 distinct generated strings in both creature and sorcery
contexts found 23 differences. All were rejected plurals after “each” such
as “for each oil counters.” The remaining probes kept their bound readings.

### Combined validation

All 34,896 records on the [pinned snapshot](grammar-optimization-20261212.md#validation-and-measurement)
kept their full reading sets, notes and other native fields apart from work
counters. Parser steps fell on 10,351 faces and tied on 24,497. The 48
sticker sheets have no such counters. The source and compiled loaders
produced byte-identical native output with SHA-256
`6c297c10d823ca0b92804c743b3b31074f6d7498f93f41bb91b69ba297f47b39`.
The rebuilt rule index mapped every face. Display templates matched after
accounting for the fingerprint, as did the 754 truncated-input and three
vocabulary refusal diagnostics. All 43,807 cases in 6,476 families passed.
Recording the passes with traces and replaying them under the same
executable reused every case and returned identical family results.

Fresh ordered trails reproduced all 34,933 readings. In a separate pass
trying unordered keys first, 33,871 readings reproduced exactly with a key
and 1,014 ordinary readings plus 48 sticker sheets used a trail.
Of 76 changed defaults, 45 gained exact wording and none lost it. The
remaining 31 changed between verified alternatives. Forty gains were on
faces with the age-counter reminder. The other five were Necrosquito,
Trawler Drake, Rose Tyler, Infinite Hourglass and Cinderslash Ravager.
Checking individual outputs mattered here. Fixing agreement alone made
ten exact reminders print an explicit payment. Preferring the general
reminder recovered them all.

In the 128-face width-eight sample, joins fell from 917,971 to 892,656.
Endless Scream was the only changed list of spellings. Its default stayed
exact. All group sizes and derivation counts matched. The four retry cases
kept their spelling lists and join counts fell from 89,453 to 88,139.

### Cost of verified printing

Changing “counters” to “counter” exposed an agreement penalty on Rogue
Skycaptain. The checker read the 2 in “pay {2} for each wage counter”
as a counter quantity. That penalty promoted an X payment with a separate
definition, and verification had to search again. The intermediate version
used 1,211,328 allocations on this face. Correcting the agreement boundary
brought it to 103,996, down from 104,186 at baseline. Both payment forms
remain in the grammar.

The broader cost check combined the 85 age-counter texts with the affected
prints, retry cases and selected controls, deduplicated to 124 faces.
Separate allocation builds measured the whole verified empty-key print
for each face in the same order. All three passes per build agreed.
Allocations fell from 30,633,964 to 30,328,813 and allocated bytes from
2,350,906,160 to 2,328,790,302. These totals exclude loading and input.

For timing, each trial pinned both optimized builds to one CPU, warmed
them up, then alternated run order across six measured pairs. The first
trial ran alongside the full checks. Median wall time for the batch went
from 7.38 to 8.36 seconds. A repeat under lighter load went from 6.78 to
6.47 seconds. Both trials excluded loading and input. The direction
changed, so these measurements establish no consistent speedup.
