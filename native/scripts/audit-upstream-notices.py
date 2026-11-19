"""Bind previously fetched notice candidates to exact cached package manifests.

Downloads only Cargo manifests at recorded GitHub revisions. Does not build,
alter the Cargo cache, admit notices to an installer, or infer missing notices.
"""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import subprocess
import tomllib
import urllib.error
import urllib.request

NATIVE = Path(__file__).resolve().parents[1]
MAX_FILE = 2 * 1024 * 1024


def sha(data):
    return hashlib.sha256(data).hexdigest()


def repository_coordinates(repository, revision, subdir):
    # Some published manifests link to their monorepo package on a branch.
    # Only the repository coordinates are used; revision/path still come from
    # the checked .cargo_vcs_info.json, never from that branch link.
    if subdir:
        repository = re.sub(r'/tree/[A-Za-z0-9_.-]+/' + re.escape(subdir) + r'/?$', '', repository)
    match = re.fullmatch(r'https://github.com/([A-Za-z0-9_.-]+)/([A-Za-z0-9_.-]+?)(?:\.git)?/?', repository)
    if not match or not re.fullmatch(r'[0-9a-f]{40}', revision):
        raise ValueError('Expected exact GitHub repository and full recorded revision')
    if subdir and (str(PurePosixPath(subdir)) != subdir or
                   any(part in ('..', '.') for part in PurePosixPath(subdir).parts) or
                   subdir.startswith('/') or '\\' in subdir or ':' in subdir):
        raise ValueError('Unsafe VCS package path')
    return f'https://raw.githubusercontent.com/{match[1]}/{match[2]}/{revision}/'


def read_bounded(path):
    if path.stat().st_size > MAX_FILE:
        raise ValueError('Evidence file exceeds budget')
    data = path.read_bytes()
    if len(data) > MAX_FILE:
        raise ValueError('Evidence file grew beyond budget')
    return data


def fetch(url):
    request = urllib.request.Request(url, headers={'User-Agent': 'LokLM-notice-provenance-audit'})
    with urllib.request.urlopen(request, timeout=15) as response:
        # Pin origin as well as the requested revision; do not accept redirected content.
        if response.url != url:
            raise ValueError('Unexpected manifest redirect')
        data = response.read(MAX_FILE + 1)
    if len(data) > MAX_FILE:
        raise ValueError('Remote manifest exceeds budget')
    return data


def field(package, workspace, name):
    value = package.get(name)
    if value == {'workspace': True}:
        return workspace.get('workspace', {}).get('package', {}).get(name)
    return value


def compare_manifest(package, original, upstream, workspace, dirty):
    parsed = tomllib.loads(upstream.decode('utf-8'))
    upstream_package = parsed.get('package', {})
    facts = {
        'originalManifestByteIdentical': original == upstream,
        'nameMatches': upstream_package.get('name') == package['name'],
        'versionMatches': field(upstream_package, workspace, 'version') == package['version'],
        'licenseDeclarationMatches': field(upstream_package, workspace, 'license') == package['license'],
        'dirtyPublication': dirty,
    }
    facts['manifestAndDeclarationMatch'] = all(facts[key] for key in (
        'originalManifestByteIdentical', 'nameMatches', 'versionMatches', 'licenseDeclarationMatches'))
    facts['cleanManifestEvidence'] = facts['manifestAndDeclarationMatch'] and not dirty
    return facts


def audit(candidates, output):
    artifact_root = (NATIVE / 'artifacts').resolve()
    output = output.resolve()
    if output.parent != artifact_root or output.exists():
        raise ValueError('Output must be a new direct child of native/artifacts')
    candidate_bytes = read_bounded(candidates)
    candidate_report = json.loads(candidate_bytes)
    lock_hash = sha((NATIVE / 'Cargo.lock').read_bytes())
    metadata = json.loads(subprocess.run([
        'cargo', 'metadata', '--locked', '--offline', '--format-version', '1',
        '--manifest-path', str(NATIVE / 'Cargo.toml'),
    ], check=True, stdout=subprocess.PIPE, encoding='utf-8').stdout)
    packages = {}
    for package in metadata['packages']:
        packages.setdefault((package['name'], package['version']), []).append(package)
    output.mkdir()
    report = {'schema': 1, 'candidateReportSha256': sha(candidate_bytes),
              'cargoLockSha256': lock_hash, 'reviewedForDistribution': False,
              'inventoryModified': False, 'packages': [],
              'limits': ['Manifest equality does not prove equality of all published source files.',
                         'Root notice scope and embedded notices still require review.',
                         'Dirty publications are never marked clean even when manifests match.',
                         'No package is admitted to the installer by this audit.']}
    downloads = {}

    def capture(url, destination):
        if url not in downloads:
            downloads[url] = fetch(url)
        data = downloads[url]
        destination.write_bytes(data)
        return data, {'url': url, 'path': destination.relative_to(output).as_posix(),
                      'sha256': sha(data), 'bytes': len(data)}

    for candidate in candidate_report['packages']:
        name, version = candidate['name'], candidate['version']
        row = {'name': name, 'version': version, 'cleanManifestEvidence': False}
        report['packages'].append(row)
        if not candidate.get('texts'):
            row['status'] = 'no-notice-candidate'
            continue
        matching = packages.get((name, version), [])
        if len(matching) != 1 or not matching[0]['source']:
            row['status'] = 'no-unique-registry-package'
            continue
        package = matching[0]
        root = Path(package['manifest_path']).parent.resolve()
        vcs_bytes = read_bounded(root / '.cargo_vcs_info.json')
        vcs = json.loads(vcs_bytes)
        if vcs != candidate.get('vcs') or package['license'] != candidate['declaredLicense']:
            raise ValueError(f'Candidate package provenance changed: {name}')
        subdir = vcs.get('path_in_vcs', '')
        base = repository_coordinates(candidate['repository'], vcs['git']['sha1'], subdir)
        if not re.fullmatch(r'[A-Za-z0-9_.+-]+', name + '-' + version):
            raise ValueError('Unsafe package folder')
        folder = output / (name + '-' + version)
        folder.mkdir()
        original = read_bounded(root / 'Cargo.toml.orig')
        (folder / 'Cargo.toml.orig').write_bytes(original)
        row.update({'source': package['source'], 'vcs': vcs,
                    'vcsSha256': sha(vcs_bytes), 'originalManifestSha256': sha(original),
                    'normalizedManifestSha256': sha(read_bounded(root / 'Cargo.toml')),
                    'noticeCandidates': []})
        for notice in candidate['texts']:
            path = (candidates.parent / notice['path']).resolve()
            if not path.is_relative_to(candidates.parent.resolve()):
                raise ValueError('External candidate text path')
            data = read_bounded(path)
            if sha(data) != notice['sha256'] or len(data) != notice['bytes']:
                raise ValueError('Notice candidate bytes changed')
            if notice['url'] != base + PurePosixPath(notice['path']).name:
                raise ValueError('Notice does not belong to the recorded repository root')
            row['noticeCandidates'].append(notice)
        try:
            upstream, evidence = capture(base + (subdir + '/' if subdir else '') + 'Cargo.toml',
                                         folder / 'Cargo.upstream.toml')
            row['upstreamManifest'] = evidence
            parsed = tomllib.loads(upstream.decode('utf-8'))
            workspace = {}
            if any(parsed.get('package', {}).get(key) == {'workspace': True}
                   for key in ('version', 'license')):
                data, evidence = capture(base + 'Cargo.toml', folder / 'Cargo.workspace.toml')
                workspace = tomllib.loads(data.decode('utf-8'))
                row['workspaceManifest'] = evidence
            row.update(compare_manifest(package, original, upstream, workspace,
                                        bool(vcs['git'].get('dirty', False))))
            row['status'] = ('manifest-evidence-matched' if row['cleanManifestEvidence']
                             else 'requires-source-review')
        except (urllib.error.URLError, TimeoutError) as error:
            row['status'] = 'upstream-manifest-unavailable'
            row['error'] = str(error)
        except tomllib.TOMLDecodeError as error:
            row['status'] = 'upstream-manifest-not-parseable-by-python-tomllib'
            row['error'] = str(error)
    if sha((NATIVE / 'Cargo.lock').read_bytes()) != lock_hash:
        raise ValueError('Cargo lock changed during audit; no stable report')
    report['counts'] = {status: sum(row['status'] == status for row in report['packages'])
                        for status in sorted({row['status'] for row in report['packages']})}
    report['networkManifestCount'] = len(downloads)
    (output / 'report.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(json.dumps({'output': str(output), 'counts': report['counts'],
                      'reviewedForDistribution': False, 'inventoryModified': False}))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--candidates', type=Path, default=NATIVE / 'artifacts/upstream-license-review/report.json')
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    audit(args.candidates, args.output)
