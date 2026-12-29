"""Pure protocol checks; no Docker, HTTP, subprocess, sleep or fixture allocation."""
import unittest
from unittest.mock import patch
from urllib.parse import urlencode

import test_note_owner_actual as runner


class IsolatedProtocolTest(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.object(runner.subprocess, 'Popen', side_effect=AssertionError('no subprocess allowed')))
        self.enterContext(patch.object(runner.tempfile, 'mkdtemp', side_effect=AssertionError('no fixture allocation allowed')))
        self.enterContext(patch.object(runner.OwnerFixture, 'docker', side_effect=AssertionError('no Docker allowed')))


class OpeningLocationTests(IsolatedProtocolTest):
    @staticmethod
    def hit(path='Ordinary new note.md', headings=None, location=None):
        headings = [] if headings is None else headings
        expected = path + '#' + headings[-1] if headings else path
        return {'path': path, 'heading_path': headings,
                'open_uri': 'obsidian://open?' + urlencode({'file': expected if location is None else location})}

    def test_exact_original_unicode_path_and_last_heading(self):
        row = self.hit('Wissen/Grüße & Frage?.md', ['Parent', 'Überblick # final'])
        self.assertTrue(runner.exact_open_uri(row))
        self.assertTrue(runner.exact_open_uri(self.hit()))

    def test_empty_final_heading_is_present_and_appends_hash(self):
        row = self.hit(headings=['Parent', ''])
        self.assertTrue(runner.exact_open_uri(row))
        row['open_uri'] = self.hit()['open_uri']
        self.assertFalse(runner.exact_open_uri(row))

    def test_wrong_path_or_nonfinal_heading_refused(self):
        for location in ('Other.md#Last', 'Ordinary new note.md#Parent', 'Ordinary new note.md'):
            with self.subTest(location=location):
                self.assertFalse(runner.exact_open_uri(self.hit(headings=['Parent', 'Last'], location=location)))

    def test_duplicates_extra_query_and_real_fragment_refused(self):
        base = self.hit()
        for suffix in ('&file=Other.md', '&file=Ordinary+new+note.md', '&%66ile=Ordinary+new+note.md',
                       '&vault=other', '&ignored=', '#Last', '#', '&'):
            with self.subTest(suffix=suffix):
                self.assertFalse(runner.exact_open_uri({**base, 'open_uri': base['open_uri'] + suffix}))

    def test_scheme_authority_path_encoding_and_missing_field_refused(self):
        base = self.hit()
        for uri in ('https://open?file=Ordinary+new+note.md',
                    'obsidian://open/?file=Ordinary+new+note.md',
                    'obsidian://user@open?file=Ordinary+new+note.md',
                    'obsidian://open:80?file=Ordinary+new+note.md',
                    'obsidian://other?file=Ordinary+new+note.md',
                    ' obsidian://open?file=Ordinary+new+note.md',
                    'obsidian://open?file=Ordinary%ZZnew%20note.md',
                    'obsidian://open?file=%FF', 'obsidian://open?file=', 'obsidian://open?other=x'):
            with self.subTest(uri=uri):
                self.assertFalse(runner.exact_open_uri({**base, 'open_uri': uri}))

    def test_malformed_hit_metadata_is_not_a_valid_opening(self):
        for headings in (None, 'Last', [None], [1]):
            with self.subTest(headings=headings):
                self.assertFalse(runner.exact_open_uri({**self.hit(), 'heading_path': headings}))


class FakeClock:
    def __init__(self):
        self.now = 100.0
        self.sleeps = []

    def monotonic(self):
        return self.now

    def sleep(self, seconds):
        self.sleeps.append(seconds)
        self.now += seconds


class SearchAdmissionTests(IsolatedProtocolTest):
    def fixture(self, outcomes, clock=None):
        fixture = runner.OwnerFixture.__new__(runner.OwnerFixture)
        fixture.remaining = lambda seconds: seconds
        calls = []
        outcomes = iter(outcomes)

        def api(path, payload, method, *, timeout):
            calls.append((path, payload.copy(), method, timeout))
            outcome = next(outcomes)
            if isinstance(outcome, BaseException):
                raise outcome
            return outcome

        fixture.api = api
        clock = clock or FakeClock()
        self.enterContext(patch.object(runner.time, 'monotonic', clock.monotonic))
        self.enterContext(patch.object(runner.time, 'sleep', clock.sleep))
        return fixture, calls, clock

    def test_429_then_success_reuses_exact_read_only_request(self):
        value = {'hits': [{'source_id': 'synthetic'}]}
        fixture, calls, clock = self.fixture([(429, None), (429, None), (200, value)])
        payload = {'query': 'Ordinary', 'source_ids': ['synthetic']}
        self.assertIs(fixture.read_only_search(payload), value)
        self.assertEqual(calls, [('/v1/search', payload, 'POST', 5)] * 3)
        self.assertEqual(clock.sleeps, [.25, .25])

    def test_successful_empty_result_is_returned_without_retry(self):
        value = {'hits': []}
        fixture, calls, clock = self.fixture([(200, value)])
        self.assertIs(fixture.read_only_search({'query': 'deleted', 'source_ids': ['gone']}), value)
        self.assertEqual(len(calls), 1)
        self.assertEqual(clock.sleeps, [])

    def test_non429_status_fails_without_replay(self):
        for code in (400, 401, 403, 409, 423, 500, 503, 504):
            with self.subTest(code=code):
                fixture, calls, clock = self.fixture([(code, None), (200, {'hits': []})])
                with self.assertRaisesRegex(runner.FixtureFailure, 'read_only_search_http_' + str(code)):
                    fixture.read_only_search({'query': 'x', 'source_ids': []})
                self.assertEqual(len(calls), 1)
                self.assertEqual(clock.sleeps, [])

    def test_transport_error_is_not_retried_even_after_gate_rejection(self):
        error = TimeoutError('synthetic timeout')
        fixture, calls, clock = self.fixture([(429, None), error, (200, {'hits': []})])
        with self.assertRaises(TimeoutError) as observed:
            fixture.read_only_search({'query': 'x', 'source_ids': []})
        self.assertIs(observed.exception, error)
        self.assertEqual(len(calls), 2)
        self.assertEqual(clock.sleeps, [.25])

    def test_gate_retry_has_time_and_attempt_bounds(self):
        fixture, calls, clock = self.fixture([(429, None)] * 81)
        with self.assertRaisesRegex(runner.FixtureFailure, 'read_only_search_gate_busy'):
            fixture.read_only_search({'query': 'x', 'source_ids': []})
        self.assertEqual(len(calls), 80)
        self.assertEqual(clock.now, 120.0)
        self.assertTrue(all(0 < call[3] <= 5 for call in calls))

    def test_attempt_bound_also_works_with_stalled_clock(self):
        clock = FakeClock()
        clock.sleep = lambda seconds: None
        fixture, calls, _ = self.fixture([(429, None)] * 81, clock)
        with self.assertRaisesRegex(runner.FixtureFailure, 'read_only_search_gate_busy'):
            fixture.read_only_search({'query': 'x', 'source_ids': []})
        self.assertEqual(len(calls), 80)

    def test_remaining_fixture_budget_limits_retry_window(self):
        fixture, calls, clock = self.fixture([(429, None)] * 10)
        fixture.remaining = lambda seconds: .5
        with self.assertRaisesRegex(runner.FixtureFailure, 'read_only_search_gate_busy'):
            fixture.read_only_search({'query': 'x', 'source_ids': []})
        self.assertEqual(len(calls), 2)
        self.assertEqual([call[3] for call in calls], [.5, .25])
        self.assertEqual(clock.now, 100.5)

    def test_search_integration_rejects_wrong_opening_despite_matching_source(self):
        fixture = runner.OwnerFixture.__new__(runner.OwnerFixture)
        fixture.report = {'checks': []}
        content = b'synthetic content'
        fixture.read_only_search = lambda payload: {'hits': [{
            'source_id': 'generated', 'path': 'Actual.md', 'source_hash': runner.digest(content),
            'heading_path': ['Final'], 'open_uri': 'obsidian://open?file=Other.md%23Final'}]}
        with self.assertRaisesRegex(runner.FixtureFailure, 'exact_source_opening_'):
            fixture.search('synthetic', 'generated', 'Actual.md', content)

    def test_search_integration_accepts_exact_last_heading_opening(self):
        fixture = runner.OwnerFixture.__new__(runner.OwnerFixture)
        fixture.report = {'checks': []}
        content = b'synthetic content'
        fixture.read_only_search = lambda payload: {'hits': [{
            'source_id': 'generated', 'path': 'Actual.md', 'source_hash': runner.digest(content),
            'heading_path': ['Parent', 'Final'], 'open_uri': 'obsidian://open?file=Actual.md%23Final'}]}
        fixture.search('synthetic', 'generated', 'Actual.md', content)
        self.assertIn('exact_source_opening_synthetic', fixture.report['checks'])


if __name__ == '__main__':
    unittest.main()
