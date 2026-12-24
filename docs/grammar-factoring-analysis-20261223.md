# Why the grammar is still large, and what makes it more generic, 2026-12-23

Review of 0.25.4 (`b4d6a821`, grammar `03c2a99602a462a7`) over the 34,896 released faces.
Earlier passes looked for rules that are identical or redundant. This one asks why a rule
had to be written at all, and tests the answers on scratch grammars. Everything up to
"Limits" describes 0.25.4. The last two sections say what was then applied.

## Summary

- Duplication is real and costs work. Removing 9,288 single-face phrase rules makes loading
  42% cheaper and printing 13.5% cheaper **for cards that never use those rules**.
- Two mechanical changes are safe on every reading: 456 rules are copies of a general
  construction, and 378 restricted categories can be replaced by the larger category that
  contains them.
- Together they cover about 3% of the declarations. Most of the rest is a long tail that
  no small set of general rules replaces.
- The tail exists because the notation lacks three things: grammatical features on
  categories, productions with parameters, and references by name instead of by position.

## The shape of the problem

The syntax modules declare 30,133 rules. 17,893 loaded rules are needed by exactly one face.

| Measure | Value |
| --- | ---: |
| Faces that would not read if they were new cards | 8,460 (24%) |
| Same, faces of 46 words or more | 2,863 of 5,155 (56%) |
| Rules with a meaning, and distinct meanings among them | 26,384 and 16,985 |
| Rules that spell the verb "put", and those used by one face | 1,960 and 1,430 |
| Rules that build several instructions at once | 4,513 (15% of rules, 38% of bytes) |
| Of those, used by one face | 3,745 (83%) |

The first row is the best measure of how generic the grammar is. Rule count alone is not:
removing 511 copies moved it only from 8,460 to 8,415.

With the single-face multi-instruction rules switched off, 3,231 faces fail. 3,043 stop at
missing syntax, 184 are refused by the binder and only 4 read differently. The general
grammar is incomplete, not wrong. It already reads 61% of the words inside those rules.

## Experiments

Each scratch grammar was checked for identical readings on all 34,896 faces, against the
43,818 family cases, and for default prints.

### 1. Copies of a general construction

`event_clause "," some_program` is written once per special program, and so is
`"if" event "," outcome "."`. Ignoring which child they take, 6,383 rules fall into 1,620
such groups. The test adds the special child to the general rule's category and removes
the copy. Earlier notes kept the explicit pairs because free pairing might over-generate.

- 669 copies met the conditions for an automatic change. 456 can go, with every reading
  unchanged. Another 55 are safe for readings but cost exact prints.
- Only 70 of 828 added alternatives caused an extra reading.
- Printing needs 3% fewer instructions.
- 40 family cases fail: 28 prints, 11 texts that should be refused, 1 extra reading. 75 exact
  default prints were lost among the 935 cards the larger set of 511 had affected, and none
  in a random sample of 694 readings.

The plan skipped 2,870 more copies: the general rule is not offered in the same place
(1,201), its child is not a plain choice (865), or a sequence uses the copy (804). These
need a broader plan and were not tested.

### 2. Restricted categories

There are 579 different choices of `ObjectFilter`, and "creature" is listed in 129 of them.
722 categories lie strictly inside a larger one of the same type. Of the 473 that could be
tested, 390 (82%) can be replaced by the larger one without changing a reading. Twelve of
those had to be put back: 11 cost prints, and 1 conflicts with the first change.

With both changes applied:

- All readings are identical.
- 4 of 1,625 exact prints in the sample are lost and 3 are gained.
- 115 family cases fail, 42 of them texts that should be refused.
- Printing costs about 3% more than with the first change alone, which is close to today's
  cost. *Oko, the Ringleader* is the exception: it goes from about 0.2 to 17 billion
  instructions and needs a fix first.
- 984 single-face rules become redundant for reading, against 746 today. Printing may still
  need some of them.

### 3. One general construction in place of a matrix

211 rules choose objects and then move them: "return a creature card from your graveyard to
your hand". They fill 170 combinations of chooser, count, source and destination. I wrote
the matrix as composed rules and switched the 211 off, which breaks 638 faces.

| Prototype | Faces that read again | Hand-written rules replaced |
| --- | ---: | ---: |
| 36 rules | 155 (24%) | 13 of 196 |
| 73 rules, adding "from among them" and other players | 176 (28%) | 16 of 196 |

This is a negative result. The recovered faces come from a few rules that were already
general. Each single-face rule differs in one more way: a trailing "with mana value", a
random order, "attached to". Opening one axis at a time does not reach them.

Similarly, adding the 800 most common missing word sequences would cover at most 47% of the
single-face multi-instruction rules.

## Why rules multiply

1. **Categories do not carry case or number.** "This creature" and "this creature's" both mean
   `Source`, so only separate category names keep "This creature's can't block" out. Several
   of the worst merges above were of this kind: a possessive as a subject, a plural as a
   singular, a noun as an adjective.
2. **Productions take no parameters.** `@sem-template` shares a meaning but not the words. Every
   change of person, number or verb is a new declaration. Even the prototype needed a
   separate rule for each verb and number.
3. **References count positions.** `@prior`, `@back(n)` and the single `@marked` slot depend on
   how many instructions came before, so a rule that spans two sentences must fix both.
   1,511 rules act and then refer to the result, 1,334 of them for one face. For 13% of
   single-face multi-instruction rules, the general grammar already reads every clause.
4. **Costs and effects are separate grammars** for the same verbs. Most of the prototype's
   46 ambiguities read the same words once as each, as in "unless you return a land".

Copying also lets meanings drift. Among rules that choose from observed cards and move them,
99 carry a `CanMoveTo` constraint and 20 do not. Those 20 deserve a check.

## Recommended order

1. **Land the 456 copies** in family batches. Fix or put back the ones behind the 40 family
   failures and 75 prints.
2. **Make the check a tool**, next to `rule-knockout`: try a new rule as a child of an existing
   construction before accepting it. This stops the growth that cleanups keep removing.
3. **Add case and number to categories, then merge the 378.** The features replace the
   refusals the narrow names provide today. Fix *Oko* first.
4. **Let templates include words.** A production with person and number parameters expands to the
   same separate rules, so it respects [print shapes](print-shapes.md).
5. **Pilot named references** on the "act, then refer" rules. This is the largest design change
   and the only one aimed at the tail. Judge it by the first row of the table above.

Do not set a target for the number of rules. Track the share of faces that need a private rule.

## Limits

- "Would not read if new" removes one face at a time from a grammar written with it in view.
  It is an estimate of coverage on new sets, not a measurement.
- Outside experiment 1's full print pass, prints were compared on samples.
- Performance figures are user instructions on one thread, for 500 sampled cards that use
  none of the 9,288 removed rules.
- Scripts, plans and the diagnostic patches are in `.cache/grammar-factoring-20261223/`,
  which Git ignores.

## What was applied

Branch `grammar-factoring`. Each step kept every default print and passed every family case.

| Step | Result |
| --- | --- |
| 1. Fold the copies | 406 folded. 50 stay: 49 for an exact print, a refusal or an extra reading, 1 for a library test. |
| 2. Make the check a tool | `tools/factor.py`. The hygiene gate refuses new copies. |
| 3a. Fix *Oko* | Its print searched "that player" for "you". It took 23.9 billion instructions with the last merge and now takes 7.8, load included. |
| 3b. Give categories person and number | `@third=@they` in `@also` ([factoring](factoring.md)). The verb lists of "each player", "they", "may" and the event verbs come from one list each. |
| 3c. Merge the restricted categories | 312 of 374 merged, and 222 categories are gone. |
| 4. Let one declaration cover words too | `@also`. 469 rules are now forms of another. |
| 5. Pilot references by role | `src/bind/acted.rs`. 14 rules gone, 2 corrected. |
| `CanMoveTo` check | 10 faces corrected, 8 from the 20 rules above and 2 found beside them. The rest choose first or at random, and are right. |

| Measure | 0.25.4 | Now |
| --- | ---: | ---: |
| Faces that would not read if they were new cards | 8,460 | 8,406 |
| Rules needed by exactly one face | 17,893 | 17,419 |
| Phrase rules | 33,169 | 32,356 |
| Exact default prints gained, with none lost | | 46 |
| Load, billion instructions | 7.61 | 7.56 |
| Print 500 cards, billion instructions | 53.82 | 51.76 |

The first row moved by 0.6%. These steps stop duplication and make the notation able
to express a general rule. They do not shorten the tail, which still needs general rules.

### What the work showed

- **Few restricted categories stood in for case or number.** Most of those that could not merge
  guard *where a result came from*, as in "the sacrificed creature". Features do not replace
  them.
- **Features were missing where a list is written once for each person.** The lists had drifted.
  "Each player discards their hand" read and "they discard their hand" did not, while "they
  discard *your* hand" did. "They mill two cards, then draw a card" had one reading, in which
  *you* draw. No released card shows any of this.
- **Case has not drifted.** Of eleven references tried as subject, object and possessive, only
  "enchanted creature's power" was missing.
- **A rule for one pair hides a wrong meaning.** After "creatures you control get +1/+1", some
  rules let "those creatures" query the battlefield again and some named the affected group. The
  role gives one answer, which changed eight faces.
- **A corpus with no differences is not enough.** The first plural category changed no released
  face and yet refused eight ordinary sentences, such as "They become blue".
- **"Those creatures" after a tap are the ones it tried to tap.** The rulings for *Sleep*,
  *Clinging Mists*, *Kill Switch* and *Kiora Bests the Sea God* include the permanents that were
  tapped already. "Tapped this way" (*Suppression Ray*, *Angel's Trumpet*) names only those that
  became tapped. So a tap with a follow-up notes its group first and both effects name the noted
  group; `Transition` stays for "tapped this way". This corrected seven faces and replaced
  eleven rules with two clauses over shared parts (`clause_tap_noted_group`).
- **Private rules now mostly hold a spelling.** Nine of the rules the role made unnecessary for
  reading stay because the printer would otherwise choose "them" or "all" over the card's words.

### Open

- **What an untap's result means.** Four faces use `Affected` after an untap, which the IR
  defines only for continuous effects.
- **A bare verb after "they".** "They mill two cards, then draw a card" now has the right reading
  and still has the one in which you draw, so it is reported as ambiguous. No released card
  means "you" there without saying so. Refusing it needs a category of clauses that name their
  subject; a list of "you" clauses also refused "they lose 1 life and target creature gets
  +1/+1".
- **"Redundant" is not unused.** 787 rules that one face uses were redundant for reading. 237 are
  gone. The others hold an exact print (416), a wording that a family case or a test checks
  (102), or are used by a rule that stays (25).
- **A comparison must cover the whole release.** Seven more rules were removed and put back.
  `rule-knockout` and `reading-changes` skipped the 48 sticker sheets without saying so, and
  five of the sheets need rules that no card uses. The release export refused them. Both tools
  now cover sticker sheets.

## Second pass: references and links

The first pass stopped at rules that wrap one phrase for one card. This pass asked why the
phrase was not simply offered in the general category of its type. The usual reason was a
pronoun that counted a position, so the phrase read only behind its own neighbour.

| Step | Result |
| --- | --- |
| Name the reference | 619 rules that spelled "it", "that card", "that player", "they" or "its" and counted a position now use the category for that word. 154 more could change without losing their own card, and stay as they were for another reading, a print, a family case or a looser reference. Four rules became exact copies and are gone. |
| Offer phrases by type | 41 phrases joined a general category such as `clause`, `operation_plain`, `program` or `event`. |
| Remove what that made unnecessary | 161 rules, each used by one face. |

| Measure | Before | After |
| --- | ---: | ---: |
| Phrase rules | 32,356 | 32,192 |
| Rules needed by exactly one face | 17,419 | 17,362 |
| Faces that would not read if they were new cards | 8,406 | 8,399 |
| Exact default prints gained, with none lost | | 48 |
| Load, billion instructions | 7.63 | 7.52 |
| Print 500 cards, billion instructions, load included | 52.90 | 51.34 |

Both costs were measured with one binary, interleaved, so they differ slightly from the table
above.

The measure that matters is the third, and it moved by seven faces. The grammar is less
repetitive, but released cards do not show it, because a face with a private wrapper usually
has private wording inside it too.

### What the second pass showed

- **The corpus accepts almost any link.** 1,128 phrases could join a general category without
  changing a released reading. Family cases that must be refused caught 33 of them, such as "the
  discarded card" where nothing was discarded. A filter on such descriptions left 455, of which
  84 made some rule unnecessary. Reading those by hand removed 15 more, and prints removed 12.
  Library tests then brought back four rules that no other check missed.
- **A wider category accepts more nonsense.** 46,870 texts were made from released faces by
  replacing a trigger or dropping a sentence. The grammar accepted 26,730 before and 97 more
  now, and refuses none it accepted. In most of the 28 read by hand, "it" has nothing to name
  and so means the permanent itself, as in the rest of the grammar.
- **One spelling of "unless" would not pay.** 127 rules say "do this unless someone pays that".
  Seventeen general rules replaced only 19 of them, and "counter that spell unless its
  controller pays" then named the wrong controller, because the meaning lists the payment first.
  *Later:* sharing the list of prices instead of the whole sentence did pay. See "What could be
  rewritten next" in [factoring](factoring.md) for what is left.
- **Speed has no hot spot left.** Loading and printing are flat. Allocation is about a quarter
  of each. Interned keys in the contract crate are the next lever, and a large change.

