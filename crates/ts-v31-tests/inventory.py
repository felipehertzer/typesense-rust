#!/usr/bin/env python3
"""The port of v31's C++ tests, test by test.

Every `TEST_F(Fixture, Name)` / `TEST(Suite, Name)` in v31's `test/*.cpp` is matched with `fn Name` in
`tests/<file stem>.rs`. Status:
- pass / fail: ported, from the `cargo test` output;
- ignored: ported with `#[ignore = "reason"]` (reason starts with `blocked:`, `v31 bug:` or `deviation:`);
- n/a: listed in `not_applicable.tsv` (`file<TAB>test or *<TAB>reason`), e.g. tests of C++-only structures;
- todo: not ported yet.

usage: inventory.py V31_TEST_DIR [--run]   (writes STATUS.md next to this script; --run runs cargo test first)
"""
import collections
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def cpp_tests(test_dir):
    out = collections.OrderedDict()
    for name in sorted(os.listdir(test_dir)):
        if not name.endswith(".cpp"):
            continue
        src = open(os.path.join(test_dir, name), encoding="utf-8", errors="replace").read()
        pairs = re.findall(r"^TEST(?:_F)?\(\s*(\w+)\s*,\s*(\w+)\s*\)", src, re.M)
        counts = collections.Counter(t for _, t in pairs)
        # A name used by two fixtures of a file is ported as `Fixture_Name` (port.py).
        tests = [f"{fx}_{t}" if counts[t] > 1 else t for fx, t in pairs]
        if tests:
            out[name[:-4]] = tests
    return out


def external_ports():
    """`external_ports.tsv`: v31 files ported in another crate (`stem<TAB>crate<TAB>test file`), with the
    crate's own test names (matched case- and underscore-insensitively)."""
    out = {}
    path = os.path.join(HERE, "external_ports.tsv")
    if os.path.exists(path):
        for line in open(path, encoding="utf-8"):
            line = line.rstrip("\n")
            if not line or line.startswith("#"):
                continue
            stem, crate, file = line.split("\t")[:3]
            out.setdefault(stem, []).append((crate, file))
    return out


def _fns(path):
    src = open(path, encoding="utf-8").read()
    out = {}
    for m in re.finditer(r"#\[test\]\s*(#\[ignore(?:\s*=\s*\"([^\"]*)\")?\]\s*)?fn (\w+)\s*\(", src):
        out[m.group(3)] = m.group(2) if m.group(1) else None
    return out


def _norm(n):
    return n.replace("_", "").lower()


def rust_tests(stem, cpp_names=(), external=None):
    """The ported tests of a v31 file by C++ name: None, or the ignore reason. Also the C++ name -> Rust name
    map (the same name except for external ports)."""
    path = os.path.join(HERE, "tests", stem + ".rs")
    if os.path.exists(path):
        fns = _fns(path)
        return fns, {n: n for n in fns}
    if external and stem in external:
        fns = {}
        for _, file in external[stem]:
            fns.update(_fns(os.path.join(HERE, "..", "..", file)))
        by_norm = {_norm(n): n for n in fns}
        out, names = {}, {}
        for c in cpp_names:
            r = by_norm.get(_norm(c))
            if r is not None:
                out[c] = fns[r]
                names[c] = r
        return out, names
    return {}, {}


def not_applicable():
    out = {}
    path = os.path.join(HERE, "not_applicable.tsv")
    if os.path.exists(path):
        for line in open(path, encoding="utf-8"):
            line = line.rstrip("\n")
            if not line or line.startswith("#"):
                continue
            f, t, why = line.split("\t", 2)
            out[(f, t)] = why
    return out


def run_results(external=None):
    cmds = [["cargo", "test", "--release", "-p", "ts-v31-tests", "--no-fail-fast", "--", "--test-threads=4"]]
    for crate, file in sorted({e for files in (external or {}).values() for e in files}):
        target = os.path.splitext(os.path.basename(file))[0]
        cmds.append(["cargo", "test", "--release", "-p", crate, "--test", target, "--no-fail-fast"])
    res = {}
    for cmd in cmds:
        r = subprocess.run(cmd, cwd=os.path.join(HERE, "..", ".."), capture_output=True, text=True)
        for line in (r.stdout + r.stderr).splitlines():
            m = re.match(r"test (\w+) \.\.\. (ok|FAILED|ignored)", line)
            if m:
                res[m.group(1)] = m.group(2)
    return res


def main():
    test_dir = sys.argv[1]
    external = external_ports()
    results = run_results(external) if "--run" in sys.argv else {}
    na = not_applicable()
    totals = collections.Counter()
    rows = []
    details = []
    for stem, tests in cpp_tests(test_dir).items():
        rs, names = rust_tests(stem, tests, external)
        c = collections.Counter()
        for t in tests:
            if (stem, t) in na or (stem, "*") in na:
                st = "n/a"
            elif t in rs and rs[t] is not None:
                st = "ignored"
                details.append(f"| {stem} | {t} | {rs[t]} |")
            elif t in rs:
                st = {"ok": "pass", "FAILED": "fail"}.get(results.get(names.get(t, t)), "ported")
                if st == "fail":
                    details.append(f"| {stem} | {t} | FAILS |")
            else:
                st = "todo"
            c[st] += 1
        totals.update(c)
        rows.append((stem, len(tests), c))
    total = sum(n for _, n, _ in rows)
    with open(os.path.join(HERE, "STATUS.md"), "w") as f:
        f.write("# v31 C++ tests ported to Rust\n\n")
        f.write("Generated by `inventory.py` (do not edit). Status per v31 `TEST_F`: see the script's docstring.\n\n")
        f.write(f"**{total} tests:** " + ", ".join(f"{k} {totals[k]}" for k in ["pass", "ported", "fail", "ignored", "n/a", "todo"] if totals[k]) + "\n\n")
        f.write("| file | tests | pass | fail | ignored | n/a | todo |\n|---|---:|---:|---:|---:|---:|---:|\n")
        for stem, n, c in rows:
            f.write(f"| {stem} | {n} | {c['pass'] + c['ported']} | {c['fail']} | {c['ignored']} | {c['n/a']} | {c['todo']} |\n")
        if details:
            f.write("\n## Not passing\n\n| file | test | why |\n|---|---|---|\n")
            f.write("\n".join(details) + "\n")
    print(f"{total} tests: " + ", ".join(f"{k} {totals[k]}" for k in ["pass", "ported", "fail", "ignored", "n/a", "todo"] if totals[k]))


if __name__ == "__main__":
    main()
