#!/usr/bin/env python3
"""Lists what the desktop's app is made of, from its own source, so that a file or a crate the desktop adds is in the
Android backend too, with nobody adding it here (docs/design/android-backend.md).

  sync.py          writes src/desktop.rs, the crates in Cargo.toml and Cargo.lock's start
  sync.py --check  exit 1 when they are not what the desktop's source says

- src/desktop.rs: the files of ../app/src that install_modules.rs needs, found by their `crate::name` uses. The ones we
  have ourselves (src/<name>.rs) are ours.
- Cargo.toml: between the two "sync.py" lines, those of the app's dependencies that these files use.
- Cargo.lock starts as the desktop's, so its versions are the ones the desktop is tested with. It is not checked in.
"""
import json
import re
import shutil
import sys
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
APP = HERE.parent / "app"
BEGIN, END = "# sync.py: the desktop app's", "# sync.py: end"


def uses(text: str) -> set[str]:
    """The names of the crate's top modules that `text` uses."""
    text = re.sub(r"//.*", "", text)
    found = set(re.findall(r"\bcrate::(\w+)", text))
    for group in re.findall(r"\bcrate::\{([^;]*)\};", text):
        found |= set(re.findall(r"(?:^|,)\s*(\w+)", group))
    return found


def desktop_files() -> dict[str, Path]:
    """Each of the app's files the library needs, by its module's name."""
    names, todo = {}, ["install_modules"]
    while todo:
        name = todo.pop()
        if name in names or (HERE / "src" / f"{name}.rs").exists():
            continue
        # (A phone's own version of a file, which iOS uses, is the one for us.)
        file = next((f for d in ("mobile", ".") if (f := APP / "src" / d / f"{name}.rs").is_file()), None)
        if file is None:
            continue  # iOS's alone, or an item of the app's main.rs: the compiler says so if it is needed
        names[name] = file
        todo += sorted(uses(file.read_text()))
    return dict(sorted(names.items()))


def desktop_rs() -> str:
    head = "// Written by sync.py: the desktop app's own files, as they are.\n"
    paths = {name: file.relative_to(APP / "src").as_posix() for name, file in desktop_files().items()}
    return head + "".join(f'#[path = "../../app/src/{path}"]\npub mod {name};\n' for name, path in paths.items())


def sources() -> str:
    """Every line of the library: ours, and the desktop's files it takes in."""
    ours = [f.read_text() for f in sorted((HERE / "src").rglob("*.rs"))]
    paths = re.findall(r'#\[path = "([^"]+)"\]', "".join(ours) + desktop_rs())
    # (host.rs's paths are from src/host.rs, desktop.rs's from src/desktop.rs: the same folder.)
    text = "".join(ours) + "".join((HERE / "src" / p).read_text() for p in paths)
    return re.sub(r"//.*", "", text)


def value(v) -> str:
    if isinstance(v, dict):
        return "{ " + ", ".join(f"{k} = {value(x)}" for k, x in v.items()) + " }"
    return json.dumps(v)


def dependencies() -> str:
    """The app's, where the library uses them; what the workspace says of one is written out."""
    app = tomllib.loads((APP / "Cargo.toml").read_text())["dependencies"]
    shared = tomllib.loads((HERE.parent / "Cargo.toml").read_text())["workspace"]["dependencies"]
    text, lines = sources(), []
    for name, spec in sorted(app.items()):
        if not re.search(rf"(?<![\w:]){name.replace('-', '_')}::", text):
            continue
        if isinstance(spec, dict) and spec.pop("workspace", False):
            own = shared[name]
            own = dict(own) if isinstance(own, dict) else {"version": own}
            if "path" in own:
                own["path"] = "../" + own["path"]
            features = own.get("features", []) + spec.pop("features", [])
            spec = own | spec | ({"features": features} if features else {})
        lines.append(f"{name} = {value(spec)}\n")
    return "".join(lines)


def cargo_toml() -> str:
    text = (HERE / "Cargo.toml").read_text()
    before, rest = text.split(BEGIN, 1)
    first, rest = rest.split("\n", 1)
    return before + BEGIN + first + "\n" + dependencies() + END + rest.split(END, 1)[1]


def main() -> int:
    wanted = {HERE / "src" / "desktop.rs": desktop_rs(), HERE / "Cargo.toml": cargo_toml()}
    changed = [p for p, text in wanted.items() if not p.exists() or p.read_text() != text]
    if "--check" in sys.argv[1:]:
        for p in changed:
            print(f"{p.relative_to(HERE)} is not what the desktop's source says: run sync.py", file=sys.stderr)
        return 1 if changed else 0
    for p in changed:
        p.write_text(wanted[p])
        print(f"wrote {p.relative_to(HERE)}")
    shutil.copyfile(HERE.parent / "Cargo.lock", HERE / "Cargo.lock")
    return 0


if __name__ == "__main__":
    sys.exit(main())
