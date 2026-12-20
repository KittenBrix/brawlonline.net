"""The SideStore (AltStore-format) source for the iOS app: one JSON file listing every published ios-v* release's
.ipa, newest first, that SideStore reads to install the app and to offer its updates by itself.
.github/workflows/ios.yml writes it after each release and keeps it on the fixed release ios-source, so the
source's URL never changes:

    https://github.com/<repo>/releases/download/ios-source/sidestore.json

    python tools/ios/sidestore_source.py --repo <owner/name> --releases releases.json --out sidestore.json

releases.json is the GitHub API's list of releases (gh api 'repos/<repo>/releases?per_page=100').
"""
import argparse
import json
import os
import re
from pathlib import Path

TAG = re.compile(r'^ios-v(\d{1,3})\.(\d{1,2})\.(\d{1,2})(?:-(\d{1,2}))?$')


def version_code(tag):
    """ios.yml's CFBundleVersion of a tag (Android's versionCode scheme); None: not an ios-v tag."""
    m = TAG.match(tag or '')
    if not m:
        return None
    return int(m[1]) * 1000000 + int(m[2]) * 10000 + int(m[3]) * 100 + int(m[4] or 0)


PROJECT = Path(__file__).resolve().parents[2] / 'launcher/src-tauri/app/gen/apple/project.yml'


def privacy_descriptions():
    """The usage descriptions (NS...UsageDescription) in the app's Info.plist, as project.yml writes them."""
    found = {}
    for line in PROJECT.read_text().splitlines():
        m = re.match(r'\s*(NS\w+UsageDescription):\s*(.+?)\s*$', line)
        if m:
            found[m.group(1)] = m.group(2).strip('"\'')
    return found


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--repo', required=True)
    parser.add_argument('--releases', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--icon', default='', help='icon URL (default: the app icon on the ios-tauri branch)')
    args = parser.parse_args()

    versions = []
    for r in json.loads(args.releases.read_text()):
        code = version_code(r.get('tag_name'))
        if code is None or r.get('draft') or r.get('prerelease'):
            continue
        ipa = next((a for a in r.get('assets', []) if a['name'].endswith('-iOS.ipa')), None)
        if not ipa:
            continue
        name = r['tag_name'][len('ios-v'):]
        versions.append({
            'version': name.split('-')[0],
            'buildVersion': str(code),
            'date': r.get('published_at') or r.get('created_at'),
            'localizedDescription': f'BrawlOnline {name}. Release notes: {r.get("html_url", "")}',
            'downloadURL': ipa['browser_download_url'],
            'size': ipa['size'],
            'minOSVersion': '15.0',
        })
    versions.sort(key=lambda v: int(v['buildVersion']), reverse=True)

    source = {
        'name': 'Brawl Online',
        'identifier': 'net.brawlonline.launcher.source',
        'sourceURL': f'https://github.com/{args.repo}/releases/download/ios-source/sidestore.json',
        'apps': [{
            'name': 'Brawl Online',
            'bundleIdentifier': 'net.brawlonline.launcher',
            'developerName': 'Brawl Online',
            'subtitle': 'Project+ and Brawl online, recompiled for iPhone and iPad.',
            'localizedDescription': 'Brawl Online with EmissaryRecomp: play Project+ and Super Smash Bros. Brawl '
                                    'from your own disc, offline or online against desktop and Android players.',
            # At the commit being released (CI's GITHUB_SHA), which has the icon whichever branch it is on.
            'iconURL': args.icon or f'https://raw.githubusercontent.com/{args.repo}/{os.environ.get("GITHUB_SHA") or "main"}/launcher/src-tauri/app/gen/apple/Assets.xcassets/AppIcon.appiconset/AppIcon-512@2x.png',
            'category': 'games',
            'versions': versions,
            # What the app's Info.plist asks for: AltStore-format stores check these against the app's own.
            'appPermissions': {'entitlements': [], 'privacy': privacy_descriptions()},
        }],
        'news': [],
    }
    args.out.write_text(json.dumps(source, indent=2) + '\n')
    print(f'{args.out}: {len(versions)} version(s), newest {versions[0]["buildVersion"] if versions else "none"}')


if __name__ == '__main__':
    main()
