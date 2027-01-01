#!/usr/bin/env python3
"""What the runners of GitHub remember from one run to the next, so that only what has changed is built again.

    tools/ci.py fresh          after `target` came back: what is as it was then gets an old date, everything else is new
    tools/ci.py keep [MB]      before `target` is kept: which files it was made of; more than MB (2500) is thrown away
    tools/ci.py room PREFIX…   of what is kept under PREFIX for this branch only the newest stays, or with PREFIX=2 two
                               (GitHub has 10 GB for all of it, and throws away what was not used for the longest time:
                               the dear things too)

Cargo goes by the date of a file, and a fresh checkout has only new ones: without this it builds all of our own crates again.
What is released is never built this way (.github/workflows/build.yml): there everything of ours is made anew.
"""
import json, os, pathlib, shutil, subprocess, sys, time
OLD = 1577836800  # 2020-01-01
TREE = pathlib.Path("target/.tree")

def tree():
    r = subprocess.run(["git", "ls-files", "-s", "-z"], check=True, capture_output=True, text=True).stdout.split("\0")
    return {n: h.split()[1] for h, n in (x.split("\t", 1) for x in r if x)}

def fresh():
    was = json.loads(TREE.read_text()) if TREE.exists() else {}; now = tree(); same = [n for n in now if was.get(n) == now[n]]
    moved = {n for n in was.keys() | now.keys() if was.get(n) != now.get(n)}; new = {str(p) for n in moved for p in pathlib.PurePath(n).parents}
    for n in same:
        # (a submodule that was not fetched, or a link that Windows does not know, has no time of its own)
        try: os.utime(n, (OLD, OLD), **({"follow_symlinks": False} if os.utime in os.supports_follow_symlinks else {}))
        except OSError: pass
    # (a folder is as old as it was only if nothing in it has changed: build scripts look at that)
    for d in {str(p) for n in now for p in pathlib.PurePath(n).parents} - new: os.utime(d, (OLD, OLD))
    print(f"{len(same)} of {len(now)} files are as they were" + (": " + ", ".join(sorted(moved)[:8]) if was else ""))

def keep(most=2500):
    t = pathlib.Path("target")
    for d in t.glob("**/incremental"): shutil.rmtree(d, ignore_errors=True)
    mb = sum(f.stat().st_size for f in t.rglob("*") if f.is_file() and not f.is_symlink()) >> 20
    if mb > most: shutil.rmtree(t); print(f"{mb} MB: too much of old, it begins anew"); return
    TREE.write_text(json.dumps(tree())); print(f"{mb} MB")

def room(prefixes):
    repo, ref = os.environ["GITHUB_REPOSITORY"], os.environ["GITHUB_REF"]
    def gh(*a): return subprocess.run(["gh", "api", *a], capture_output=True, text=True)
    for p in prefixes:
        p, _, most = p.partition("="); r = gh("-X", "GET", f"repos/{repo}/actions/caches", "-f", f"key={p}", "-f", f"ref={ref}", "-f", "per_page=100")
        if r.returncode: print(p, r.stderr.strip()[:200]); continue
        l = sorted(json.loads(r.stdout)["actions_caches"], key=lambda c: c["created_at"], reverse=True)
        for c in l[int(most or 1):]: gh("-X", "DELETE", f"repos/{repo}/actions/caches/{c['id']}"); print(f"gone: {c['key'][:70]} ({c['size_in_bytes'] >> 20} MB)")

if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["fresh"]: fresh()
    elif a[:1] == ["keep"]: keep(*map(int, a[1:2]))
    elif a[:1] == ["room"] and a[1:]: room(a[1:])
    else: sys.exit(__doc__)
