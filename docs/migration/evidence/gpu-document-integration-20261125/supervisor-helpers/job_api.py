import ctypes as C
from ctypes import wintypes as W
k = C.WinDLL('kernel32', use_last_error=True)
n = C.WinDLL('ntdll')

class IO(C.Structure):
    _fields_ = [(x, C.c_ulonglong) for x in ('read_ops','write_ops','other_ops','read_bytes','write_bytes','other_bytes')]

class BASIC(C.Structure):
    _fields_ = [('process_time',C.c_longlong),('job_time',C.c_longlong),('flags',W.DWORD),('min_working',C.c_size_t),('max_working',C.c_size_t),('active_limit',W.DWORD),('affinity',C.c_size_t),('priority',W.DWORD),('scheduling',W.DWORD)]

class EXTENDED(C.Structure):
    _fields_ = [('basic',BASIC),('io',IO),('process_memory',C.c_size_t),('job_memory',C.c_size_t),('peak_process_memory',C.c_size_t),('peak_job_memory',C.c_size_t)]

class ACCOUNT(C.Structure):
    _fields_ = [('user',C.c_longlong),('kernel',C.c_longlong),('period_user',C.c_longlong),('period_kernel',C.c_longlong),('page_faults',W.DWORD),('total',W.DWORD),('active',W.DWORD),('terminated',W.DWORD)]

class MEMORY(C.Structure):
    _fields_ = [('length',W.DWORD),('load',W.DWORD)] + [(x,C.c_ulonglong) for x in ('total_physical','available_physical','total_page','available_page','total_virtual','available_virtual','extended')]

k.CreateJobObjectW.argtypes=[C.c_void_p,W.LPCWSTR]; k.CreateJobObjectW.restype=W.HANDLE
k.SetInformationJobObject.argtypes=[W.HANDLE,C.c_int,C.c_void_p,W.DWORD]; k.SetInformationJobObject.restype=W.BOOL
k.AssignProcessToJobObject.argtypes=[W.HANDLE,W.HANDLE]; k.AssignProcessToJobObject.restype=W.BOOL
k.QueryInformationJobObject.argtypes=[W.HANDLE,C.c_int,C.c_void_p,W.DWORD,C.c_void_p]; k.QueryInformationJobObject.restype=W.BOOL
k.TerminateJobObject.argtypes=[W.HANDLE,W.UINT]; k.TerminateJobObject.restype=W.BOOL
k.CloseHandle.argtypes=[W.HANDLE]; k.CloseHandle.restype=W.BOOL
k.GetCurrentProcess.restype=W.HANDLE
k.GetProcessAffinityMask.argtypes=[W.HANDLE,C.POINTER(C.c_size_t),C.POINTER(C.c_size_t)]; k.GetProcessAffinityMask.restype=W.BOOL
k.GlobalMemoryStatusEx.argtypes=[C.POINTER(MEMORY)]; k.GlobalMemoryStatusEx.restype=W.BOOL
n.NtResumeProcess.argtypes=[W.HANDLE]; n.NtResumeProcess.restype=C.c_long

def checked(ok):
    if not ok: raise C.WinError(C.get_last_error())

def memory():
    m=MEMORY();m.length=C.sizeof(m);checked(k.GlobalMemoryStatusEx(C.byref(m)));return m.available_physical

def active(job):
    a=ACCOUNT();checked(k.QueryInformationJobObject(job,1,C.byref(a),C.sizeof(a),None));return a.active

