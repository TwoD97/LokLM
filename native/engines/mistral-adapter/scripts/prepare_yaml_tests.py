"""Copy verified patched sources into a new disposable independent Cargo root.

Does not invoke Cargo or modify the audited vendor package. The only source-copy
change is an empty workspace table; an optional reviewed test lock replaces the
copy's archived lock. Build outputs must stay in this disposable root.
"""
import argparse
import hashlib
from pathlib import Path
import shutil

from vendor_serde_saphyr import ROOT, TARGET, verify


def prepare(destination, lock=None):
    verify()
    destination = destination.resolve()
    assert not destination.exists(), "Destination must be new"
    assert not destination.is_relative_to(ROOT), "Use an external disposable root"
    if lock:
        lock = lock.resolve()
        assert lock.is_file(), "Reviewed test lock is missing"
    shutil.copytree(TARGET, destination)
    manifest = destination / "Cargo.toml"
    manifest.write_bytes(manifest.read_bytes() + b"\n[workspace]\n")
    if lock:
        shutil.copyfile(lock, destination / "Cargo.lock")
    print(f"Disposable test root: {destination}")
    print(f"Manifest SHA256: {hashlib.sha256(manifest.read_bytes()).hexdigest()}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--lock", type=Path)
    args = parser.parse_args()
    prepare(args.destination, args.lock)
