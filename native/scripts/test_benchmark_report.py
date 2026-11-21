import copy
import unittest

from benchmark_report import performance_report, retrieval_report


def performance():
    context = {k: 'a' * 64 for k in ['model_sha256', 'executable_sha256', 'ui_sha256', 'corpus_sha256']}
    context.update(engine='llama.cpp', backend='synthetic', source_revision='b' * 40,
                   index_fingerprint='c' * 64, operation='generate', data_kind='synthetic')
    row = dict(sample_id='one', case_id='case-1', phase='warm', status='ok', elapsed_ms=100,
               first_response_ms=20, decode_ms=80, decode_tokens=8,
               process_tree_peak_bytes=2000, device_vram_peak_bytes=None)
    return {'version': 1, 'runs': [{'identity': context, 'installed_bytes': 5000, 'samples': [row]}]}


def ref(chunk='1', document='1', page=1):
    return dict(chunk_id=chunk, document_id=document, page_from=page, page_to=page)


def retrieval():
    return {'version': 1, 'identity': dict(corpus_sha256='a' * 64, index_fingerprint='b' * 64,
            source_revision='c' * 40, method='lexical', data_kind='synthetic'), 'k': 2,
            'cases': [dict(case_id='positive', status='ok', scope=['1'], expected=[ref()], hits=[ref()])]}


class ReportTests(unittest.TestCase):
    def test_errors_and_missing_measurements_are_not_fast_successes_or_zero_memory(self):
        data = performance()
        failed = dict(data['runs'][0]['samples'][0], sample_id='two', status='timeout',
                      elapsed_ms=1000, first_response_ms=None, decode_ms=None,
                      decode_tokens=None, process_tree_peak_bytes=None)
        data['runs'][0]['samples'].append(failed)
        group = performance_report(data)['groups'][0]
        self.assertEqual(group['outcomes'], {'ok': 1, 'timeout': 1})
        self.assertEqual(group['elapsed_all_ms'], {'n': 2, 'p50': 100, 'p95': 1000, 'max': 1000})
        self.assertEqual(group['elapsed_success_ms']['n'], 1)
        self.assertEqual(group['process_tree_peak_bytes']['n'], 1)
        self.assertEqual(group['device_vram_peak_bytes']['p50'], None)
        self.assertEqual(group['decode_tokens_per_second'], 100)

    def test_cold_warm_and_changed_model_ui_source_never_merge(self):
        data = performance()
        base = data['runs'][0]
        for i, field in enumerate(['model_sha256', 'ui_sha256', 'source_revision']):
            other = copy.deepcopy(base)
            other['identity'][field] = 'd' * (40 if field == 'source_revision' else 64)
            other['samples'][0]['sample_id'] = f'other-{i}'
            data['runs'].append(other)
        base['samples'].append(dict(base['samples'][0], sample_id='cold', phase='cold'))
        self.assertEqual(len(performance_report(data)['groups']), 5)

    def test_invalid_and_duplicate_measurements_reject(self):
        for field, value in [('elapsed_ms', float('nan')), ('decode_ms', -1), ('decode_tokens', True),
                             ('first_response_ms', 101), ('decode_ms', None), ('phase', 'mixed')]:
            data = performance()
            data['runs'][0]['samples'][0][field] = value
            with self.assertRaises(ValueError, msg=field):
                performance_report(data)
        data = performance()
        data['runs'][0]['samples'] *= 2
        with self.assertRaises(ValueError):
            performance_report(data)
        data = performance()
        other = copy.deepcopy(data['runs'][0])
        other['installed_bytes'] += 1
        data['runs'].append(other)
        with self.assertRaises(ValueError):
            performance_report(data)

    def test_failure_and_unsupported_cases_stay_in_recall_denominator(self):
        data = retrieval()
        for status in ['error', 'unsupported']:
            data['cases'].append(dict(data['cases'][0], case_id=status, status=status))
        result = retrieval_report(data)
        self.assertEqual(result['positive_cases'], 3)
        self.assertAlmostEqual(result['mean_passage_recall_at_k'], 1 / 3)
        self.assertAlmostEqual(result['mean_document_recall_at_k'], 1 / 3)
        self.assertAlmostEqual(result['mean_reciprocal_rank_at_k'], 1 / 3)

    def test_duplicate_hits_consume_ranks_and_bad_pages_are_separate(self):
        data = retrieval()
        data['cases'][0].update(expected=[ref(), ref('2')], hits=[ref(page=2), ref(page=2), ref('2')])
        result = retrieval_report(data)
        self.assertEqual(result['mean_passage_recall_at_k'], .5)
        self.assertEqual(result['source_page_accuracy'], 0)
        self.assertEqual(result['duplicate_hits'], 1)

    def test_scope_leak_including_beyond_k_and_no_hit_results(self):
        data = retrieval()
        data['cases'][0]['hits'] += [ref('2'), ref('3', 'foreign')]
        data['cases'] += [dict(case_id='empty', status='ok', scope=['missing'], expected=[], hits=[]),
                          dict(case_id='bad-empty', status='error', scope=[], expected=[], hits=[])]
        result = retrieval_report(data)
        self.assertEqual(result['scope_violations'], 1)
        self.assertEqual(result['no_hit_accuracy'], .5)

    def test_metadata_admission_and_input_not_modified(self):
        data = retrieval()
        before = copy.deepcopy(data)
        self.assertEqual(retrieval_report(data)['mean_passage_recall_at_k'], 1)
        self.assertEqual(data, before)
        for mutate in [lambda d: d['cases'][0]['expected'].append(ref()),
                       lambda d: d['cases'][0]['expected'][0].update(document_id='outside'),
                       lambda d: d['cases'][0]['hits'][0].update(page_from=0),
                       lambda d: d.update(k=True), lambda d: d['cases'].append(d['cases'][0])]:
            data = retrieval()
            mutate(data)
            with self.assertRaises(ValueError):
                retrieval_report(data)

    def test_unknown_pages_do_not_become_perfect_page_accuracy(self):
        data = retrieval()
        for row in data['cases'][0]['expected'] + data['cases'][0]['hits']:
            row.update(page_from=None, page_to=None)
        result = retrieval_report(data)
        self.assertEqual(result['mean_passage_recall_at_k'], 1)
        self.assertIsNone(result['source_page_accuracy'])
        self.assertEqual(result['cases'][0]['source_page_checked'], 0)


if __name__ == '__main__':
    unittest.main()
