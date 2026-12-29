"""Load the installed native addon and the primary CUDA backend without inference."""
import ctypes
import os
from pathlib import Path
import subprocess
import sys


def verify():
    if os.getenv("RUNNER_ENVIRONMENT") != "github-hosted" or os.getenv("GITHUB_ACTIONS") != "true":
        raise RuntimeError("Requires disposable hosted runner")
    root = Path(sys.argv[1]).resolve()
    if root.parent != Path(os.environ["RUNNER_TEMP"]).resolve() or not root.name.startswith("loklm-test-"):
        raise RuntimeError("Expected disposable test root")
    windows = sys.platform == "win32"
    variant = "win-x64-cuda" if windows else "linux-x64-cuda"
    package = root / "Test install/resources/node_modules/@node-llama-cpp" / variant
    binaries = package / "bins" / variant
    addon = binaries / "llama-addon.node"
    # Node provides the N-API symbols and the OS resolves the full import tree.
    # This catches a missing or misnamed llama/ggml DLL, not just missing metadata.
    subprocess.run(["node", "-e", "require(process.argv[1])", str(addon)], check=True)
    print("Loaded installed CUDA addon with native dependencies", flush=True)

    # The CUDA plugin is loaded dynamically. Supply real runtime libraries on
    # this GPU-less runner only, without modifying the app or the host driver.
    runtime = root / "cuda-runtime"
    subprocess.run([sys.executable, "-m", "pip", "install", "--no-cache-dir",
                    "--target", str(runtime), "--only-binary=:all:", "--no-deps",
                    "--require-hashes", "-r", "scripts/cuda-smoke-requirements.txt"], check=True)
    paths = [binaries]
    paths.extend(sorted({file.parent for file in runtime.rglob("*.dll" if windows else "*.so*")}))
    if windows:
        handles = [os.add_dll_directory(str(path)) for path in paths]
        ctypes.WinDLL(str(binaries / "ggml-cuda.dll"))
        for handle in handles:
            handle.close()
    else:
        # Extract the userspace driver library only. Never install a kernel module.
        # Select a real versioned package, excluding transitional metapackages.
        names = subprocess.check_output(["apt-cache", "search", "--names-only",
                                         "^libnvidia-compute-[0-9]+$"], text=True)
        for name in sorted((line.split()[0] for line in names.splitlines()), reverse=True):
            info = subprocess.check_output(["apt-cache", "show", name], text=True)
            sizes = [int(line.split()[1]) for line in info.splitlines() if line.startswith("Installed-Size:")]
            if sizes and sizes[0] > 50000:
                break
        else:
            raise RuntimeError("No NVIDIA userspace driver package in Ubuntu repositories")
        subprocess.run(["apt-get", "download", name], cwd=runtime, check=True)
        deb, = runtime.glob("*.deb")
        subprocess.run(["dpkg-deb", "-x", str(deb), str(runtime / "driver")], check=True)
        paths.append(next((runtime / "driver").rglob("libcuda.so.1")).parent)
        subprocess.run([sys.executable, "-c", "import ctypes,sys; ctypes.CDLL(sys.argv[1])",
                        str(binaries / "libggml-cuda.so")], check=True,
                       env=dict(os.environ, LD_LIBRARY_PATH=os.pathsep.join(map(str, paths))))
    print("Loaded primary CUDA plugin and its runtime dependencies")


if __name__ == "__main__":
    verify()
