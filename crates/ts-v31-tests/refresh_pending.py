#!/usr/bin/env python3
"""Regenerates the not-yet-ported tests from a fresh draft: PENDING gets the draft's blocks for the names it
already holds plus NAMES (taken out of tests/<stem>.rs if they are there).
usage: refresh_pending.py STEM DRAFT.rs PENDING.rs [NAME...]"""
import re, sys, os
stem, draft, pending = sys.argv[1:4]
extra = set(sys.argv[4:])
split = lambda s: [b for b in re.split(r"(?m)^(?=#\[test\]\n)", s) if b.strip()]
name = lambda b: re.search(r"fn (\w+)", b).group(1)
want = {name(b) for b in split(open(pending).read())} | extra
d = open(draft).read()
new = [b for b in split(d[d.index("#[test]"):]) if name(b) in want]
open(pending, "w").write("".join(new))
if extra:
    tp = os.path.join(os.path.dirname(os.path.abspath(__file__)), "tests", stem + ".rs")
    t = open(tp).read()
    i = t.index("#[test]")
    head, blocks = t[:i], split(t[i:])
    open(tp, "w").write(head + "".join(b for b in blocks if name(b) not in extra))
print(f"pending {len(new)}")
