#!/usr/bin/env python3
"""Keeps the tests of a `port.py` draft that compile; moves the others to a pending file for the hand pass.

The draft is a header (setup code) followed by `#[test]` blocks. The script writes the header and every
block to `tests/<stem>.rs`, compiles, drops the blocks the errors point into, and repeats until the file
compiles. Dropped blocks go to PENDING (appended), one per test, to be ported by hand.

usage: split_draft.py STEM DRAFT.rs PENDING.rs
"""
import re
import subprocess
import sys
import os

HERE = os.path.dirname(os.path.abspath(__file__))


def parse(draft):
    i = draft.index("#[test]")
    header, rest = draft[:i], draft[i:]
    blocks = [b for b in re.split(r"(?m)^(?=#\[test\]\n)", rest) if b.strip()]
    return header, blocks


def compile_errors(stem):
    """(compiled, {line: [error messages]}) for tests/STEM.rs."""
    r = subprocess.run(["cargo", "test", "-p", "ts-v31-tests", "--test", stem, "--no-run", "--message-format=short"],
                       cwd=os.path.join(HERE, "..", ".."), capture_output=True, text=True)
    lines = {}
    for m in re.finditer(rf"tests/{stem}\.rs:(\d+):\d+: error(?:\[\w+\])?: (.*)", r.stderr):
        lines.setdefault(int(m.group(1)), []).append(m.group(2))
    ok = r.returncode == 0
    if not ok and not lines:
        sys.stderr.write(r.stderr[-3000:])
    return ok, lines


def main():
    stem, draft_path, pending_path = sys.argv[1:4]
    header, blocks = parse(open(draft_path, encoding="utf-8").read())
    out = os.path.join(HERE, "tests", stem + ".rs")
    dropped = []
    for _ in range(30):
        text = header + "".join(blocks)
        open(out, "w").write(text)
        ok, err_lines = compile_errors(stem)
        if ok:
            break
        if not err_lines:
            sys.exit("errors outside the tests: fix the header")
        starts = []
        line = header.count("\n") + 1
        for b in blocks:
            starts.append(line)
            line += b.count("\n")
        bad = {}
        for el, msgs in sorted(err_lines.items()):
            idx = max((k for k, s in enumerate(starts) if s <= el), default=None)
            if idx is not None:
                bad.setdefault(idx, []).extend(f"// ERR line {el - starts[idx] + 1}: {m}" for m in msgs)
        if not bad:
            sys.exit("errors in the header: fix it")
        # The block's errors go above it in the pending file (first 6), for the hand pass.
        dropped += ["\n".join(bad[k][:6]) + "\n" + blocks[k] for k in sorted(bad)]
        blocks = [b for k, b in enumerate(blocks) if k not in bad]
    with open(pending_path, "a") as f:
        f.write("".join(dropped))
    names = lambda bs: [re.search(r"fn (\w+)", b).group(1) for b in bs]
    print(f"kept {len(blocks)}, pending {len(dropped)}: {', '.join(names(dropped))}")


if __name__ == "__main__":
    main()
