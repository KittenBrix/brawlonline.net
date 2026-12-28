#!/usr/bin/env python3
"""What the robots do for Dragoon's Android packs (docs/maintaining-the-mobile-apps.md, "Dragoon's own track").

    dragoon_track.py build   --releases R --runs W --version V --core C --head SHA
    dragoon_track.py promote --releases R --runs W --soak HOURS

R and W are files with GitHub's answers about the Dragoon repository: its releases, and the runs of the workflow it
would start, dragoon-android.yml or dragoon-android-promote.yml (gh run list --json status,conclusion,headSha,displayTitle,url). Prints name=value lines for GITHUB_OUTPUT: `go` (true or
false), `why`, and `build` or `tag`. `stop=true`: a person has to look.
"""
import argparse
import datetime
import json
import re

TAG = re.compile(r'dragoon-android-v(\d+)\.(\d+)\.(\d+)(-(?!\d+(?:-|$))[0-9A-Za-z.]+)?(?:-([1-9]\d?))?')


def core_of(release):
    """The notes' line "Core: 0.2.77", which the launcher reads too (crates/engine_seam/src/releases.rs)."""
    match = re.search(r'^Core:[ \t]*(\d+\.\d+\.\d+)[ \t]*\r?$', release.get('body') or '', re.M)
    return match and match[1]


def tagged(releases):
    """(tag's match, release) of Dragoon's Android releases, drafts aside."""
    found = ((TAG.fullmatch(release['tag_name']), release) for release in releases if not release['draft'])
    return [(match, release) for match, release in found if match]


def plan_build(releases, runs, version, core, head):
    """Builds `version` (the repository's VERSION) with `core` unless that was released, prerelease or not."""
    builds = [-1]
    for match, release in tagged(releases):
        if '.'.join(match.group(1, 2, 3)) + (match[4] or '') != version:
            continue
        if core_of(release) == core:
            return {'go': False, 'why': f'{release["tag_name"]} has core {core}'}
        builds.append(int(match[5] or 0))
    if any(run['status'] != 'completed' for run in runs):
        return {'go': False, 'why': 'a Dragoon Android build is running'}
    # (The run's name: dragoon-android.yml's run-name.)
    last = next((run for run in runs if run['headSha'] == head and f'core {core},' in run['displayTitle']), None)
    if last and last['conclusion'] != 'success':
        return {'go': False, 'stop': True, 'why': f'the last build of this commit with core {core} failed: {last["url"]}'}
    build = max(builds) + 1
    if build > 99:
        return {'go': False, 'stop': True, 'why': f'{version} has used all 100 build numbers: raise VERSION'}
    return {'go': True, 'build': build, 'why': f'no release of {version} has core {core}'}


def plan_promote(releases, runs, soak, now):
    """The newest prerelease once it has soaked. Previews (0.7.41-dev.1) are a person's to release."""
    plain = [(tuple(int(part or 0) for part in match.group(1, 2, 3, 5)), release) for match, release in tagged(releases) if not match[4]]
    if not plain:
        return {'go': False, 'why': 'no Dragoon Android release'}
    newest = max(plain, key=lambda one: one[0])[1]
    tag = newest['tag_name']
    if not newest['prerelease']:
        return {'go': False, 'why': f'{tag} is released already'}
    age = (now - datetime.datetime.fromisoformat(newest['published_at'].replace('Z', '+00:00'))).total_seconds() / 3600
    if age < soak:
        return {'go': False, 'why': f'{tag} was published {age:.1f} h ago: waiting for the {soak:g} h soak'}
    # (dragoon-android-promote.yml's run-name ends with the tag.) A release taken back by hand stays back: it had a run.
    last = next((run for run in runs if run['displayTitle'].split(' ')[-1] == tag), None)
    if last and last['status'] != 'completed':
        return {'go': False, 'why': f'{tag} is being released'}
    if last and last['conclusion'] == 'success':
        return {'go': False, 'why': f'{tag} was released before and taken back'}
    if last:
        return {'go': False, 'stop': True, 'why': f'releasing {tag} failed: {last["url"]}'}
    return {'go': True, 'tag': tag, 'why': f'{tag} was published {age:.1f} h ago'}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest='command', required=True)
    build = commands.add_parser('build')
    promote = commands.add_parser('promote')
    for command in (build, promote):
        command.add_argument('--releases', required=True)
        command.add_argument('--runs', required=True)
    for name in ('--version', '--core', '--head'):
        build.add_argument(name, required=True)
    promote.add_argument('--soak', type=float, required=True)
    args = parser.parse_args()
    with open(args.releases) as file:
        releases = json.load(file)
    with open(args.runs) as file:
        runs = json.load(file)
    if args.command == 'build':
        plan = plan_build(releases, runs, args.version, args.core, args.head)
    else:
        plan = plan_promote(releases, runs, args.soak, datetime.datetime.now(datetime.timezone.utc))
    for name, value in plan.items():
        print(f'{name}={str(value).lower() if isinstance(value, bool) else value}')


if __name__ == '__main__':
    main()
