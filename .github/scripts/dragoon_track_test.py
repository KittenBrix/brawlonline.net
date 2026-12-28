"""python3 .github/scripts/dragoon_track_test.py: the decisions of the Dragoon tracks (dragoon_track.py, tools/ios/dragoon_lock.py)."""
import datetime
import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / '.github/scripts'), str(ROOT / 'tools/ios')]
from dragoon_lock import decide  # noqa: E402
from dragoon_track import plan_build, plan_promote  # noqa: E402

NOW = datetime.datetime(2026, 12, 29, 12, tzinfo=datetime.timezone.utc)


def release(tag, core='0.2.77', hours=10, pre=True, draft=False):
    at = (NOW - datetime.timedelta(hours=hours)).strftime('%Y-%m-%dT%H:%M:%SZ')
    return {'tag_name': tag, 'body': f'Text.\r\n\r\nCore: {core}\r\n', 'prerelease': pre, 'draft': draft, 'published_at': at}


def run(status='completed', conclusion='success', head='a', core='0.2.78'):
    return {'status': status, 'conclusion': conclusion, 'headSha': head, 'url': 'URL', 'displayTitle': f'Dragoon Android, core {core}, build 0'}


class Build(unittest.TestCase):
    def plan(self, releases=(), runs=()):
        return plan_build(releases, runs, '0.7.40', '0.2.78', 'a')

    def test_a_new_core_is_built_once_with_the_next_number(self):
        self.assertEqual(self.plan()['build'], 0)
        old = [release('dragoon-android-v0.7.40'), release('dragoon-android-v0.7.40-9'), release('dragoon-android-v0.7.40-10', pre=False)]
        self.assertEqual((self.plan(old)['go'], self.plan(old)['build']), (True, 11))
        self.assertFalse(self.plan([*old, release('dragoon-android-v0.7.40-11', '0.2.78')])['go'])

    def test_other_releases_do_not_count(self):
        others = [release('android-v0.7.40', '0.2.78'), release('dragoon-android-v0.7.39', '0.2.78'), release('dragoon-ios-v0.7.40', '0.2.78'),
                  release('dragoon-android-v0.7.40-dev.1', '0.2.78'), release('dragoon-android-v0.7.40', '0.2.78', draft=True)]
        self.assertEqual((self.plan(others)['go'], self.plan(others)['build']), (True, 0))

    def test_a_running_or_failed_build_is_not_started_again(self):
        self.assertFalse(self.plan(runs=[run('in_progress', '')])['go'])
        failed = self.plan(runs=[run(conclusion='failure')])
        self.assertEqual((failed['go'], failed['stop']), (False, True))
        # A new commit or another core is another build.
        self.assertTrue(self.plan(runs=[run(conclusion='failure', head='b'), run(conclusion='failure', core='0.2.77')])['go'])

    def test_no_number_is_left(self):
        self.assertTrue(self.plan([release('dragoon-android-v0.7.40-99')])['stop'])


class Promote(unittest.TestCase):
    def plan(self, *releases, runs=()):
        return plan_promote(releases, runs, 3, NOW)

    def test_the_newest_prerelease_is_released_after_the_soak(self):
        self.assertFalse(self.plan(release('dragoon-android-v0.7.40', hours=2.9))['go'])
        self.assertEqual(self.plan(release('dragoon-android-v0.7.40', hours=3))['tag'], 'dragoon-android-v0.7.40')
        both = [release('dragoon-android-v0.7.40-9'), release('dragoon-android-v0.7.40-10')]
        self.assertEqual(self.plan(*both)['tag'], 'dragoon-android-v0.7.40-10')
        # A newer one that soaks holds an older one back, and so does a newer one that is out.
        self.assertFalse(self.plan(*both, release('dragoon-android-v0.7.41', hours=1))['go'])
        self.assertFalse(self.plan(*both, release('dragoon-android-v0.7.41', pre=False))['go'])

    def test_a_release_is_tried_once(self):
        tag = 'dragoon-android-v0.7.40'

        def tried(status, conclusion, name=tag):
            return self.plan(release(tag), runs=[{**run(status, conclusion), 'displayTitle': f'Dragoon Android promote {name}'}])
        self.assertTrue(tried('completed', 'failure')['stop'])
        for plan in (tried('queued', ''), tried('completed', 'success')):
            self.assertEqual((plan['go'], plan.get('stop')), (False, None))
        self.assertTrue(tried('completed', 'failure', tag + '-1')['go'])

    def test_previews_and_other_releases_are_left_alone(self):
        others = [release(tag) for tag in ('dragoon-android-v0.7.40-dev.1', 'android-v0.2.77', 'tauri-android-v0.2.77', 'dragoon-ios-v0.7.40')]
        self.assertFalse(self.plan(*others, release('dragoon-android-v0.7.40', draft=True))['go'])


class Ios(unittest.TestCase):
    A, B = 'a' * 40, 'b' * 40

    def decide(self, tested, test_build=False):
        got = decide({'dragoon': {'repo': 'o/r', 'commit': self.A, 'tested': tested}}, test_build)
        return got['dragoon'], got['dragoon_tested']

    def test_only_the_tested_commit_is_in_the_app(self):
        self.assertEqual(self.decide(''), (False, False))
        self.assertEqual(self.decide(self.B), (False, False))
        self.assertEqual(self.decide(self.A), (True, True))
        self.assertEqual(self.decide('', test_build=True), (True, False))
        self.assertFalse(decide({'emissary': {}})['dragoon'])

    def test_a_wrong_entry_is_an_error(self):
        for wrong in (True, 'yes', self.A[:9]):
            with self.assertRaises(ValueError, msg=wrong):
                self.decide(wrong)
        with self.assertRaises(ValueError):
            decide({}, test_build=True)

    def test_the_repositorys_own_lock_can_be_read(self):
        decide(json.loads((ROOT / 'ios.lock').read_text()))


if __name__ == '__main__':
    unittest.main()
