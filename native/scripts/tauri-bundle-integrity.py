"""Admit only Tauri's exact manifest normalization and NSIS bundle marker."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil

OLD = b'__TAURI_BUNDLE_TYPE_VAR_UNK'
NEW = b'__TAURI_BUNDLE_TYPE_VAR_NSS'


def nsis_bytes(original):
    if len(original) > 128 * 1024 * 1024 or original.count(OLD) != 1:
        raise ValueError('Require exactly one known Tauri bundle marker in a bounded EXE')
    return original.replace(OLD, NEW, 1)


def restore_manifest(before, current):
    original = before.read_bytes()
    now = current.read_bytes()
    expected = original.decode('utf-8').replace('tauri-build = "2"', 'tauri-build = { version = "2", features = [] }')
    expected = expected.replace('tauri = "2"', 'tauri = { version = "2", features = [] }')
    if now != original and now.decode('utf-8').replace('\r\n', '\n') != expected.replace('\r\n', '\n'):
        raise ValueError('Unexpected Cargo manifest change; preserve it for review')
    if now != original:
        changed = before.with_name('Cargo.toml.tauri-normalized')
        with changed.open('xb') as file:
            file.write(now)
        current.write_bytes(original)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest='action', required=True)
    restore = sub.add_parser('restore-manifest')
    restore.add_argument('before', type=Path)
    restore.add_argument('current', type=Path)
    prepare = sub.add_parser('prepare-report')
    prepare.add_argument('package', type=Path)
    prepare.add_argument('output', type=Path)
    verify = sub.add_parser('verify-exe')
    verify.add_argument('original', type=Path)
    verify.add_argument('bundled', type=Path)
    resources = sub.add_parser('stage-resources')
    resources.add_argument('package', type=Path)
    resources.add_argument('output', type=Path)
    resources.add_argument('installed_report', type=Path)
    resources.add_argument('desktop', type=Path)
    args = parser.parse_args()
    if args.action == 'restore-manifest':
        restore_manifest(args.before, args.current)
    elif args.action == 'prepare-report':
        report = json.loads((args.package / 'package-report.json').read_text())
        expected = nsis_bytes((args.package / 'loklm-native.exe').read_bytes())
        new_hash = hashlib.sha256(expected).hexdigest()
        report['bundle_transform'] = {'kind': 'tauri-nsis-marker-only',
                                     'original_executable_sha256': report['normal_executable_sha256']}
        report['normal_executable_sha256'] = new_hash
        for row in report['files']:
            if row['path'] == 'loklm-native.exe':
                row['sha256'] = new_hash
        with args.output.open('x', encoding='utf-8') as file:
            json.dump(report, file, indent=2)
            file.write('\n')
    elif args.action == 'stage-resources':
        report = json.loads((args.package / 'package-report.json').read_text())
        args.output.mkdir()
        mapping = {}
        for row in report['files']:
            if row['path'] == 'loklm-native.exe':
                continue
            relative = Path(row['path'])
            if relative.is_absolute() or '..' in relative.parts or ':' in str(relative):
                raise ValueError('Invalid resource destination')
            source = args.package / relative
            dest = args.output / relative
            dest.parent.mkdir(parents=True, exist_ok=True)
            with source.open('rb') as src, dest.open('xb') as dst:
                shutil.copyfileobj(src, dst, 1024 * 1024)
            with dest.open('rb') as file:
                digest = hashlib.file_digest(file, 'sha256').hexdigest()
            if dest.stat().st_size != row['bytes'] or digest != row['sha256']:
                raise ValueError('Resource copy differs from admitted package')
            if dest.drive.lower() != args.desktop.drive.lower():
                raise ValueError('Installer resources must be staged on the desktop project volume')
            mapping[dest.absolute().as_posix()] = row['path']
        mapping[args.installed_report.absolute().as_posix()] = 'package-report.json'
        print(json.dumps(mapping))
    else:
        original = args.original.read_bytes()
        actual = args.bundled.read_bytes()
        if actual != nsis_bytes(original):
            raise ValueError('Bundled executable changed beyond the exact NSIS marker')
        print(json.dumps({'original_sha256': hashlib.sha256(original).hexdigest(),
                          'bundled_sha256': hashlib.sha256(actual).hexdigest(),
                          'changed_bytes': 3, 'transform': 'UNK to NSS only'}))


if __name__ == '__main__':
    main()
