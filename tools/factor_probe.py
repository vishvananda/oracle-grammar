#!/usr/bin/env python3
"""Compare synthetic sentence families using two grammar directories and the same helpers."""
import argparse
from dataclasses import dataclass
import json
import os
from pathlib import Path
import subprocess
import tempfile

import dev


@dataclass(frozen=True)
class Sentence:
    family: str
    text: str
    card_type: str = 'Creature'
    reject: bool = False


def entries():
    subjects = [
        ('This creature', False),
        ('Each creature you control', False),
        ('Each other creature you control', False),
        ('Each Goblin you control', False),
        ('Creatures you control', True),
        ('Other creatures you control', True),
        ('Goblins you control', True),
    ]
    endings = [
        'tapped', 'tapped unless you control a Goblin',
        'with a +1/+1 counter on {}', 'with two +1/+1 counters on {}',
        'with a number of +1/+1 counters on {} equal to your life total',
        'with a +1/+1 counter on {} for each artifact you control',
        'with an additional +1/+1 counter on {}', 'with two additional +1/+1 counters on {}',
        'with a number of additional +1/+1 counters on {} equal to your life total',
        'with an additional +1/+1 counter on {} for each artifact you control',
        'tapped with a +1/+1 counter on {}', 'tapped with two +1/+1 counters on {}',
    ]
    for subject, plural in subjects:
        verb, wrong = ('enter', 'enters') if plural else ('enters', 'enter')
        pronoun, other = ('them', 'it') if plural else ('it', 'them')
        for ending in endings:
            yield Sentence('entry', f'{subject} {verb} {ending.format(pronoun)}.')
            if '{}' in ending:
                yield Sentence('pronoun', f'{subject} {verb} {ending.format(other)}.', reject=True)
        yield Sentence('verb', f'{subject} {wrong} tapped.', reject=True)
        for count in ('two +1/+1 counter', 'a +1/+1 counters',
                      'two additional +1/+1 counter', 'an additional +1/+1 counters'):
            yield Sentence('number', f'{subject} {verb} with {count} on {pronoun}.', reject=True)


def replacements():
    pairs = [
        ('this creature would be destroyed', 'regenerate it'),
        ('this artifact would be destroyed', 'regenerate it'),
        ('a creature you control would die', 'exile it instead'),
        ('a creature you control would die', "return it to its owner's hand instead"),
        ('a creature you control would die', 'put two +1/+1 counters on it instead'),
        ('you would draw a card', 'draw two cards instead'),
        ('you would draw a card', 'you gain 2 life instead'),
        ('you would draw a card', 'exile the top three cards of your library instead'),
        ('you would gain life', 'draw that many cards instead'),
        ('you would gain life', 'you gain twice that much life instead'),
        ('you would gain life', 'you gain that much life plus 1 instead'),
        ('a source would deal damage to you', 'prevent 1 of that damage'),
        ('a source would deal damage to you', 'prevent that damage'),
        ('an opponent would lose life', 'they lose twice that much life instead'),
        ('an opponent would lose life', 'they lose that much life plus 1 instead'),
        ('one or more tokens would be created under your control',
         'twice that many of those tokens are created instead'),
        ('one or more tokens would be created under your control',
         'those tokens plus an additional Treasure token are created instead'),
        ('one or more +1/+1 counters would be put on a creature you control',
         'twice that many +1/+1 counters are put on it instead'),
        ('one or more +1/+1 counters would be put on a creature you control',
         'that many plus one +1/+1 counters are put on it instead'),
        ("a card would be put into an opponent's graveyard from anywhere", 'exile it instead'),
        ('you would lose the game', 'draw seven cards instead'),
        ('a creature an opponent controls would die', 'exile it instead'),
        ('a creature an opponent controls would die',
         'exile it and create a Treasure token instead'),
        ('a source you control would deal damage to a permanent or player',
         'it deals double that damage instead'),
        ('a source you control would deal damage to a permanent or player',
         'it deals that much damage plus 1 instead'),
        ('an opponent would draw a card', 'that player skips that draw instead'),
        ('you would create one or more tokens', 'create twice that many of those tokens instead'),
        ('a land you control would be tapped for mana',
         'it produces twice as much of that mana instead'),
        ('you would scry a number of cards', 'draw that many cards instead'),
        ('a player would draw a card', 'that player draws two cards instead'),
        ('this creature would die', 'exile it instead'),
        ('this creature would die', "shuffle it into its owner's library instead"),
        ('you would discard a card', 'put it on top of your library instead'),
        ('you would lose the game', 'draw a card instead'),
        ('an opponent would draw a card', 'they draw two cards instead'),
        ('a player would lose life', 'that player loses twice that much life instead'),
        ('an opponent would gain life', 'that player gains no life instead'),
        ('an effect would create one or more tokens', 'it creates three times that many of those tokens instead'),
        ('you would flip a coin', 'instead flip two coins and ignore one'),
        ('each opponent would flip a coin', 'instead that player flips two coins and ignores one'),
        ('a player would flip a coin', 'instead that player flips two coins and ignores one'),
        ('an opponent would flip a coin', 'instead that player flips two coins and ignores one'),
        ('you would roll one or more dice',
         'instead roll that many dice plus one and ignore the lowest roll'),
        ('you would roll one or more planar dice',
         'instead roll that many planar dice plus one and ignore one'),
        ('you would roll one or more six-sided dice',
         "instead roll them and you may exchange one result with this creature's base power or base toughness"),
        ('you would roll one or more six-sided dice',
         'instead roll that many dice plus one and ignore the lowest roll'),
        ('a creature you control would explore', 'instead you scry 1, then that creature explores'),
        ('a creature you control would untap during your untap step',
         'put two +1/+1 counters on it instead'),
        ('a creature you control would untap during your untap step',
         'put a stun counter on it instead'),
        ("a permanent with a wind counter on it would untap during its controller's untap step",
         'remove all wind counters from it instead'),
        ('a Zombie you control would deal combat damage to a player',
         'instead that player mills that many cards'),
        ('damage would be dealt to an opponent', 'instead that player mills that many cards'),
        ('a creature would deal combat damage to this creature',
         'prevent that damage and put a +1/+1 counter on this creature'),
        ('damage would be dealt to you', 'prevent that damage and draw a card'),
        ('you would create a Food token', 'instead create a Food token and a Treasure token'),
        ('you would copy a spell one or more times',
         'instead copy it that many times plus an additional time. You may choose new targets for the additional copy'),
        ("a nontoken creature would enter and it wasn't cast", 'exile it instead'),
        ("a creature would enter and it wasn't cast", 'exile it instead'),
        ("a card would be put into an opponent's graveyard from anywhere",
         'exile that card with an ice counter on it instead'),
        ("a card would be put into an opponent's graveyard from anywhere",
         "return it to its owner's hand instead"),
        ('this creature would die', "put it on the bottom of its owner's library instead"),
        ('a creature you control would die', 'instead exile it and you gain 2 life'),
        ('a creature an opponent controls would die',
         'instead exile that card and create a 2/2 black Zombie creature token'),
        ('your life total would be reduced to 0 or less',
         "instead transform this creature and your life total becomes 3. Then if this creature didn't transform this way, you lose the game"),
        ('a card would be put into your graveyard from anywhere',
         "put it on top of its owner's library instead"),
    ]
    mismatches = [
        ('this creature would be destroyed', 'draw a card'),
        ('this creature would be destroyed', 'regenerate them'),
        ('this creature would die', 'regenerate it'),
        ('it would be destroyed', 'regenerate it'),
        ('an opponent would lose life', 'that player skips that draw instead'),
        ('an opponent would lose life', 'they loses twice that much life instead'),
        ('an opponent would lose life', 'that player lose that much life plus 1 instead'),
        ('a player would draw a card', 'that player draw two cards instead'),
        ('a player would draw a card', 'they draws two cards instead'),
        ('a player would draw a card', 'put two +1/+1 counters on it instead'),
        ('you would discard a card', 'that player skips that draw instead'),
        ('a creature you control would die', 'put two +1/+1 counter on it instead'),
        ('a creature you control would die', 'put a +1/+1 counters on it instead'),
        ('you would create one or more tokens', 'it creates twice that many of those tokens instead'),
        ('an effect would create one or more tokens', 'create twice that many of those tokens instead'),
        ('a land you control would be tapped for mana', 'exile it instead'),
        ('you would flip a coin', 'instead that player flips two coins and ignores one'),
        ('each opponent would flip a coin', 'instead flip two coins and ignore one'),
        ('a player would flip a coin', 'instead flip two coins and ignore one'),
        ('you would roll one or more planar dice',
         'instead roll that many dice plus one and ignore the lowest roll'),
        ('you would roll one or more dice',
         'instead roll that many planar dice plus one and ignore one'),
        ('you would roll one or more six-sided dice',
         'instead roll that many planar dice plus one and ignore one'),
        ('you would roll one or more planar dice',
         "instead roll them and you may exchange one result with this creature's base power or base toughness"),
        ('you would roll one or more dice',
         "instead roll them and you may exchange one result with this creature's base power or base toughness"),
        ('you would flip a coin', 'instead you scry 1, then that creature explores'),
        ('you would roll one or more dice', 'put two +1/+1 counters on it instead'),
        ('you would flip a coin', 'put a stun counter on it instead'),
        ('a creature would deal damage to this creature', 'instead that player mills that many cards'),
        ('damage would be dealt to this creature', 'instead that player mills that many cards'),
        ('a creature would deal damage', 'instead that player mills that many cards'),
        ('a creature you control would untap during your untap step',
         'instead that player mills that many cards'),
        ('you would roll one or more dice', 'instead that player mills that many cards'),
        ('a creature you control would die', 'instead that player mills that many cards'),
        ('a creature you control would die', 'instead you scry 1, then that creature explores'),
        ("a card would be put into an opponent's graveyard from anywhere",
         'instead you scry 1, then that creature explores'),
        ("a card would be put into an opponent's graveyard from anywhere",
         'put two +1/+1 counters on it instead'),
        ("a card would be put into an opponent's graveyard from anywhere",
         'remove all wind counters from it instead'),
        ('you would create a Food token', 'instead you scry 1, then that creature explores'),
        ('you would copy a spell one or more times', 'exile that card instead'),
        ('a creature you control would explore', 'exile that card instead'),
        ('you would flip a coin', 'exile that card instead'),
        ('you would create a Food token', 'put two +1/+1 counters on it instead'),
        ('you would roll one or more dice', 'regenerate it'),
    ]
    for event, body in pairs:
        yield from contexts(event, body)
    for event, body in mismatches:
        for case in contexts(event, body):
            yield Sentence('mismatch', case.text, case.card_type, reject=True)


def contexts(event, body):
    plain = f'If {event}, {body}.'
    for text in (plain, f'As long as you control a Goblin, if {event}, {body}.',
                 f'During your turn, if {event}, {body}.',
                 f'If {event} while you control a Goblin, {body}.',
                 f'If {event} during your turn, {body}.'):
        yield Sentence('replacement', text, 'Enchantment')
    yield Sentence('duration', f'Until end of turn, if {event}, {body}.', 'Sorcery')
    yield Sentence('quoted', f'Create a 1/1 white Soldier creature token with "{plain}"',
                   'Sorcery')


def prices():
    """Vary the action, the payer and whether the price is an alternative."""
    actions = [
        ('mills two cards', 'mill two cards'),
        ('discards an artifact card', 'discard an artifact card'),
        ('discards two land cards', 'discard two land cards'),
        ('discards a card at random', 'discard a card at random'),
        ('discards two cards at random', 'discard two cards at random'),
        ('mills three cards or discards a creature card',
         'mill three cards or discard a creature card'),
        ('discards two land cards or mills a card', 'discard two land cards or mill a card'),
        ('discards a card at random or pays 3 life', 'discard a card at random or pay 3 life'),
        ('sacrifices a creature of their choice or discards a card at random',
         'sacrifice a creature of their choice or discard a card at random'),
    ]
    for action, subject in [
        ('target opponent loses 3 life', 'that player'),
        ('target opponent loses 3 life', 'they'),
        ('each opponent loses 3 life', 'that player'),
        ('each opponent loses 3 life', 'they'),
        ('counter target spell', 'its controller'),
        ('destroy target creature', 'its controller'),
    ]:
        start = f'When this creature enters, {action} unless {subject} '
        for third, bare in actions:
            verb, wrong = (bare, third) if subject == 'they' else (third, bare)
            yield Sentence('price', start + verb + '.')
            yield Sentence('agreement', start + wrong + '.', reject=True)

    for price in ['discards their hand', 'exiles all cards from their graveyard']:
        ending = f'unless its controller {price}.'
        for target in ['spell', 'spell or ability', 'activated or triggered ability',
                       'spell with {X} in its mana cost']:
            for lead in ['', 'Tap target creature. ']:
                yield Sentence('counter price', f'{lead}Counter target {target} {ending}', 'Instant')
        yield Sentence('no target', f'Whenever an opponent casts a spell, counter that spell {ending}',
                       reject=True)


def readings(row):
    """Compare all supported readings, independently of enumeration order."""
    ir = row['canonical_ir']
    if (ir['truncated'] or len(ir['values']) != row['readings']
            or (row['refusal'] or '').startswith('Limit(')):
        raise ValueError(f'incomplete inspection at case {row["id"]}')
    return sorted(json.dumps(value, sort_keys=True) for value in ir['values'])


def inspect(cases, folder, env):
    request = folder/'request.json'
    parsed = {}
    for start in range(0, len(cases), 256):
        batch = cases[start:start+256]
        inputs = [dict(id=i, name='Test Card', text=s.text) for i, s in enumerate(batch)]
        request.write_text(json.dumps(dict(cases=inputs, include_readings=True)))
        output = subprocess.check_output([dev.WORK/'inspect', request], env=env)
        for case, row in zip(batch, json.loads(output)['rows'], strict=True):
            if batch[row['id']] != case:
                raise ValueError('out of order inspection')
            parsed[case] = readings(row)
    return parsed


def check_prints(parsed, folder, env):
    # Never require a spelling for malformed controls that the old grammar accepted.
    supported = [case for case, values in parsed.items() if values and not case.reject]
    if not supported:
        return {}
    checks = [dict(name='Test Card', types=[s.card_type], text=s.text,
                   readings=len(parsed[s]), exact=True, default=True) for s in supported]
    family, receipt = folder/'family.json', folder/'receipt.jsonl'
    family.write_text(json.dumps(dict(family='factoring', cases=checks)))
    result = subprocess.run([dev.WORK/'family-check', '--compositional', family,
                             f'--record-results={receipt}'], env=env, stdout=subprocess.PIPE)
    if result.returncode:
        raise ValueError(f'print check failed: {result.stdout.decode()}')
    rows = [json.loads(line) for line in receipt.read_text().splitlines()]
    if rows[-1] != dict(kind='complete', passed=len(checks)):
        raise ValueError('incomplete family receipt')
    return {case: row['pass']['observation']
            for case, row in zip(supported, rows[1:-1], strict=True)}


def measure(cases, grammar):
    env = dict(os.environ, ORACLE_GRAMMAR_DIR=str(grammar.resolve(strict=True)))
    with tempfile.TemporaryDirectory(dir=dev.WORK) as tmp:
        parsed = inspect(cases, Path(tmp), env)
        prints = check_prints(parsed, Path(tmp), env)
    for family in dict.fromkeys(s.family for s in cases):
        batch = [s for s in cases if s.family == family]
        once = sum(len(parsed[s]) == 1 for s in batch)
        several = sum(len(parsed[s]) > 1 for s in batch)
        print(f'{family:15} total {len(batch):3}   unique {once:3}   ambiguous {several:3}'
              f'   refused {len(batch) - once - several:3}')
    print(f'{len(prints)} supported sentences passed exact and default printing')
    return parsed, prints


def compare(before, after):
    old, old_print = before
    new, new_print = after
    failed = False
    for case, values in new.items():
        if case.reject:
            if values:
                print('accepted negative', case.text)
                failed = True
        elif old[case] and old[case] != values:
            print('changed readings', case.text)
            failed = True
        elif len(values) > 1:
            print('ambiguous', case.text)
            failed = True
        elif not values:
            print('unread', case.text)
        elif old[case] and old_print[case] != new_print[case]:
            # With one unchanged reading, only the verified default can differ.
            print('changed default', case.text)
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('before', type=Path, help='original grammar directory')
    parser.add_argument('after', nargs='?', type=Path, default=dev.ROOT/'grammar')
    args = parser.parse_args()
    cases = [*entries(), *replacements(), *prices()]
    with dev.lock(shared=True):
        dev.ready()
        print('Before')
        before = measure(cases, args.before)
        print('After')
        after = measure(cases, args.after)
    return int(compare(before, after))


if __name__ == '__main__':
    raise SystemExit(main())
