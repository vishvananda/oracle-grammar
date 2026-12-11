"""Optional native print-quality sidecar and same-source release comparison."""
from collections import Counter
import gzip
import hashlib
import json
from pathlib import Path
import re
import subprocess

PROFILE = 'default-card-keyed-v1'
STATUSES = {'exact', 'different', 'no_verified_spelling', 'error'}


def measure(binary, outcomes, output, *, cwd, env, prior_dir=None, grammar=None, rows=None):
    def run(source):
        subprocess.run([str(binary), 'print-quality', str(source), str(output)],
                       cwd=cwd, env=env, check=True)
        with output.open() as stream:
            return [json.loads(line) for line in stream]

    reuse = reusable(prior_dir, grammar) if prior_dir else {}
    if not reuse:
        return run(outcomes)
    import releases

    assembled = []
    pending = []
    for row in rows:
        old = reuse.get(stable_key(row))
        if old and old[0] == measurement_input(row):
            assembled.append({**old[1], 'identity': row['identity'], 'name': row['name']})
        else:
            pending.append(row)
            assembled.append(None)
    if pending:
        subset = cwd/'print-pending.jsonl'
        with subset.open('xb') as stream:
            for row in pending:
                stream.write(releases.json_bytes(row))
        measured = iter(run(subset))
        assembled = [next(measured) if row is None else row for row in assembled]
        if next(measured, None) is not None:
            raise ValueError('print quality returned excess outcomes')
    return assembled


def stable_key(row):
    identity = row['identity']
    return identity['provider_id'], identity['face_index']


def measurement_input(row):
    import releases

    # Layout name, context (including other faces), exact original bytes,
    # status, and the complete typed readings and notes all affect printing.
    inputs = {key: row.get(key) for key in
              ('name', 'context', 'record_kind', 'schema_version', 'status', 'readings')}
    inputs['oracle_text'] = row['source'].get('oracle_text', '')
    return hashlib.sha256(releases.json_bytes(inputs)).digest()


def reusable(prior_dir, grammar):
    """Reuse evidence only for the very same print producer and inputs."""
    import releases

    directory = Path(prior_dir)
    manifest = releases.verify(directory)
    if manifest['grammar'] != grammar or 'print-quality.jsonl.gz' not in manifest['assets']:
        return {}
    entries = {}
    with (gzip.open(directory/'outcomes.jsonl.gz', 'rt', encoding='utf-8') as outcomes,
          gzip.open(directory/'print-quality.jsonl.gz', 'rt', encoding='utf-8') as quality):
        for original, measurement in zip(outcomes, quality, strict=True):
            row, evidence = json.loads(original), json.loads(measurement)
            validate([evidence], [row])
            key = stable_key(row)
            if key in entries:
                raise ValueError('duplicate print quality face identity')
            entries[key] = measurement_input(row), evidence
    return entries


def validate(rows, outcomes, *, record_reading_ids=False):
    if len(rows) != len(outcomes):
        raise ValueError('print quality must cover every source occurrence')
    counts = Counter()
    for row, outcome in zip(rows, outcomes):
        if (row.get('format_version') != 1 or row.get('profile') != PROFILE
                or row['identity'] != outcome['identity']
                or row['semantic_readings'] != outcome.get('semantic_readings')):
            raise ValueError('print quality face/profile mismatch')
        source = outcome['source'].get('oracle_text', '')
        if row['oracle_sha256'] != hashlib.sha256(source.encode('utf-8')).hexdigest():
            raise ValueError('print quality Oracle bytes mismatch')
        readings = row['print_readings']
        measured = row['print_status'] == 'measured'
        if measured != bool(readings) or row['print_status'] not in ('measured', 'not_run'):
            raise ValueError('invalid print quality status')
        if measured and [r['reading'] for r in readings] != list(range(len(outcome['readings']))):
            raise ValueError('print quality does not cover each reading')
        for reading in readings:
            status = reading['status']
            digest = reading['printed_sha256']
            if (status not in STATUSES or bool(digest) != (status in ('exact', 'different'))
                    or digest is not None and not re.fullmatch('[a-f0-9]{64}', digest)
                    or (status == 'exact') != (digest == row['oracle_sha256'])):
                raise ValueError('print quality status disagrees with the text comparison')
            if record_reading_ids or 'reading_sha256' in reading:
                import releases

                selected = outcome['readings'][reading['reading']]
                identity = hashlib.sha256(releases.json_bytes(selected)).hexdigest()
                if reading.get('reading_sha256', identity) != identity:
                    raise ValueError('print measurement refers to a different reading')
                if record_reading_ids:
                    reading['reading_sha256'] = identity
            counts[status] += 1
        counts['measured_faces' if measured else 'not_run_faces'] += 1
    return dict(counts)


def compare(current, prior):
    """Compare only the same exact Oracle input under the same print profile."""
    def indexed(rows):
        result = {}
        for row in rows:
            key = stable_key(row)
            if row['profile'] != PROFILE or key in result:
                raise ValueError('print quality comparison requires unique faces and one profile')
            result[key] = row
        return result

    before, after = indexed(prior), indexed(current)
    changes = []
    availability_changes = []
    newly_verified = 0
    no_longer_verified = 0
    comparable = 0
    unavailable = 0
    for key in sorted(before.keys() & after.keys()):
        left, right = before[key], after[key]
        if left['oracle_sha256'] != right['oracle_sha256']:
            continue
        old = {r['printed_sha256'] for r in left['print_readings'] if r['printed_sha256']}
        new = {r['printed_sha256'] for r in right['print_readings'] if r['printed_sha256']}
        if not old or not new:
            unavailable += 1
            if bool(old) != bool(new):
                newly_verified += bool(new)
                no_longer_verified += bool(old)
                availability_changes.append({'identity': right['identity'], 'name': right['name'],
                                             'prior_verified': bool(old), 'current_verified': bool(new)})
            continue
        comparable += 1
        old_by_reading, new_by_reading = verified_readings(left), verified_readings(right)
        changed_readings = sorted(key for key in old_by_reading.keys() & new_by_reading.keys()
                                  if old_by_reading[key] != new_by_reading[key])
        if old != new or changed_readings:
            changes.append({'identity': right['identity'], 'name': right['name'],
                            'prior': sorted(old), 'current': sorted(new),
                            'changed_readings': changed_readings})
    return {'profile': PROFILE, 'comparable_faces': comparable,
            'unavailable_faces': unavailable, 'changed_faces': len(changes),
            'newly_verified_faces': newly_verified, 'no_longer_verified_faces': no_longer_verified,
            'changes': changes, 'availability_changes': availability_changes}


def verified_readings(row):
    return {r['reading_sha256']: r['printed_sha256'] for r in row['print_readings']
            if r.get('reading_sha256') and r['printed_sha256']}


def bundle_comparison(prior_dir, current):
    import releases

    prior_dir = Path(prior_dir)
    manifest = releases.verify(prior_dir)
    if 'print-quality.jsonl.gz' not in manifest['assets']:
        raise ValueError('prior release has no verified print-quality sidecar')
    with gzip.open(prior_dir/'print-quality.jsonl.gz', 'rt', encoding='utf-8') as stream:
        report = compare(current, (json.loads(line) for line in stream))
    report['prior_tag'] = manifest['tag']
    return report
