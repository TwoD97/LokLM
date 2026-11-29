"""Exact installed MSVC telemetry-helper cleanup, only after accepted command output."""
import hashlib
from pathlib import Path
import time
from job_api import C, W, k
from job_members import PidList

EXPECTED = Path('C:/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/VC/Tools/MSVC/14.44.35207/bin/Hostx64/x64/vctip.exe')
EXPECTED_SHA = 'dfaee6bdd1d491a73a2fd5a04c2d8b19764967eade20be84fd2f3c882a8cee48'
EXPECTED_BYTES = 335328
ADMITTED = [(EXPECTED, EXPECTED_SHA, EXPECTED_BYTES), (EXPECTED.with_name('mspdbsrv.exe'), '31ce24ef9f75cd30c089e47575791054328c865715c9e74f98a24275d58c8d2a', 186248)]
k.TerminateProcess.argtypes = [W.HANDLE, W.UINT]
k.TerminateProcess.restype = W.BOOL
k.WaitForSingleObject.argtypes = [W.HANDLE, W.DWORD]
k.WaitForSingleObject.restype = W.DWORD
k.GetProcessTimes.argtypes = [W.HANDLE, C.POINTER(W.FILETIME), C.POINTER(W.FILETIME), C.POINTER(W.FILETIME), C.POINTER(W.FILETIME)]
k.GetProcessTimes.restype = W.BOOL


def members(job):
    listing = PidList()
    assert k.QueryInformationJobObject(job, 3, C.byref(listing), C.sizeof(listing), None), 'owned PID query failed'
    assert listing.assigned == listing.listed and 0 <= listing.listed <= 16, 'incomplete or excessive owned PID set'
    ids = [int(pid) for pid in listing.pids[:listing.listed]]
    assert len(ids) == len(set(ids)) and all(pid > 0 for pid in ids), 'invalid owned PID set'
    return sorted(ids)


def verify_installed():
    for path, digest, size in ADMITTED:
        for part in (path, *path.parents):
            assert not (getattr(part.lstat(), 'st_file_attributes', 0) & 1024), 'helper path has reparse component'
        assert path.stat().st_size == size, 'installed helper size changed'
        assert hashlib.sha256(path.read_bytes()).hexdigest() == digest, 'installed helper hash changed'


def member_identity(handle, job, row):
    belongs = W.BOOL()
    assert k.IsProcessInJob(handle, job, C.byref(belongs)) and belongs.value, 'handle no longer belongs to owned Job'
    buffer = C.create_unicode_buffer(32768)
    length = W.DWORD(len(buffer))
    assert k.QueryFullProcessImageNameW(handle, 0, buffer, C.byref(length)), 'cannot query helper executable path'
    image = Path(buffer.value)
    identities = [(digest, size) for path, digest, size in ADMITTED if str(image).casefold() == str(path).casefold()]
    assert len(identities) == 1, 'remaining Job member is not exact admitted helper'
    created, exited, kernel, user = W.FILETIME(), W.FILETIME(), W.FILETIME(), W.FILETIME()
    assert k.GetProcessTimes(handle, C.byref(created), C.byref(exited), C.byref(kernel), C.byref(user)), 'cannot query helper creation identity'
    row.update(executable_path=str(image), executable_sha256=identities[0][0],
               creation_filetime=(created.dwHighDateTime << 32) | created.dwLowDateTime,
               confirmed_job_member=True)


def cleanup(job, *, command_exit, output_accepted, deadline, evidence):
    """Never accepts command failures; handles stay open across identity/termination.

    Exact output validation is performed by the supervisor before entry. All
    remaining identities must pass before any helper termination is attempted.
    No PID/name-only kill, breakaway, environment read or systemwide enumeration.
    """
    assert command_exit == 0 and output_accepted is True, 'command/output not accepted'
    evidence.update(policy='exact_owned_ms_vctip_or_mspdbsrv', command_exit=command_exit,
                    output_accepted=True, helpers=[], completed=False)
    handles = []
    try:
        assert time.monotonic() < deadline, 'quiescence/deadline exhausted before helper verification'
        verify_installed()
        ids = members(job)
        evidence['initial_job_member_pids'] = ids
        for pid in ids:
            assert time.monotonic() < deadline, 'helper identity budget expired'
            handle = k.OpenProcess(0x1000 | 0x0001 | 0x00100000, False, pid)
            assert handle, 'cannot acquire exact helper handle'
            handles.append((pid, handle))
            row = {'pid': pid}; evidence['helpers'].append(row)
            member_identity(handle, job, row)
        # Refuse an added/removed member rather than guessing about a race.
        assert members(job) == ids, 'owned member set changed during verification'
        verify_installed()
        for (pid, handle), row in zip(handles, evidence['helpers']):
            assert time.monotonic() < deadline, 'helper cleanup budget expired'
            if k.WaitForSingleObject(handle, 0) == 0:
                row['exited_before_termination'] = True
                continue
            member_identity(handle, job, row)
            row['terminate_monotonic'] = time.monotonic()
            assert k.TerminateProcess(handle, 0), 'exact owned helper termination failed'
            row['termination_requested'] = True
            row['immediate_wait_result'] = int(k.WaitForSingleObject(handle, 0))
        assert time.monotonic() < deadline, 'helper cleanup exceeded original quiescence/deadline budget'
        evidence['completed'] = True
        evidence['completed_monotonic'] = time.monotonic()
        # Supervisor still requires actual Job zero, closes this Job, and creates
        # a fresh Job for the next command. This helper never grants acceptance.
    finally:
        for _, handle in handles:
            k.CloseHandle(handle)
