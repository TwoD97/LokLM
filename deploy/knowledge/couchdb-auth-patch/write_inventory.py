"""Inventory only this isolated proposal; no runtime or external files are read."""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent
target = ROOT / "FILE_INVENTORY.json"
files = []
for path in sorted(ROOT.rglob("*")):
    if not path.is_file() or path == target:
        continue
    relative = path.relative_to(ROOT).as_posix()
    if "__pycache__" in path.parts or path.suffix == ".pyc":
        raise ValueError("Unexpected compiled Python cache in review inventory")
    data = path.read_bytes()
    files.append({"path": relative, "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()})
summary = {"scope": "new deploy/knowledge/couchdb-auth-patch directory only",
           "files_excluding_this_inventory": len(files), "bytes": sum(f["bytes"] for f in files),
           "artifacts": files,
           "sensitive_scope": "Official source/licenses, synthetic fixture reports, local image/build IDs, public certificate hashes; no generated private keys/passwords/settings/vault/transcripts",
           "binary_artifact": "evidence/production/fabric_db_meta.beam (5220 bytes) only",
           "original_files_modified": False, "commit_created": False}
target.write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
print(json.dumps({"files": len(files), "bytes": summary["bytes"], "inventory_sha256": hashlib.sha256(target.read_bytes()).hexdigest()}))
