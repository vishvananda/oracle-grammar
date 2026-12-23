"""Copies fold, contained categories merge, inflections become forms, and copies cannot return."""
from pathlib import Path
import json
import tempfile
import unittest

import factor

GRAMMAR = '''/* Any program an event starts. */
/* @sem %trigger($event, $program) */
triggered ::= "when" event "," program "."

/* @sem %trigger($event, $draw_twice) */
triggered_draw_twice ::= "when" event "," draw_twice "."

ability ::= triggered | triggered_draw_twice

event ::= dies | attacks

/* @sem EventSpec::Dies */
dies ::= "it" "dies"

/* @sem EventSpec::Attacks */
attacks ::= "it" "attacks"

program ::= draw | shuffle

/* @sem %effect(@draw) */
draw ::= "draw" "a" "card"

/* @sem %effect(@shuffle) */
shuffle ::= "shuffle"

/* @sem %effect(@draw_two) */
draw_twice ::= "draw" "two" "cards"
'''


class FactorTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        for name in ('grammar/syntax', 'tools', 'src'):
            (self.root/name).mkdir(parents=True)
        (self.root/'grammar/syntax/templates.ebnf').write_text(
            '/* @sem-template trigger($e, $p) = Ability::Triggered{event:$e, body:$p} */\n'
            '/* @sem-template effect($o) = Instruction::[Effect{operation:$o}] */\n')

    def grammar(self, text):
        (self.root/'grammar/syntax/a.ebnf').write_text(text)

    def text(self):
        return (self.root/'grammar/syntax/a.ebnf').read_text()

    def test_a_copy_folds_into_the_general_rule(self):
        self.grammar(GRAMMAR)
        self.assertEqual(list(factor.constructions(factor.read(self.root)).values()),
                         [['triggered', 'triggered_draw_twice']])
        removed, kept = factor.fold(self.root, [('triggered_draw_twice', 'triggered')])
        self.assertEqual((removed, kept), (['triggered_draw_twice'], {}))
        self.assertIn('program ::= draw | shuffle | draw_twice\n', self.text())
        self.assertIn('ability ::= triggered\n', self.text())
        self.assertNotIn('$draw_twice', self.text())

    def test_only_a_copy_folds(self):
        self.grammar(GRAMMAR)
        with self.assertRaisesRegex(ValueError, 'does not repeat the construction'):
            factor.fold(self.root, [('dies', 'attacks')])
        # A child that begins with the category would recurse at once.
        self.grammar(GRAMMAR.replace('draw_twice ::= "draw"', 'draw_twice ::= program "draw"'))
        with self.assertRaisesRegex(ValueError, 'already begins with'):
            factor.fold(self.root, [('triggered_draw_twice', 'triggered')])

    def test_a_contained_category_gives_way_to_the_larger_one(self):
        self.grammar(GRAMMAR + '''
narrow ::= dies | attacks

wide ::= dies | attacks | blocks

/* @sem EventSpec::Blocks */
blocks ::= "it" "blocks"

/* @sem Ability::Delayed{event:$narrow, first:$narrow} */
delayed ::= "next" "narrow" narrow

/* @sem Ability::Either{one:$narrow, two:$wide} */
either ::= narrow "or" wide
''')
        larger = factor.contained(factor.read(self.root), factor.types(self.root))
        self.assertEqual(larger, {'event': ['wide'], 'narrow': ['wide']})
        removed, kept = factor.merge(self.root, [('narrow', 'wide')])
        # One body cannot take the same child twice, so `either` keeps the narrow choice.
        self.assertEqual((removed, kept), ([], {'narrow': ['either']}))
        self.assertIn('/* @sem Ability::Delayed{event:$wide, first:$wide} */\n'
                      'delayed ::= "next" "narrow" wide\n', self.text())
        self.assertIn('either ::= narrow "or" wide\n', self.text())
        with self.assertRaisesRegex(ValueError, 'does not contain'):
            factor.merge(self.root, [('wide', 'narrow')])

    def test_an_inflection_becomes_a_form(self):
        self.grammar(GRAMMAR + '''
/* Said of you. */
/* @sem Instruction::[Effect{operation:Exile($it)}] */
exile_base ::= "exile" it "from" "your" "graveyard"

/* @sem Instruction::[Effect{operation:Exile($them)}] */
exile_third ::= "exiles" them "from" "their" "graveyard"

/* @sem Instruction::[Effect{operation:Return($them)}] */
return_third ::= "exiles" them "to" "their" "graveyard"

/* @sem ObjectRef::It */
it ::= "it"

/* @sem ObjectRef::It */
them ::= "them"
''')
        self.assertEqual(factor.forms(factor.read(self.root)), {'exile_third': (
            'exile_base', {'"exile"': '"exiles"', 'it': 'them', '"your"': '"their"'})})
        before = factor.read(self.root)['exile_third']
        factor.declare(self.root, [('exile_third', 'exile_base')])
        self.assertIn('/* Said of you. */\n'
                      '/* @also exile_third: "exile"="exiles", it=them, "your"="their" */\n'
                      '/* @sem Instruction::[Effect{operation:Exile($it)}] */\n'
                      'exile_base ::= "exile"', self.text())
        self.assertNotIn('exile_third ::=', self.text())
        after = factor.read(self.root)['exile_third']
        self.assertEqual((after.tokens, after.sem, after.base),
                         (before.tokens, before.sem, 'exile_base'))
        self.assertEqual(factor.forms(factor.read(self.root)), {})

    def test_a_form_changes_words_that_stand_for_one_another(self):
        for old, new, alike in (('"exile"', '"exiles"', True), ('"it"', '"them"', True),
                                ('"creature"', '"of"', False), ('player', 'opponent', True)):
            self.assertEqual(factor.related(old, new), alike, (old, new))

    def test_a_new_copy_fails_and_a_removed_one_leaves_the_baseline(self):
        copies = ''.join(f'\n/* @sem %trigger($event, $p{i}) */\n'
                         f'copy_{i} ::= "when" event "," p{i} "."\n' for i in range(2))
        self.grammar(GRAMMAR + copies)
        self.assertEqual(factor.check(self.root), [])
        factor.main(['--root', str(self.root), 'baseline'])
        self.assertEqual(list(json.loads((self.root/factor.BASELINE_PATH).read_text()).values()),
                         [4])
        self.assertEqual(factor.check(self.root), [])
        self.grammar(GRAMMAR + copies + copies.replace('copy_', 'more_').replace('p1', 'p2'))
        self.assertIn('6 rules repeat one construction, 4 allowed', factor.check(self.root)[0])
        self.grammar(GRAMMAR)
        self.assertIn('1 constructions have fewer copies', factor.check(self.root)[0])

    def test_a_declared_form_is_not_a_copy(self):
        self.grammar(GRAMMAR.replace(
            '/* @sem %trigger($event, $program) */',
            '/* @also triggered_attacks: "when"="whenever", event=attacks */\n'
            '/* @sem %trigger($event, $program) */'))
        self.assertIn('triggered_attacks', factor.read(self.root))
        self.assertEqual(list(factor.constructions(factor.read(self.root)).values()),
                         [['triggered', 'triggered_draw_twice']])

    def test_repository_matches_its_baseline(self):
        self.assertEqual(factor.check(), [])


if __name__ == '__main__':
    unittest.main()
