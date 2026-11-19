"""Reproduce the approved manifest-only patch from the official crate archive.

No network or Cargo operations. Refuses an existing destination. --verify checks
the complete vendored file set against the recorded original/patched hashes.
"""
import argparse
import difflib
import hashlib
import json
from pathlib import Path, PurePosixPath
import tarfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
NAME = "serde-saphyr-0.0.16"
SHA = "4db5a4a562bcc0017c34cd0efbabf447be783f00576a2a516947f884e6a7ed57"
URL = "https://static.crates.io/crates/serde-saphyr/serde-saphyr-0.0.16.crate"
TARGET = ROOT / "vendor" / NAME
PROVENANCE = ROOT / "provenance" / f"{NAME}.json"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def verify():
    record = json.loads(PROVENANCE.read_text(encoding="utf-8"))
    assert record["archive_sha256"] == SHA
    expected = {entry["path"]: entry for entry in record["files"]}
    actual = {p.relative_to(TARGET).as_posix(): p for p in TARGET.rglob("*") if p.is_file()}
    assert actual.keys() == expected.keys(), "Vendored file inventory changed"
    for name, path in actual.items():
        assert digest(path.read_bytes()) == expected[name]["patched_sha256"], name
    changed = {n for n, e in expected.items() if e["original_sha256"] != e["patched_sha256"]}
    assert changed == {"Cargo.toml", "Cargo.toml.orig"}
    print(f"Verified {len(actual)} complete archive files; only two runtime dependency declarations changed")


def vendor(archive):
    payload = archive.read_bytes()
    assert digest(payload) == SHA, "Official crate archive checksum mismatch"
    assert not TARGET.exists(), "Refusing to overwrite an existing vendor directory"
    entries = {}
    folded = set()
    total = 0
    with tarfile.open(archive, "r:gz") as package:
        for item in package:
            path = PurePosixPath(item.name)
            assert not path.is_absolute() and path.parts[0] == NAME
            assert ".." not in path.parts and "\\" not in item.name and ":" not in item.name
            if item.isdir():
                continue
            assert item.isfile(), f"Unsupported archive entry: {item.name}"
            relative = PurePosixPath(*path.parts[1:]).as_posix()
            assert relative and relative.casefold() not in folded
            folded.add(relative.casefold())
            total += item.size
            assert len(entries) < 3000 and total <= 64 * 1024 * 1024
            data = package.extractfile(item).read()
            assert len(data) == item.size
            entries[relative] = data

    patched = dict(entries)
    diffs = []
    for filename in ("Cargo.toml", "Cargo.toml.orig"):
        original = entries[filename].decode("utf-8")
        parsed = tomllib.loads(original)
        assert parsed["package"]["version"] == "0.0.16"
        old = parsed["dependencies"]["regex"]["version"]
        assert old.replace(" ", "") == ">=1.0,<1.13"
        # Exactly one runtime bound occurs; dev-dependency remains untouched.
        quoted = f'"{old}"'
        assert original.count(quoted) == 1
        replacement = original.replace(quoted, '"=1.13.2"', 1)
        changed = tomllib.loads(replacement)
        expected = dict(parsed["dependencies"]["regex"])
        expected["version"] = "=1.13.2"
        assert changed["dependencies"]["regex"] == expected
        changed["dependencies"]["regex"] = parsed["dependencies"]["regex"]
        assert changed == parsed, "Unexpected semantic manifest change"
        patched[filename] = replacement.encode("utf-8")
        diffs.extend(difflib.unified_diff(original.splitlines(keepends=True),
            replacement.splitlines(keepends=True), fromfile=f"a/{filename}", tofile=f"b/{filename}"))

    assert any("LICENSE" in p for p in entries), "License files missing"
    TARGET.mkdir(parents=True)
    for filename, data in patched.items():
        destination = TARGET / filename
        assert destination.resolve().is_relative_to(TARGET.resolve())
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(data)
    PROVENANCE.parent.mkdir(parents=True, exist_ok=True)
    record = {
        "archive_url": URL,
        "archive_sha256": SHA,
        "archive_bytes": len(payload),
        "upstream_tag_commit": "40501fbb8b5a64886ea26d66518128ac484ab3a8",
        "patch": "Only runtime regex dependency bound changed to =1.13.2 in normalized/source manifests",
        "files": [{"path": p, "bytes_original": len(entries[p]), "bytes_patched": len(patched[p]),
            "original_sha256": digest(entries[p]), "patched_sha256": digest(patched[p])}
            for p in sorted(entries)],
    }
    PROVENANCE.write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8", newline="\n")
    PROVENANCE.with_suffix(".patch").write_text("".join(diffs), encoding="utf-8", newline="\n")
    verify()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, nargs="?")
    parser.add_argument("--verify", action="store_true")
    args = parser.parse_args()
    if args.verify:
        verify()
    else:
        assert args.archive, "Provide the previously downloaded official archive"
        vendor(args.archive)
