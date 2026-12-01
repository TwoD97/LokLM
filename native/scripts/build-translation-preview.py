"""Bounded Translation tests and normal CUDA build; --plan never executes tools."""
import argparse
import json
import os
from pathlib import Path
import shutil
import sys

# --plan must not create even import-cache files. This is process-local only.
sys.dont_write_bytecode = True
from preview_validation import build_context, build_plan, run_build

ROOT = Path(__file__).resolve().parents[2]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', required=True, type=Path)
    parser.add_argument('--plan', action='store_true')
    args = parser.parse_args(argv)
    context = build_context(ROOT, os.environ, trunk=shutil.which('trunk'))
    output = args.output.absolute()
    if args.plan:
        print(json.dumps(build_plan(context, 'translation', output), indent=2))
        return 0
    return run_build(context, 'translation', output)


if __name__ == '__main__':
    raise SystemExit(main())
