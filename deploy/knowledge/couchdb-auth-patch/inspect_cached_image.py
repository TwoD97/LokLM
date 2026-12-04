"""Inspect approved files in one stopped, owned cached-image container; never starts it."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import tarfile
import uuid

IMAGE = "sha256:4018c37018bd1308562e6e85d3d3be2ecb7da764420daaa03d4043f5f664fdb9"
LABEL = "org.loklm.couchdb-source-inspection"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--inspect", action="store_true")
    args = parser.parse_args()
    if not args.inspect:
        print("Plan: inspect exact cached image, create one stopped labelled container,")
        print("copy release/compiler metadata and headers, remove only that owned container.")
        return
    if os.name != "posix":
        raise SystemExit("Use Linux/WSL with the explicitly authorized local Docker socket")
    root = Path(__file__).resolve().parent
    output = root / "image-inspection.json"
    with output.open("x", encoding="utf-8") as f:
        f.write('{"status":"started"}\n')
    env = {k: v for k, v in os.environ.items() if not k.startswith(("DOCKER_", "COMPOSE_"))}
    name = "loklm-couchdb-source-" + uuid.uuid4().hex
    container = None
    report = {"image": IMAGE, "container_name": name, "started": False, "files": [],
              "cleanup": "not_created", "builds": 0}

    def docker(*arguments, check=True):
        result = subprocess.run(["docker", "--host", "unix:///var/run/docker.sock", *arguments],
                                env=env, capture_output=True, timeout=30)
        if check and result.returncode:
            raise RuntimeError("Stopped-container inspection command failed")
        return result

    def archive(path):
        result = docker("cp", container + ":" + path, "-", check=False)
        if result.returncode:
            report["files"].append({"path": path, "present": False})
            return []
        if len(result.stdout) > 16 * 1024 * 1024:
            raise ValueError("Metadata archive exceeds source-inspection bound")
        with tarfile.open(fileobj=io.BytesIO(result.stdout)) as tar:
            found = []
            for member in tar:
                entry = {"path": path, "member": member.name, "size": member.size,
                         "type": member.type.decode("ascii"), "present": True}
                # Never extract arbitrary paths. Read only approved text metadata/headers.
                allowed = (member.name.endswith((".rel", ".app", ".hrl"))
                           or member.name.rsplit("/", 1)[-1] in
                           ("RELEASES", "OTP_VERSION", "start_erl.data", "VERSION", "erl"))
                if member.isfile() and allowed and member.size <= 1024 * 1024:
                    data = tar.extractfile(member).read()
                    entry["sha256"] = hashlib.sha256(data).hexdigest()
                    try:
                        entry["text"] = data.decode("utf-8")
                    except UnicodeDecodeError:
                        entry["binary"] = True
                report["files"].append(entry)
                found.append(entry)
            return found

    try:
        image = json.loads(docker("image", "inspect", IMAGE).stdout)[0]
        if image["Id"] != IMAGE:
            raise ValueError("Image identity mismatch")
        report["architecture"] = image["Architecture"]
        report["os"] = image["Os"]
        volumes = image.get("Config", {}).get("Volumes", {}) or {}
        if set(volumes) != {"/opt/couchdb/data"}:
            raise ValueError("Unexpected image volume declarations")
        container = docker("create", "--pull=never", "--name", name, "--label", LABEL + "=" + name,
                           "--network", "none", "--read-only", "--mount",
                           "type=tmpfs,destination=/opt/couchdb/data", "--entrypoint", "/bin/false",
                           IMAGE).stdout.decode().strip()
        info = json.loads(docker("inspect", container).stdout)[0]
        if (info["Image"] != IMAGE or info["State"]["Status"] != "created"
                or info["Config"]["Labels"].get(LABEL) != name):
            raise ValueError("Stopped-container identity mismatch")
        release = archive("/opt/couchdb/releases")
        texts = "\n".join(e.get("text", "") for e in release)
        archive("/opt/couchdb/bin/erl")
        archive("/opt/couchdb/VERSION")
        for app in ("compiler", "eunit", "stdlib", "kernel", "syntax_tools", "couch", "fabric", "mem3"):
            versions = re.findall(r'\{' + app + r',\s*"([^"]+)"', texts)
            if not versions:
                report.setdefault("apps_not_in_release_metadata", []).append(app)
            for version in sorted(set(versions)):
                if not re.fullmatch(r"[0-9A-Za-z._+-]+", version):
                    raise ValueError("Unexpected application version")
                archive(f"/opt/couchdb/lib/{app}-{version}/ebin/{app}.app")
                if app == "compiler":
                    archive(f"/opt/couchdb/lib/{app}-{version}/ebin/compile.beam")
                if app in ("couch", "fabric", "mem3", "eunit"):
                    header = "couch_db.hrl" if app == "couch" else app + ".hrl"
                    archive(f"/opt/couchdb/lib/{app}-{version}/include/{header}")
        # Known distro Erlang installation metadata, not arbitrary filesystem discovery.
        for base in ("/usr/local/lib/erlang", "/usr/lib/erlang"):
            system_release = archive(base + "/releases/RELEASES")
            system_text = "\n".join(e.get("text", "") for e in system_release)
            for app in ("compiler", "eunit"):
                for version in sorted(set(re.findall(r'\{' + app + r',\s*"([^"]+)"', system_text))):
                    if not re.fullmatch(r"[0-9A-Za-z._+-]+", version):
                        raise ValueError("Unexpected system application version")
                    archive(f"{base}/lib/{app}-{version}/ebin/{app}.app")
                    if app == "eunit":
                        archive(f"{base}/lib/{app}-{version}/include/eunit.hrl")
        report["status"] = "inspection_complete"
    finally:
        if container:
            info = json.loads(docker("inspect", container).stdout)[0]
            if (info["Name"] != "/" + name or info["Image"] != IMAGE
                    or info["Config"]["Labels"].get(LABEL) != name or info["State"]["Running"]):
                raise RuntimeError("Refusing cleanup: stopped-container ownership mismatch")
            docker("rm", container)
            report["cleanup"] = "owned_stopped_container_removed"
        output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"status": report["status"], "cleanup": report["cleanup"],
                      "metadata_entries": len(report["files"]), "started": False, "builds": 0}))


if __name__ == "__main__":
    main()
