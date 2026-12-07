"""Process-local CUDA build settings for the Windows Writing supervisors."""
import os
from pathlib import Path

PACKAGE = Path('E:/LokLM-Releases/Windows-CUDA-Preview-20261129')


def configure(target):
    cuda = Path(os.environ['CUDA_PATH_V13_3'])
    nvcc = cuda / 'bin/nvcc.exe'
    clang = Path(os.environ['LOCALAPPDATA']) / (
        'LokLM-build-cache/tools/libclang-18.1.1/'
        'libclang-18.1.1.data/platlib/clang/native'
    )
    for path in (nvcc, clang / 'libclang.dll'):
        if not path.is_file():
            raise RuntimeError(f'Required CUDA build tool missing: {path}')
    env = dict(os.environ)
    env.update(
        CUDA_PATH=str(cuda), CUDACXX=str(nvcc), CMAKE_CUDA_COMPILER=str(nvcc),
        LIBCLANG_PATH=str(clang), CMAKE_GENERATOR='Visual Studio 17 2022',
        CMAKE_GENERATOR_PLATFORM='x64', CMAKE_GENERATOR_TOOLSET='host=x64',
        CMAKE_CUDA_ARCHITECTURES='120a-real', CMAKE_CUDA_FLAGS='--threads=1',
        CMAKE_MSVC_RUNTIME_LIBRARY='MultiThreadedDLL', CARGO_TARGET_DIR=str(target),
        CARGO_BUILD_JOBS='1', RUST_TEST_THREADS='1', CMAKE_BUILD_PARALLEL_LEVEL='1',
        MSBUILDDISABLENODEREUSE='1',
    )
    return env
