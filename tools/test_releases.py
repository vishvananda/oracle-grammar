"""Release hashes, input scope, outcome accounting and deterministic assets."""
import gzip
import json
import lzma
import os
from pathlib import Path
import tempfile
import tarfile
import io
import unittest
from unittest.mock import call, patch

import releases


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        clean = {key: value for key, value in os.environ.items() if not key.startswith('ORACLE_GRAMMAR_')}
        environment = patch.dict(os.environ, clean, clear=True)
        environment.start()
        self.addCleanup(environment.stop)
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.meta = {'grammar': {'version': '0.1.0', 'commit': 'a'*40},
                     'model': {'schema_version': 190, 'packages': {}}}
        self.spec = {'provider': 'scryfall', 'snapshot_id': 'sha256-test', 'sha256': 'a'*64,
                     'population': {'kind': 'all', 'policy': 'Synthetic fixtures only'}}

    def row(self, index, status='unique'):
        row = {'identity': {'record_index': index, 'face_index': 0}, 'schema_version': 190,
               'format_version': 1, 'status': status, 'readings': []}
        if status in ('unique', 'ambiguous'):
            n = 1 if status == 'unique' else 2
            row.update(semantic_readings=n, readings=[{'card': {'synthetic': i}} for i in range(n)])
        return row

    def bundle(self, name, rows):
        path = self.root/name
        releases.bundle(path, rows, self.meta, self.spec, 1)
        return path

    def test_accounting_and_ambiguity_are_preserved(self):
        rows = [self.row(i, s) for i, s in enumerate(('unique', 'ambiguous', 'refused', 'limit'))]
        out = self.bundle('out', rows)
        manifest = releases.verify(out)
        self.assertEqual(manifest['counts']['input_faces'], 4)
        self.assertEqual(manifest['counts']['counts'], dict.fromkeys(('unique', 'ambiguous', 'refused', 'limit'), 1))
        with gzip.open(out/'outcomes.jsonl.gz', 'rt') as f:
            self.assertEqual([json.loads(line) for line in f], rows)
        with gzip.open(out/'faces.jsonl.gz', 'rt') as f:
            self.assertEqual([json.loads(line) for line in f], rows[:1])
        self.assertEqual(manifest['counts']['gates']['print_reparse'], 'not_run')

    def test_reordering_and_compression_are_reproducible(self):
        rows = [self.row(i) for i in range(3)]
        one, two = self.bundle('one', rows), self.bundle('two', list(reversed(rows)))
        self.assertEqual({p.name: p.read_bytes() for p in one.iterdir()},
                         {p.name: p.read_bytes() for p in two.iterdir()})

    def test_typed_layout_records_can_accompany_ordinary_faces(self):
        row = self.row(1)
        row.update(format_version=2, record_kind='sticker_sheet')
        row['readings'][0]['card'] = {
            'layout': 'StickerSheet', 'faces': [], 'schema_version': row['schema_version']
        }
        out = self.bundle('mixed', [self.row(0), row])
        with gzip.open(out/'faces.jsonl.gz', 'rt') as file:
            self.assertEqual([json.loads(line) for line in file], [self.row(0), row])
        row['readings'][0]['card']['faces'] = [{}]
        with self.assertRaisesRegex(ValueError, 'invalid sticker sheet outcome'):
            self.bundle('invalid', [row])

    def test_rejects_partial_success_schema_drift_and_duplicates(self):
        row = self.row(0); row['status'] = 'limit'
        for bad in ([row], [self.row(0), self.row(0)],
                    [{**self.row(0), 'schema_version': 191}],
                    [{**self.row(0), 'semantic_readings': 2}],
                    [{**self.row(0), 'status': 'ambiguous'}]):
            with self.assertRaises(ValueError):
                self.bundle('bad', bad)
            self.assertFalse((self.root/'bad').exists())

    def test_checksum_and_inventory_tampering_is_rejected(self):
        out = self.bundle('out', [self.row(0)])
        path = out/'faces.jsonl.gz'; original = path.read_bytes()
        path.write_bytes(original+b'x')
        with self.assertRaisesRegex(ValueError, 'checksum mismatch'):
            releases.verify(out)
        path.write_bytes(original)
        (out/'extra').write_text('not listed')
        with self.assertRaisesRegex(ValueError, 'unlisted'):
            releases.verify(out)

    def test_input_manifest_requires_pinned_source_and_explicit_population(self):
        source = self.root/'oracle.json'; source.write_text('[]')
        spec = self.root/'source.json'
        value = {'format_version': 1, **self.spec, 'sha256': releases.digest(source)}
        spec.write_text(json.dumps(value))
        self.assertEqual(releases.source_spec(spec, source), value)
        for change in ({'sha256': 'b'*64}, {'population': {}}, {'snapshot_id': '../escape'},
                       {'population': {'kind': 'oracle_ids', 'policy': 'allowed', 'oracle_ids': ['x', 'x']}}):
            spec.write_text(json.dumps({**value, **change}))
            with self.assertRaises(ValueError):
                releases.source_spec(spec, source)

    def test_crate_upload_limit_is_checked_before_release_preparation(self):
        archive = self.root/'package.crate'
        with patch.object(releases, 'MAX_CRATE_BYTES', 8):
            archive.write_bytes(b'12345678')
            releases.check_crate_sizes([archive])
            archive.write_bytes(b'123456789')
            with self.assertRaisesRegex(ValueError, 'package.crate.*9 bytes.*8-byte'):
                releases.check_crate_sizes([archive])

    def test_runtime_overrides_cannot_leak_into_releases(self):
        with patch.dict('os.environ', {'ORACLE_GRAMMAR_DIR': 'alternate'}):
            with self.assertRaisesRegex(ValueError, 'override'):
                releases.environment()

    def test_syntax_source_archive_is_deterministic(self):
        grammar = self.root/'grammar'; grammar.mkdir()
        sources = {'LICENSE': b'license', 'NOTICE': b'notice',
                   'grammar/one.ebnf': b'/* @sem Example::Unit */\nrule ::= "word"\n',
                   'grammar/lexical.ebnf': b'lexical ::= "word"\n'}
        for name, data in sources.items():
            (self.root/name).write_bytes(data)
        flat = b'lexical ::= "word"\nrule ::= "word"\n'
        one, two = self.root/'one.tar.xz', self.root/'two.tar.xz'
        releases.grammar_archive(one, flat, self.root)
        os.utime(self.root/'grammar/one.ebnf', (123, 123))
        releases.grammar_archive(two, flat, self.root)
        self.assertEqual(one.read_bytes(), two.read_bytes())
        with tarfile.open(one, 'r:xz') as archive:
            self.assertEqual({m.name: archive.extractfile(m).read() for m in archive},
                             {**sources, 'grammar.ebnf': flat})

    def test_runtime_archive_preserves_the_table_used_by_the_smoke_check(self):
        raw = b'ORACLE-GRAMMAR-2\nsynthetic table'
        binaries = self.root/'bin'
        compressed = self.root/releases.RUNTIME_ASSET
        source_rows = b'{"status":"unique"}\n{"status":"refused"}\n'

        def compile_table(command, **_options):
            self.assertEqual(Path(command[0]), binaries/'compile-grammar')
            Path(command[1]).write_bytes(raw)

        with patch.object(releases.subprocess, 'run', side_effect=compile_table):
            releases.runtime_archive(binaries, compressed, self.root, releases.environment())
        self.assertEqual(lzma.decompress(compressed.read_bytes()), raw)

        def smoke(command, **_options):
            output = Path(command[2])
            if len(command) > 3:
                self.assertEqual(command[3], '--compiled-table')
                self.assertEqual(Path(command[4]).read_bytes(), raw)
                output.write_bytes(source_rows.replace(b'refused', b'unique'))
            else:
                output.write_bytes(source_rows)

        with patch.object(releases.subprocess, 'run', side_effect=smoke):
            with self.assertRaisesRegex(ValueError, 'changes native CLI outcomes'):
                releases.native_smoke(binaries, compressed)

    def test_release_build_features_follow_the_tagged_producer(self):
        manifest = self.root/'Cargo.toml'
        manifest.write_text('[[bin]]\nname = "compile-grammar-slice"\n')
        self.assertEqual(releases.build_features(self.root), ('cli', 'embedded-grammar'))
        manifest.write_text('[[bin]]\nname = "compile-grammar"\n')
        self.assertEqual(releases.build_features(self.root), ('cli', 'embedded-grammar', 'compiled-grammar'))

    def test_face_tag_pins_the_source_specification(self):
        tag = 'faces-oracle-sha256-test-s190-g0.1.0-r1'
        directory = self.root/'releases/faces'; directory.mkdir(parents=True)
        path = directory/(tag+'.json')
        spec = {'format_version': 1, 'grammar_tag': 'grammar-v0.1.0', 'revision': 1,
                'source': {'format_version': 1, **self.spec, 'url': 'https://example.invalid/oracle.json'}}
        path.write_text(json.dumps(spec))
        from face_releases import specification
        self.assertEqual(specification(tag=tag, root=self.root, meta=self.meta), spec)
        for change in ({'grammar_tag': 'grammar-v0.2.0'}, {'revision': 2}):
            path.write_text(json.dumps({**spec, **change}))
            with self.assertRaisesRegex(ValueError, 'disagree'):
                specification(tag=tag, root=self.root, meta=self.meta)
        with self.assertRaises(ValueError):
            specification(tag='../escape', root=self.root, meta=self.meta)

    def test_pushed_face_tag_routes_only_an_exact_companion_away_from_export(self):
        from face_releases import pushed_tag_route
        tag = 'faces-oracle-sha256-test-s190-g0.1.0-r1'
        directory = self.root/'releases/faces'
        directory.mkdir(parents=True)
        source = {'format_version': 1, **self.spec, 'url': 'https://example.invalid/oracle.json'}
        (directory.parent/'oracle-source.json').write_text(json.dumps(
            {'format_version': 1, 'revision': 1, 'source': source}))
        model = {'schema_version': 190, 'packages': {'oracle-ir-grammar': '0.1.0'}}
        with patch.object(releases, 'model_identity', return_value=model), \
             patch.object(releases, 'run', return_value='a'*40):
            self.assertEqual(pushed_tag_route(tag, self.root), 'companion')
            with self.assertRaisesRegex(ValueError, 'missing explicit face specification'):
                pushed_tag_route(tag[:-1]+'2', self.root)
        with patch.object(releases, 'model_identity', return_value=model), \
             patch.object(releases, 'run', side_effect=['a'*40, 'b'*40]):
            with self.assertRaisesRegex(ValueError, 'exact code tag'):
                pushed_tag_route(tag, self.root)
        (directory/(tag+'.json')).write_text('{}')
        self.assertEqual(pushed_tag_route(tag, self.root), 'export')

    def test_prepare_uses_one_build_for_both_release_bundles(self):
        import face_releases
        tag = 'grammar-v0.1.0'
        binaries = self.root/'binaries'
        code, faces = self.root/'code', self.root/'faces'
        bundle = {}
        archives = {'oracle-ir': self.root/'oracle-ir.crate'}
        receipt = self.root/'families.jsonl'
        with patch.object(releases, 'metadata', return_value=self.meta), \
             patch.object(face_releases, 'specification', return_value=bundle) as spec, \
             patch.object(releases, 'build', return_value=binaries) as build, \
             patch.object(releases, 'package_archives', return_value=archives) as package, \
             patch.object(face_releases, 'export_bundle') as face_export, \
             patch.object(releases, 'check_families') as families, \
             patch.object(releases, 'code_bundle') as code_export:
            releases.prepare(code, faces, tag, reuse_results=receipt)
        build.assert_called_once_with()
        spec.assert_called_once_with(grammar_tag=tag, meta=self.meta)
        face_export.assert_called_once_with(faces, bundle, self.meta, binaries,
                                             print_quality=False, prior_print_bundle=None)
        staging = package.call_args.args[1]
        package.assert_called_once_with(self.meta, staging)
        families.assert_called_once_with(binaries, reuse_results=receipt)
        code_export.assert_called_once_with(code, tag, self.meta, binaries, archives, staging)

    def test_prepare_skips_families_only_when_ci_passed_them(self):
        import face_releases
        for passed in (True, False):
            with patch.object(releases, 'metadata', return_value=self.meta), \
                 patch.object(face_releases, 'specification', return_value={}), \
                 patch.object(releases, 'build', return_value=self.root), \
                 patch.object(releases, 'package_archives', return_value={}), \
                 patch.object(face_releases, 'export_bundle') as faces, \
                 patch.object(releases, 'passed_in_ci', return_value=passed) as ci, \
                 patch.object(releases, 'check_families') as families, \
                 patch.object(releases, 'code_bundle') as code:
                releases.prepare(self.root/'code', self.root/'faces', 'grammar-v0.1.0',
                                 families_from_ci='owner/repo', record_results=None)
            ci.assert_called_once_with('owner/repo', 'a'*40, 'families')
            self.assertEqual(families.call_count, 0 if passed else 1)
            faces.assert_called_once()
            code.assert_called_once()
        with self.assertRaisesRegex(ValueError, 'cannot be combined'):
            releases.prepare(self.root/'code', self.root/'faces', 'grammar-v0.1.0',
                             families_from_ci='owner/repo', record_results='receipt')

    def test_ci_result_must_be_a_main_pass_of_the_job_on_the_exact_commit(self):
        commit = 'a'*40
        good = {'id': 7, 'head_sha': commit, 'event': 'push', 'head_branch': 'main', 'conclusion': 'success'}
        passed = {'name': 'families', 'conclusion': 'success'}

        def asked(run, jobs):
            replies = [json.dumps({'workflow_runs': [run] if run else []}), json.dumps({'jobs': jobs})]
            with patch.object(releases, 'run', side_effect=replies):
                return releases.passed_in_ci('owner/repo', commit, 'families')

        self.assertTrue(asked(good, [{'name': 'check', 'conclusion': 'failure'}, passed]))
        self.assertFalse(asked(None, []))
        for change in ({'head_sha': 'b'*40}, {'event': 'pull_request'}, {'head_branch': 'topic'},
                       {'conclusion': 'failure'}, {'conclusion': None}):
            self.assertFalse(asked({**good, **change}, [passed]), change)
        for jobs in ([], [{'name': 'check', 'conclusion': 'success'}],
                     [{**passed, 'conclusion': 'skipped'}], [{**passed, 'conclusion': 'failure'}]):
            self.assertFalse(asked(good, jobs), jobs)

    def test_an_unreadable_ci_result_proves_nothing(self):
        failure = releases.subprocess.CalledProcessError(1, 'gh')
        for reply in ({'side_effect': failure}, {'side_effect': FileNotFoundError('gh')},
                      {'return_value': 'not JSON'}, {'return_value': '{}'}):
            with patch.object(releases, 'run', **reply), patch('sys.stderr', io.StringIO()):
                self.assertFalse(releases.passed_in_ci('owner/repo', 'a'*40, 'check'))
        for repository, commit in (('owner', 'a'*40), ('owner/repo', 'main')):
            with self.assertRaisesRegex(ValueError, 'invalid GitHub'):
                releases.passed_in_ci(repository, commit, 'check')

    def test_ci_checks_the_family_evaluator_that_a_release_builds(self):
        workflows = releases.ROOT/'.github/workflows'
        ci, release = ((workflows/name).read_text() for name in ('ci.yml', 'release-grammar.yml'))
        features = ','.join(releases.CODE_FEATURES)
        self.assertIn(f'cargo build --locked --release --features {features} --bin family-check\n', ci)
        for text in (ci, release):
            self.assertEqual(text.count('shared-key: release\n'), 1)
            self.assertEqual(text.count("CARGO_PROFILE_DEV_DEBUG: '0'\n"), 1)

    def test_release_checkout_must_remain_immutable_during_build(self):
        with patch.object(releases, 'metadata', return_value=self.meta):
            releases.unchanged(self.meta)
            with self.assertRaisesRegex(ValueError, 'checkout changed'):
                releases.unchanged({**self.meta, 'grammar': {'commit': 'b'*40}})

    def test_publication_preflight_needs_both_bundles_and_the_registry_bytes(self):
        tag, repository = 'grammar-v0.1.0', 'owner/repo'
        face_tag, commit = 'faces-oracle-sha256-test-s190-g0.1.0-r1', 'a'*40
        meta = {**self.meta, 'model': {**self.meta['model'], 'packages': {'oracle-ir-grammar': '0.1.0'}}}
        source = {'format_version': 1, **self.spec, 'url': 'https://example.invalid/oracle.json'}
        pins = self.root/'releases'
        pins.mkdir()
        (pins/'oracle-source.json').write_text(json.dumps({
            'format_version': 1, 'revision': 1, 'source': source,
        }))
        code = {**meta, 'tag': tag, 'kind': 'oracle-grammar-code',
                'assets': {'oracle-ir-grammar-0.1.0.crate': {'sha256': 'b'*64}}}
        faces = {**meta, 'tag': face_tag, 'kind': 'oracle-grammar-native-faces',
                 **releases.face_source_identity(source),
                 'assets': {'oracle-source.json': {'sha256': source['sha256']}},
                 'exporter': {'revision': 1, 'commit': commit}}
        published = {'isDraft': False, 'isPrerelease': False}
        draft = {**published, 'isDraft': True}
        lookups = [published, None, published, draft, published, published, published, published]
        with patch.object(releases, 'producer_identity', return_value=meta), \
             patch.object(releases, 'github_release', side_effect=lookups), \
             patch.object(releases, 'github_release_manifest', side_effect=[code, faces, code, faces]) as manifest, \
             patch.object(releases, 'check_github_tag') as check_tag, \
             patch.object(releases, 'registry_checksum', side_effect=['b'*64, 'c'*64]):
            self.assertFalse(releases.publication_complete(tag, repository, self.root))
            self.assertFalse(releases.publication_complete(tag, repository, self.root))
            manifest.assert_not_called()
            self.assertTrue(releases.publication_complete(tag, repository, self.root))
            self.assertEqual(check_tag.call_args_list, [call(tag, repository, commit),
                                                       call(face_tag, repository, commit)])
            with self.assertRaisesRegex(ValueError, 'registry checksum differs'):
                releases.publication_complete(tag, repository, self.root)

    def test_existing_github_release_must_match_before_reuse(self):
        out = self.bundle('out', [self.row(0)])
        manifest = releases.verify(out)
        published = {'isDraft': False, 'isPrerelease': False}
        draft = {**published, 'isDraft': True}
        with patch.object(releases, 'github_release', side_effect=[published, published, draft]), \
             patch.object(releases, 'check_github_tag') as check_tag, \
             patch.object(releases, 'github_release_manifest', side_effect=[manifest, {}]), \
             patch.object(releases.subprocess, 'run') as upload:
            releases.github(out, 'owner/repo', draft=False)
            check_tag.assert_called_once_with(manifest['tag'], 'owner/repo', 'a'*40)
            with self.assertRaisesRegex(ValueError, 'differs from the prepared release'):
                releases.github(out, 'owner/repo', draft=False)
            with self.assertRaisesRegex(ValueError, 'not a final release'):
                releases.github(out, 'owner/repo', draft=False)
            upload.assert_not_called()

    def crate(self, name, *, source=b'pub struct Card;', commit=b'old', lock=b'old', manifest=b'name = "model"', normalized=None):
        path = self.root/name
        with tarfile.open(path, 'w:gz') as archive:
            for filename, data in {'src/lib.rs': source, '.cargo_vcs_info.json': commit,
                                   'Cargo.lock': lock, 'Cargo.toml': normalized or manifest+b'\n# Cargo-generated normalization',
                                   'Cargo.toml.orig': manifest}.items():
                info = tarfile.TarInfo('model-0.1.0/'+filename); info.size = len(data)
                archive.addfile(info, io.BytesIO(data))
        return path

    def test_model_reuse_ignores_regenerated_provenance_but_preserves_sources(self):
        published = self.crate('published.crate')
        current = self.crate('current.crate', commit=b'new grammar commit', lock=b'new workspace lock')
        releases.compare_crate_sources(current, published)
        self.assertNotEqual(releases.digest(current), releases.digest(published))
        for current in (self.crate('changed-source.crate', source=b'pub struct DifferentCard;'),
                        self.crate('changed-dependencies.crate', manifest=b'name = "model"\nserde = "2"'),
                        self.crate('changed-inherited-dependencies.crate', normalized=b'name = "model"\nserde = "2"')):
            with self.assertRaisesRegex(ValueError, 'bump its package version'):
                releases.compare_crate_sources(current, published)

    def test_reused_models_are_not_replaced_by_temporary_registry_versions(self):
        published = self.crate('published.crate')
        target = self.root/'target'; (target/'package').mkdir(parents=True)
        candidate = self.crate('candidate.crate', commit=b'new grammar commit')
        import shutil
        shutil.copyfile(candidate, target/'package/oracle-ir-0.1.0.crate')
        reused = self.root/'reused'; reused.mkdir()
        versions = dict.fromkeys(releases.PACKAGES, '0.1.0')
        def download(url, path, checksum):
            self.assertEqual(checksum, releases.digest(published))
            shutil.copyfile(published, path)
        with patch.object(releases, 'run', return_value=json.dumps({'target_directory': str(target)})), \
             patch.object(releases, 'registry_checksum', side_effect=lambda p, v: releases.digest(published) if p == 'oracle-ir' else None), \
             patch.object(releases, 'fetch', side_effect=download), \
             patch.object(releases.subprocess, 'run') as command:
            archives = releases.package_archives({'model': {'packages': versions}}, reused)
        self.assertEqual(releases.digest(archives['oracle-ir']), releases.digest(published))
        selected = command.call_args_list[-1].args[0]
        self.assertEqual(selected, ['cargo', 'package', '--locked', '-p', 'oracle-ir-contract', '-p', 'oracle-ir-grammar'])

    def publish_fixture(self):
        source = self.root/'producer'; source.mkdir()
        target = self.root/'target'; staged = target/'package'/'tmp-crate'; staged.mkdir(parents=True)
        versions = dict.fromkeys(releases.PACKAGES, '0.2.0')
        assets = {}
        for package in releases.PACKAGES:
            name = package+'-0.2.0.crate'
            (staged/name).write_bytes(('verified '+package).encode())
            (staged.parent/name).write_bytes(b'stale package archive')
            assets[name] = {'sha256': releases.digest(staged/name)}
        return source, target, {'kind': 'oracle-grammar-code', 'grammar': self.meta['grammar'],
                                'model': {'packages': versions}, 'assets': assets}

    def test_publish_checks_the_actual_staged_candidate_in_the_exact_producer(self):
        source, target, manifest = self.publish_fixture()
        uploaded = set()

        def command(args, **kwargs):
            self.assertEqual(kwargs['cwd'], source)
            # Preparation compiled the archive; its checksum stands in for a rebuild.
            self.assertLessEqual({'--locked', '--no-verify'}, set(args))
            if '--dry-run' not in args:
                uploaded.add(args[-1])

        def checksum(package, version):
            self.assertEqual(version, '0.2.0')
            return manifest['assets'][package+'-0.2.0.crate']['sha256'] if package in uploaded else None

        with patch.object(releases, 'verify', return_value=manifest), \
             patch.object(releases, 'metadata', return_value=self.meta) as metadata, \
             patch.object(releases, 'registry_checksum', side_effect=checksum), \
             patch.object(releases, 'run', return_value=json.dumps({'target_directory': str(target)})), \
             patch.object(releases.subprocess, 'run', side_effect=command):
            releases.publish_crates(self.root, source)
        metadata.assert_called_once_with(source)
        self.assertEqual(uploaded, set(releases.PACKAGES))

    def test_mismatched_staged_candidate_is_never_uploaded(self):
        source, target, manifest = self.publish_fixture()
        (target/'package'/'tmp-crate'/'oracle-ir-0.2.0.crate').write_bytes(b'wrong candidate')
        with patch.object(releases, 'verify', return_value=manifest), \
             patch.object(releases, 'metadata', return_value=self.meta), \
             patch.object(releases, 'registry_checksum', return_value=None), \
             patch.object(releases, 'run', return_value=json.dumps({'target_directory': str(target)})), \
             patch.object(releases.subprocess, 'run') as command:
            with self.assertRaisesRegex(ValueError, 'dry-run package differs'):
                releases.publish_crates(self.root, source)
        self.assertEqual(len(command.call_args_list), 1)
        self.assertIn('--dry-run', command.call_args.args[0])


if __name__ == '__main__':
    unittest.main()
