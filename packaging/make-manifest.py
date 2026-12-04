#!/usr/bin/env python3
"""Stage release files, write payload assets and build the release manifest.

The installer (installer/) reads manifest.json: every file of every target
with its size, SHA-256, target and component, plus the release asset that
holds it. Steps, run per target in the release workflow and once at the end:

  make-manifest.py stage   --target T --build-dir target/T/release --out dist/stage
  make-manifest.py payload --target T --stage dist/stage --out dist/payload
  make-manifest.py merge   --version 1.2.3 --out dist/manifest.json dist/payload/manifest-*.json

`stage` lays the files out exactly as they are installed (bin/, lib/,
include/, licenses). `payload` copies each staged file to a flat asset named
payload-<target>-<path with / replaced by .> (target independent files use
"any") and writes a manifest fragment. `merge` joins the fragments.
Standard library only.
"""

import argparse
import hashlib
import json
import os
import shutil
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DOCS = ["LICENSE-MIT", "LICENSE-APACHE", "README.md"]


def binaries(target):
    exe = ".exe" if "windows" in target else ""
    return [("valkyr-server" + exe, "server"), ("valkyr" + exe, "cli")]


def libraries(target):
    if "windows" in target:
        return ["valkyr_ffi.dll", "valkyr_ffi.dll.lib", "valkyr_ffi.lib"]
    if "apple" in target:
        return ["libvalkyr_ffi.dylib", "libvalkyr_ffi.a"]
    return ["libvalkyr_ffi.so", "libvalkyr_ffi.a"]


def component_of(path, target):
    name = path.split("/")[-1]
    for b, comp in binaries(target):
        if path == "bin/" + b:
            return comp
    if path.startswith("lib/") or path.startswith("include/"):
        return "sdk"
    if path.startswith("dashboard/"):
        return "dashboard"
    if name in DOCS:
        return "base"
    raise SystemExit("no component for " + path)


def target_of(path, target):
    # Licenses, readme and the C header are the same on every platform.
    if path in DOCS or path.startswith("include/") or path.startswith("dashboard/"):
        return "any"
    return target


def copy(src, dst):
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    shutil.copyfile(src, dst)


def stage(args):
    out = args.out
    if os.path.isdir(out):
        shutil.rmtree(out)
    for b, _ in binaries(args.target):
        copy(os.path.join(args.build_dir, b), os.path.join(out, "bin", b))
        if not b.endswith(".exe"):
            os.chmod(os.path.join(out, "bin", b), 0o755)
    for lib in libraries(args.target):
        copy(os.path.join(args.build_dir, lib), os.path.join(out, "lib", lib))
    copy(os.path.join(ROOT, "crates", "valkyr-ffi", "include", "valkyr.h"),
         os.path.join(out, "include", "valkyr.h"))
    for d in DOCS:
        p = os.path.join(ROOT, d)
        if os.path.isfile(p):
            copy(p, os.path.join(out, d))
        else:
            print("warning: %s not found, not staged" % d, file=sys.stderr)
    print("staged %s into %s" % (args.target, out))


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


def payload(args):
    os.makedirs(args.out, exist_ok=True)
    files = []
    for dirpath, _, names in os.walk(args.stage):
        for n in sorted(names):
            full = os.path.join(dirpath, n)
            rel = os.path.relpath(full, args.stage).replace(os.sep, "/")
            tgt = target_of(rel, args.target)
            asset = "payload-%s-%s" % (tgt, rel.replace("/", "."))
            shutil.copyfile(full, os.path.join(args.out, asset))
            entry = {
                "path": rel,
                "size": os.path.getsize(full),
                "sha256": sha256(full),
                "target": tgt,
                "component": component_of(rel, args.target),
                "asset": asset,
            }
            if rel.startswith("bin/"):
                entry["exec"] = True
            files.append(entry)
    files.sort(key=lambda f: (f["target"], f["path"]))
    frag = os.path.join(args.out, "manifest-%s.json" % args.target)
    with open(frag, "w", newline="\n", encoding="utf-8") as f:
        json.dump({"files": files}, f, indent=2)
        f.write("\n")
    print("wrote %s (%d files)" % (frag, len(files)))


def merge(args):
    by_key = {}
    for frag in args.fragments:
        with open(frag, encoding="utf-8") as f:
            for e in json.load(f)["files"]:
                key = (e["target"], e["path"])
                old = by_key.get(key)
                if old and old["sha256"] != e["sha256"]:
                    raise SystemExit("%s differs between targets" % e["path"])
                by_key[key] = e
    version = args.version.lstrip("v")
    files = [by_key[k] for k in sorted(by_key)]
    with open(args.out, "w", newline="\n", encoding="utf-8") as f:
        json.dump({"version": version, "files": files}, f, indent=2)
        f.write("\n")
    print("wrote %s: version %s, %d files" % (args.out, version, len(files)))


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("stage")
    s.add_argument("--target", required=True)
    s.add_argument("--build-dir", required=True)
    s.add_argument("--out", required=True)
    s.set_defaults(func=stage)
    s = sub.add_parser("payload")
    s.add_argument("--target", required=True)
    s.add_argument("--stage", required=True)
    s.add_argument("--out", required=True)
    s.set_defaults(func=payload)
    s = sub.add_parser("merge")
    s.add_argument("--version", required=True)
    s.add_argument("--out", required=True)
    s.add_argument("fragments", nargs="+")
    s.set_defaults(func=merge)
    args = p.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()
