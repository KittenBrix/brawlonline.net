#!/usr/bin/env python3
"""Makes a game client's pack: a zip of a folder's files with a ppo-engine.json (docs/adding-a-game-client.md).

    make_pack.py <folder> <out folder> --backend fake --version 1.1.0 --core 0.2.77 --library lib/libfake_engine.so \\
        [--host abi] [--host-abi 1] [--feature core --feature readOnlyCard] [--arch arm64]

All files of the folder go in. It prints the zip's path and its SHA-256, as a line of a release's SHA256SUMS.
"""
import argparse
import hashlib
import json
import pathlib
import sys
import zipfile

MANIFEST = "ppo-engine.json"

args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
args.add_argument("folder", type=pathlib.Path)
args.add_argument("out", type=pathlib.Path)
args.add_argument("--backend", required=True, help="the client's id in the launcher's registry")
args.add_argument("--version", required=True)
args.add_argument("--core", required=True, help="the launcher version (lib/core) its game code goes with")
args.add_argument("--library", required=True, help="its path in the folder")
args.add_argument("--host", default="abi", help="abi or android-sdl")
args.add_argument("--host-abi", type=int, default=1)
args.add_argument("--feature", action="append", default=[], help="core, readOnlyCard, playback...")
args.add_argument("--arch", default="arm64", choices=["arm64", "x86_64"])
args = args.parse_args()

files = {p.relative_to(args.folder).as_posix(): p for p in sorted(args.folder.rglob("*")) if p.is_file() and p.name != MANIFEST}
if args.library not in files:
    sys.exit(f"{args.library} is not in {args.folder}")
manifest = {
    "v": 1,
    "backend": args.backend,
    "version": args.version,
    "core": args.core,
    "host": args.host,
    "hostAbi": args.host_abi,
    "library": args.library,
    "features": {name: True for name in args.feature},
    "sha256": {name: hashlib.sha256(path.read_bytes()).hexdigest() for name, path in files.items()},
}
args.out.mkdir(parents=True, exist_ok=True)
pack = args.out / f"ppo-engine-{args.backend}-v{args.version}-android-{args.arch}.zip"
with zipfile.ZipFile(pack, "w", zipfile.ZIP_DEFLATED) as out:
    out.writestr(MANIFEST, json.dumps(manifest, indent=2) + "\n")
    for name, path in files.items():
        out.write(path, name)
print(pack, file=sys.stderr)
print(f"{hashlib.sha256(pack.read_bytes()).hexdigest()}  {pack.name}")
