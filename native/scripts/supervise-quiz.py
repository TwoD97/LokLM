"""Bounded synthetic Quiz native acceptance; --plan never launches the app."""
import argparse
import json
import os
from pathlib import Path
import shutil
import sys

# --plan must not create even import-cache files. This is process-local only.
sys.dont_write_bytecode = True
from preview_validation import native_phase, native_plan, run_native

ROOT = Path(__file__).resolve().parents[2]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--build', required=True, type=Path)
    parser.add_argument('--output', required=True, type=Path)
    parser.add_argument('--fixture', required=True, type=Path)
    parser.add_argument('--plan', action='store_true')
    args = parser.parse_args(argv)
    build, output = args.build.absolute(), args.output.absolute()
    phase = native_phase(ROOT, 'quiz', build, output, os.environ, node=shutil.which('node'), fixture=args.fixture.absolute())
    if args.plan:
        print(json.dumps(native_plan(phase, 'quiz', output), indent=2))
        return 0
    return run_native(phase, build, output)


if __name__ == '__main__':
    raise SystemExit(main())
