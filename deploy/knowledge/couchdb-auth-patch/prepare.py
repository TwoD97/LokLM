"""Offline, source-only patch generator; --write touches this directory only."""
from __future__ import annotations

import argparse
import difflib
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent
REVISION = "11f0d36438afef9f2d30b4192d709feed908046e"
FABRIC = "src/fabric/src/fabric_db_meta.erl"
HTTP = "src/chttpd/test/eunit/chttpd_security_tests.erl"


def replace_once(source: str, before: str, after: str) -> str:
    if source.count(before) != 1:
        raise ValueError(f"Expected exactly one source anchor: {before[:80]!r}")
    return source.replace(before, after, 1)


def fabric_patch(source: str) -> str:
    source = replace_once(source, "    num_workers\n}).", "    num_workers,\n    security_denials = []\n}).")
    source = replace_once(source, """        {ok, #acc{finished = Finished}} ->
            case check_sec_set(length(Workers), Finished) of
                ok -> ok;
                Error -> Error
            end;""", """        {ok, Result} ->
            security_set_result(Result);""")
    source = replace_once(source, """    couch_log:error("Failed to set security object on ~p :: ~p", [Dst, Error]),
    NewAcc = Acc#acc{workers = (Acc#acc.workers -- [W])},""", """    couch_log:error("Failed to set security object on ~p :: ~p", [Dst, Error]),
    Denials = record_security_denial(Error, W, Acc#acc.security_denials),
    NewAcc = Acc#acc{workers = (Acc#acc.workers -- [W]), security_denials = Denials},""")
    source = replace_once(source, "\ncheck_sec_set(NumWorkers, SetWorkers) ->", """
% Preserve a unanimous authorization denial, not a missing or mixed quorum.
% Count each worker once; duplicate replies cannot manufacture unanimity.
record_security_denial({Kind, Reason} = Error, W, Denials) when
    (Kind =:= forbidden orelse Kind =:= unauthorized), is_binary(Reason)
->
    lists:keystore(W, 1, Denials, {W, Error});
record_security_denial(_, _, Denials) ->
    Denials.

security_set_result(#acc{num_workers = N, finished = Finished} = Acc) ->
    case check_sec_set(N, Finished) of
        {error, no_majority} = Error ->
            unanimous_security_denial(Acc, Error);
        Result ->
            Result
    end.

unanimous_security_denial(#acc{num_workers = N, finished = [], security_denials = Ds}, Error) when
    N > 0, length(Ds) =:= N
->
    case lists:usort([D || {_, D} <- Ds]) of
        [Denial] -> Denial;
        _ -> Error
    end;
unanimous_security_denial(_, Error) ->
    Error.

check_sec_set(NumWorkers, SetWorkers) ->""")
    return source + (ROOT / "tests/fabric_denial_tests.erl.inc").read_text(encoding="utf-8")


def http_patch(source: str) -> str:
    source = replace_once(source, "                    fun should_disallow_db_member_purged_infos_limit/1\n", """                    fun should_disallow_db_member_purged_infos_limit/1,
                    fun should_deny_member_security_update/1,
                    fun should_deny_anonymous_security_update/1,
                    fun should_allow_server_admin_security_update/1,
                    fun should_allow_named_db_admin_security_update/1,
                    fun should_allow_role_db_admin_security_update/1
""")
    return source + (ROOT / "tests/http_security_tests.erl.inc").read_text(encoding="utf-8")


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    pin = json.loads((ROOT / "source-pin.json").read_text(encoding="utf-8"))
    for path, digest in pin["sha256"].items():
        if sha((ROOT / "upstream" / path).read_bytes()) != digest:
            raise ValueError(f"Upstream source hash mismatch: {path}")
    outputs: dict[str, bytes] = {}
    diff = []
    changes = []
    for path, transform in [(FABRIC, fabric_patch), (HTTP, http_patch)]:
        raw = (ROOT / "upstream" / path).read_bytes()
        original = raw.decode("utf-8")
        patched = transform(original)
        data = patched.encode("utf-8")
        outputs[f"patched/{path}"] = data
        diff.extend(difflib.unified_diff(original.splitlines(True), patched.splitlines(True),
                                         fromfile=f"a/{path}", tofile=f"b/{path}"))
        changes.append({"path": path, "original_sha256": sha(raw), "patched_sha256": sha(data)})
    patch = "".join(diff).encode("utf-8")
    outputs["security-denial.patch"] = patch
    manifest = {"revision": REVISION, "patch_sha256": sha(patch), "files": changes,
                "runtime_status": "UNCOMPILED_UNRUN", "production_image_changed": False}
    outputs["patch-manifest.json"] = (json.dumps(manifest, indent=2) + "\n").encode()
    for relative, data in outputs.items():
        dest = ROOT / relative
        if args.write:
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)
        elif not dest.exists() or dest.read_bytes() != data:
            raise ValueError(f"Generated artifact differs: {relative}; review before --write")
    print(json.dumps({"mode": "write" if args.write else "verify", "patch_sha256": sha(patch),
                      "verified_original_files": len(pin["sha256"]), "outputs": len(outputs),
                      "runtime_tests_executed": 0}))


if __name__ == "__main__":
    main()
