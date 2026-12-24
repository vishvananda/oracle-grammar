"""The synthetic comparison must distinguish coverage, ambiguity, wording and meaning."""
import contextlib
import io
import unittest

import factor_probe as probe


class ProbeTests(unittest.TestCase):
    def test_generated_sentences_are_distinct(self):
        entries = list(probe.entries())
        replacements = list(probe.replacements())
        self.assertEqual(sum(s.reject for s in entries), 105)
        self.assertEqual(sum(not s.reject for s in entries), 84)
        self.assertEqual(len(replacements), 63)
        self.assertEqual(len({s.text for s in entries + replacements}), 252)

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
