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

## Rewriting a sentence family

Folding joins rules that are copies. A family can also hold many rules that each fit one
card and differ in several places at once, which no fold joins. Write such a sentence out as
its choices instead:

1. List what varies. Preventing damage varies in how much, what kind of damage, who deals it,
   who takes it, how long, and what follows.
2. Switch off the family's one-card rules and run `reading-changes` over its cards. That is how
   little the general rules carry today.
3. Write one category for each choice and a few clauses that join them. Retire every rule the
   clauses replace, and run `reading-changes` over the whole population. It must stay empty.
4. Generate sentences from the choices, most of which no card has, and read them with both
   grammars. Count those read, those read twice and those whose meaning changed. If few more
   are read, drop the attempt: the rule count alone does not justify it.
5. Compare `print-quality`. A clause that is right for a few cards can take over the default
   print of many: letting any duration lead turned "this turn" into "until end of turn, ...".
6. Put the family's cards and the generated sentences in a family file with `"exact": true` and
   run `family-check`. It finds wording that reads but can no longer be printed, which the
   checks above miss. A category prints only from the form its meaning is stored in: "target
   creature" is stored as that one object, so a member that builds a set of one never prints.

Before a general follow-up replaces a private one, try every word that refers back. "Put a
+1/+1 counter on that creature" after "if damage would be dealt to another creature" must mean
that creature, and a general follow-up first read it as the ability's own card. Fix that where
references are bound (`src/bind/replaced_damage.rs` for this one), then fold the private rules.
A reference the event cannot supply must be refused, not given to the nearest object.

A one-card rule that writes "it" out loses to a general one that reads "it" through `it_ref`,
because each `@prefer` on the way to the pronoun counts. Give both the same body first; only
then does a preference on the fixed wording decide.

Preventing damage was the first family done this way. 95 rules became 73, in the block that
starts at `prevent_shield_clause`, and no card's reading changed. Of 1,712 generated sentences the
grammar read 908 before and 1,551 after, each in one way.

Changing how much damage is dealt was the second, in the block that starts at
`replacement_damage_changed`. 63 rules became 59, which is no saving. Of 1,800 generated sentences
the grammar read 155 before and all of them after, each in one way. The one-card rules had also
read 51 of 600 sentences that contradict themselves: "would deal damage to a creature ... to that
player instead". When a clause names something a second time, capture both mentions and compare
them with a checked function (`@echoed` in `src/functions/damage_echo.rs`) rather than spelling
out the pairs that fit.

Changing how many counters are put was the third, in the block that starts at
`replacement_counters_changed`. 38 rules became 50. Of 1,182 generated sentences the grammar read
35 before and 1,160 after. The change says the event over again: its counters, what they go on
and who puts them. `@recounted` (`src/functions/counter_echo.rs`) reads all of that as a second
event and compares the two.

Revealing cards until one turns up was the fourth, in the block that starts at `until_revealed`.
93 rules became 103. Of 1,126 generated sentences the grammar read 33 before and all of them
after. Who reveals, what ends it, where the found cards go and what becomes of the rest are
chosen apart, and the functions in `src/functions/reveal_until.rs` carry each into the others:
"those cards" must be several, and "their library" is that of whoever reveals.

Preferences add up, and any preference outweighs the style model. That family first had one on
each usual part, so its sentences scored five and filled the beam. Rules with wording of their own
were never tried, and some cards could not be printed at all. Declare the usual sentence as an
`@also` form of the clause and prefer that form once (`until_usual`). The style model settles the
rest. A meaning whose steps are stored in another order than they are said can only be written by
a rule of its own, which then needs a preference too.

Results are numbered in the order of the text, and a rule's own `@next` counts from where the
rule starts. So `@back(2)` in a small part names the wrong result as soon as another rule wraps
the sentence and adds an effect of its own. A checked function that joins the parts can stand
them at the start of the sentence, as `placed` does there.

Permission to use cards just exiled was the fifth, in the block that starts at
`exiled_permission`. 31 rules became 26. Of 900 generated sentences the grammar read 91 before and
all of them after: how long, what may be done with which cards, and the cost are chosen apart. It
needed no function, only a template and an `@also` form for the cost that may stand on either side.
Free combination also let the permission follow a step that leaves the cards in a graveyard, which
four family cases refuse. `src/bind/exiled_permission.rs` compares the two steps once, for every
wording. Check such a guard against the stored readings of all cards before writing it.

How a card arrives on the battlefield was the sixth, in the block that starts at `arrives`: tapped
or attacking, under whose control, and with which counters. Of 243 generated sentences the grammar
read 79 before and all of them after. The arrival is one part behind five carriers: the general
move, this card from your graveyard, the card a search found, cards taken from among those looked
at, and a card chosen from your hand. A part shared across carriers gains more than another rule in
each.

Eleven rules offered `("return" | "put")` and later `("to" | "onto")`, so they also printed "return
it onto the battlefield". More specific rules had hidden that. Each is now an `@also` pair, one verb
with its own preposition, which put about 100 default prints right.

Three smaller families followed, all found by generating sentences rather than by reading rules.
"During your turn" and "for the first time each turn" now wrap one list of events each
(`event_on_your_turn`, `event_first_each_turn_shared`). Every rule about what spells cost ends in
the same part (`spell_cost_ending`). "Choose one. If …, you may choose both instead" takes any
condition after any trigger (`raised_modes`). In each case one carrier already accepted a wide list
and its neighbours accepted a narrow copy, so look for the widest list first and share that one.

Later rounds went the same way. Delayed actions share one list of moments (`delayed_moment`).
"Unless its controller pays", "unless that player pays" and "unless they pay" share one list of
prices (`payer_price`), with the "they" forms declared by `@also`. "As long as …," and "during
your turn," can lead the replacements in `conditional_replacement`.

`@prefer` only counts on a rule that is one of several alternatives. On a fixed part of another rule
it does nothing. Preferences add up over a card, so a preferred rule can make the printer repeat a
line that it could have said once.

Measure before rewriting. Generate a few hundred sentences from a family's choices and count what is
read already. Searches read 250 of 250, and "look at the top five cards" 505 of 800 with nearly
every miss from two absent entries in shared lists. Adding those two reads 624 and retires eight
rules. A family is worth writing again only when most of its choices do not combine. Leave out a
wording no card uses: "Put two of them into your hand. Put the rest into your graveyard" read
correctly and then took over the default print of 75 cards. Then drop each one-card rule alone and
reread its cards, and print them too: `exiled_many_land_permission` reads nothing new, but only it
can write two permissions that are stored as one.

A general clause that joins any event to any outcome reads far more than Oracle says.
`replacement_if_event` read 1,137 of 1,987 pairs whose halves came from cards about different
things, such as "if you would draw a card, instead flip two coins". When the halves do not fit in
meaning, refuse them in the validator (`validate/event_changes.rs` in the contract crate), which
covers every rule at once. When only the words do not fit, as with "that draw", give the outcome a
clause of its own.

## Entry, replacement and payment experiments

Run `python3 tools/dev.py build` once, then compare a saved grammar directory with the working
grammar. Both directories should use the same engine and model. For example, from the repository
root with a separate checkout of the starting revision under `.cache/before`, run

```sh
python3 tools/factor_probe.py .cache/before/grammar
```

The probe generates 1,071 sentences. It compares complete sets of readings, checks exact wording and
verified default printing for supported examples, and lists changed defaults separately. A lost or
changed reading, an ambiguity, an accepted negative or an incomplete inspection fails the run.
An unread example that neither grammar handles is reported for review. Add cases with independent
meaning checks to the Rust tests and representative spellings to the registered families.

The first pass used 252 of those sentences, including nine replacement pairs in seven contexts.

| Original sample | 0.28.0 | First pass |
| --- | ---: | ---: |
| Entries read once | 40 of 84 | 82 of 84 |
| Agreement errors accepted | 13 of 105 | 0 of 105 |
| Replacements read once | 30 of 63 | 63 of 63 |

The entry sample crosses seven subjects with twelve endings. The subject determines "enter" or
"enters" and "them" or "it". The amount determines "counter" or "counters" independently.
`singular_entry_program` and its plural form share the programs for tapping and adding counters.
Only a source entering the battlefield uses `@entering_controller`. Keep the group's preference
for "additional" out of the source's counted forms. The two gaps both start with "This creature
enters" and count additional counters using "for each" or "equal to". Accepting them in a trial
changed 147 fixture defaults and lost 69 exact defaults. Battlefield moves also keep their own
spelled counts so Captain Jean-Luc Picard still prints "seven".

For replacements, vary the wording around an event and its compatible outcome together.
A leading condition and a condition inside the
event give the same `Conditional` ability. A duration creates a replacement when the spell
resolves, with `UntilExpired` as its limit. The `@also` declaration on `windowed_replacements`
requires a duration form for every member. Counter changes still use `@recounted` to check the
second mention of the counters, actor and recipient. For deaths, allowing any operation after
"exile it and" gave Ravenloft Adventurer and Ravenous Slime an extra reading. Keep follow-ups that refer
back to the dying object in the clauses that bind it.

On the [pinned release population](../releases/oracle-source.json), all 34,896 rows kept their
unique readings. Vampire Socialite gained an exact default and no other default changed.
The number of faces requiring a singleton fell from 8,298 to 8,296. Callous Sell-Sword, The
Inner Light and Vampire Socialite no longer needed one. Dakkon, Shadow Slayer needed the
separate "on him" form. Counting rules without an `@also` base in `tools/factor.py` gives 30
more independent declarations, 12 of them with an explicit `@sem`.

The same separation of roles matters in two smaller families. In "unless they have you draw",
the named payer chooses and the ability controller draws. In "unless they have this creature
deal 3 damage to them", the payer receives damage from the written source. A creature that
defines its own power and toughness uses `@defining_static`. An attachment changing its host
or an ability changing a population uses an ordinary static ability.

## Adding a replacement pair

The second pass tested 36 pairs and 12 mismatches in each of seven contexts. The five
enchantment contexts are a plain clause, two leading conditions and the same two conditions
inside the event. The other two contexts install a replacement for a duration or grant it to
a token in quotation marks.

| Expanded sample | First pass | Second pass |
| --- | ---: | ---: |
| Enchantment sentences read once | 129 of 180 | 180 of 180 |
| Duration sentences read once | 24 of 36 | 36 of 36 |
| Quoted sentences read once | 27 of 36 | 36 of 36 |
| Mismatches accepted | 1 of 84 | 0 of 84 |

1. First extend the event or body of an existing pair. For example, a discard can change
   the destination of the discarded card. It can use the same destination rules as a
   zone change, and can also say "put it on top of your library instead".
2. For a new combination, declare `paired_NAME`, `windowed_NAME` and `temporary_NAME` as
   forms with the same event and body. Add only `paired_NAME` to `paired_replacements`.
   The category's two forms require the other names, and `tools/test_factor_probe.py`
   checks their operands. A separate preference or a different subject can require a
   narrower form. In particular, a duration can introduce a prevention shield whose
   ordinary print ends in "this turn".
3. Check what supplies each reference. In a draw or life loss, "that player" and "they"
   refer to the pending player. The draw supplies no permanent for "put two counters on it".
   A land "you control" restricts the mana source and leaves the tapping player unspecified.
   "You would create", "under your control" and "an effect would create" share a token
   multiplier while constraining different parts of the event.
4. Check the activation zone before offering a rule in `replacement_clause`. Of the 29
   replacements previously listed directly in `ability`, seven remain there. Four apply
   everywhere. Two require an enchanted player or a linked pile. The first-token choice
   keeps its conditional Equipment wording separate because the general attachment
   reference printed "enchanted creature" on Mirrormind Crown.

The second pass kept all 34,896 unique readings and all released default prints. Two
generated shuffle sentences changed where their conditions print. Both still print exactly
on request. Faces needing a singleton fell from 8,296 to 8,295. Holo-Engineer and Tippy-Toe,
Terrific Partner stopped needing one and Gravebane Zombie began needing one. The number
of independent declarations fell by 11, including a net reduction of 18 with an explicit
`@sem`.

## Pairing events with their outcomes

The third pass retired the remaining choice of unrelated events and outcomes in
`replacement_if_event`. A player about to flip a coin supplies the subject of
"that player flips". A creature about to explore supplies "that creature" after
the scry. A card moving to a graveyard can change destination, but cannot explore
or have counters removed as though it were untapping. Use a narrower event when a
reference requires it. Damage to a player can become "that player mills", while
damage to a permanent cannot.

An ordinary roll and a roll of six-sided dice can both add a die and ignore the
lowest result. Only the six-sided wording offers the power or toughness exchange.
Planar dice use a different instruction for which die to ignore. The grammar keeps
these wordings separate even where the IR validator accepts the same kind of event.

The expanded probe tries 63 pairs and 39 mismatches in each of seven contexts.
Both columns use that same sample.

| Replacement sentences | Before | After |
| --- | ---: | ---: |
| Enchantment sentences read once | 257 of 315 | 315 of 315 |
| Duration sentences read once | 41 of 63 | 63 of 63 |
| Quoted sentences read once | 59 of 63 | 63 of 63 |
| Mismatches accepted | 48 of 273 | 0 of 273 |

A permanent entering without being cast can use the same destination changes
in all seven contexts. `filter_phrase` already carries "nontoken", so Hallowed
Moonlight, Mistcaller and Containment Priest share one event and keep their
different restrictions.

The replacement changes alone preserved all 34,896 released readings and
their default prints. Seven generated replacements changed their default
wording. All 523 supported examples still print exactly on request and have
a verified default. The two unread examples are the same entry-counter
sentences as before.

Against 0.29.0, the number of faces needing a singleton stayed at 8,297.
Containment Priest stopped needing one. Brave the Wilds now needs one because
it is the only spell in the sample with a target introduced by bargain.

Most previously conditional-only replacements now also stand alone. Keep the
Equipment wording of `replacement_first_tokens_equipped_copy` separate. The
ordinary singular entry rule already covers "each other creature you control
enters with an additional … counter on it".

## Regenerating the permanent about to be destroyed

Three released cards say "If this creature would be destroyed, regenerate it."
The previous rule allowed any program after the comma. When the same rule
read "If enchanted creature would be destroyed, regenerate it.", the shield
went to the Aura.

Use `replacement_permanent` to name a source or an attachment's host, as for
damage prevention. The shield refers to the pending `EventSubject`. A plain
replacement on the source [proves that identity](event-source-normal-form.md)
and keeps its existing `Source` reading. On an enchanted or equipped permanent
the shield follows the host. A replacement installed for a duration binds the
subject when its own event happens.

Adding two pairs and four mismatches to the seven contexts brought the probe
to 455 valid replacement sentences. All read once, up from 449. The old
grammar accepted eight of the 301 mismatches and the new one refuses them all.
The attachment tests also edit the event and check the printed ability by
reparsing it.

## Sharing payment actions

The grammar already has cost parts for milling, discarding cards of a given
kind and discarding at random. Declare "mills" and "discards" with `@also`
on those parts, then add the third-person forms to `third_action_part`.
Its `@third=@cost` form gives "they" the same choices. The same actions
work alone and on either side of "or".

When each player decides, keep "they" for a single sacrifice. Letting
"that player" take every price changed Bellowing Mauler and Tomb of
Annihilation. Preferring "they" throughout also changed choices between
actions, including Torment of Hailfire.

Perplex and Grip of Amnesia now use the same counter clause. Their prices
name the controller inside the cost as well as at the offer. Keep them in
`target_counter_price`, where the current target supplies that controller
even if another target came first. An earlier event naming a spell supplies
no target slot.

| Generated payments | 0.30.0 | Fourth pass |
| --- | ---: | ---: |
| Action prices read once | 2 of 54 | 54 of 54 |
| Controller prices read once | 4 of 16 | 16 of 16 |
| Wrong inflection or missing target accepted | 0 of 56 | 0 of 56 |

The expanded probe verifies exact and default printing for 607 sentences.
The same two entry-counter examples remain unread. Against 0.30.0, all
34,896 faces kept their readings and default prints. The same 8,297 faces
still require a singleton. The fourth pass removes two independent
declarations overall, with three fewer explicit `@sem` declarations.

## What could be rewritten next

- **Static subjects.** Check agreement and the affected objects when one
  permanent or a whole population changes. Keep characteristic-defining
  abilities separate from effects applied to an attachment's host.
- **Prices that name the controller.** Investigate how a spell named by a
  trigger could supply the controller inside a cost. Test a preceding target
  to catch an accidental reference to that target.

Smaller points, each a decision rather than a rewrite:

- 26 cards have several readings only because of a hybrid mana reminder: "({U/B} can be paid with
  …)" names a symbol, and the notes record which one it explains (`src/engine/card.rs`). Dropping
  that would make them unambiguous but changes the published notes.
- "Each player … X, where X is …" keeps a second reading on purpose (`immediate_values.rs`).
- 13 default prints say "return them … under its owner's control". The pronoun should agree.
- "At end of combat" may follow a delayed action but not lead it. Leading, it gave 14 cards a second
  reading, because it is also a trigger.

Some misses are right to leave. "Overload", "entwine" and "prototype" need text that the generated
sentence lacked, and "enters … if" after a count is wording no card uses. The remaining cost is
spread out: no family of rules stands out in loading or printing, and the next lever there is
interned keys in the contract crate.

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
