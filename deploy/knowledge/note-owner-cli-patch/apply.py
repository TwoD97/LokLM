"""Exact pinned source patch, never invoked implicitly; no dependency/network operations."""
import argparse
import hashlib
from pathlib import Path

PINNED = {
    "src/apps/cli/serviceModules/CLIServiceModules.ts": "bc2cf6ff474f78e268248463a800056a111cc08fabb3c69f8493e6267b370eeb",
    "src/apps/cli/commands/runCommand.ts": "c7754e40a05967211c00e14699e1c94e1cd33a780c49c9721a17cd967d020e10",
}


def once(source, old, new):
    if source.count(old) != 1:
        raise ValueError("pinned hook anchor changed")
    return source.replace(old, new, 1)


def planned(root):
    inputs = {}
    for relative, expected in PINNED.items():
        raw = (root / relative).read_bytes()
        if hashlib.sha256(raw).hexdigest() != expected:
            raise ValueError(f"pinned source mismatch: {relative}")
        inputs[relative] = raw.decode("utf-8")
    composition = inputs["src/apps/cli/serviceModules/CLIServiceModules.ts"]
    composition = 'import { registerNoteOwnerBinding } from "../NoteOwner";\n' + composition
    composition = once(composition,
        "    const { fileHandler, rebuilder } = composeSharedServiceModules(services, databaseFileAccess, storageAccess);\n",
        "    const { fileHandler, rebuilder } = composeSharedServiceModules(services, databaseFileAccess, storageAccess);\n"
        "    registerNoteOwnerBinding(core, services, { fileHandler, rebuilder, databaseFileAccess, storageAccess }, vaultAccess, basePath);\n")
    command = 'import { startNoteOwnerAfterInitialSync } from "../NoteOwner";\n' + inputs["src/apps/cli/commands/runCommand.ts"]
    command = once(command, "        return true;\n    }\n\n    if (options.command === \"sync\")",
        "        await startNoteOwnerAfterInitialSync(core);\n        return true;\n    }\n\n    if (options.command === \"sync\")")
    target = root / "src/apps/cli/NoteOwner.ts"
    if target.exists():
        raise ValueError("owner shim target already exists")
    return {"src/apps/cli/serviceModules/CLIServiceModules.ts": composition.encode(),
            "src/apps/cli/commands/runCommand.ts": command.encode(),
            "src/apps/cli/NoteOwner.ts": Path(__file__).with_name("NoteOwner.ts").read_bytes()}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    changes = planned(args.root.resolve())  # Verify every input/anchor before any write.
    if not args.check:
        for relative, value in changes.items():
            (args.root / relative).write_bytes(value)
    print("verified owner hook: 2 exact pinned files, 1 new shim; " + ("no writes" if args.check else "applied"))


if __name__ == "__main__":
    main()
