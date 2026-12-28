#!/usr/bin/env python3
"""Whether the iOS app has Dragoon in it, from ios.lock (docs/maintaining-the-mobile-apps.md, "Dragoon on iOS").

    dragoon_lock.py ios.lock [--test-build]

    "dragoon": { "repo": "KittenBrix/Emissary-Dragoon", "commit": "<full id>", "tested": "" }

THE SWITCH is `tested`: the commit that was played on an iPhone or iPad. Dragoon is in the app only while it is the same
as `commit`, so a new pin takes Dragoon out until it is tested too. --test-build: in it all the same, for that test.
Prints name=value lines for GITHUB_OUTPUT: dragoon (true or false), dragoon_tested, dragoon_repo, dragoon_commit.
"""
import argparse
import json
import re
import sys


def decide(lock, test_build=False):
    entry = lock.get('dragoon')
    if entry is None:
        if test_build:
            raise ValueError('ios.lock has no dragoon entry to build')
        return {'dragoon': False, 'dragoon_tested': False, 'dragoon_repo': '', 'dragoon_commit': ''}
    repo, commit, tested = entry['repo'], entry['commit'], entry.get('tested', '')
    if not re.fullmatch(r'[\w.-]+/[\w.-]+', repo):
        raise ValueError(f'dragoon.repo is not owner/name: {repo}')
    for name, value in (('commit', commit), ('tested', tested or '0' * 40)):
        if not isinstance(value, str) or not re.fullmatch(r'[0-9a-f]{40}', value):
            raise ValueError(f'dragoon.{name} is not a full commit id: {value}')
    passed = tested == commit
    return {'dragoon': passed or test_build, 'dragoon_tested': passed, 'dragoon_repo': repo, 'dragoon_commit': commit}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('lock')
    parser.add_argument('--test-build', action='store_true')
    args = parser.parse_args()
    try:
        with open(args.lock) as file:
            decided = decide(json.load(file), args.test_build)
    except (KeyError, ValueError) as err:
        sys.exit(f'::error::ios.lock: {err}')
    for name, value in decided.items():
        print(f'{name}={str(value).lower() if isinstance(value, bool) else value}')


if __name__ == '__main__':
    main()
