"""Collect cached dependency notices without builds, downloads or model access.

The manifest distinguishes collected text from an actual distribution review.
Includes normal and build dependencies for Windows desktop and the WASM UI;
this conservative inventory can include build-only/target-conditional notices.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

NATIVE = Path(__file__).resolve().parents[1]
REPO = NATIVE.parent
PREFIXES = ('LICENSE', 'LICENCE', 'COPYING', 'NOTICE', 'UNLICENSE', 'COPYRIGHT')
MAX_FILE = 2 * 1024 * 1024
MAX_TOTAL = 64 * 1024 * 1024


def digest(data):
    return hashlib.sha256(data).hexdigest()


def graph(target, root_name):
    process = subprocess.run([
        'cargo', 'metadata', '--locked', '--offline', '--format-version', '1',
        '--manifest-path', str(NATIVE / 'Cargo.toml'), '--filter-platform', target,
    ], check=True, stdout=subprocess.PIPE, encoding='utf-8')
    metadata = json.loads(process.stdout)
    packages = {item['id']: item for item in metadata['packages']}
    nodes = {item['id']: item for item in metadata['resolve']['nodes']}
    roots = [item['id'] for item in packages.values() if item['name'] == root_name]
    if len(roots) != 1:
        raise ValueError(f'Expected exactly one {root_name} package')
    pending, seen = list(roots), set()
    while pending:
        identifier = pending.pop()
        if identifier in seen:
            continue
        seen.add(identifier)
        pending.extend(dep['pkg'] for dep in nodes[identifier]['deps']
                       if any(kind['kind'] != 'dev' for kind in dep['dep_kinds']))
    return {identifier: packages[identifier] for identifier in seen}


def collect(output):
    artifact_root = (NATIVE / 'artifacts').resolve()
    output = output.resolve()
    if output.parent != artifact_root:
        raise ValueError('Output must be a new direct child of native/artifacts')
    if output.exists():
        raise ValueError('Inventory already exists; retain it and choose a new output directory')
    packages, scopes = {}, {}
    for target, root in [('x86_64-pc-windows-msvc', 'loklm-native'),
                         ('wasm32-unknown-unknown', 'loklm-ui')]:
        found = graph(target, root)
        packages.update(found)
        for identifier in found:
            scopes.setdefault(identifier, []).append(target)
    artifact_root.mkdir(exist_ok=True)
    output.mkdir()
    report = {'schema': 1, 'scope': 'normal and build dependency closure; no dev-only edges',
              'cargoLockSha256': digest((NATIVE / 'Cargo.lock').read_bytes()),
              'reviewedForDistribution': False, 'packages': [], 'missingText': []}
    total = 0
    for identifier, package in sorted(packages.items(), key=lambda item: (item[1]['name'], item[1]['version'])):
        folder_name = f"{package['name']}-{package['version']}"
        if not re.fullmatch(r'[A-Za-z0-9_.+\-]+', folder_name):
            raise ValueError('Unsafe package path')
        root = Path(package['manifest_path']).parent.resolve()
        paths = {path for path in root.rglob('*') if path.is_file()
                 and path.name.upper().startswith(PREFIXES)} if package['source'] else set()
        if package['license_file']:
            paths.add(root / package['license_file'])
        texts = []
        if package['source'] is None:
            paths = {REPO / 'LICENSE'}
        for path in sorted(paths):
            resolved = path.resolve()
            if path.is_symlink() or (package['source'] and not resolved.is_relative_to(root)):
                raise ValueError(f'External license path in {folder_name}')
            relative = path.relative_to(root) if package['source'] else Path('LICENSE')
            size = path.stat().st_size
            if size > MAX_FILE or total + size > MAX_TOTAL:
                raise ValueError('License inventory exceeds bounded copy budget')
            data = path.read_bytes()
            destination = output / folder_name / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(data)
            total += len(data)
            texts.append({'path': destination.relative_to(output).as_posix(),
                          'bytes': len(data), 'sha256': digest(data)})
        row = {'name': package['name'], 'version': package['version'],
               'declaredLicense': package['license'], 'source': package['source'] or 'workspace',
               'scopes': scopes[identifier], 'texts': texts}
        report['packages'].append(row)
        if not texts:
            report['missingText'].append({'name': package['name'], 'version': package['version'],
                                          'declaredLicense': package['license']})
    report['packageCount'] = len(packages)
    report['copiedBytes'] = total
    report['allPackagesHaveSomeText'] = not report['missingText']
    report['limits'] = ['Presence of some license text is not a complete embedded-vendor license review.',
                        'System WebView2 and separately supplied model weights are not Rust packages.',
                        'Local SQLite3MC and project notices are separate installer resources.']
    (output / 'manifest.json').write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    print(json.dumps({'output': str(output), 'packages': len(packages), 'copiedBytes': total,
                      'missingText': report['missingText'], 'reviewedForDistribution': False}, indent=2))
    return 0 if not report['missingText'] else 2


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=NATIVE / 'artifacts/license-inventory')
    args = parser.parse_args()
    raise SystemExit(collect(args.output))
