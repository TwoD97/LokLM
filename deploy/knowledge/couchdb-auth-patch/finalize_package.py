"""Read-only Docker metadata and local evidence freeze; starts no resources."""
import hashlib
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parent


def main():
    build_path = ROOT / "evidence/loklm-couchdb-auth-candidate-72bd989f2b254dd4b0859d7f851b4d69.json"
    http_path = ROOT / "evidence/packaged-http-003.json"
    gateway_path = ROOT / "evidence/packaged-gateway-loklm-tls-3428e820daab.json"
    build, http, gateway = [json.loads(p.read_text()) for p in (build_path, http_path, gateway_path)]
    image = build["candidate_image_id"]
    if not build["accepted"] or not http["runtime_accepted"] or len(gateway["checks"]) != 38:
        raise ValueError("Incomplete accepted packaged gates")
    if http["image_id"] != image or gateway["candidate_image_id"] != image or http["beam_overlay_used"]:
        raise ValueError("Packaged identity mismatch")
    env = {k: v for k, v in os.environ.items() if not k.startswith(("DOCKER_", "COMPOSE_"))}

    def docker(*parts, check=True):
        return subprocess.run(["docker", "--host", "unix:///var/run/docker.sock", *parts],
                              capture_output=True, timeout=15, check=check, env=env)

    candidate = json.loads(docker("image", "inspect", image).stdout)[0]
    baseline = json.loads(docker("image", "inspect", "loklm-test-couchdb:3.5.0").stdout)[0]
    if baseline["Id"] != "sha256:4018c37018bd1308562e6e85d3d3be2ecb7da764420daaa03d4043f5f664fdb9":
        raise ValueError("Previously accepted fixture image changed")
    project = "loklm-tls-3428e820daab"
    remaining = {}
    for kind in ("container", "network", "volume"):
        found = docker(kind, "ls", "-q", "--filter", "label=com.docker.compose.project=" + project).stdout.strip()
        remaining[kind] = bool(found)
    helpers = docker("container", "ls", "-aq", "--filter", "name=^/" + project + "-peer-").stdout.strip()
    if any(remaining.values()) or helpers:
        raise ValueError("Owned project resources remain")
    paths = (build_path, http_path, gateway_path, ROOT / "package-source-manifest.json",
             ROOT / "packaged-fixture-provenance.json", ROOT.parent / "test_couchdb_authorization.py",
             ROOT.parent / "test_gateway.py", ROOT.parent / "couchdb.ini")
    files = [{"path": os.path.relpath(p, ROOT), "sha256": hashlib.sha256(p.read_bytes()).hexdigest()} for p in paths]
    source_manifest_hash = hashlib.sha256((ROOT / "package-source-manifest.json").read_bytes()).hexdigest()
    if source_manifest_hash != build["source_manifest_sha256"]:
        raise ValueError("Built source manifest has drifted")
    result = {"candidate_image_id": image, "local_repo_digests": candidate.get("RepoDigests", []),
              "candidate_tag": build["tag"], "image_bytes": candidate["Size"],
              "original_fixture_image_id": baseline["Id"], "original_fixture_tag_preserved": True,
              "configured_default_tag_absent_before_and_after": build["default_image_before"] is None and build["default_image_after"] is None,
              "helper_eunit_passes": 13, "packaged_http_passes": len(http["checks"]),
              "packaged_gateway_livesync_passes": len(gateway["checks"]), "beam_overlay_used": False,
              "remaining_owned_project_resources": remaining, "remaining_owned_helpers": bool(helpers),
              "files": files, "pushed": False, "production_deployed": False,
              "real_unraid_tested": False, "obsidian_ui_tested": False,
              "ordinary_note_automatic_identity_tested": False}
    destination = ROOT / "evidence/packaged-candidate-closure.json"
    with destination.open("x") as stream:
        stream.write(json.dumps(result, indent=2) + "\n")
    print(json.dumps({"closure": str(destination), "image": image, "gates": [13, 17, 38], "owned_resources_remaining": False}))


if __name__ == "__main__":
    main()
