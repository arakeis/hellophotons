"""Contrôles du schéma v1 et, sur demande, des preuves de la séance Jupiter."""
import argparse
import copy
import csv
import hashlib
import json
from pathlib import Path
import struct

from jsonschema import Draft202012Validator

DOCS = Path(__file__).resolve().parents[2] / 'docs' / 'planetary-p0'


def check_schema(session):
    schema = json.loads((DOCS / 'session.schema.json').read_text())
    Draft202012Validator.check_schema(schema)
    validator = Draft202012Validator(schema)
    validator.validate(session)
    validator.validate(dict(session, result=None, steps=[]))
    for section, key, value in [
        ('source', 'sha256', 'short'),
        ('source', 'name', '../file'),
        ('source', 'name', '..\\file'),
        ('result', 'used', -1),
        ('source', 'headerUtcTicks', 638713702242747106),
        ('result', 'planes', 'rgba'),
        ('result', 'xywh', [0, 0, 20, 0]),
        ('decode', 'format', 'ser.mono16'),
        ('decode', 'format', 'unknown'),
    ]:
        invalid = copy.deepcopy(session)
        invalid[section][key] = value
        assert not validator.is_valid(invalid), (section, key, value)
    assert not validator.is_valid(dict(session, schemaVersion=2))
    seen = {session['source']['id']}
    for step in session['steps']:
        assert set(step['inputs']) <= seen and step['id'] not in seen
        seen.add(step['id'])
    assert session['result']['step'] == session['steps'][-1]['id']
    print('Schéma, deux exemples valides, dix cas invalides et dépendances vérifiés.')


def check_files(session, root):
    source, result = session['source'], session['result']
    reference = root / 'corpus' / 'JUP-01-reference'
    bench = root / 'bench' / 'JUP'
    evidence = [s['evidence'] for s in session['steps'] if 'evidence' in s]
    for item in [source, result['raw'], *evidence]:
        path, = [d / item['name'] for d in (root, bench, reference) if (d / item['name']).is_file()]
        with path.open('rb') as f:
            assert hashlib.file_digest(f, 'sha256').hexdigest() == item['sha256']
    count = source['readable']
    assert count == source['declared'] == result['used']
    with (root / source['name']).open('rb') as f:
        assert f.seek(0, 2) == int(source['bytes'])
        for pos, stamp in [(170, source['headerUtcTicks']), (-8*count, result['firstUtcTicks']),
                           (-8, result['lastUtcTicks'])]:
            f.seek(pos, 2 if pos < 0 else 0)
            assert str(struct.unpack('<Q', f.read(8))[0]) == stamp
    for path in [bench / 'rank.csv', reference / 'offsets.csv']:
        with path.open() as f:
            assert sorted(int(row['index_zero_based']) for row in csv.DictReader(f)) == list(range(count))
    assert json.loads((reference / 'report.json').read_text())['common_xywh'] == result['xywh']
    print('Quatre empreintes, trois temps UTC, deux séries d’indices et champ commun vérifiés.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--corpus-root', type=Path)
    args = parser.parse_args()
    example = json.loads((DOCS / 'jupiter.session.json').read_text())
    check_schema(example)
    if args.corpus_root:
        check_files(example, args.corpus_root)
