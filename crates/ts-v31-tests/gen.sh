#!/bin/bash
# Regenerates tests/STEM.rs from Typesense's test/STEM.cpp: header (hand/STEM.header.rs) + port.py draft, the hand
# edits (hand/STEM.py) applied to the draft, then split_draft.py (what compiles stays, the rest goes to the pending
# file in $PORT_DRAFTS).
# usage: V31_SRC=/path/to/typesense [PORT_DRAFTS=dir] gen.sh STEM "PRELUDE"
set -eu
STEM=$1; PRELUDE=$2
HERE=$(cd "$(dirname "$0")" && pwd)
V=${V31_SRC:?set V31_SRC to a Typesense checkout of the v31 line}
D=${PORT_DRAFTS:-$HERE/../../target/port-drafts}
mkdir -p "$D"
cp "$HERE/hand/$STEM.header.rs" "$D/$STEM.draft.rs"
python3 "$HERE/port.py" "--prelude=$PRELUDE" "--rules=$HERE/hand/$STEM.py" "$V/test/$STEM.cpp" >> "$D/$STEM.draft.rs"
python3 - "$D/$STEM.draft.rs" "$HERE/hand/$STEM.py" <<'PY'
import re, sys, runpy
draft, hand = sys.argv[1], sys.argv[2]
hand_vars = runpy.run_path(hand) if __import__("os").path.exists(hand) else {}
edits = hand_vars.get("EDITS", [])
# Regex rewrites of the converted Rust (`RS_RULES` of hand/STEM.py: (pattern, replacement)), on every test.
rs_rules = hand_vars.get("RS_RULES", [])
s = open(draft).read()
head, rest = s[:s.index("#[test]")], s[s.index("#[test]"):]
blocks = [b for b in re.split(r"(?m)^(?=#\[test\]\n)", rest) if b.strip()]
missing = []
for k, b in enumerate(blocks):
    for pattern, repl in rs_rules:
        b = re.sub(pattern, repl, b)
    blocks[k] = b
for test, old, new in edits:
    hit = False
    for k, b in enumerate(blocks):
        if test != "*" and re.search(r"fn (\w+)", b).group(1) != test:
            continue
        if old is None:  # a hand port of the whole test
            blocks[k] = new.strip("\n") + "\n\n"
            hit = True
        elif old in b:
            blocks[k] = b.replace(old, new)
            hit = True
    if not hit:
        missing.append((test, old[:60]))
open(draft, "w").write(head + "".join(blocks))
for m in missing:
    print("hand edit not applied:", m)
PY
rm -f "$D/$STEM.pending.rs"
python3 "$HERE/split_draft.py" "$STEM" "$D/$STEM.draft.rs" "$D/$STEM.pending.rs"
# Formatted as the rest of the code (the repository's rustfmt.toml), so a regeneration leaves no format change.
rustfmt --edition 2024 "$HERE/tests/$STEM.rs"
