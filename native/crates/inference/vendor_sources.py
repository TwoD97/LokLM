"""Verify/extract exact cached crate archives; later audit every vendor change.

No network, compiler, model, or runtime access. Extraction refuses an existing
target and archive links/nonregular members. Original bytes are never rewritten.
"""
import argparse
import difflib
import hashlib
import json
from pathlib import Path, PurePosixPath
import tarfile

PACKAGES = {
    "llama-cpp-2-0.1.161": "7e5249e590eab4a5015ba35cf078a4548b941e841ef8024310c3a10b2edb7179",
    "llama-cpp-sys-2-0.1.161": "e9bea77fde41bbc15a278891cd5edd2ba07c5260d162614b41080ba1f100b39b",
}
BASE = Path(__file__).resolve().parent


def digest(data):
    return hashlib.sha256(data).hexdigest()


def capture(cache):
    records = {}
    # Validate every archive and member before creating any target.
    payloads = {}
    for package, expected in PACKAGES.items():
        archive = cache / (package + ".crate")
        if digest(archive.read_bytes()) != expected:
            raise ValueError("Archive digest mismatch: " + package)
        if (BASE / "vendor" / package).exists():
            raise ValueError("Vendor target already exists: " + package)
        files = {}
        with tarfile.open(archive) as source:
            for entry in source.getmembers():
                path = PurePosixPath(entry.name)
                if path.is_absolute() or ".." in path.parts or path.parts[0] != package:
                    raise ValueError("Unsafe archive path")
                if entry.isdir():
                    continue
                if not entry.isfile() or "\\" in entry.name or ":" in entry.name:
                    raise ValueError("Nonregular/unsafe archive entry")
                if entry.name in files:
                    raise ValueError("Duplicate archive path")
                files[entry.name] = source.extractfile(entry).read()
        payloads.update(files)
        records[package] = {
            "archive_sha256": expected,
            "wrapper_repository_revision": "e7af607ebd5ec2932709ef918c17cca2f9b0fce4",
            "files": {name: {"sha256": digest(data), "bytes": len(data)}
                      for name, data in sorted(files.items())},
        }
    for name, data in payloads.items():
        target = BASE / "vendor" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    (BASE / "VENDOR_SOURCES.json").write_text(
        json.dumps(records, indent=2) + "\n", encoding="utf-8"
    )
    print(json.dumps({"packages": len(records), "files": len(payloads),
                      "source_bytes": sum(map(len, payloads.values()))}))


def audit():
    records = json.loads((BASE / "VENDOR_SOURCES.json").read_text(encoding="utf-8"))
    original = {name: info for package in records.values()
                for name, info in package["files"].items()}
    actual = {}
    for path in sorted((BASE / "vendor").rglob("*")):
        if path.is_symlink():
            raise ValueError("Vendor symlink is not allowed")
        if path.is_file():
            actual[path.relative_to(BASE / "vendor").as_posix()] = digest(path.read_bytes())
    print(json.dumps({
        "changed": [name for name, info in original.items()
                    if name in actual and info["sha256"] != actual[name]],
        "removed": sorted(original.keys() - actual.keys()),
        "added": sorted(actual.keys() - original.keys()),
    }, indent=2))


def patch_report(cache):
    """Reproduce the review diff against authenticated original archives."""
    records = json.loads((BASE / "VENDOR_SOURCES.json").read_text(encoding="utf-8"))
    report = {"packages": {}, "changes": [], "added": []}
    patch = []
    original_names = set()
    for package, record in records.items():
        archive_path = cache / (package + ".crate")
        if digest(archive_path.read_bytes()) != PACKAGES[package]:
            raise ValueError("Archive digest mismatch: " + package)
        report["packages"][package] = {
            key: record[key] for key in ["archive_sha256", "wrapper_repository_revision"]
        }
        with tarfile.open(archive_path) as archive:
            for name, info in record["files"].items():
                original_names.add(name)
                content = (BASE / "vendor" / name).read_bytes()
                if digest(content) == info["sha256"]:
                    continue
                original = archive.extractfile(name).read()
                if digest(original) != info["sha256"]:
                    raise ValueError("Manifest does not match original archive")
                diff = list(difflib.unified_diff(
                    original.decode("utf-8").splitlines(True),
                    content.decode("utf-8").splitlines(True),
                    fromfile="a/" + name, tofile="b/" + name,
                ))
                patch.extend(diff)
                report["changes"].append({
                    "path": name, "original_sha256": info["sha256"],
                    "patched_sha256": digest(content),
                    "added_lines": sum(s.startswith("+") and not s.startswith("+++") for s in diff),
                    "removed_lines": sum(s.startswith("-") and not s.startswith("---") for s in diff),
                })
    for target in sorted((BASE / "vendor").rglob("*")):
        if target.is_symlink():
            raise ValueError("Vendor symlink is not allowed")
        if not target.is_file():
            continue
        name = target.relative_to(BASE / "vendor").as_posix()
        if name not in original_names:
            content = target.read_bytes()
            patch.extend(difflib.unified_diff(
                [], content.decode("utf-8").splitlines(True),
                fromfile="/dev/null", tofile="b/" + name,
            ))
            report["added"].append({"path": name, "sha256": digest(content),
                                     "lines": len(content.splitlines())})
    (BASE / "VENDOR_PATCH.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    (BASE / "vendor-observation.patch").write_text("".join(patch), encoding="utf-8", newline="\n")
    print(json.dumps({"changed_files": len(report["changes"]), "added_files": len(report["added"]),
                      "added_lines": sum(c["added_lines"] for c in report["changes"])
                                     + sum(c["lines"] for c in report["added"]),
                      "removed_lines": sum(c["removed_lines"] for c in report["changes"])}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--capture-cache", type=Path)
    mode.add_argument("--patch-cache", type=Path)
    args = parser.parse_args()
    if args.capture_cache:
        capture(args.capture_cache)
    elif args.patch_cache:
        patch_report(args.patch_cache)
    else:
        audit()
