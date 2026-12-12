# Grammar cleanup and rule incidence

The [December optimization analysis](grammar-optimization-20261212.md)
uses the first retirement pass as its baseline. It measures which declarations
can share structure and which operations dominate parsing and printing.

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
