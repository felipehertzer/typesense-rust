#!/usr/bin/env python3
"""Moves the named tests from a pending draft to tests/<stem>.rs (appended), for the hand pass.
usage: take.py STEM PENDING.rs NAME..."""
import re, sys, os
stem, pending, names = sys.argv[1], sys.argv[2], set(sys.argv[3:])
s = open(pending).read()
blocks = [b for b in re.split(r"(?m)^(?=#\[test\]\n)", s) if b.strip()]
take = [b for b in blocks if re.search(r"fn (\w+)", b).group(1) in names]
keep = [b for b in blocks if b not in take]
open(pending, "w").write("".join(keep))
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "tests", stem + ".rs"), "a") as f:
    f.write("".join(take))
print(f"moved {len(take)}, {len(keep)} left")
