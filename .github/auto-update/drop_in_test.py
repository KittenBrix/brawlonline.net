#!/usr/bin/env python3
"""python3 .github/auto-update/drop_in_test.py: drop_in.py on small repositories."""
import json
import os
import subprocess
import sys
import tempfile
import unittest

TOOL = os.path.join(os.path.dirname(os.path.abspath(__file__)), "drop_in.py")


class DropIn(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.dir = os.path.join(self.tmp.name, "r")
        self.rec = os.path.join(self.tmp.name, "rec.json")
        os.mkdir(self.dir)
        self.git("init", "-q", "-b", "main")

    def git(self, *args, ok=True):
        p = subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "rerere.enabled=false", *args],
                           cwd=self.dir, capture_output=True, text=True)
        if ok:
            self.assertEqual(p.returncode, 0, p.stderr)
        return p.stdout

    def commit(self, files):
        for name, text in files.items():
            path = os.path.join(self.dir, name)
            if text is None:
                os.remove(path)
            else:
                with open(path, "wb") as f:
                    f.write(text if isinstance(text, bytes) else text.encode())
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "c")

    def merge(self, base, ours, theirs):
        self.commit(base)
        self.git("checkout", "-q", "-b", "desktop")
        self.commit(theirs)
        self.git("checkout", "-q", "main")
        self.commit(ours)
        self.git("merge", "--no-commit", "--no-ff", "desktop", ok=False)
        self.assertEqual(self.tool("resolve").returncode, 0)
        self.assertEqual(self.git("diff", "--name-only", "--diff-filter=U"), "")

    def tool(self, cmd, *args):
        return subprocess.run([sys.executable, TOOL, cmd, "--record", self.rec, *args], cwd=self.dir,
                              capture_output=True, text=True)

    def read(self, name):
        with open(os.path.join(self.dir, name), newline="") as f:
            return f.read()

    def test_both_added_keeps_both_with_a_shared_closing_brace(self):
        self.merge({"a.c": "top\n\nend\n"}, {"a.c": "top\nint ours() {\n  x;\n}\n\nend\n"},
                   {"a.c": "top\nint theirs() {\n  y;\n}\n\nend\n"})
        self.assertEqual(self.read("a.c"), "top\nint ours() {\n  x;\n}\nint theirs() {\n  y;\n}\n\nend\n")
        self.assertEqual(self.tool("list").stdout, "")

    def test_same_lines_changed_takes_the_desktops_and_keeps_our_other_edits(self):
        mid = "".join(f"{i}\n" for i in range(9))
        self.merge({"a": "x\n" + mid + "z\n"}, {"a": "ours\n" + mid + "phone\n"}, {"a": "desk\n" + mid + "z\n"})
        self.assertEqual(self.read("a"), "desk\n" + mid + "phone\n")
        self.assertEqual(self.tool("list").stdout, "a\tdesktop\t1\n".replace("desktop", "both"))

    def test_deleted_by_the_desktop_and_the_patch_has_our_edit(self):
        self.merge({"a": "x\n", "k": "k\n"}, {"a": "ours\n"}, {"a": None})
        self.assertFalse(os.path.exists(os.path.join(self.dir, "a")))
        out = os.path.join(self.tmp.name, "p")
        self.tool("patch", "--out", out)
        with open(out) as f:
            self.assertIn("+ours", f.read())

    def test_deleted_by_us_and_changed_by_the_desktop_comes_back(self):
        self.merge({"a": "x\n", "k": "k\n"}, {"a": None}, {"a": "desk\n"})
        self.assertEqual(self.read("a"), "desk\n")

    def test_binary_takes_the_desktops(self):
        self.merge({"a": b"\0a"}, {"a": b"\0ours"}, {"a": b"\0desk"})
        self.assertEqual(self.read("a"), "\0desk")

    def test_crlf_stays(self):
        self.merge({"a": "x\r\ny\r\n"}, {"a": "o\r\ny\r\n"}, {"a": "d\r\ny\r\n"})
        self.assertEqual(self.read("a"), "d\r\ny\r\n")

    def test_lower_steps_down_to_the_desktops_file(self):
        mid = "".join(f"{i}\n" for i in range(9))
        self.merge({"a": "x\n" + mid + "z\n", "clean": "c\n"},
                   {"a": "x\nours\n" + mid + "phone\n", "clean": "ours\n", "fork": "f\n"},
                   {"a": "x\ndesk\n" + mid + "z\n"})
        self.assertEqual(self.read("a"), "x\nours\ndesk\n" + mid + "phone\n")
        self.assertEqual(self.tool("lower", "a").returncode, 0)
        self.assertEqual(self.read("a"), "x\ndesk\n" + mid + "phone\n")
        self.assertEqual(self.tool("lower", "a").returncode, 0)
        self.assertEqual(self.read("a"), "x\ndesk\n" + mid + "z\n")
        self.assertEqual(self.tool("lower", "a").returncode, 1)
        self.assertEqual(self.tool("lower", "clean").returncode, 0)
        self.assertEqual(self.read("clean"), "c\n")
        self.assertEqual(self.tool("lower", "fork").returncode, 1)
        self.assertEqual(self.read("fork"), "f\n")
        with open(self.rec) as f:
            self.assertEqual(sorted(json.load(f)["files"]), ["a", "clean"])


if __name__ == "__main__":
    unittest.main()
