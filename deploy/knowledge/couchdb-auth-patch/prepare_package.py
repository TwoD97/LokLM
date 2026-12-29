"""Prepare/verify a narrow candidate build context; never builds an image."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent
CONFIG_SHA = "9e48b0ef51abde3797976951b45e295528b25ecea752283ebd6f55232f74da50"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    pin = json.loads((ROOT / "patch-manifest.json").read_text())
    config = ROOT.parent / "couchdb.ini"
    if hashlib.sha256(config.read_bytes()).hexdigest() != CONFIG_SHA:
        raise ValueError("Default nonsecret config changed; review before resnapshot")
    inputs = [(config, "couchdb.ini"),
              (ROOT / "patched/src/fabric/src/fabric_db_meta.erl", "src/fabric_db_meta.erl"),
              (ROOT / "upstream/LICENSE", "licenses/LICENSE-CouchDB"),
              (ROOT / "upstream/NOTICE", "licenses/NOTICE-CouchDB"),
              (ROOT / "security-denial.patch", "licenses/security-denial.patch"),
              (ROOT / "source-pin.json", "licenses/source-pin.json"),
              (ROOT / "patch-manifest.json", "licenses/patch-manifest.json")]
    source_sha = next(x["patched_sha256"] for x in pin["files"] if x["path"].endswith("fabric_db_meta.erl"))
    if hashlib.sha256(inputs[1][0].read_bytes()).hexdigest() != source_sha:
        raise ValueError("Patched source changed")
    for source, relative in inputs:
        data = source.read_bytes()
        dest = ROOT / "packaging" / relative
        if args.write:
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)
        elif not dest.exists() or dest.read_bytes() != data:
            raise ValueError("Build context differs: " + relative)
    records = [{"path": path.relative_to(ROOT / "packaging").as_posix(),
                "sha256": hashlib.sha256(path.read_bytes()).hexdigest(), "bytes": path.stat().st_size}
               for path in sorted((ROOT / "packaging").rglob("*")) if path.is_file()]
    manifest = {"base": "couchdb:3.5.0@sha256:1c0a30a54535377bc9ae23f42efb1ca4e92abe796f78ec98b768ac1d5874cc1b",
                "config_sha256": CONFIG_SHA, "files": records, "build_executed": False,
                "candidate_image_id": None, "candidate_repository_digest": None}
    encoded = (json.dumps(manifest, indent=2) + "\n").encode()
    target = ROOT / "package-source-manifest.json"
    if args.write:
        target.write_bytes(encoded)
    elif target.read_bytes() != encoded:
        raise ValueError("Build context manifest differs")
    print(json.dumps({"context_files_verified": len(records), "build_executed": False}))


if __name__ == "__main__":
    main()
