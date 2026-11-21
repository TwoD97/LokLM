// Forced into both the FILE bridge and its native C/C++ dependency compilation.
// Fail this configuration; never silently switch another caller's CRT choice.
#pragma once
#if !defined(_WIN32) || !defined(_MSC_VER) || !defined(_DLL) || defined(_DEBUG) || defined(_CRT_GLOBAL_STATE_ISOLATION)
#error "LokLM FILE bridge requires reviewed MSVC dynamic non-debug application CRT"
#endif
#pragma detect_mismatch("LokLM_FILE_CRT", "MD-application-v1")
