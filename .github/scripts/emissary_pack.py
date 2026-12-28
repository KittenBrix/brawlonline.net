#!/usr/bin/env python3
"""Whether EmissaryRecomp's Android pack has to be built, or an earlier one is the same (android.yml, docs/android-releases.md).

Building the pack takes most of an Android build, and most builds change nothing in it. What it is made of gets one id;
a release's manifest-android.json carries the id of its pack ("inputs"), so a build with the same id publishes that pack
again: the same bytes, which phones that have it don't download a second time.

    emissary_pack.py id --emissary <clone> --commit <sha> --app-version 0.2.77 --also ndk=29.0.1 --also game=<sha>
    emissary_pack.py find --id <id> --out <folder>      # needs gh; exit 0 and the pack in the folder, or exit 3: none
    emissary_pack.py check --emissary <clone> --commit <sha> --build <ninja's folder> --ninja <ninja> --source <build/source>
    emissary_pack.py stamp --id <id> --manifest manifest-android.json
    emissary_pack.py verify --pack <folder> --emissary <clone> --commit <sha> --app-version 0.2.77

Run in a checkout of this repository (its HEAD is what the pack is built with). The id covers what part_of_it() says;
`check`, after a build, holds that against every file Ninja read, so a file the id misses fails there and the pack is
published without an id: never taken again. `verify` looks at a pack, built or taken: matchmaking and the app read its
versions, and phones with a wrong one could not play online.
"""
import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import zipfile
from pathlib import Path

# EmissaryRecomp's files that are not in the pack: the app around it (in the APK), docs, workflows, their helpers.
NOT_IN_IT = ('wiicompiled/android/', 'docs/', '.github/', 'tools/ci/', 'tools/ios/', 'tools/android/app.sh', 'README.md')
CORE = 'dolphin/Source/Core/'


def git(folder, *args):
    return subprocess.run(['git', '-C', str(folder), *args], check=True, stdout=subprocess.PIPE).stdout.decode()


def our_parts(emissary, commit):
    """This repository's files and folders the pack is built from, as its CMake files name them."""
    parts = {'core', 'dolphin/Externals', CORE + 'Common', '.github/scripts/stamp-version.sh'}
    cmake = git('.', 'show', 'HEAD:core/standalone/CMakeLists.txt').replace('Source/Core/', '')
    parts |= {CORE + name for name in re.findall(r'(?:Core|InputCommon|VideoCommon|AudioCommon)/[\w./]*\w', cmake)}
    for name in git(emissary, 'ls-tree', '-r', '--name-only', commit, 'wiicompiled/runtime/').splitlines():
        if name.endswith('.cmake') or name.endswith('/CMakeLists.txt'):
            text = git(emissary, 'show', f'{commit}:{name}')
            parts |= set(re.findall(r'\$\{BRAWL_ONLINE_ROOT\}/(dolphin/[\w./-]*\w)', text))
    return sorted(parts)


def part_of_it(path, parts):
    return any(path == part or path.startswith(part + '/') for part in parts)


def make_id(args):
    parts = our_parts(args.emissary, args.commit)
    lines = [f'appVersion {args.app_version}', *sorted(args.also)]
    lines += ['ours ' + line for line in git('.', 'ls-tree', '-r', 'HEAD', '--', *parts).splitlines()]
    lines += ['theirs ' + line for line in git(args.emissary, 'ls-tree', '-r', args.commit).splitlines()
              if not line.split('\t', 1)[1].startswith(NOT_IN_IT)]
    print(hashlib.sha256('\n'.join(lines).encode()).hexdigest()[:32])
    print(f'{len(lines)} inputs', file=sys.stderr)


def gh(*args):
    return subprocess.run(['gh', *args], check=True, stdout=subprocess.PIPE).stdout


def find(args):
    repo = os.environ['GITHUB_REPOSITORY']
    releases = json.loads(gh('api', f'repos/{repo}/releases?per_page=30'))
    for release in releases:
        assets = {a['name'] for a in release['assets']}
        packs = [name for name in assets if re.fullmatch(r'EmissaryRecomp-v[\d.]+-Android-arm64\.zip', name)]
        if release['draft'] or len(packs) != 1 or not {'manifest-android.json', 'SHA256SUMS'} <= assets:
            continue
        tag = release['tag_name']
        args.out.mkdir(parents=True, exist_ok=True)
        manifest = args.out / 'manifest-android.json'
        get = ('release', 'download', tag, '--repo', repo, '--clobber', '--dir', str(args.out))
        gh(*get, '--pattern', 'manifest-android.json')
        if json.loads(manifest.read_text(encoding='utf-8-sig')).get('inputs') != args.id:
            manifest.unlink()
            continue
        gh(*get, '--pattern', packs[0], '--pattern', 'SHA256SUMS')
        sums = args.out / 'SHA256SUMS'
        wanted = {line.split()[1].lstrip('*'): line.split()[0] for line in sums.read_text().splitlines() if line.strip()}
        sums.unlink()
        have = hashlib.sha256((args.out / packs[0]).read_bytes()).hexdigest()
        if wanted.get(packs[0]) != have:
            print(f'{tag}: {packs[0]} is not what its SHA256SUMS says; not taken', file=sys.stderr)
            (args.out / packs[0]).unlink()
            manifest.unlink()
            continue
        print(tag)
        return 0
    return 3


def read_by_ninja(args):
    """Every file the build read: sources and headers (deps), what CMake read (build.ninja's), what is copied (inputs)."""
    def ninja(*tool):
        done = subprocess.run([str(args.ninja), '-C', str(args.build), '-t', *tool], stdout=subprocess.PIPE)
        return done.stdout.decode(errors='replace').splitlines()
    names = {line.strip() for line in ninja('deps') if line.startswith(' ')}
    names |= {line.strip() for line in ninja('query', 'build.ninja') if line.startswith('    ')}
    names |= {line.strip() for line in ninja('inputs', 'WiiCompiled')}
    for name in names:
        name = re.sub(r'^\|\|? ', '', name)
        yield os.path.normpath(os.path.join(args.build, name)).replace('\\', '/')


def below(path, folder):
    """path relative to folder, or None (Windows: whatever the case of the drive's letter)."""
    prefix = os.path.abspath(folder).replace('\\', '/') + '/'
    return path[len(prefix):] if path.lower().startswith(prefix.lower()) else None


def check(args):
    args.build = os.path.abspath(args.build)
    parts = our_parts(args.emissary, args.commit)
    ours, missed = 0, set()
    for path in read_by_ninja(args):
        name = below(path, '.')
        if name is not None:
            ours += 1
            if not part_of_it(name, parts):
                missed.add(name)
            continue
        name = below(path, args.source)
        if name is not None and name.startswith(NOT_IN_IT):
            missed.add('EmissaryRecomp: ' + name)
    print(f'{ours} files of this repository are in the pack, {len(missed)} of them not in its id')
    for name in sorted(missed)[:30]:
        print(f'  {name}')
    if not ours:
        print('  (none at all: the build folder could not be read)')
    return 1 if missed or not ours else 0


def stamp(args):
    manifest = json.loads(args.manifest.read_text(encoding='utf-8-sig'))
    manifest['inputs'] = args.id
    args.manifest.write_text(json.dumps(manifest, indent=2) + '\n')


def verify(args):
    wrong = []
    manifest = json.loads((args.pack / 'manifest-android.json').read_text(encoding='utf-8-sig'))
    version = 'v' + git(args.emissary, 'show', f'{args.commit}:VERSION').strip()
    for name, want in (('brawlOnline', args.app_version), ('version', version), ('abi', 'arm64-v8a')):
        if manifest.get(name) != want:
            wrong.append(f'manifest-android.json: {name} is {manifest.get(name)}, not {want}')
    packs = sorted(args.pack.glob('*.zip'))
    if [p.name for p in packs] != [f'EmissaryRecomp-{version}-Android-arm64.zip']:
        wrong.append(f'the packs are {[p.name for p in packs]}, not {version}')
    for pack in packs:
        with zipfile.ZipFile(pack) as zipped:
            bad = zipped.testzip()
            if bad:
                wrong.append(f'{pack.name}: {bad} is damaged')
            names = zipped.namelist()
            inner = json.loads(zipped.read('manifest.json').decode('utf-8-sig')) if 'manifest.json' in names else {}
            for name in ('brawlOnline', 'version', 'commit'):
                if inner.get(name) != manifest.get(name):
                    wrong.append(f'{pack.name}: its {name} is {inner.get(name)}, the manifest says {manifest.get(name)}')
            head = zipped.open('lib/libmain.so').read(20) if 'lib/libmain.so' in names else b''
            if head[:4] != b'\x7fELF' or int.from_bytes(head[18:20], 'little') != 183:
                wrong.append(f'{pack.name}: lib/libmain.so is not an arm64 library')
            files = sum(1 for name in names if name.startswith('runtime/') and not name.endswith('/'))
            if not files:
                wrong.append(f'{pack.name}: no runtime files')
            print(f'{pack.name}: Brawl Online {manifest.get("brawlOnline")}, {files} runtime files')
    for line in wrong:
        print(f'::error::{line}')
    return 1 if wrong else 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest='command', required=True)
    p = sub.add_parser('id')
    p.add_argument('--emissary', required=True)
    p.add_argument('--commit', required=True)
    p.add_argument('--app-version', required=True)
    p.add_argument('--also', action='append', default=[], help='name=value of anything else the pack depends on')
    p.set_defaults(run=make_id)
    p = sub.add_parser('find')
    p.add_argument('--id', required=True)
    p.add_argument('--out', type=Path, required=True)
    p.set_defaults(run=find)
    p = sub.add_parser('check')
    p.add_argument('--emissary', required=True)
    p.add_argument('--commit', required=True)
    p.add_argument('--build', required=True)
    p.add_argument('--ninja', required=True)
    p.add_argument('--source', required=True)
    p.set_defaults(run=check)
    p = sub.add_parser('stamp')
    p.add_argument('--id', required=True)
    p.add_argument('--manifest', type=Path, required=True)
    p.set_defaults(run=stamp)
    p = sub.add_parser('verify')
    p.add_argument('--pack', type=Path, required=True)
    p.add_argument('--emissary', required=True)
    p.add_argument('--commit', required=True)
    p.add_argument('--app-version', required=True)
    p.set_defaults(run=verify)
    args = parser.parse_args()
    return args.run(args)


if __name__ == '__main__':
    sys.exit(main())
