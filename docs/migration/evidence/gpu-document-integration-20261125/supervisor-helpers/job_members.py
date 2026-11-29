"""Bounded, read-only diagnostics for one owned Windows Job; no process control."""
import time
from pathlib import PureWindowsPath
from job_api import C, W, k

k.OpenProcess.argtypes = [W.DWORD, W.BOOL, W.DWORD]
k.OpenProcess.restype = W.HANDLE
k.IsProcessInJob.argtypes = [W.HANDLE, W.HANDLE, C.POINTER(W.BOOL)]
k.IsProcessInJob.restype = W.BOOL
k.QueryFullProcessImageNameW.argtypes = [W.HANDLE, W.DWORD, W.LPWSTR, C.POINTER(W.DWORD)]
k.QueryFullProcessImageNameW.restype = W.BOOL


class PidList(C.Structure):
    _fields_ = [('assigned', W.DWORD), ('listed', W.DWORD), ('pids', C.c_size_t * 256)]


def snapshot(job):
    """One PID query; at most16 image queries,250ms admission budget between calls.

    The Win32 queries are local metadata calls, not command/environment reads.
    Native call latency cannot be preempted here; caller invokes this once at the
    beginning of the existing five-second quiescence interval, never in cleanup.
    Errors never escape and never change the acceptance or termination policy.
    """
    began = time.monotonic()
    result = {'processes': [], 'identity_scope': 'current_owned_job_only',
              'name_limit': 16, 'budget_seconds': .25, 'query_complete': False}
    try:
        pids = PidList()
        ok = k.QueryInformationJobObject(job, 3, C.byref(pids), C.sizeof(pids), None)
        if not ok:
            result['pid_query_winerror'] = C.get_last_error()
            return result
        result.update(assigned_count=int(pids.assigned), listed_count=int(pids.listed))
        if pids.listed > 256:
            result['invalid_count'] = True
            return result
        result['job_member_pids'] = [int(pid) for pid in pids.pids[:pids.listed]]
        result['name_queries_truncated'] = pids.listed > 16
        for pid in result['job_member_pids'][:16]:
            if time.monotonic() - began >= .25:
                result['budget_exhausted'] = True
                break
            row = {'pid': pid, 'confirmed_job_member': False}
            result['processes'].append(row)
            handle = k.OpenProcess(0x1000, False, pid)  # QUERY_LIMITED_INFORMATION only.
            if not handle:
                row['open_winerror'] = C.get_last_error()
                continue
            try:
                member = W.BOOL()
                if not k.IsProcessInJob(handle, job, C.byref(member)):
                    row['membership_winerror'] = C.get_last_error()
                    continue
                row['confirmed_job_member'] = bool(member.value)
                if not member.value:
                    row['identity_not_read'] = 'process exited/reused or no longer belongs to Job'
                    continue
                buffer = C.create_unicode_buffer(32768)
                length = W.DWORD(len(buffer))
                if k.QueryFullProcessImageNameW(handle, 0, buffer, C.byref(length)):
                    row['executable_name'] = PureWindowsPath(buffer.value).name
                else:
                    row['image_winerror'] = C.get_last_error()
            finally:
                k.CloseHandle(handle)
        result['query_complete'] = not result.get('budget_exhausted') and not result['name_queries_truncated']
    except BaseException as error:
        result['diagnostic_error_type'] = type(error).__name__
    finally:
        result['elapsed_seconds'] = time.monotonic() - began
    return result
