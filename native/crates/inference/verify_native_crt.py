"""Inspect actual MSVC objects; replay C/C++ negatives into a new output directory.

Run from an existing x64 MSVC developer environment after the normal CPU build.
No linking, model access, cache changes, dependency downloads or GPU execution.
"""
import argparse
import ctypes
import hashlib
import json
from pathlib import Path
import subprocess


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def split_command(command):
    shell = ctypes.WinDLL('shell32', use_last_error=True)
    shell.CommandLineToArgvW.argtypes = [ctypes.c_wchar_p, ctypes.POINTER(ctypes.c_int)]
    shell.CommandLineToArgvW.restype = ctypes.POINTER(ctypes.c_wchar_p)
    count = ctypes.c_int()
    pointer = shell.CommandLineToArgvW('cl.exe ' + command, ctypes.byref(count))
    if not pointer:
        raise ctypes.WinError(ctypes.get_last_error())
    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    kernel.LocalFree.argtypes = [ctypes.c_void_p]
    kernel.LocalFree.restype = ctypes.c_void_p
    try:
        return [pointer[i] for i in range(count.value)][1:]
    finally:
        kernel.LocalFree(pointer)


def run(argv, cwd):
    result = subprocess.run(argv, cwd=cwd, capture_output=True, text=True,
                            errors='replace', timeout=90, check=False)
    return result.returncode, result.stdout + result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--build', required=True, type=Path, help='Actual sys OUT_DIR/build')
    parser.add_argument('--output', required=True, type=Path, help='New disposable evidence directory')
    args = parser.parse_args()
    build, output = args.build.resolve(strict=True), args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    cache = build / 'CMakeCache.txt'
    cache_text = cache.read_text(encoding='utf-8')
    for key in ['GGML_CUDA', 'GGML_VULKAN', 'GGML_METAL', 'GGML_OPENMP']:
        assert f'{key}:BOOL=OFF' in cache_text, f'Unexpected backend configuration: {key}'
    cwd = build / 'ggml/src'
    tlog = cwd / 'ggml-base.dir/RelWithDebInfo/ggml-base.tlog/CL.command.1.tlog'
    lines = tlog.read_text(encoding='utf-16').splitlines()
    records = {}
    for i, line in enumerate(lines[:-1]):
        if line.startswith('^') and Path(line[1:]).name.lower() in {'ggml.c', 'gguf.cpp'}:
            records[Path(line[1:]).name.lower()] = (line[1:], split_command(lines[i + 1]))
    assert set(records) == {'ggml.c', 'gguf.cpp'}, 'Missing actual C or C++ command'
    report = {'passed': False, 'build': str(build), 'cache_sha256': sha(cache),
              'tlog_sha256': sha(tlog), 'objects': [], 'negatives': [], 'model_loaded': False}
    protected = {cache: sha(cache), tlog: sha(tlog)}
    try:
        for source_name, (source, command) in records.items():
            assert '/MD' in command and '/c' in command
            guards = [Path(token[3:]) for token in command if token.lower().startswith('/fi')
                      and token.lower().endswith('model_file_crt.h')]
            assert guards and all(p.is_file() for p in guards), 'Forced CRT include missing'
            object_flag, = [t for t in command if t.lower().startswith('/fo')]
            actual = (cwd / object_flag[3:]).resolve(strict=True)
            # MSBuild records /Fo as a directory for its per-source compilation.
            if actual.is_dir():
                actual = (actual / (Path(source).stem + '.obj')).resolve(strict=True)
            assert actual.is_relative_to(build), 'Object must belong to this actual build'
            protected[actual] = sha(actual)
            code, directives = run(['dumpbin.exe', '/directives', str(actual)], cwd)
            (output / (source_name + '.directives.txt')).write_text(directives, encoding='utf-8')
            assert code == 0 and 'LokLM_FILE_CRT=MD-application-v1' in directives
            assert 'MSVCRT' in directives.upper() and 'LIBCMT' not in directives.upper()
            report['objects'].append({'source': source_name, 'source_sha256': sha(Path(source)),
                                      'path': str(actual), 'sha256': protected[actual],
                                      'guard_sha256': sha(guards[0])})
            for crt in ['/MT', '/MDd']:
                stem = source_name + '-' + crt[1:]
                replay = []
                for token in command:
                    if token == '/MD':
                        replay.append(crt)
                    elif token.lower().startswith('/fo'):
                        replay.append('/Fo' + str(output / (stem + '.obj')))
                    elif token.lower().startswith('/fd'):
                        replay.append('/Fd' + str(output / (stem + '.pdb')))
                    else:
                        replay.append(token)
                code, diagnostic = run(['cl.exe', *replay], cwd)
                log = output / (stem + '.log')
                log.write_text(diagnostic, encoding='utf-8')
                assert code != 0 and 'LokLM FILE bridge requires reviewed MSVC' in diagnostic
                report['negatives'].append({'source': source_name, 'crt': crt, 'exit': code,
                                            'log_sha256': sha(log), 'argv': replay})
        # Include the actual common wrapper object in CRT identity evidence.
        wrappers = list(build.parent.glob('*wrapper_common.o'))
        assert len(wrappers) == 1, 'Expected one current common-wrapper object'
        wrapper = wrappers[0]
        protected[wrapper] = sha(wrapper)
        code, directives = run(['dumpbin.exe', '/directives', str(wrapper)], cwd)
        (output / 'wrapper_common.directives.txt').write_text(directives, encoding='utf-8')
        assert code == 0 and 'LokLM_FILE_CRT=MD-application-v1' in directives
        assert 'MSVCRT' in directives.upper() and 'LIBCMT' not in directives.upper()
        report['objects'].append({'source': 'wrapper_common.cpp', 'path': str(wrapper), 'sha256': sha(wrapper)})
        assert all(sha(path) == old for path, old in protected.items()), 'Production build changed during replay'
        report['passed'] = True
    finally:
        (output / 'report.json').write_text(json.dumps(report, indent=2), encoding='utf-8')
    print(json.dumps({'passed': True, 'objects': len(report['objects']), 'negative_compiles': len(report['negatives'])}))


if __name__ == '__main__':
    main()
