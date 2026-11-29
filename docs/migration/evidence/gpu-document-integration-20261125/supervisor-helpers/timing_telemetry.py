"""Best-effort timing output; native cleanup must never depend on its delivery."""
from datetime import datetime, timezone
import json
from pathlib import Path
import queue
import threading
import time


class TimingTelemetry:
    def __init__(self, path=None, *, writer=None, capacity=256):
        self.path = None if path is None else Path(path)
        self.queue = queue.Queue(maxsize=capacity)
        self.dropped = 0
        self.errors = 0
        self.delivered = 0
        self.closed = threading.Event()
        self.writer = writer or self._write
        self.thread = threading.Thread(target=self._run, name='timing-writer', daemon=True)
        self.thread.start()

    def _write(self, record):
        # Runs only in the daemon writer, never in the deadline/cleanup thread.
        with self.path.open('a', encoding='utf-8') as stream:
            stream.write(json.dumps(record) + '\n')
            stream.flush()

    def _run(self):
        while not self.closed.is_set() or not self.queue.empty():
            try:
                record = self.queue.get(timeout=.05)
            except queue.Empty:
                continue
            try:
                self.writer(record)
                self.delivered += 1
            except BaseException:
                self.errors += 1
            finally:
                self.queue.task_done()

    def emit(self, record):
        try:
            if self.closed.is_set():
                self.dropped += 1
            else:
                self.queue.put_nowait(record)
        except queue.Full:
            self.dropped += 1
        except BaseException:
            self.errors += 1

    def snapshot(self):
        # Counter reads require no disk operation or wait for the writer.
        return {'dropped': self.dropped, 'errors': self.errors,
                'delivered': self.delivered, 'pending': self.queue.qsize(),
                'writer_alive': self.thread.is_alive()}

    def finish_after_cleanup(self, timeout=.2):
        # Called only after native cleanup. A stuck writer cannot hold shutdown.
        self.closed.set()
        self.thread.join(timeout=max(0, min(timeout, .2)))
        return self.snapshot()


def safe_event(telemetry, kind, started=None, **details):
    now = time.monotonic()
    record = {'event': kind, 'monotonic_seconds': now,
              'utc': datetime.now(timezone.utc).isoformat(),
              'elapsed_seconds': None if started is None else now - started,
              **details}
    try:
        if telemetry is not None:
            telemetry.emit(record)
    except BaseException:
        # Injected/malfunctioning logger must not interrupt the native operation.
        record['telemetry_emit_failed'] = True
    return record


def safe_capture(telemetry, kind, started, **details):
    try:
        return safe_event(telemetry, kind, started, **details)
    except BaseException:
        return {'event': kind, 'telemetry_capture_failed': True}


def terminate_owned_job(job, code, terminate, telemetry=None, started=None):
    before = safe_capture(telemetry, 'before_TerminateJobObject', started, code=code)
    try:
        result = terminate(job, code)
    except BaseException:
        safe_capture(telemetry, 'TerminateJobObject_raised', started)
        raise
    after = safe_capture(telemetry, 'after_TerminateJobObject', started, result=bool(result))
    return result, before, after


def close_owned_job(job, close, telemetry=None, started=None):
    safe_capture(telemetry, 'before_job_handle_close', started)
    try:
        return close(job)
    finally:
        safe_capture(telemetry, 'after_job_handle_close', started)
