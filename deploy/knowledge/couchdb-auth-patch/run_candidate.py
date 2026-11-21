"""Explicit bounded, isolated cached-image compiler and helper gate. No service startup."""
import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
import urllib.request
import uuid

ROOT = Path(__file__).resolve().parent
IMAGE = "sha256:4018c37018bd1308562e6e85d3d3be2ecb7da764420daaa03d4043f5f664fdb9"
OTP = "f607645b971572b03f9f45551b1804f41fac8fa7"
LABEL = "org.loklm.couchdb-auth-compile"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    args = parser.parse_args()
    if not args.run:
        print("Use --run only in the explicit bounded compiler slot")
        return
    if os.name != "posix":
        raise SystemExit("Linux/WSL required")
    deadline = time.monotonic() + 480
    task = "loklm-auth-compile-" + uuid.uuid4().hex
    output = Path(tempfile.mkdtemp(prefix=task + "-"))
    evidence = ROOT / "evidence"
    evidence.mkdir(exist_ok=True)
    record = evidence / (task + ".json")
    report = {"task": task, "image": IMAGE, "output": str(output), "stages": [], "cleanup": [],
              "started_utc": datetime.now(timezone.utc).isoformat(), "service_started": False}
    env = {k: v for k, v in os.environ.items() if not k.startswith(("DOCKER_", "COMPOSE_"))}

    def docker(*parts, timeout=120, check=True):
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise TimeoutError("Compiler gate deadline")
        result = subprocess.run(["docker", "--host", "unix:///var/run/docker.sock", *parts],
                                env=env, capture_output=True, timeout=min(timeout, remaining))
        if check and result.returncode:
            raise RuntimeError("Docker metadata or cleanup failed")
        return result

    def execute(stage, erlang):
        name = task + "-" + stage
        shell = ('export ROOTDIR=/opt/couchdb BINDIR=/opt/couchdb/erts-14.2.5.9/bin EMU=beam PROGNAME=erl; '
                 'exec "$BINDIR/erlexec" +S 2:2 +SDcpu 1 +SDio 1 +A 1 '
                 '-boot "$ROOTDIR/releases/start_clean" -noshell -noinput -eval "$1"')
        stage_record = {"name": stage}
        report["stages"].append(stage_record)
        try:
            result = docker("run", "--pull=never", "--name", name, "--label", LABEL + "=" + task,
                            "--network", "none", "--cpus", "2", "--memory", "1g", "--pids-limit", "128",
                            "--read-only", "--tmpfs", "/opt/couchdb/data", "--tmpfs", "/tmp",
                            "--mount", f"type=bind,source={ROOT},target=/candidate,readonly",
                            "--mount", f"type=bind,source={output},target=/output",
                            "--user", "0:0", "--entrypoint", "/bin/sh", IMAGE,
                            "-c", shell, "compiler", erlang, timeout=180, check=False)
            stage_record.update(exit_code=result.returncode,
                                stdout=result.stdout.decode("utf-8", errors="replace"),
                                stderr=result.stderr.decode("utf-8", errors="replace"))
            if result.returncode:
                raise RuntimeError(f"First unexpected failure in {stage}; stopped")
        finally:
            inspected = docker("inspect", name, timeout=10, check=False)
            if inspected.returncode == 0:
                info = json.loads(inspected.stdout)[0]
                if (info["Name"] != "/" + name or info["Image"] != IMAGE
                        or info["Config"]["Labels"].get(LABEL) != task):
                    raise RuntimeError("Compiler cleanup identity mismatch")
                removed = docker("rm", "--force", info["Id"], timeout=10, check=False)
                report["cleanup"].append({"name": name, "removed": removed.returncode == 0})

    try:
        pin = json.loads((ROOT / "patch-manifest.json").read_text())
        source = ROOT / "patched/src/fabric/src/fabric_db_meta.erl"
        expected = next(x["patched_sha256"] for x in pin["files"] if x["path"].endswith("fabric_db_meta.erl"))
        if hashlib.sha256(source.read_bytes()).hexdigest() != expected:
            raise ValueError("Candidate source mismatch")
        report["source_sha256"] = expected
        execute("production", '''
            false = lists:keymember(couch, 1, application:which_applications()),
            io:format("OTP=~p COMPILER=~p EUNIT=~p ASSERT=~p~n", [erlang:system_info(otp_release),
                code:which(compile), code:lib_dir(eunit), filelib:is_file("/opt/couchdb/lib/stdlib-5.2.3.3/include/assert.hrl")]),
            {ok, fabric_db_meta, Beam, []} = compile:file("/candidate/patched/src/fabric/src/fabric_db_meta.erl",
                [binary, return_errors, return_warnings, warnings_as_errors]),
            {ok, Out} = file:open("/output/fabric_db_meta.beam", [write, binary, exclusive]),
            ok = file:write(Out, Beam), ok = file:close(Out),
            {ok, {fabric_db_meta, [{exports, Exports}]}} = beam_lib:chunks(Beam, [exports]),
            io:format("EXPORTS=~p~n", [Exports]), halt(0).
        ''')
        beam = output / "fabric_db_meta.beam"
        report["beam_sha256"] = hashlib.sha256(beam.read_bytes()).hexdigest()
        report["beam_bytes"] = beam.stat().st_size
        # Matching, isolated EUnit source. No system OTP/package install.
        deps = output / "eunit-2.9"
        (deps / "src").mkdir(parents=True)
        (deps / "include").mkdir()
        (deps / "ebin").mkdir()
        sources = ["eunit", "eunit_autoexport", "eunit_data", "eunit_lib", "eunit_listener",
                   "eunit_proc", "eunit_serial", "eunit_server", "eunit_striptests", "eunit_surefire",
                   "eunit_test", "eunit_tests", "eunit_tty"]
        paths = ["lib/eunit/src/" + name + ".erl" for name in sources]
        paths += ["lib/eunit/src/eunit_internal.hrl", "lib/eunit/include/eunit.hrl",
                  "lib/eunit/src/eunit.app.src", "lib/eunit/vsn.mk", "LICENSE.txt"]
        report["test_dependencies"] = {"otp_commit": OTP, "files": []}
        for relative in paths:
            if time.monotonic() >= deadline:
                raise TimeoutError("Source fetch deadline")
            url = f"https://raw.githubusercontent.com/erlang/otp/{OTP}/{relative}"
            with urllib.request.urlopen(url, timeout=15) as response:
                data = response.read(1024 * 1024)
            if relative.startswith("lib/eunit/src/"):
                dest = deps / "src" / Path(relative).name
            elif relative.startswith("lib/eunit/include/"):
                dest = deps / "include" / Path(relative).name
            else:
                dest = deps / Path(relative).name
            dest.write_bytes(data)
            report["test_dependencies"]["files"].append({"url": url, "path": str(dest.relative_to(output)),
                                                        "sha256": hashlib.sha256(data).hexdigest(), "bytes": len(data)})
        app = (deps / "src/eunit.app.src").read_text().replace('"%VSN%"', '"2.9"')
        (deps / "ebin/eunit.app").write_text(app)
        (output / "test").mkdir()
        execute("eunit", '''
            false = lists:keymember(couch, 1, application:which_applications()),
            true = filelib:is_file("/opt/couchdb/lib/stdlib-5.2.3.3/include/assert.hrl"),
            true = code:add_patha("/output/eunit-2.9/ebin"),
            Options = [return_errors, return_warnings, {d, 'NOTEST'}, {i, "/output/eunit-2.9/include"},
                       {outdir, "/output/eunit-2.9/ebin"}],
            Files = ["/output/eunit-2.9/src/eunit_autoexport.erl", "/output/eunit-2.9/src/eunit_striptests.erl"] ++
                (filelib:wildcard("/output/eunit-2.9/src/*.erl") --
                 ["/output/eunit-2.9/src/eunit_autoexport.erl", "/output/eunit-2.9/src/eunit_striptests.erl"]),
            lists:foreach(fun(F) -> case compile:file(F, Options) of
                {ok, _, []} -> ok;
                {ok, _, Warnings} -> io:format("DEPENDENCY_WARNINGS=~p~n", [Warnings]);
                Other -> io:format("DEPENDENCY_COMPILE=~p~n", [Other]), halt(2)
            end end, Files),
            {ok, fabric_db_meta, []} = compile:file("/candidate/patched/src/fabric/src/fabric_db_meta.erl",
                [return_errors, return_warnings, warnings_as_errors, {d, 'TEST'}, {outdir, "/output/test"}]),
            {module, fabric_db_meta} = code:load_abs("/output/test/fabric_db_meta"),
            ok = eunit:test(fabric_db_meta, [verbose]), halt(0).
        ''')
        report["accepted"] = True
    except Exception as error:
        report["accepted"] = False
        report["failure"] = {"type": type(error).__name__, "message": str(error)}
    finally:
        report["finished_utc"] = datetime.now(timezone.utc).isoformat()
        record.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({"report": str(record), "accepted": report.get("accepted", False),
                      "output": str(output), "cleanup": report["cleanup"]}))
    return 0 if report.get("accepted") else 1


if __name__ == "__main__":
    raise SystemExit(main())
