"""Copies shared sources into the packages that cannot reference files outside their folder.

  python tools/sync.py          copy
  python tools/sync.py --check  fail when a copy differs (used in CI)
"""
import os
import shutil
import sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")

LUA = ["valkyr_core.lua", "sha256_native.lua", "rp_firewall.lua", "rp_state.lua"]
FIVEM_SHARED = [
    "server/locale.lua", "server/main.lua", "server/discord.lua", "server/bans.lua", "server/economy.lua",
    "server/firewall.lua", "server/entities.lua", "server/txadmin.lua", "server/boot.lua",
    "server/frameworks/qbcore.lua", "server/frameworks/standalone.lua", "client/baits.lua",
]

COPIES = []  # (source, destination), relative to ROOT
for pkg in ("roleplay/fivem-rp", "roleplay/redm-rp"):
    for f in LUA:
        COPIES.append(("shared/lua/" + f, pkg + "/lib/" + f))
for f in FIVEM_SHARED:
    COPIES.append(("roleplay/fivem-rp/" + f, "roleplay/redm-rp/" + f))

# Extra copies registered by packages: tools/copies.txt lines "src -> dst"
extra = os.path.join(ROOT, "tools", "copies.txt")
if os.path.exists(extra):
    for line in open(extra, encoding="utf-8"):
        line = line.strip()
        if line and not line.startswith("#"):
            a, b = [x.strip() for x in line.split("->")]
            COPIES.append((a, b))


def main():
    check = "--check" in sys.argv
    bad = 0
    for src, dst in COPIES:
        s, d = os.path.join(ROOT, src), os.path.join(ROOT, dst)
        if not os.path.exists(s):
            print("missing source", src)
            bad += 1
            continue
        same = os.path.exists(d) and open(s, "rb").read() == open(d, "rb").read()
        if same:
            continue
        if check:
            print("out of sync:", dst)
            bad += 1
        else:
            os.makedirs(os.path.dirname(d), exist_ok=True)
            shutil.copyfile(s, d)
            print("copied", dst)
    sys.exit(1 if bad else 0)


main()
