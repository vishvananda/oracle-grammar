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
