"""Stage the accepted Windows CUDA preview without building or launching it.

Local testing only. This does not authorize public redistribution, establish
installer acceptance, or turn a build for one GPU architecture into a universal
binary. Every supplied payload is copied exclusively and verified afterwards.
"""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import shutil
import stat

ROOT = Path(__file__).resolve().parents[2]
DLLS = {'cublas64_13.dll', 'cublaslt64_13.dll', 'msvcp140.dll',
        'vcruntime140.dll', 'vcruntime140_1.dll'}
RESERVED = {'con', 'prn', 'aux', 'nul', *(f'com{i}' for i in range(1, 10)),
            *(f'lpt{i}' for i in range(1, 10))}


def sha(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def local_path(path):
    path = Path(path).absolute()
    if str(path).startswith('\\\\'):
        raise ValueError('Network paths are not admitted')
    for part in (path, *path.parents):
        if part.exists() or part.is_symlink():
            info = part.lstat()
            if stat.S_ISLNK(info.st_mode) or getattr(info, 'st_file_attributes', 0) & 0x400:
                raise ValueError(f'Reparse path not admitted: {part}')
    return path


def destination(name):
    if not isinstance(name, str) or '\\' in name or ':' in name:
        raise ValueError('Invalid destination')
    path = PurePosixPath(name)
    if path.is_absolute() or not path.parts or path.as_posix() != name:
        raise ValueError('Destination must be a canonical relative path')
    for part in path.parts:
        if part in ('.', '..') or part.rstrip(' .') != part or part.split('.')[0].lower() in RESERVED:
            raise ValueError('Unsafe destination component')
    return path


def verify(row, root=ROOT):
    path = Path(row['path'])
    path = local_path(path if path.is_absolute() else root / path)
    expected = row['sha256']
    if not re.fullmatch('[a-f0-9]{64}', expected) or row['bytes'] <= 0:
        raise ValueError('Invalid file admission')
    if not path.is_file() or path.stat().st_size != row['bytes'] or sha(path) != expected:
        raise ValueError(f'Input differs from admission: {path}')
    return path


def read_record(row, root):
    return json.loads(verify(row, root).read_text(encoding='utf-8-sig'))


def plan(manifest, root=ROOT):
    if manifest['schema'] != 1 or manifest['purpose'] != 'local-cuda-preview':
        raise ValueError('Only the local CUDA preview policy is admitted')
    accepted = read_record(manifest['acceptance'], root)
    build = read_record(manifest['build'], root)
    admission = read_record(manifest['admission'], root)
    if (accepted.get('accepted') is not True or build.get('state') != 'complete'
            or build.get('exit_code') != 0 or build.get('owned_active_processes') != 0
            or build.get('normal_executable') is not True or build.get('features') != ['gpu-cuda']
            or not all(build.get(k) is True for k in ('source_unchanged', 'dist_unchanged', 'historical_artifacts_unchanged'))):
        raise ValueError('An accepted normal CUDA executable is required')
    if build['admission_sha256'] != manifest['admission']['sha256']:
        raise ValueError('Build source admission mismatch')
    if build['preserved_executable'] != accepted['normal']:
        raise ValueError('Build and runtime evidence disagree')
    architecture = build['environment_overrides']['CMAKE_CUDA_ARCHITECTURES']
    if architecture != manifest['cuda_architectures']:
        raise ValueError('CUDA architecture must match the actual build')
    for row in admission['source_files'] + admission['dist_files']:
        verify(row, root)
    inventory = read_record(manifest['inventory'], root)
    lock = [r for r in admission['source_files'] if r['path'] == 'native/Cargo.lock']
    if (len(lock) != 1 or inventory['cargoLockSha256'] != lock[0]['sha256']
            or inventory.get('desktopFeatures') != ['gpu-cuda']):
        raise ValueError('CUDA notice graph does not match the accepted lock/features')
    payload = list(manifest['payload'])
    names = [destination(r['destination']).as_posix().lower() for r in payload]
    if len(names) != len(set(names)) or 'package-report.json' in names:
        raise ValueError('Duplicate or reserved destination')
    binaries = {n for n in names if n.endswith(('.exe', '.dll'))}
    if binaries != DLLS | {'loklm-native.exe'}:
        raise ValueError('Only the exact application and admitted CUDA/CRT DLL set may be staged')
    executable = [r for r in payload if r['destination'].lower() == 'loklm-native.exe'][0]
    if {k: executable[k] for k in ('path', 'bytes', 'sha256')} != accepted['normal']:
        raise ValueError('Payload is not the accepted normal executable')
    pe_review = read_record(manifest['pe_review'], root)
    reviewed = {r['file']['destination'].lower(): r['file'] for r in pe_review['files']}
    if len(reviewed) != len(pe_review['files']) or set(reviewed) != binaries:
        raise ValueError('PE dependency review does not cover the binary payload')
    for row in payload:
        key = row['destination'].lower()
        if key in binaries and reviewed[key] != row:
            raise ValueError('PE review describes different runtime files')
    inventory_path = verify(manifest['inventory'], root)
    embedded = inventory.get('embeddedAssets', [])
    eld = root / 'native/crates/core/vendor/eld-original/PROVENANCE.json'
    if eld.exists():
        notices = [asset for asset in embedded if asset.get('name') == 'eld' and asset.get('version') == '2.0.3']
        if len(notices) != 1:
            raise ValueError('Embedded ELD notices are missing from the package inventory')
        names = {PurePosixPath(row['path']).name for row in notices[0]['texts']}
        if not {'LICENSE', 'PROVENANCE.json', 'LOKLM-CHANGES.txt'} <= names:
            raise ValueError('Embedded ELD notice set is incomplete')
    for package in [*inventory['packages'], *embedded]:
        for notice in package['texts']:
            rel = destination(notice['path'])
            payload.append({**notice, 'path': str(inventory_path.parent / str(rel)),
                            'destination': 'licenses/dependencies/' + str(rel)})
    payload.append({**manifest['inventory'], 'destination': 'licenses/dependencies/manifest.json'})
    payload.append({**manifest['pe_review'], 'destination': 'evidence/pe-imports.json'})
    seen = set()
    prepared = []
    for row in payload:
        target = destination(row['destination'])
        key = str(target).lower()
        if key in seen:
            raise ValueError('Duplicate notice/payload destination')
        seen.add(key)
        prepared.append((verify(row, root), target, row))
    if sum(r['bytes'] for _, _, r in prepared) > 1024 * 1024 * 1024:
        raise ValueError('Preview exceeds the one GiB package budget')
    required = {'licenses/nvidia-eula.txt', 'licenses/nvidia-license.txt',
                'licenses/loklm-license.txt', 'readme.txt'}
    if not required <= seen:
        raise ValueError('Required notices/instructions are missing')
    return prepared, inventory


def stage(manifest_path, output, *, validate_only=False, root=ROOT):
    manifest_path = local_path(manifest_path)
    manifest_sha = sha(manifest_path)
    manifest = json.loads(manifest_path.read_text(encoding='utf-8-sig'))
    prepared, inventory = plan(manifest, root)
    output = local_path(output)
    if output.exists():
        raise ValueError('Destination exists; preserve it and use a new folder')
    report = {'schema': 1, 'state': 'validated', 'manifest_sha256': manifest_sha,
              'cuda_architectures': manifest['cuda_architectures'],
              'normal_executable_sha256': next(r['sha256'] for r in manifest['payload']
                                              if r['destination'].lower() == 'loklm-native.exe'),
              'public_distribution_ready': False, 'runtime_tested_from_package': False,
              'installer_tested': False, 'missing_notice_count': len(inventory['missingText']),
              'files': [{'path': str(rel), 'bytes': row['bytes'], 'sha256': row['sha256']}
                        for _, rel, row in prepared]}
    if validate_only:
        return report
    output.parent.mkdir(parents=True, exist_ok=True)
    output.mkdir()  # Exclusive creation: never replace a user's previous package.
    for source, relative, row in prepared:
        target = output / str(relative)
        target.parent.mkdir(parents=True, exist_ok=True)
        with source.open('rb') as source_file, target.open('xb') as destination_file:
            shutil.copyfileobj(source_file, destination_file, 1024 * 1024)
        verify({**row, 'path': str(target)}, root)
    if sha(manifest_path) != manifest_sha:
        raise ValueError('Manifest changed during copy')
    report['state'] = 'staged'
    (output / 'package-report.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    return report


def verify_package(manifest_path, output, *, root=ROOT):
    manifest_path = local_path(manifest_path)
    prepared, _ = plan(json.loads(manifest_path.read_text(encoding='utf-8-sig')), root)
    output = local_path(output)
    report = json.loads((output / 'package-report.json').read_text())
    expected = [{'path': str(rel), 'bytes': row['bytes'], 'sha256': row['sha256']}
                for _, rel, row in prepared]
    if report['state'] != 'staged' or report['manifest_sha256'] != sha(manifest_path) or report['files'] != expected:
        raise ValueError('Package report differs from admission')
    actual = set()
    for path in output.rglob('*'):
        local_path(path)
        if path.is_file():
            actual.add(path.relative_to(output).as_posix())
    if actual != {r['path'] for r in expected} | {'package-report.json'}:
        raise ValueError('Package has unexpected or missing files')
    for row in expected:
        verify(row, output)
    return report


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--manifest', required=True, type=Path)
    parser.add_argument('--output', required=True, type=Path)
    parser.add_argument('--validate-only', action='store_true')
    parser.add_argument('--verify-package', action='store_true')
    args = parser.parse_args()
    if args.verify_package and args.validate_only:
        parser.error('Choose validation or existing-package verification')
    result = (verify_package(args.manifest, args.output) if args.verify_package else
              stage(args.manifest, args.output, validate_only=args.validate_only))
    print(json.dumps({k: v for k, v in result.items() if k != 'files'}, indent=2))
