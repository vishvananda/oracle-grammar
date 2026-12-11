from pathlib import Path
import hashlib
import tempfile
import unittest

import print_quality
import releases


def quality(name, number, oracle, printed):
    oracle = hashlib.sha256(oracle.encode()).hexdigest()
    printed = hashlib.sha256(printed.encode()).hexdigest() if printed is not None else None
    return {'name': name, 'identity': {'provider_id': name, 'face_index': 0, 'record_index': number},
            'format_version': 1, 'profile': print_quality.PROFILE, 'semantic_readings': 1,
            'oracle_sha256': oracle, 'print_status': 'measured' if printed else 'not_run',
            'print_readings': [{'reading': 0, 'status': 'exact' if printed == oracle else 'different',
                                'printed_sha256': printed}] if printed else []}


class PrintQualityTests(unittest.TestCase):
    def test_comparison_uses_stable_ids_and_unchanged_oracle_words(self):
        previous = [quality('A', 0, 'oracle-a', 'old-a'), quality('B', 1, 'old-oracle', 'old-b'),
                    quality('C', 2, 'oracle-c', None), quality('D', 3, 'oracle-d', 'same-d')]
        current = [quality('D', 0, 'oracle-d', 'same-d'), quality('B', 1, 'new-oracle', 'new-b'),
                   quality('C', 2, 'oracle-c', 'new-c'), quality('A', 3, 'oracle-a', 'new-a')]
        diff = print_quality.compare(current, previous)
        self.assertEqual(diff['comparable_faces'], 2)
        self.assertEqual(diff['unavailable_faces'], 1)
        self.assertEqual(diff['changed_faces'], 1)
        self.assertEqual(diff['changes'][0]['name'], 'A')
        self.assertEqual(diff['newly_verified_faces'], 1)
        self.assertEqual(diff['no_longer_verified_faces'], 0)
        self.assertEqual(diff['availability_changes'][0]['name'], 'C')

    def test_bundle_keeps_reading_and_spelling_measurements_separate(self):
        outcome = {'name': 'A', 'source': {'oracle_text': 'oracle'}, 'identity': {'provider_id': 'A', 'face_index': 0, 'record_index': 0},
                   'format_version': 1, 'schema_version': 240, 'status': 'unique',
                   'semantic_readings': 1, 'readings': [{'card': {}, 'notes': []}]}
        data = {'model': {'schema_version': 240}, 'grammar': {'version': '1.0.0', 'commit': 'a' * 40}}
        spec = {'provider': 'scryfall', 'snapshot_id': 'test', 'sha256': 'c' * 64,
                'population': {'kind': 'all', 'policy': 'test'}}
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            first, second = root/'first', root/'second'
            releases.bundle(first, [outcome], data, spec, 1, print_rows=[quality('A', 0, 'oracle', 'oracle')])
            releases.bundle(second, [outcome], data, spec, 2,
                            print_rows=[quality('A', 0, 'oracle', 'different')],
                            prior_print_bundle=first)
            manifest = releases.verify(second)
            self.assertEqual(manifest['counts']['counts']['unique'], 1)
            self.assertEqual(manifest['counts']['print_quality']['different'], 1)
            self.assertIn('print-changes.json', manifest['assets'])
            self.assertIn('changed on 1 of 1 comparable faces', releases.github_notes(manifest))

    def test_wrong_face_or_impossible_exactness_fails(self):
        row = quality('A', 0, 'oracle', 'printed')
        outcome = {'identity': row['identity'], 'source': {'oracle_text': 'oracle'}, 'semantic_readings': 1, 'readings': [{'card': {}}]}
        row['print_readings'][0]['status'] = 'exact'
        with self.assertRaisesRegex(ValueError, 'text comparison'):
            print_quality.validate([row], [outcome])

    def test_comparison_detects_prints_exchanged_between_same_readings(self):
        left = quality('A', 0, 'source', 'old')
        left['print_readings'][0]['reading_sha256'] = 'a'
        left['print_readings'].append({'reading_sha256': 'b', 'printed_sha256': 'another'})
        right = {**left, 'print_readings': list(left['print_readings'])}
        right['print_readings'] = [
            {**entry, 'printed_sha256': peer['printed_sha256']}
            for entry, peer in zip(left['print_readings'], reversed(left['print_readings']))
        ]
        diff = print_quality.compare([right], [left])
        self.assertEqual(diff['changes'][0]['changed_readings'], ['a', 'b'])

    def test_exact_producer_reuse_checks_inputs_and_ignores_record_order(self):
        from unittest import mock

        measurement = quality('A', 0, 'oracle', 'oracle')
        outcome = {'name': 'A', 'source': {'oracle_text': 'oracle'}, 'identity': measurement['identity'],
                   'format_version': 1, 'schema_version': 240, 'status': 'unique',
                   'context': {'characteristics': 'original'}, 'semantic_readings': 1,
                   'readings': [{'card': {}, 'notes': []}]}
        meta = {'model': {'schema_version': 240}, 'grammar': {'version': '1.0.0', 'commit': 'a' * 40}}
        spec = {'provider': 'scryfall', 'snapshot_id': 'test', 'sha256': 'c' * 64,
                'population': {'kind': 'all', 'policy': 'test'}}
        with tempfile.TemporaryDirectory() as directory:
            directory = Path(directory)
            prior = directory/'prior'
            releases.bundle(prior, [outcome], meta, spec, 1, print_rows=[measurement])
            moved = {**outcome, 'identity': {**outcome['identity'], 'record_index': 19}}
            with mock.patch('print_quality.subprocess.run') as printed:
                rows = print_quality.measure('native', None, None, cwd=directory, env={},
                                             prior_dir=prior, grammar=meta['grammar'], rows=[moved])
            printed.assert_not_called()
            self.assertEqual(rows[0]['identity'], moved['identity'])
            self.assertEqual(rows[0]['print_readings'], measurement['print_readings'])
            self.assertEqual(print_quality.reusable(prior, {'commit': 'different'}), {})
            self.assertNotEqual(print_quality.measurement_input(moved),
                                print_quality.measurement_input({**moved, 'context': None}))
