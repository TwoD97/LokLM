"""Build only the explicit optional candidate from its verified narrow context."""
import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import uuid

ROOT = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    args = parser.parse_args()
    if not args.run:
        print("Explicit --run and a scheduled local build slot required")
        return
    manifest = json.loads((ROOT / "package-source-manifest.json").read_text())
    for row in manifest["files"]:
        path = ROOT / "packaging" / row["path"]
        if hashlib.sha256(path.read_bytes()).hexdigest() != row["sha256"]:
            raise ValueError("Build context hash changed: " + row["path"])
    env = {k: v for k, v in os.environ.items() if not k.startswith(("DOCKER_", "COMPOSE_"))}
    command = ["docker", "--host", "unix:///var/run/docker.sock"]
    task = "loklm-couchdb-auth-candidate-" + uuid.uuid4().hex
    tag = "loklm-couchdb-auth-candidate:" + task.rsplit("-", 1)[-1]
    output = Path(tempfile.mkdtemp(prefix=task + "-"))
    report = {"task": task, "tag": tag, "base": manifest["base"], "started_utc": datetime.now(timezone.utc).isoformat(),
              "source_manifest_sha256": hashlib.sha256((ROOT / "package-source-manifest.json").read_bytes()).hexdigest()}
    record = ROOT / "evidence" / (task + ".json")
    base = subprocess.run(command + ["image", "inspect", manifest["base"]], capture_output=True, timeout=15, env=env)
    if base.returncode:
        raise ValueError("Pinned base is not cached; no pull permitted")
    inspected = json.loads(base.stdout)[0]
    report["base_image_id"] = inspected["Id"]
    if inspected["Architecture"] != "amd64":
        raise ValueError("Unreviewed image architecture")
    default = subprocess.run(command + ["image", "inspect", "loklm-couchdb:3.5.0"], capture_output=True, timeout=15, env=env)
    report["default_image_before"] = json.loads(default.stdout)[0]["Id"] if default.returncode == 0 else None
    try:
        built = subprocess.run(command + ["build", "--pull=false", "--network=none", "--memory=1g",
                                "--cpu-period=100000", "--cpu-quota=200000", "--progress=plain",
                                "--iidfile", str(output / "image-id"), "--tag", tag, str(ROOT / "packaging")],
                               capture_output=True, timeout=240, env=env)
        report.update(build_exit=built.returncode, stdout=built.stdout.decode(errors="replace"),
                      stderr=built.stderr.decode(errors="replace"))
        if built.returncode:
            raise RuntimeError("Candidate build failed; inspect retained bounded output")
        identity = (output / "image-id").read_text().strip()
        meta = subprocess.run(command + ["image", "inspect", identity], capture_output=True, timeout=15, check=True, env=env)
        image = json.loads(meta.stdout)[0]
        if image["Id"] != identity:
            raise ValueError("Candidate image identity mismatch")
        report.update(candidate_image_id=identity, repository_digests=image.get("RepoDigests", []),
                      size=image["Size"], labels=image["Config"].get("Labels", {}), accepted=True)
    except Exception as error:
        report.update(accepted=False, failure={"type": type(error).__name__, "reason": str(error)})
    finally:
        after = subprocess.run(command + ["image", "inspect", "loklm-couchdb:3.5.0"], capture_output=True, timeout=15, env=env)
        report["default_image_after"] = json.loads(after.stdout)[0]["Id"] if after.returncode == 0 else None
        report["default_image_unchanged"] = report["default_image_before"] == report["default_image_after"]
        report["finished_utc"] = datetime.now(timezone.utc).isoformat()
        record.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({"report": str(record), "accepted": report.get("accepted", False),
                      "candidate_image_id": report.get("candidate_image_id"), "default_unchanged": report["default_image_unchanged"]}))
    return 0 if report.get("accepted") else 1


if __name__ == "__main__":
    raise SystemExit(main())
