"""Source/host-YAML checks only: no Docker, TypeScript, service or dependency install."""
import json
from pathlib import Path
import re
import shlex
import unittest

import yaml

HERE = Path(__file__).resolve().parent


def stages(text):
    result = {}
    current = None
    for line in re.sub(r"\\\r?\n\s*", " ", text).splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        instruction, value = line.strip().split(None, 1)
        if instruction == "FROM":
            parent, marker, name = value.split()
            if marker != "AS" or name in result:
                raise ValueError("unexpected stage declaration")
            current = result[name] = {"parent": parent, "instructions": []}
        else:
            current["instructions"].append((instruction, value))
    return result


def dependencies(graph, name):
    found = {name}
    stage = graph[name]
    targets = [stage["parent"]]
    targets += [shlex.split(v)[0].split("=", 1)[1]
                for k, v in stage["instructions"] if k == "COPY" and v.startswith("--from=")]
    for target in targets:
        if target in graph:
            found |= dependencies(graph, target)
    return found


class DeploymentSources(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.docker = (HERE / "LiveSync.Dockerfile").read_text()
        cls.graph = stages(cls.docker)
        cls.base = yaml.safe_load((HERE / "compose.yaml").read_text())
        cls.overlay_text = (HERE / "compose.note-owner.yaml").read_text()
        cls.overlay = yaml.safe_load(cls.overlay_text)

    def test_default_buildkit_graph_excludes_owner_and_retains_pins(self):
        self.assertEqual(list(self.graph)[-1], "baseline")
        self.assertEqual(dependencies(self.graph, "baseline"), {"baseline", "runtime-base", "build"})
        expected = "node:22-slim@sha256:e9f565d32859f0cbfb52125eafe8be39390f24dac302dc3cdf566e8ba3ab21ee"
        self.assertEqual(self.graph["build"]["parent"], expected)
        self.assertEqual(self.graph["runtime-base"]["parent"], expected)
        runs = [v for k, v in self.graph["build"]["instructions"] if k == "RUN"]
        commands = "\n".join(runs)
        self.assertIn("5b57324bc72a6c7a330c280b876ae9c6f8e83221", commands)
        self.assertIn("npm ci --legacy-peer-deps --no-audit --no-fund && npm run build -w self-hosted-livesync-cli", runs)
        self.assertNotIn("owner", commands)

    def test_explicit_owner_patch_then_typecheck_then_bundle(self):
        self.assertEqual(self.graph["note-owner-build"]["parent"], "build")
        runs = [v for k, v in self.graph["note-owner-build"]["instructions"] if k == "RUN"]
        self.assertEqual(runs, ["python3 /owner-patch/apply.py /src --check && python3 /owner-patch/apply.py /src",
                               "npm run check -w self-hosted-livesync-cli && npm run build -w self-hosted-livesync-cli"])
        self.assertEqual(dependencies(self.graph, "note-owner"), {"note-owner", "note-owner-build", "build", "runtime-base"})

    def test_baseline_runtime_uses_original_build_outputs_and_start(self):
        copies = [v for k, v in self.graph["baseline"]["instructions"] if k == "COPY"]
        self.assertEqual(copies, ["--from=build /src/node_modules ./node_modules",
                                 "--from=build /src/src/apps/cli/dist ./dist", "--from=build /src/LICENSE ./LIVESYNC-LICENSE"])
        config = dict(self.graph["runtime-base"]["instructions"])
        self.assertEqual(config["USER"], "1000:1000")
        self.assertEqual(config["WORKDIR"], "/app")
        self.assertEqual(json.loads(config["ENTRYPOINT"]), ["node", "/app/dist/index.cjs", "/state", "--settings", "/state/settings.json", "--vault", "/vault"])
        self.assertEqual(json.loads(config["CMD"]), ["daemon"])

    def test_explicit_runtime_copy_closes_relative_module_dependencies(self):
        copied = set()
        for kind, value in self.graph["note-owner"]["instructions"]:
            if kind != "COPY" or value.startswith("--from="):
                continue
            *sources, destination = shlex.split(value)
            for source in sources:
                self.assertEqual(destination, "/app/" + Path(source).parent.name + "/")
                self.assertNotIn("test", source)
                self.assertNotIn("*", source)
                self.assertTrue((HERE / source).is_file())
                copied.add((HERE / source).resolve())
        self.assertEqual(len(copied), 16)
        for source in copied:
            if source.suffix != ".mjs":
                continue
            for relative in re.findall(r"(?:from\s*|import\s*)['\"](\.[^'\"]+)['\"]", source.read_text()):
                self.assertIn((source.parent / relative).resolve(), copied, (source.name, relative))
        provenance = HERE / "note-identity/yaml-provenance.json"
        self.assertIn(provenance.resolve(), copied)
        pinned = json.loads(provenance.read_text())
        self.assertEqual(pinned["package"], "yaml")
        self.assertTrue(pinned["files"])
        self.assertIn("package.json", pinned["files"])
        self.assertIn("dist/index.js", pinned["files"])
        self.assertTrue(all(re.fullmatch(r"[0-9a-f]{64}", h) for h in pinned["files"].values()))

    def test_overlay_changes_only_explicit_livesync_target_policy_and_socket(self):
        self.assertEqual(set(self.overlay), {"services"})
        self.assertEqual(set(self.overlay["services"]), {"livesync"})
        service = self.overlay["services"]["livesync"]
        self.assertEqual(set(service), {"build", "image", "user", "environment", "tmpfs"})
        self.assertEqual(service["build"], {"target": "note-owner"})
        self.assertEqual(service["image"], "loklm-livesync:1.0.51-note-owner")
        env = service["environment"]
        self.assertEqual(env["LOKLM_NOTE_OWNER_ENABLED"], "1")
        for key in ["LOKLM_NOTE_OWNER_AUTHORITY", "LOKLM_NOTE_OWNER_FUTURE_ARRIVALS"]:
            self.assertTrue(env[key].startswith("${" + key + ":?"))
        self.assertEqual(set(env), {"LOKLM_NOTE_OWNER_ENABLED", "LOKLM_NOTE_OWNER_AUTHORITY", "LOKLM_NOTE_OWNER_FUTURE_ARRIVALS"})

    def test_socket_user_options_match_default_and_custom_service_user(self):
        for uid, gid in [("1000", "1000"), ("1234", "4321")]:
            text = self.overlay_text.replace("${LOKLM_UID:-1000}", uid).replace("${LOKLM_GID:-1000}", gid)
            service = yaml.safe_load(text)["services"]["livesync"]
            self.assertEqual(service["user"], uid + ":" + gid)
            mount, options = service["tmpfs"][0].split(":", 1)
            self.assertEqual(mount, "/run/loklm-note-owner")
            self.assertEqual(set(options.split(",")), {"rw", "noexec", "nosuid", "nodev", "size=1m", "mode=0700", "uid=" + uid, "gid=" + gid})

    def test_base_compose_remains_unmodified_disabled_policy(self):
        service = self.base["services"]["livesync"]
        self.assertNotIn("target", service["build"])
        self.assertEqual(service["image"], "loklm-livesync:1.0.51")
        self.assertNotIn("environment", service)
        self.assertNotIn("ports", service)
        self.assertTrue(service["read_only"])
        self.assertEqual(service["tmpfs"], ["/tmp:size=128m,mode=1777"])
        # These are separate source assertions, NOT proof of Compose merge semantics.

    def test_shim_keeps_disabled_import_boundary_and_fixed_module_path(self):
        shim = (HERE / "note-owner-cli-patch/NoteOwner.ts").read_text()
        self.assertLess(shim.index('if (enabled === undefined || enabled === "0") return;'), shim.index("await import(moduleUrl)"))
        self.assertIn('pathToFileURL("/app/note-owner/daemon.mjs")', shim)
        self.assertIn('!["0", "1"].includes(arrivals ?? "")', shim)


if __name__ == "__main__":
    unittest.main()
