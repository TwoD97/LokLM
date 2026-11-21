"""Offline, identity-bound performance and retrieval reports; never runs models.

Input files contain synthetic case IDs and measurements, not prompts/documents.
Unknown measurements stay null. This reporter does not certify their collection.
"""
import argparse
from collections import Counter
import hashlib
import json
import math
from pathlib import Path
import re


VERSION = 1
MAX_ROWS = 10000


def exact(value, keys):
    if not isinstance(value, dict) or set(value) != set(keys.split()):
        raise ValueError('Unexpected or missing report fields')


def label(value):
    if not isinstance(value, str) or not re.fullmatch(r'[A-Za-z0-9_.:/-]{1,128}', value):
        raise ValueError('Expected bounded identifier, not free text')
    return value


def number(value, *, optional=False, integer=False):
    if optional and value is None:
        return None
    if type(value) not in ((int,) if integer else (int, float)) or not math.isfinite(value) or value < 0:
        raise ValueError('Expected finite nonnegative measurement')
    return value


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(',', ':'),
                                     allow_nan=False).encode()).hexdigest()


def bounded_rows(value, *, empty=False):
    if not isinstance(value, list) or not (0 if empty else 1) <= len(value) <= MAX_ROWS:
        raise ValueError('Invalid bounded row count')
    return value


def identity(value, fields):
    exact(value, fields)
    for key, item in value.items():
        label(item)
        if key.endswith('_sha256') and not re.fullmatch('[a-f0-9]{64}', item):
            raise ValueError('Expected lowercase SHA256 identity')
        if key == 'source_revision' and not re.fullmatch('[a-f0-9]{40}|[a-f0-9]{64}', item):
            raise ValueError('Expected immutable source revision')
    if value['data_kind'] not in ('synthetic', 'measured'):
        raise ValueError('Declare synthetic or measured input')
    return dict(value)


def distribution(values):
    values = sorted(v for v in values if v is not None)
    if not values:
        return {'n': 0, 'p50': None, 'p95': None, 'max': None}
    return {'n': len(values), 'p50': values[math.ceil(len(values) * .50) - 1],
            'p95': values[math.ceil(len(values) * .95) - 1], 'max': values[-1]}


def performance_report(document):
    exact(document, 'version runs')
    if type(document['version']) is not int or document['version'] != VERSION:
        raise ValueError('Unsupported report version')
    groups, identities, ids = {}, {}, set()
    total = 0
    for run in bounded_rows(document['runs']):
        exact(run, 'identity installed_bytes samples')
        context = identity(run['identity'], 'engine backend model_sha256 source_revision executable_sha256 '
                           'ui_sha256 corpus_sha256 index_fingerprint operation data_kind')
        installed = number(run['installed_bytes'], optional=True, integer=True)
        key = digest(context)
        if key in identities and identities[key][1] != installed:
            raise ValueError('Conflicting installed size for the same identity')
        identities[key] = (context, installed)
        for row in bounded_rows(run['samples']):
            total += 1
            if total > MAX_ROWS:
                raise ValueError('Too many total samples')
            exact(row, 'sample_id case_id phase status elapsed_ms first_response_ms decode_ms decode_tokens '
                  'process_tree_peak_bytes device_vram_peak_bytes')
            sample_id, case = label(row['sample_id']), label(row['case_id'])
            if sample_id in ids:
                raise ValueError('Duplicate sample ID')
            ids.add(sample_id)
            if row['phase'] not in ('cold', 'warm') or row['status'] not in ('ok', 'error', 'timeout', 'cancelled'):
                raise ValueError('Invalid phase/status')
            elapsed = number(row['elapsed_ms'])
            first = number(row['first_response_ms'], optional=True)
            decode = number(row['decode_ms'], optional=True)
            tokens = number(row['decode_tokens'], optional=True, integer=True)
            number(row['process_tree_peak_bytes'], optional=True, integer=True)
            number(row['device_vram_peak_bytes'], optional=True, integer=True)
            if first is not None and first > elapsed or decode is not None and decode > elapsed:
                raise ValueError('Stage duration exceeds whole sample')
            if (decode is None) != (tokens is None) or tokens and not decode:
                raise ValueError('Decode timing and tokens must be a valid pair')
            groups.setdefault((key, row['phase']), []).append({**row, 'case_id': case})
    reports = []
    for (key, phase), rows in sorted(groups.items()):
        good = [r for r in rows if r['status'] == 'ok']
        decoding = [r for r in good if r['decode_ms'] is not None and r['decode_ms'] > 0]
        seconds = sum(r['decode_ms'] for r in decoding) / 1000
        reports.append({
            'identity': identities[key][0], 'identity_sha256': key, 'phase': phase,
            'installed_bytes': identities[key][1], 'samples': len(rows),
            'outcomes': dict(sorted(Counter(r['status'] for r in rows).items())),
            'case_counts': dict(sorted(Counter(r['case_id'] for r in rows).items())),
            'elapsed_all_ms': distribution(r['elapsed_ms'] for r in rows),
            'elapsed_success_ms': distribution(r['elapsed_ms'] for r in good),
            'first_response_success_ms': distribution(r['first_response_ms'] for r in good),
            'process_tree_peak_bytes': distribution(r['process_tree_peak_bytes'] for r in rows),
            'device_vram_peak_bytes': distribution(r['device_vram_peak_bytes'] for r in rows),
            'decode_samples': len(decoding),
            'decode_tokens_per_second': sum(r['decode_tokens'] for r in decoding) / seconds if seconds else None,
        })
    return {'version': VERSION, 'reporter_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
            'input_sha256': digest(document), 'kind': 'performance',
            'percentile_method': 'nearest_rank', 'groups': reports,
            'measurement_scope': 'Supplied whole-process-tree RAM and selected-device VRAM peaks; '
                                 'device VRAM may include other processes. Missing readings are null.',
            'comparison_policy': 'No automatic winner. Match identities, case coverage and collection method; '
                                 'cold/warm and failed samples remain separate.'}


def reference(value):
    exact(value, 'chunk_id document_id page_from page_to')
    label(value['chunk_id'])
    label(value['document_id'])
    number(value['page_from'], integer=True, optional=True)
    number(value['page_to'], integer=True, optional=True)
    if (value['page_from'] is None) != (value['page_to'] is None):
        raise ValueError('Incomplete page range')
    if value['page_from'] is not None and (value['page_from'] < 1 or value['page_to'] < value['page_from']):
        raise ValueError('Invalid page range')
    return value


def retrieval_report(document):
    exact(document, 'version identity k cases')
    if type(document['version']) is not int or document['version'] != VERSION:
        raise ValueError('Unsupported report version')
    context = identity(document['identity'], 'corpus_sha256 index_fingerprint source_revision method data_kind')
    k = number(document['k'], integer=True)
    if not 1 <= k <= 1000:
        raise ValueError('k must be 1..1000')
    reports, ids = [], set()
    for row in bounded_rows(document['cases']):
        exact(row, 'case_id status scope expected hits')
        case = label(row['case_id'])
        if case in ids:
            raise ValueError('Duplicate case ID')
        ids.add(case)
        if row['status'] not in ('ok', 'error', 'unsupported'):
            raise ValueError('Invalid retrieval status')
        scope = {label(v) for v in bounded_rows(row['scope'], empty=True)}
        truth = [reference(v) for v in bounded_rows(row['expected'], empty=True)]
        hits = [reference(v) for v in bounded_rows(row['hits'], empty=True)]
        expected = {v['chunk_id']: v for v in truth}
        if len(expected) != len(truth):
            raise ValueError('Duplicate expected chunk')
        if scope and any(v['document_id'] not in scope for v in truth):
            raise ValueError('Expected source outside declared scope')
        violations = sum(bool(scope and v['document_id'] not in scope) for v in hits)
        duplicates = len(hits) - len({v['chunk_id'] for v in hits})
        top = hits[:k] if row['status'] == 'ok' else []
        found = {v['chunk_id'] for v in top} & expected.keys()
        source_hits = [v for v in top if v['chunk_id'] in expected
                       and expected[v['chunk_id']]['page_from'] is not None]
        source_matches = sum(expected[v['chunk_id']] == v for v in source_hits)
        source_count = len(source_hits)
        expected_docs = {v['document_id'] for v in truth}
        found_docs = {v['document_id'] for v in top} & expected_docs
        reciprocal = next((1 / (i + 1) for i, v in enumerate(top) if v['chunk_id'] in expected), 0)
        no_hit_correct = row['status'] == 'ok' and not hits if not truth else None
        reports.append({'case_id': case, 'status': row['status'],
                        'passage_recall_at_k': len(found) / len(expected) if expected else None,
                        'document_recall_at_k': len(found_docs) / len(expected_docs) if expected_docs else None,
                        'reciprocal_rank_at_k': reciprocal if truth else None,
                        'source_page_matches': source_matches, 'source_page_checked': source_count,
                        'no_hit_correct': no_hit_correct, 'scope_violations': violations,
                        'duplicate_hits': duplicates})
    positives = [r for r in reports if r['passage_recall_at_k'] is not None]
    empty = [r for r in reports if r['no_hit_correct'] is not None]
    checked = sum(r['source_page_checked'] for r in reports)
    return {'version': VERSION, 'kind': 'retrieval',
            'reporter_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
            'input_sha256': digest(document), 'identity': context,
            'k': k, 'cases': reports, 'outcomes': dict(Counter(r['status'] for r in reports)),
            'positive_cases': len(positives), 'no_hit_cases': len(empty),
            'mean_passage_recall_at_k': sum(r['passage_recall_at_k'] for r in positives) / len(positives) if positives else None,
            'mean_document_recall_at_k': sum(r['document_recall_at_k'] for r in positives) / len(positives) if positives else None,
            'mean_reciprocal_rank_at_k': sum(r['reciprocal_rank_at_k'] for r in positives) / len(positives) if positives else None,
            'source_page_accuracy': sum(r['source_page_matches'] for r in reports) / checked if checked else None,
            'no_hit_accuracy': sum(r['no_hit_correct'] for r in empty) / len(empty) if empty else None,
            'scope_violations': sum(r['scope_violations'] for r in reports),
            'duplicate_hits': sum(r['duplicate_hits'] for r in reports),
            'limitations': 'Scores supplied retrieval results only; no answer, model-quality or latency claim. '
                           'Errors/unsupported positive cases count as zero recall. Duplicate hits consume ranks.'}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('kind', choices=['performance', 'retrieval'])
    parser.add_argument('input', type=Path)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    if args.input.stat().st_size > 8 * 1024 * 1024:
        raise ValueError('Input exceeds 8 MiB')
    if args.input.resolve() == args.output.resolve():
        raise ValueError('Output must not overwrite input')
    document = json.loads(args.input.read_text(encoding='utf-8-sig'))
    report = performance_report(document) if args.kind == 'performance' else retrieval_report(document)
    with args.output.open('x', encoding='utf-8') as output:
        json.dump(report, output, indent=2, allow_nan=False)
        output.write('\n')
    print(json.dumps({'output': str(args.output), 'kind': args.kind, 'input_sha256': report['input_sha256']}))


if __name__ == '__main__':
    main()
