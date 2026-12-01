#!/usr/bin/env python3
"""Append one immutable schema epoch to the model's type history."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import tempfile

HISTORY = Path(__file__).resolve().parents[1] / 'crates/oracle-ir/schema/history'


def changes(previous, current):
    return {'set': {name: value for name, value in sorted(current.items())
                    if name not in previous or previous[name] != value},
            'remove': sorted(previous.keys() - current.keys())}


def replay(history):
    types, signatures = {}, {}
    paths = sorted(history.glob('*.json'), key=lambda path: int(path.stem))
    for path in paths:
        record = json.loads(path.read_bytes())
        for part, table in [('descriptor', types), ('signature', signatures)]:
            if part in record:
                delta = record[part]['changes']
                for name in delta['remove']:
                    del table[name]
                table.update(delta['set'])
    return int(paths[-1].stem), types, signatures


def append(history, descriptor, signature):
    data = json.loads(descriptor)
    epoch = data['schema_version']
    prior, types, signatures = replay(history)
    if type(epoch) is not int or epoch != prior + 1:
        raise ValueError(f'expected schema epoch {prior + 1}')
    current = data['schema']['types']
    canonical = {'schema': {'types': current}, 'schema_version': epoch}
    if descriptor != (json.dumps(canonical, ensure_ascii=False, indent=2, sort_keys=True)+'\n').encode():
        raise ValueError('expected the pretty, sorted frozen descriptor with its final newline')
    heading, *lines = signature.decode().splitlines()
    debug = dict(line.split(': ', 1) for line in lines)
    expected = f'schema_version={epoch}\n' + ''.join(f'{name}: {debug[name]}\n' for name in sorted(debug))
    if heading != f'schema_version={epoch}' or signature != expected.encode() or debug.keys() != current.keys():
        raise ValueError('signature must match the descriptor epoch and type names')
    record = {
        'descriptor': {'newline': True, 'changes': changes(types, current),
                       'sha256': hashlib.sha256(descriptor).hexdigest()},
        'signature': {'changes': changes(signatures, debug),
                      'sha256': hashlib.sha256(signature).hexdigest()},
    }
    path = history / f'{epoch}.json'
    with tempfile.TemporaryDirectory(dir=history) as temporary:
        ready = Path(temporary) / path.name
        ready.write_text(json.dumps(record, ensure_ascii=False, separators=(',', ':'))+'\n', encoding='utf-8')
        os.link(ready, path)
    return path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('descriptor', type=Path)
    parser.add_argument('signature', type=Path)
    args = parser.parse_args()
    print(append(HISTORY, args.descriptor.read_bytes(), args.signature.read_bytes()).name)


if __name__ == '__main__':
    main()
