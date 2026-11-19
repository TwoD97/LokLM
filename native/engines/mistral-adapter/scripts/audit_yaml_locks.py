"""Check isolated YAML lock boundaries and emit reproducible provenance.

No Cargo invocation, network, compilation, model access or cache mutation.
"""
import argparse
import hashlib
import json
from pathlib import Path
import tomllib

from vendor_serde_saphyr import ROOT, SHA, verify

REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
FAMILY = {"regex", "regex-automata", "regex-syntax"}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def packages(path):
    return tomllib.loads(path.read_text(encoding="utf-8"))["package"]


def audit(cache):
    verify()
    main = packages(ROOT / "Cargo.lock")
    paths = {name: ROOT / "compat" / name / "Cargo.lock"
             for name in ("baseline", "patched", "upstream-tests")}
    locks = {name: packages(path) for name, path in paths.items()}
    for entries in locks.values():
        for p in entries:
            assert p.get("source") in (None, REGISTRY), p
            assert not p.get("source") or len(p["checksum"]) == 64, p
    baseline = {p["name"]: p for p in locks["baseline"]}
    patched = {p["name"]: p for p in locks["patched"]}
    expected_differences = FAMILY | {
        "serde-saphyr", "loklm-serde-quoting-baseline", "loklm-serde-quoting-patched"}
    differences = {name for name in baseline.keys() | patched.keys()
                   if baseline.get(name) != patched.get(name)}
    assert differences == expected_differences, differences
    archived = {p["name"]: p for p in packages(
        ROOT / "vendor/serde-saphyr-0.0.16/Cargo.lock") if p["name"] in FAMILY}
    production = {p["name"]: p for p in main if p["name"] in FAMILY}
    for name in FAMILY:
        assert baseline[name] == archived[name], name
        assert patched[name] == production[name], name
    assert baseline["serde-saphyr"]["checksum"] == SHA
    assert patched["serde-saphyr"].get("source") is None
    # Compare complete entries, including multiple major versions of one name.
    common = lambda entries: sorted(
        [p for p in entries if p["name"] not in expected_differences],
        key=lambda p: (p["name"], p["version"]))
    assert common(locks["baseline"]) == common(locks["patched"])
    for p in common(locks["baseline"]):
        name = p["name"]
        assert any((q["name"], q["version"], q.get("checksum")) ==
                   (name, p["version"], p.get("checksum")) for q in main), name
    archive = cache / "serde-saphyr-0.0.16.crate"
    assert digest(archive) == SHA, "Baseline official archive checksum mismatch"
    # Windows-target fetch may omit packages used only on other targets. Record
    # each available archive verified, and distinguish absent non-target sources.
    archive_checks = []
    all_registry = {(p["name"], p["version"]): p for entries in locks.values()
                    for p in entries if p.get("source")}
    for (name, version), p in sorted(all_registry.items()):
        path = cache / f"{name}-{version}.crate"
        present = path.is_file()
        if present:
            assert digest(path) == p["checksum"], str(path)
        archive_checks.append({"name": name, "version": version,
                               "checksum": p["checksum"], "archive_verified": present})
    main_ids = {(p["name"], p["version"], p.get("checksum")) for p in main}
    test_only = [p for p in locks["upstream-tests"] if p.get("source") and
                 (p["name"], p["version"], p.get("checksum")) not in main_ids]
    return {
        "main_lock_sha256": digest(ROOT / "Cargo.lock"),
        "original_vendor_lock_sha256": digest(ROOT / "vendor/serde-saphyr-0.0.16/Cargo.lock"),
        "locks": {name: {"sha256": digest(paths[name]), "packages": len(entries)}
                  for name, entries in locks.items()},
        "baseline_archive_sha256": SHA,
        "differential_changes": [{"name": name, "baseline": baseline.get(name),
                                  "patched": patched.get(name)} for name in sorted(differences)],
        "upstream_test_dependencies_not_in_main_lock": test_only,
        "registry_archive_checks": archive_checks,
        "proof": "Source/lock integrity only; no compilation or behavior result",
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, required=True,
                        help="The crates.io registry cache directory")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    report = audit(args.cache)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8", newline="\n")
    print(json.dumps({"locks": report["locks"], "differential_changes":
                     [x["name"] for x in report["differential_changes"]]}, indent=2))
