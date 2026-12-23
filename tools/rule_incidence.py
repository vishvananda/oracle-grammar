#!/usr/bin/env python3
"""Invert native-export rule-usage evidence into a phrase rule to face map."""
import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import re

import mined


def locations(root):
    found = {}
    comments_or_strings = re.compile(r'"(?:[^"\\]|\\.)*"|/\*.*?\*/', re.S)
    declaration = re.compile(r'^\s*([A-Za-z_]\w*)\s*::=')
    for path in mined.grammar_files(root):
        for index, line in enumerate(path.read_text().splitlines(), 1):
            if match := mined.ALSO.search(line):
                found[match[1]] = f'{path.relative_to(root)}:{index}'
        code = comments_or_strings.sub(
            lambda match: re.sub(r'[^\n]', ' ', match[0]) if match[0].startswith('/*') else match[0],
            path.read_text(),
        )
        for index, line in enumerate(code.splitlines(), 1):
            if match := declaration.match(line):
                found[match[1]] = f'{path.relative_to(root)}:{index}'
    return found


def invert(outcomes, sidecar):
    digest = hashlib.sha256()
    with outcomes.open('rb') as native, sidecar.open() as trace:
        header = json.loads(next(trace))
        if header['format_version'] != 1:
            raise ValueError('unsupported rule-usage format')
        observed = {name: [] for name in header['rules']}
        required = {name: [] for name in header['rules']}
        faces, incomplete = [], []
        statuses = Counter()
        for index, (raw, record) in enumerate(zip(native, map(json.loads, trace), strict=True)):
            digest.update(raw)
            outcome = json.loads(raw)
            if (outcome['identity'], outcome['name']) != (record['identity'], record['name']):
                raise ValueError(f'sidecar identity mismatch at row {index}')
            status = record['status']
            statuses[status] += 1
            faces.append((record['name'], record['identity']))
            if status != 'mapped':
                incomplete.append({'face': index, 'status': status, 'detail': record.get('detail')})
                continue
            if not outcome['readings']:
                raise ValueError(f'trace without native readings at row {index}')
            used = record['usage']['observed']
            needed = record['usage']['required']
            used_set, needed_set = set(used), set(needed)
            if not needed_set <= used_set or len(used_set) != len(used) or len(needed_set) != len(needed):
                raise ValueError(f'invalid rule sets at row {index}')
            for rule in used:
                observed[rule].append(index)
            for rule in needed:
                required[rule].append(index)
    return header, digest.hexdigest(), faces, statuses, observed, required, incomplete


def write_map(out, source, faces, observed, required):
    with (out/'faces.jsonl').open('x') as stream:
        for index, (name, identity) in enumerate(faces):
            print(json.dumps({'face': index, 'name': name, 'identity': identity}, ensure_ascii=False), file=stream)
    with (out/'rule-to-faces.jsonl').open('x') as mapping, \
         (out/'singletons.tsv').open('x', newline='') as singletons, \
         (out/'unobserved.tsv').open('x', newline='') as unobserved:
        single = csv.writer(singletons, delimiter='\t')
        zero = csv.writer(unobserved, delimiter='\t')
        single.writerow(['rule', 'source', 'face', 'name', 'provider_id', 'face_index', 'observed_faces'])
        zero.writerow(['rule', 'source'])
        for rule, used in observed.items():
            needed = required[rule]
            location = source.get(rule, '')
            print(json.dumps({'rule': rule, 'source': location, 'observed': used, 'required': needed}), file=mapping)
            if not used:
                zero.writerow([rule, location])
            if len(needed) == 1:
                face = needed[0]
                name, identity = faces[face]
                single.writerow([rule, location, face, name, identity['provider_id'], identity['face_index'], len(used)])


def one_card(occurrences, faces):
    return bool(occurrences) and len({faces[i][1]['provider_id'] for i in occurrences}) == 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('outcomes', type=Path)
    parser.add_argument('rule_usage', type=Path)
    parser.add_argument('output_dir', type=Path)
    args = parser.parse_args()
    header, digest, faces, statuses, observed, required, gaps = invert(args.outcomes, args.rule_usage)
    args.output_dir.mkdir()
    write_map(args.output_dir, locations(mined.ROOT), faces, observed, required)
    summary = {
        'grammar_fingerprint': header['grammar_fingerprint'], 'outcomes_sha256': digest,
        'face_status': dict(statuses), 'phrase_rules': len(observed),
        'observed_on_zero_faces': sum(not used for used in observed.values()),
        'observed_on_one_face': sum(len(used) == 1 for used in observed.values()),
        'observed_on_one_card': sum(one_card(used, faces) for used in observed.values()),
        'required_on_zero_faces': sum(not needed for needed in required.values()),
        'required_on_one_face': sum(len(needed) == 1 for needed in required.values()),
        'required_on_one_card': sum(one_card(needed, faces) for needed in required.values()),
        'required_on_multiple_faces': sum(len(needed) > 1 for needed in required.values()),
        'distinct_faces_needing_singletons': len({needed[0] for needed in required.values() if len(needed) == 1}),
        'unmapped_faces': gaps,
    }
    result = json.dumps(summary, ensure_ascii=False, indent=2) + '\n'
    (args.output_dir/'summary.json').write_text(result)
    print(result, end='')


if __name__ == '__main__':
    main()
