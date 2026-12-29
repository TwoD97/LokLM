"""Copy already-produced, hash-verified compiler artifacts; never runs a container."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    report = json.loads(args.report.read_text())
    if not report.get("accepted") or not all(x["removed"] for x in report["cleanup"]):
        raise ValueError("Requires accepted, cleaned compiler/helper report")
    output = Path(report["output"]).resolve(strict=True)
    records = []

    def retain(relative, destination, digest):
        source = (output / relative).resolve(strict=True)
        if not source.is_relative_to(output):
            raise ValueError("Source outside compiler output")
        data = source.read_bytes()
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError("Compiler artifact hash changed")
        dest = (ROOT / destination).resolve()
        if not dest.is_relative_to(ROOT):
            raise ValueError("Destination outside isolated proposal")
        dest.parent.mkdir(parents=True, exist_ok=True)
        if dest.exists():
            if dest.read_bytes() != data:
                raise ValueError("Refusing existing evidence overwrite")
        else:
            with dest.open("xb") as f:
                f.write(data)
        records.append({"path": destination, "sha256": digest, "bytes": len(data)})

    retain("fabric_db_meta.beam", "evidence/production/fabric_db_meta.beam", report["beam_sha256"])
    for item in report["test_dependencies"]["files"]:
        retain(item["path"], "test-dependencies/" + item["path"], item["sha256"])
    app = output / "eunit-2.9/ebin/eunit.app"
    retain("eunit-2.9/ebin/eunit.app", "test-dependencies/eunit-2.9/ebin/eunit.app",
           hashlib.sha256(app.read_bytes()).hexdigest())
    manifest = {"compiler_report": args.report.name, "otp_commit": report["test_dependencies"]["otp_commit"],
                "generated_app_change": "eunit.app.src %VSN% replaced by 2.9 only", "artifacts": records}
    destination = ROOT / "evidence/retained-artifacts.json"
    with destination.open("x") as f:
        f.write(json.dumps(manifest, indent=2) + "\n")
    print(json.dumps({"verified_retained_artifacts": len(records), "containers_started": 0}))


if __name__ == "__main__":
    main()
