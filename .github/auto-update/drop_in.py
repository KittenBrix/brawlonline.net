#!/usr/bin/env python3
"""Drops the Android app's edits onto a desktop release: the desktop's files are the base and always win.

update.sh runs `resolve` in a merge of upstream that stopped on conflicts (ours: the fork, theirs: the desktop), so a
release never waits for a person to merge it. Each conflicting piece, in this order:

  both     both sides only added lines at the same place (imports, functions, list entries): both are kept, ours first
  desktop  else the desktop's lines; ours are left out
  file     the desktop's whole file (binary files, and what `lower` steps down to)

A file the desktop deleted is deleted; one we deleted and the desktop changed comes back.

repair-launcher.sh runs `lower FILE` on a file the merge left broken: one step down that list, until it is the
desktop's own. `patch` writes the fork's edits of every file that lost some (the record's), to put back afterwards with
`git apply --3way`: nothing is lost.

  drop_in.py resolve --record R.json                  in a stopped merge; stages every conflict
  drop_in.py lower --record R.json FILE...            exits 1 when nothing can be lowered (all the desktop's already)
  drop_in.py patch --record R.json --out FILE.patch [--also COMMIT]
                                                      the fork's edits of the files that lost some (and COMMIT's, the
                                                      queued Android changes merged after)
  drop_in.py list --record R.json                     "path<TAB>how<TAB>pieces left out", one per file that lost some
"""
import argparse
import json
import os
import subprocess
import sys
import tempfile

SIZE = 31  # conflict markers no source file has
STEPS = ["both", "desktop", "file"]


def git(*args, check=True):
    p = subprocess.run(["git", *args], capture_output=True)
    if check and p.returncode:
        sys.exit(f"git {' '.join(args)}: {p.stderr.decode(errors='replace').strip()}")
    return p


def blob(ref, path):
    """The file at a commit, or None when it isn't there."""
    p = git("cat-file", "blob", f"{ref}:{path}", check=False)
    return p.stdout if p.returncode == 0 else None


def combine(base, ours, theirs, how):
    """(the file, pieces kept from both sides, pieces of ours left out); None when it is no text file."""
    if how == "file":
        return theirs, 0, 0
    with tempfile.TemporaryDirectory() as tmp:
        names = []
        for name, data in (("ours", ours), ("base", base), ("theirs", theirs)):
            names.append(os.path.join(tmp, name))
            with open(names[-1], "wb") as f:
                f.write(data)
        # --diff3: each side whole. The default style moves lines the two sides share (a closing brace) out of the
        # conflict, and keeping both sides would then be missing one.
        p = subprocess.run(["git", "merge-file", "-p", "--diff3", f"--marker-size={SIZE}", *names], capture_output=True)
    if p.returncode < 0 or p.returncode > 127:
        return None
    out, both, left_out = [], 0, 0
    side, parts = None, {}
    marks = {b"<" * SIZE: "ours", b"|" * SIZE: "base", b"=" * SIZE: "theirs"}
    for line in p.stdout.splitlines(keepends=True):
        mark = line[:SIZE]
        if mark in marks:
            side = marks[mark]
            parts.setdefault(side, [])
        elif mark == b">" * SIZE:
            o, b, t = parts["ours"], parts["base"], parts["theirs"]
            if how == "both" and not any(x.strip() for x in b) and o != t:
                if o and not o[-1].endswith(b"\n"):
                    o[-1] += b"\n"
                out += o + t
                both += 1
            else:
                out += t
                left_out += 1
            side, parts = None, {}
        elif side:
            parts[side].append(line)
        else:
            out.append(line)
    return b"".join(out), both, left_out


def write(path, data, mode_from):
    os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
    if os.path.lexists(path):
        os.remove(path)
    # The desktop's mode (executable, link) and then our bytes.
    git("checkout", "-q", mode_from, "--", path)
    if not os.path.islink(path):
        with open(path, "wb") as f:
            f.write(data)
    git("add", "--", path)


def place(rec, path, how):
    """Puts `path` in the tree `how` says, and in the record."""
    base, ours, theirs = (blob(rec[k], path) for k in ("base", "ours", "theirs"))
    if theirs is None:
        git("rm", "-q", "-f", "--ignore-unmatch", "--", path)
        rec["files"][path] = {"how": "deleted", "left_out": 1}
        return
    if ours is None or how == "file":
        write(path, theirs, rec["theirs"])
        rec["files"][path] = {"how": "file", "left_out": 1 if ours is not None else 0}
        return
    done = combine(base or b"", ours, theirs, how)
    if done is None:
        return place(rec, path, "file")
    data, both, left_out = done
    write(path, data, rec["theirs"])
    rec["files"][path] = {"how": how, "both": both, "left_out": left_out}


def resolve(rec):
    unmerged = git("diff", "--name-only", "--diff-filter=U", "-z").stdout.decode().split("\0")
    for path in filter(None, unmerged):
        # A submodule has no lines to combine: the desktop's commit.
        entry = git("ls-tree", rec["theirs"], "--", path).stdout.decode()
        if entry.startswith("160000"):
            git("update-index", "--cacheinfo", f"160000,{entry.split()[2]},{path}")
            rec["files"][path] = {"how": "file", "left_out": 1}
        else:
            place(rec, path, "both")


def lower(rec, paths):
    changed = False
    for path in paths:
        theirs = blob(rec["theirs"], path)
        if theirs is None:
            continue  # a file only the fork has: there is no desktop version of it
        with open(path, "rb") as f:
            now = f.read()
        was = rec["files"].get(path, {}).get("how")
        # A file that merged without a conflict (not in the record) goes straight to the desktop's.
        steps = STEPS[STEPS.index(was) + 1:] if was in STEPS else ["file"]
        for how in steps:
            if now == theirs:
                break
            place(rec, path, how)
            with open(path, "rb") as f:
                if f.read() != now:
                    print(f"{path}: {how}")
                    changed = True
                    break
    return changed


def lost(rec):
    return {p: f for p, f in sorted(rec["files"].items()) if f["left_out"]}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("cmd", choices=["resolve", "lower", "patch", "list"])
    ap.add_argument("--record", required=True)
    ap.add_argument("--out")
    ap.add_argument("--also")
    ap.add_argument("files", nargs="*")
    a = ap.parse_args()
    os.chdir(git("rev-parse", "--show-toplevel").stdout.decode().strip())
    if a.cmd == "resolve":
        rev = lambda *r: git("rev-parse", *r).stdout.decode().strip()
        ours, theirs = rev("HEAD"), rev("MERGE_HEAD")
        base = git("merge-base", ours, theirs).stdout.decode().strip()
        rec = {"base": base, "ours": ours, "theirs": theirs, "files": {}}
    else:
        with open(a.record) as f:
            rec = json.load(f)
    code = 0
    if a.cmd == "resolve":
        resolve(rec)
    elif a.cmd == "lower":
        code = 0 if lower(rec, a.files) else 1
    elif a.cmd == "list":
        for p, f in lost(rec).items():
            print(f"{p}\t{f['how']}\t{f['left_out']}")
    elif a.cmd == "patch":
        files = list(lost(rec))
        data = git("diff", "--binary", "--full-index", rec["base"], rec["ours"], "--", *files).stdout if files else b""
        if a.also and files:
            data += git("diff", "--binary", "--full-index", f"{rec['ours']}...{a.also}", "--", *files).stdout
        with open(a.out, "wb") as f:
            f.write(data)
    if a.cmd in ("resolve", "lower"):
        with open(a.record, "w") as f:
            json.dump(rec, f, indent=1)
    sys.exit(code)


if __name__ == "__main__":
    main()
