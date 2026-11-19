"""Compare diagnostic YAML artifacts without conflating equal bugs with fidelity.

Exit 0 means the complete observations agree, NOT that strings preserve type.
Exit 1 means a differential mismatch or invalid/incomplete capture. The separate
Rust fidelity test remains authoritative and fails on any preservation loss.
"""
import argparse
import hashlib
import json
from pathlib import Path

OPERATIONS = ("value_yaml", "string_roundtrip", "typed", "key_yaml", "key_roundtrip")
FLAGS = ("string_roundtrip_preserved", "scalar_type_preserved", "key_roundtrip_preserved")


def read(path):
    rows = json.loads(path.read_bytes())
    assert isinstance(rows, list) and len(rows) > 140, "Missing/nonempty corpus requirement"
    expected_path = Path(__file__).resolve().parents[1] / "provenance/quoting-corpus-inputs.json"
    expected = json.loads(expected_path.read_bytes())
    assert len(expected) == 144 and "_10" in expected
    assert [row.get("input") for row in rows] == expected, "Original corpus inputs/order changed"
    for row in rows:
        assert set(row) == {"input", *OPERATIONS, *FLAGS}, "Unexpected observation shape"
        assert isinstance(row["input"], str)
        for field in OPERATIONS:
            result = row[field]
            assert isinstance(result, dict)
            status = result.get("status")
            if status == "ok":
                assert set(result) == {"status", "value"}
            elif status == "error":
                assert set(result) == {"status", "error"} and isinstance(result["error"], str)
            else:
                assert result == {"status": "not_attempted", "reason": "serialization_failed"}
                assert field in ("string_roundtrip", "typed", "key_roundtrip")
                parent = "key_yaml" if field == "key_roundtrip" else "value_yaml"
                assert row[parent]["status"] == "error"
        for flag, field, expected in (
            (FLAGS[0], "string_roundtrip", row["input"]),
            (FLAGS[1], "typed", row["input"]),
            (FLAGS[2], "key_roundtrip", {row["input"]: "synthetic"}),
        ):
            result = row[field]
            preserved = result["status"] == "ok" and result["value"] == expected
            assert isinstance(row[flag], bool) and row[flag] == preserved, "Inconsistent preservation flag"
    return rows


def compare(baseline_path, patched_path):
    baseline, patched = read(baseline_path), read(patched_path)
    assert [r["input"] for r in baseline] == [r["input"] for r in patched], "Corpus inputs/order differ"
    failures = lambda rows: [
        {"index": index, "input": row["input"],
         "failed_checks": [field for field in FLAGS if not row[field]]}
        for index, row in enumerate(rows) if not all(row[field] for field in FLAGS)]
    baseline_failures, patched_failures = failures(baseline), failures(patched)
    differences = [{"index": index, "input": b["input"],
                    "changed_fields": [field for field in b if b[field] != p[field]]}
                   for index, (b, p) in enumerate(zip(baseline, patched)) if b != p]
    return {
        "entries": len(baseline),
        "observations_equal": not differences,
        "baseline_fidelity_passed": not baseline_failures,
        "patched_fidelity_passed": not patched_failures,
        "baseline_fidelity_failures": baseline_failures,
        "patched_fidelity_failures": patched_failures,
        "differential_mismatches": differences,
        "baseline_sha256": hashlib.sha256(baseline_path.read_bytes()).hexdigest(),
        "patched_sha256": hashlib.sha256(patched_path.read_bytes()).hexdigest(),
        "scope": "Diagnostic equality only; equal failures do not establish scalar preservation or engine parity",
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("patched", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        report = compare(args.baseline, args.patched)
    except (AssertionError, OSError, ValueError, KeyError, TypeError) as error:
        report = {"observations_equal": False, "capture_error": str(error)}
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(report, ensure_ascii=False))
    raise SystemExit(0 if report["observations_equal"] else 1)
