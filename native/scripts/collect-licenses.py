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


def graph(target, root_name, features=()):
    command = [
        'cargo', 'metadata', '--locked', '--offline', '--format-version', '1',
        '--manifest-path', str(NATIVE / 'Cargo.toml'), '--filter-platform', target,
    ]
    if features:
        command.extend(['--features', ','.join(features)])
    process = subprocess.run(command, check=True, stdout=subprocess.PIPE, encoding='utf-8')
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
    workspace_members = set(metadata['workspace_members'])
    return {identifier: {**packages[identifier],
                         '_workspaceMember': identifier in workspace_members}
            for identifier in seen}


def notice_files(package):
    """Use the project notice only for members of this actual workspace.

    Cargo's source=None also describes patched/vendored third-party packages.
    Their license texts must come from their own package, never from LokLM.
    """
    root = Path(package['manifest_path']).parent.resolve()
    first_party = package.get('_workspaceMember', False) and not package['source']
    if first_party:
        if not root.is_relative_to(NATIVE.resolve()):
            raise ValueError('Workspace notice requested for a package outside native')
        return 'workspace-member', [(REPO / 'LICENSE', Path('LICENSE'))]

    paths = {path for path in root.rglob('*') if path.is_file()
             and path.name.upper().startswith(PREFIXES)}
    if package['license_file']:
        paths.add(root / package['license_file'])
    result = []
    for path in sorted(paths):
        resolved = path.resolve()
        if path.is_symlink() or not resolved.is_relative_to(root):
            raise ValueError(f"External license path in {package['name']}-{package['version']}")
        result.append((path, path.relative_to(root)))
    return ('registry' if package['source'] else 'third-party-path'), result


def collect(output, *, cuda=False):
    artifact_root = (NATIVE / 'artifacts').resolve()
    output = output.resolve()
    if output.parent != artifact_root:
        raise ValueError('Output must be a new direct child of native/artifacts')
    if output.exists():
        raise ValueError('Inventory already exists; retain it and choose a new output directory')
    packages, scopes = {}, {}
    for target, root in [('x86_64-pc-windows-msvc', 'loklm-native'),
                         ('wasm32-unknown-unknown', 'loklm-ui')]:
        features = ('loklm-native/gpu-cuda',) if cuda and root == 'loklm-native' else ()
        found = graph(target, root, features)
        packages.update(found)
        for identifier in found:
            scopes.setdefault(identifier, []).append(target)
    artifact_root.mkdir(exist_ok=True)
    output.mkdir()
    report = {'schema': 1, 'scope': 'normal and build dependency closure; no dev-only edges',
              'desktopFeatures': ['gpu-cuda'] if cuda else [],
              'nativeRuntimeLibrariesIncluded': False,
              'cargoLockSha256': digest((NATIVE / 'Cargo.lock').read_bytes()),
              'reviewedForDistribution': False, 'packages': [], 'missingText': []}
    total = 0
    for identifier, package in sorted(packages.items(), key=lambda item: (item[1]['name'], item[1]['version'])):
        folder_name = f"{package['name']}-{package['version']}"
        if not re.fullmatch(r'[A-Za-z0-9_.+\-]+', folder_name):
            raise ValueError('Unsafe package path')
        provenance, paths = notice_files(package)
        texts = []
        for path, relative in paths:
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
               'declaredLicense': package['license'],
               'source': package['source'] or provenance, 'noticeProvenance': provenance,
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
    parser.add_argument('--cuda', action='store_true', help='Include the desktop CUDA feature dependency closure; no compilation')
    args = parser.parse_args()
    raise SystemExit(collect(args.output, cuda=args.cuda))
