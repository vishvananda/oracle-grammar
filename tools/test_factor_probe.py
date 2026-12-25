"""The synthetic comparison must distinguish coverage, ambiguity, wording and meaning."""
import contextlib
import io
import unittest

import factor
import factor_probe as probe


class ProbeTests(unittest.TestCase):
    def test_contexts_keep_the_event_and_its_body_together(self):
        # @also requires each named form to exist. Check its operands as well.
        rules = factor.read()
        for plain in rules['paired_replacements'].children:
            with self.subTest(plain=plain):
                event, body = rules[plain].children
                windowed = plain.replace('paired_', 'windowed_', 1)
                temporary = plain.replace('paired_', 'temporary_', 1)
                self.assertEqual(rules[windowed].children, [event, 'replacement_event_window', body])
                self.assertEqual(rules[temporary].children, ['duration', event, body])

    def test_generated_sentences_are_distinct(self):
        entries = list(probe.entries())
        replacements = list(probe.replacements())
        self.assertEqual(sum(s.reject for s in entries), 105)
        self.assertEqual(sum(not s.reject for s in entries), 84)
        self.assertEqual(sum(s.reject for s in replacements), 43 * 7)
        self.assertEqual(sum(not s.reject for s in replacements), 65 * 7)
        prices = list(probe.prices())
        self.assertEqual(sum(s.reject for s in prices), 56)
        self.assertEqual(sum(not s.reject for s in prices), 70)
        self.assertEqual(len({s.text for s in entries + replacements + prices}), 1071)

    def test_compare_whole_sets_without_order_or_partial_results(self):
        def row(*values, truncated=False, refusal=None):
            return dict(id=0, readings=len(values), refusal=refusal,
                        canonical_ir=dict(values=values, truncated=truncated))

        first, second = dict(kind='Replacement'), dict(kind='Conditional')
        self.assertEqual(probe.readings(row(first, second)), probe.readings(row(second, first)))
        for incomplete in [row(first, truncated=True), row(refusal='Limit("work")')]:
            with self.assertRaises(ValueError):
                probe.readings(incomplete)

    def test_new_coverage_and_default_changes_are_reviewable(self):
        sentence = probe.Sentence('example', 'Text.')
        negative = probe.Sentence('example', 'Bad text.', reject=True)

        def result(*values, printed='old', rejected=True):
            return ({sentence: values, negative: [] if rejected else ['unexpected']},
                    {sentence: printed})

        with contextlib.redirect_stdout(io.StringIO()) as output:
            self.assertFalse(probe.compare(result(), result('a')))
            self.assertFalse(probe.compare(result('a'), result('a', printed='new')))
            self.assertIn('changed default', output.getvalue())
            self.assertTrue(probe.compare(result('a'), result('b')))
            self.assertTrue(probe.compare(result('a'), result()))
            self.assertTrue(probe.compare(result(), result('a', 'b')))
            self.assertTrue(probe.compare(result(), result(rejected=False)))
