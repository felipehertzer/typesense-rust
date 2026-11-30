#!/usr/bin/env python3
"""First pass of porting a v31 C++ test file to the Rust harness (`src/lib.rs`).

It rewrites the common idioms (declarations, `collection->search(...)`, nlohmann accessors, gtest
assertions, initializer lists, raw strings) and leaves the rest for the hand pass: the output is a
starting point that must compile and pass test by test, not a finished port.

usage: port.py V31_TEST.cpp [TEST_NAME ...] > draft.rs
"""
import re
import sys


def blocks(src):
    """(name, body) of each TEST_F / TEST, by brace matching."""
    for m in re.finditer(r"^TEST(?:_F)?\(\s*(\w+)\s*,\s*(\w+)\s*\)\s*\{", src, re.M):
        i = m.end()
        depth = 1
        j = i
        in_str = None
        while j < len(src) and depth:
            c = src[j]
            if in_str:
                if c == "\\":
                    j += 2
                    continue
                if c == in_str:
                    in_str = None
            elif src.startswith('R"', j):
                k = src.index("(", j)
                delim = src[j + 2:k]
                end = src.index(")" + delim + '"', k)
                j = end + len(delim) + 2
                continue
            elif c in "\"'":
                in_str = c
            elif src.startswith("//", j):
                j = src.index("\n", j)
                continue
            elif c == "{":
                depth += 1
            elif c == "}":
                depth -= 1
            j += 1
        yield m.group(1), m.group(2), src[i:j - 1]


def merge_literals(s):
    """Adjacent C++ string literals separated only by whitespace become one (C++ concatenates them)."""
    out = []
    i = 0
    n = len(s)
    while i < n:
        c = s[i]
        if s.startswith("//", i):
            j = s.find("\n", i)
            j = n if j < 0 else j
            out.append(s[i:j])
            i = j
            continue
        if c == "'" and i + 2 < n:
            j = i + 1
            while j < n and s[j] != "'":
                j += 2 if s[j] == "\\" else 1
            out.append(s[i:j + 1])
            i = j + 1
            continue
        if s.startswith('R"', i):
            k = s.index("(", i)
            delim = s[i + 2:k]
            j = s.index(")" + delim + '"', k) + len(delim) + 2
            out.append(s[i:j])
            i = j
            continue
        if c == '"':
            parts = []
            while True:
                j = i + 1
                while j < n and s[j] != '"':
                    j += 2 if s[j] == "\\" else 1
                parts.append(s[i + 1:j])
                k = j + 1
                while k < n and s[k] in " \t\n\r":
                    k += 1
                if k < n and s[k] == '"':
                    i = k
                    continue
                i = j + 1
                break
            out.append('"' + "".join(parts) + '"')
            continue
        out.append(c)
        i += 1
    return "".join(out)


def split_top(args):
    out, depth, cur, q = [], 0, "", None
    for c in args:
        if q:
            cur += c
            if c == q and not cur.endswith("\\" + q):
                q = None
            continue
        if c in "\"'":
            q = c
        elif c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
        elif c == "," and depth == 0:
            out.append(cur)
            cur = ""
            continue
        cur += c
    out.append(cur)
    return [a.strip() for a in out]


def rewrite_add(s):
    """`x.add(doc, op[, id[, dirty]])` → `x.add_with(doc, op, id, dirty)` with v31's defaults."""
    out, i = [], 0
    while True:
        j = s.find(".add(", i)
        if j < 0:
            out.append(s[i:])
            return "".join(out)
        k, depth = j + 5, 1
        while depth:
            if s[k] in "([{":
                depth += 1
            elif s[k] in ")]}":
                depth -= 1
            k += 1
        args = split_top(s[j + 5:k - 1])
        # C++ passes the document by const reference: a variable is borrowed, not moved.
        if args and re.fullmatch(r"[A-Za-z_]\w*", args[0].strip()):
            args[0] = "&" + args[0].strip()
        if len(args) > 1:
            while len(args) < 3:
                args.append('""')
            if len(args) < 4:
                args.append("dirty_values::COERCE_OR_REJECT")
            out.append(s[i:j] + ".add_with(" + ", ".join(args) + ")")
        else:
            out.append(s[i:j] + ".add(" + ", ".join(args) + ")")
        i = k


def rewrite_call(s, name, borrow=(), borrow_mut=(), defaults=()):
    """`x.name(args)`: arguments at `borrow` that are plain variables are borrowed (C++ passes them by const
    reference), those at `borrow_mut` mutably (non-const references); missing trailing arguments take
    `defaults` (C++ default arguments)."""
    out, i = [], 0
    while True:
        j = s.find(name, i)
        if j < 0:
            out.append(s[i:])
            return "".join(out)
        k, depth = j + len(name), 1
        while depth:
            if s[k] in "([{":
                depth += 1
            elif s[k] in ")]}":
                depth -= 1
            k += 1
        args = [a.strip() for a in split_top(s[j + len(name):k - 1])]
        while len(args) < len(defaults) and defaults[len(args)]:
            args.append(defaults[len(args)])
        for p in borrow:
            if p < len(args) and re.fullmatch(r"[A-Za-z_]\w*", args[p]):
                args[p] = "&" + args[p]
        for p in borrow_mut:
            if p < len(args) and re.fullmatch(r"[A-Za-z_]\w*", args[p]):
                args[p] = "&mut " + args[p]
        out.append(s[i:j] + name + ", ".join(args) + ")")
        i = k


def json_literals(s):
    """`nlohmann::json::object({{"k", v}, …})` → `json!({"k": v, …})`, `nlohmann::json::array({a, …})` →
    `json!([a, …])`; a variable inside is copied (cloned), as C++ copies it."""
    def value(v):
        v = v.strip()
        m = re.match(r"nlohmann::json::(object|array)\(\s*(\{.*\})\s*\)$", v, re.S)
        if m:
            return literal(m.group(1), m.group(2))
        # A nested initializer list (`{{"k", v}, …}` or `{a, b}`): nlohmann reads it as an object or an array.
        if v.startswith("{"):
            return json_init(v)
        if re.fullmatch(r"[A-Za-z_]\w*", v) and v not in ("true", "false"):
            return v + ".clone()"
        return v
    def literal(kind, braces):
        items = [x for x in split_top(braces.strip()[1:-1]) if x.strip()]
        if kind == "array":
            return "[" + ", ".join(value(x) for x in items) + "]"
        pairs = []
        for item in items:
            k, v = split_top(item.strip()[1:-1])
            pairs.append(f"{k.strip()}: {value(v)}")
        # Object braces as markers until the end, so the brace-list rules leave them alone.
        return "\x02" + ", ".join(pairs) + "\x03"
    out, i = [], 0
    while True:
        m = re.compile(r"nlohmann::json::(object|array)\(\s*\{").search(s, i)
        if not m:
            out.append(s[i:])
            return "".join(out)
        start = m.start()
        k, depth = s.index("(", start) + 1, 1
        while depth:
            if s[k] in "([{":
                depth += 1
            elif s[k] in ")]}":
                depth -= 1
            k += 1
        inner = s[s.index("(", start) + 1:k - 1]
        out.append(s[i:start] + "json!(" + literal(m.group(1), inner) + ")")
        i = k


# An operand of `?:`: a string, a number, a variable with calls/indexes, or a parenthesized expression.
ATOM = (r'(?:"\x01\d+\x01"|-?\d+(?:\.\d+)?|[A-Za-z_][\w:]*(?:\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\))?(?:\[[^\]]*\])*(?:\.\w+(?:\([^()]*\))?(?:\[[^\]]*\])*)*'
        r'|\((?:[^()]|\([^()]*\))*\)(?:\.\w+\([^()]*\))*)')

RUST_SCALAR = {"float": "f64", "double": "f64", "int": "i64", "size_t": "i64", "uint32_t": "i64", "uint64_t": "i64",
               "int64_t": "i64", "int32_t": "i64", "long": "i64", "bool": "bool", "std::string": "&str",
               "nlohmann::json": "Value"}


def vector_literal(braces, depth, scalar):
    """`{a, {b, c}}` at `depth` vector levels → `vec![a, vec![b, c]]`; float items get `.0`, json items that are
    nlohmann initializer lists (`{{"k", v}, …}`) become `json!` objects."""
    items = [re.sub(r"//[^\n]*", "", x).strip() for x in split_top(braces.strip()[1:-1])]
    out = []
    for x in items:
        if not x:
            continue
        if depth > 1 and x.startswith("{"):
            out.append(vector_literal(x, depth - 1, scalar))
        elif scalar == "Value" and x.startswith("{"):
            out.append("json!(" + json_init(x) + ")")
        elif scalar == "f64" and re.fullmatch(r"-?\d+", x):
            out.append(x + ".0")
        else:
            out.append(x)
    return "vec![" + ", ".join(out) + "]"


def drop_gtest_messages(s):
    """`ASSERT_XX(a, b) << "why" << x;` (over several lines too) → `ASSERT_XX(a, b);`: gtest's failure message."""
    out, i = [], 0
    pat = re.compile(r"\b(?:ASSERT|EXPECT)_\w+\(")
    while True:
        m = pat.search(s, i)
        if not m:
            out.append(s[i:])
            return "".join(out)
        k, depth = m.end(), 1
        while k < len(s) and depth:
            if s[k] == "(":
                depth += 1
            elif s[k] == ")":
                depth -= 1
            k += 1
        msg = re.match(r"\s*<<", s[k:])
        if depth or not msg:
            out.append(s[i:k])
            i = k
            continue
        end = s.find(";", k)
        out.append(s[i:k])
        i = end if end >= 0 else k


def json_temporaries(s):
    """`nlohmann::json{…}` and `nlohmann::json({…})` (a temporary built from an initializer list) → `json!(…)`."""
    out, i = [], 0
    pat = re.compile(r"\bnlohmann::json\s*(\(\s*)?\{")
    while True:
        m = pat.search(s, i)
        if not m:
            out.append(s[i:])
            return "".join(out)
        k, depth = m.end(), 1
        while k < len(s) and depth:
            if s[k] == "{":
                depth += 1
            elif s[k] == "}":
                depth -= 1
            k += 1
        close = re.match(r"\s*\)", s[k:]) if m.group(1) else None
        if depth or (m.group(1) and not close):
            out.append(s[i:m.end()])
            i = m.end()
            continue
        braces = re.sub(r"//[^\n]*", "", s[m.end() - 1:k])
        # Temporaries and `nlohmann::json::array/object({…})` nested inside come first.
        braces = "{" + json_literals(json_temporaries(braces[1:-1])) + "}"
        out.append(s[i:m.start()] + f"json!({json_init(braces)})")
        i = k + (close.end() if close else 0)


def json_push_backs(s):
    """`x.push_back({…})` on a json value (an indexed json, `embedded_params_vec`, or a json variable of the
    test) → `x.push_back(json!(…))`: nlohmann reads the list as an object or an array."""
    names = set(re.findall(r"\bnlohmann::json\s+(\w+)", s))
    alt = "|".join(sorted(names, key=len, reverse=True)) or "(?!)"
    pat = re.compile(r"(?:\b[\w.]*embedded_params_vec|\b\w+(?:\[[^\]\n]+\])+|\b(?:" + alt + r"))\.push_back\(\s*\{")
    out, i = [], 0
    while True:
        m = pat.search(s, i)
        if not m:
            out.append(s[i:])
            return "".join(out)
        k, depth = m.end(), 1
        while k < len(s) and depth:
            if s[k] == "{":
                depth += 1
            elif s[k] == "}":
                depth -= 1
            k += 1
        close = re.match(r"\s*\)", s[k:])
        if depth or not close:
            out.append(s[i:m.end()])
            i = m.end()
            continue
        braces = re.sub(r"//[^\n]*", "", s[m.end() - 1:k])
        braces = "{" + json_literals(json_temporaries(braces[1:-1])) + "}"
        head = s[m.start():m.end()]
        head = head[:head.rindex("(") + 1]
        out.append(s[i:m.start()] + head + f"json!({json_init(braces)}))")
        i = k + close.end()


def json_call_args(s):
    """A nlohmann object built from an initializer list in a call's arguments (`f(x, {{"k", v}, …})`) →
    `json!({…})`. Runs after the map and lambda rules, which take their own brace arguments first."""
    out, i = [], 0
    pat = re.compile(r"([(,]\s*)\{(?=\s*\{\s*\"\x01\d+\x01\"\s*,)")
    while True:
        m = pat.search(s, i)
        if not m:
            out.append(s[i:])
            return "".join(out)
        start = m.end() - 1
        k, depth = start + 1, 1
        while k < len(s) and depth:
            if s[k] == "{":
                depth += 1
            elif s[k] == "}":
                depth -= 1
            k += 1
        close = re.match(r"\s*[),]", s[k:])
        if depth or not close:
            out.append(s[i:m.end()])
            i = m.end()
            continue
        braces = re.sub(r"//[^\n]*", "", s[start:k])
        init = json_init(braces)
        if not init.startswith("\x02"):
            out.append(s[i:m.end()])
            i = m.end()
            continue
        out.append(s[i:m.start()] + m.group(1) + f"json!({init})")
        i = k


def json_brace_inits(s):
    """`nlohmann::json x = {…};` at any depth of braces → `nlohmann::json x = json!(…);`; also `x = {{…}};` for
    a json variable `x` declared in the test."""
    names = set(re.findall(r"\bnlohmann::json\s+(\w+)", s))
    alt = "|".join(sorted(names, key=len, reverse=True)) or "(?!)"
    out, i = [], 0
    pat = re.compile(r"(?:\bnlohmann::json\s+(\w+)|^([ \t]*)((?:" + alt + r")(?:\[\"\x01\d+\x01\"\])*))\s*=\s*\{", re.M)
    while True:
        m = pat.search(s, i)
        if not m:
            out.append(s[i:])
            return "".join(out)
        k, depth = m.end(), 1
        while k < len(s) and depth:
            if s[k] == "{":
                depth += 1
            elif s[k] == "}":
                depth -= 1
            k += 1
        tail = re.match(r"\s*;", s[k:])
        if depth or not tail:
            out.append(s[i:m.end()])
            i = m.end()
            continue
        braces = re.sub(r"//[^\n]*", "", s[m.end() - 1:k])
        if m.group(1):
            out.append(s[i:m.start()] + f"nlohmann::json {m.group(1)} = json!({json_init(braces)});")
        else:
            out.append(s[i:m.start()] + f"{m.group(2)}{m.group(3)} = json!({json_init(braces)});")
        i = k + tail.end()


def json_init(x):
    """A nlohmann initializer list as `json!` syntax: `{{"k", v}, …}` is an object, `{a, b}` an array."""
    x = x.strip()
    if not x.startswith("{"):
        t = re.fullmatch(r"([^?]+?)\s*\?\s*([^?:]+?)\s*:\s*([^?:]+)", x, re.S)
        if t:
            return f"(if {t.group(1)} {{ {t.group(2)} }} else {{ {t.group(3)} }})"
        return x
    items = [i.strip() for i in split_top(x[1:-1]) if i.strip()]
    if not items:
        # Empty braces value-initialize the element: null.
        return "null"
    pairs = [split_top(i.strip()[1:-1]) for i in items if i.startswith("{")]
    if items and len(pairs) == len(items) and all(len(p) == 2 and re.fullmatch(r'"\x01\d+\x01"', p[0].strip()) for p in pairs):
        return "\x02" + ", ".join(f"{k.strip()}: {json_init(v)}" for k, v in pairs) + "\x03"
    return "[" + ", ".join(json_init(i) for i in items) + "]"


LAMBDA_PARAM_TYPES = [
    (r"(?:const\s+)?std::string\s*&?", "&str", "str"),
    (r"(?:const\s+)?std::set<std::string>\s*&?", "std::collections::BTreeSet<String>", "set"),
    (r"(?:const\s+)?std::vector<std::string>\s*&?", "Vec<String>", "vec"),
    (r"(?:const\s+)?std::map<std::string,\s*std::string>\s*&?", "std::collections::BTreeMap<String, String>", "map"),
    (r"nlohmann::json\s*&", "&mut Value", "jsonmut"),
    (r"(?:const\s+)?nlohmann::json\s*&?", "Value", "json"),
    (r"(?:const\s+)?(?:size_t|uint32_t|uint64_t|int|int64_t|int32_t|long)\s*&?", "usize", "int"),
    (r"(?:const\s+)?bool\s*&?", "bool", "bool"),
    (r"(?:const\s+)?api_key_t\s*&", "&ts_auth::ApiKey", "apikey"),
    (r"(?:const\s+)?(?:float|double)\s*&?", "f64", "float"),
]


def lambdas(s):
    """`auto f = [&](const std::string& q, …) {` → `let f = |q: &str, …| {`; calls of `f` get their `{…}` literals
    as the parameter's type (`&set(&[…])`, `&strs(&[…])`, `params(&[…])`) and their string variables borrowed."""
    kinds = {}
    def header(m):
        name, params = m.group(1), m.group(2)
        out, ks = [], []
        for p in [x.replace("\x04", ",").strip() for x in split_top(re.sub(r"<[^<>]*>", lambda t: t.group(0).replace(",", "\x04"), params)) if x.strip()]:
            pname = re.search(r"(\w+)\s*$", p).group(1)
            ptype = p[: -len(pname)].strip()
            for pat, rust, kind in LAMBDA_PARAM_TYPES:
                if re.fullmatch(pat, ptype):
                    # A parameter taken by value (a copy the body may change) is mutable.
                    owned = not rust.startswith("&") and "const" not in ptype and "&" not in ptype
                    out.append(f"{'mut ' if owned and kind in ('set', 'vec', 'map', 'json') else ''}{pname}: {rust}")
                    ks.append(kind)
                    break
            else:
                return m.group(0)
        kinds[name] = ks
        return f"let {name} = |{', '.join(out)}| {{"
    s = re.sub(r"(?:const\s+)?auto\s+(\w+)\s*=\s*\[[^\]]*\]\s*\(((?:[^()]|\([^()]*\))*)\)\s*(?:->\s*[\w:<>]+\s*)?\{", header, s)
    for name, ks in kinds.items():
        def call(m):
            k, depth = m.end(), 1
            while depth:
                depth += {"(": 1, ")": -1}.get(s_[0][k], 0)
                k += 1
            args = split_top(s_[0][m.end():k - 1])
            for i, kind in enumerate(ks):
                if i >= len(args):
                    break
                a = args[i].strip()
                lit = a.startswith("{")
                if kind == "set" and lit:
                    args[i] = "set(&[" + a[1:-1] + "])"
                elif kind == "vec" and lit:
                    args[i] = "strs(&[" + a[1:-1] + "])"
                elif kind in ("set", "vec", "map", "json") and re.fullmatch(r"[A-Za-z_]\w*", a):
                    args[i] = a + ".clone()"
                elif kind == "map" and lit:
                    pairs = [split_top(x.strip()[1:-1]) for x in split_top(a[1:-1]) if x.strip()]
                    args[i] = "params(&[" + ", ".join(f"(&*({p[0]}), &*({p[1]}))" for p in pairs) + "])"
                elif kind == "str" and re.fullmatch(r"[A-Za-z_]\w*", a):
                    args[i] = "&" + a
                elif kind == "jsonmut" and re.fullmatch(r"[A-Za-z_]\w*", a):
                    args[i] = "&mut " + a
                elif kind == "json" and lit:
                    args[i] = "json!(" + json_init(a) + ")"
            return (m.group(0) + ", ".join(args) + ")", k)
        out, i = [], 0
        s_ = [s]
        for m in re.finditer(r"(?<![\w.])" + name + r"\(", s):
            if m.start() < i:
                continue
            text, end = call(m)
            out.append(s[i:m.start()] + text)
            i = end
        out.append(s[i:])
        s = "".join(out)
    return s


def cxx_rules(s):
    """C++ declarations and expressions with no Rust spelling of their own."""
    s = lambdas(s)
    # `uint32_t a = 0, b = 0;` and `a=4, b=1;` (the comma operator): one statement each.
    def split_decl(m):
        parts = split_top(m.group(3))
        return "\n".join(f"{m.group(1)}{m.group(2)} {p.strip()};" for p in parts)
    s = re.sub(r"^([ \t]*)(uint32_t|size_t|int|int64_t|uint64_t)\s+(\w+\s*=\s*[^,;=\n]+(?:,\s*\w+\s*=\s*[^,;=\n]+)+);", split_decl, s, flags=re.M)
    s = re.sub(r"^([ \t]*)(\w+\s*=\s*[\w.]+),\s*(\w+\s*=\s*[\w.]+);", r"\1\2;\n\1\3;", s, flags=re.M)
    s = re.sub(r"static_cast<uint64_t>\(std::time\(nullptr\)\)", "0", s)
    s = re.sub(r"\bStringUtils::hash_wy\(\s*(\w+)\.c_str\(\)\s*,\s*\1\.size\(\)\s*\)", r"hash_wy(&\1)", s)
    s = re.sub(r"\bfield::json_fields_to_fields\(\s*(\w+)\s*,\s*(\w+)\s*,\s*(\w+)\s*,\s*(\w+)\s*\)", r"env.json_fields_to_fields(\1, &mut \2, &mut \3, &mut \4)", s)
    s = re.sub(r"\bfields::type\b", "fields::r#type", s)
    s = re.sub(r"\bconst\s+auto\s*&\s*(\w+)\s*=", r"auto \1 =", s)
    # `store->get(Collection::get_meta_key(name), meta);`: the collection's meta record.
    s = re.sub(r"\bstore->get\(\s*Collection::get_meta_key\(([^()]*)\)\s*,\s*(\w+)\s*\)\s*;", r"\2 = env.collection_meta(\1);", s)
    # `art_leaf* leaf = const_cast<Index*>(coll->_get_index())->get_token_leaf("f", (const unsigned char*) t.c_str(), t.size() + 1);`
    s = re.sub(r'\bart_leaf\s*\*\s*(\w+)\s*=\s*const_cast<Index\s*\*>\(\s*(\w+)->_get_index\(\)\s*\)->get_token_leaf\(\s*("\x01\d+\x01"|\w+)\s*,\s*\(const unsigned char\s*\*\)\s*(\w+)\.c_str\(\)\s*,\s*\4\.size\(\)\s*\+\s*1\s*\)\s*;',
               r"let \1 = \2.get_token_leaf(\3, &\4);", s)
    s = re.sub(r"\bposting_t::num_ids\(\s*(\w+)->values\s*\)", r"\1.as_ref().unwrap().num_ids()", s)
    s = re.sub(r'\bstd::string\(("\x01\d+\x01")\)', r"\1", s)
    s = re.sub(r"^\s*SCOPED_TRACE\(.*?\);\s*$", "", s, flags=re.M)
    # `doc["k"] = {};`: nlohmann's empty initializer list is null.
    s = re.sub(r'^(\s*\w+(?:\["[^"\n]*"\])+)\s*=\s*\{\s*\}\s*;', r"\1 = Value::Null;", s, flags=re.M)
    # Several statements on one line (`nlohmann::json a; a["id"] = "0"; …`): one per line.
    s = re.sub(r';[ \t]+(?=\w+\[")', ';\n    ', s)
    s = re.sub(r'(\bnlohmann::json\s+\w+\s*;)[ \t]+(?=\w)', r'\1\n    ', s)
    # `EXPECT_NO_THROW(stmt);` is the statement; `Option<bool> x(false);` a declared option.
    s = re.sub(r"\b(?:EXPECT|ASSERT)_NO_THROW\((.*?)\);\s*$", r"\1;", s, flags=re.M)
    s = re.sub(r"\bOption<bool>\s+(\w+)\((true|false)\)\s*;", r"let mut \1: Op<bool> = Op::ok_with(\2);", s)
    s = re.sub(r"\bCollectionManager::do_search\(", "collectionManager.do_search(", s)
    s = re.sub(r"\bconst\s+std::string\s*&\s*(\w+)\s*=", r"std::string \1 =", s)
    # A range `for` over a brace list, and a `for` whose body is one statement.
    s = re.sub(r"(\bfor\s*\([^:;()]*:\s*)\{([^{}]*)\}(\s*\))", r"\1[\2]\3", s)
    s = re.sub(r"\bfor\s*\(\s*(?:const\s+)?auto\s*&?\s*\[(\w+),\s*(\w+)\]\s*:\s*(\w+)\s*\)\s*\{", r"for (\1, \2) in \3.iter() {", s)
    s = re.sub(r"(\bdrop_collection\([^(),]*),\s*(?:true|false)\s*\)", r"\1)", s)
    s = re.sub(r"\bget_collection_unsafe\(([^()]*)\)", r"get_collection(\1).unwrap()", s)
    s = re.sub(r"(\bfor\s*\((?:[^()]|\([^()]*\))*\))[ \t]*(\n?[ \t]*)([^{\s][^;\n]*;)", r"\1 {\2\3 }", s)
    # nlohmann initializer lists: `nlohmann::json x = {{"k", v}, …};` and `doc["k"] = {{…}};`.
    s = json_brace_inits(s)
    s = re.sub(r'^(\s*\w+(?:\["\x01\d+\x01"\])+)\s*=\s*(\{(?:[^{};]|\{(?:[^{};]|\{[^{};]*\})*\})*\{(?:[^{};]|\{[^{};]*\})*\}(?:[^{};]|\{(?:[^{};]|\{[^{};]*\})*\})*\})\s*;',
               lambda m: f"{m.group(1)} = json!({json_init(m.group(2))});", s, flags=re.M)
    # `x = {{"k", v}, …};`: a json variable given a new object.
    s = re.sub(r'^(\s*)(\w+)\s*=\s*(\{\s*[\{\[](?:[^{};]|\{(?:[^{};]|\{[^{};]*\})*\})*\})\s*;',
               lambda m: f"{m.group(1)}{m.group(2)} = json!({json_init(m.group(3))});", s, flags=re.M)
    # Qualifiers that change nothing in a test.
    s = re.sub(r"\bstatic\s+constexpr\s+|\bconstexpr\s+", "", s)
    s = re.sub(r"\bauto\s+const\s*&?", "auto", s)
    s = re.sub(r"\bconst\s+(?=(?:auto|size_t|int|uint32_t|uint64_t|int64_t|int32_t|bool|float|double|std::string|std::vector|std::map|nlohmann::json)\b(?![^=;(]*&))", "", s)
    # Integer literal suffixes.
    s = re.sub(r"\b(\d+)(?:ULL|UL|LL|U|L)\b", r"\1", s)
    s = re.sub(r"std::stod\(((?:[^()]|\([^()]*\))*)\)", r"(\1).parse::<f64>().unwrap()", s)
    s = re.sub(r"\bstd::string\(([A-Za-z_][\w.]*)\)", r"(\1).to_string()", s)
    s = re.sub(r"std::stof\(((?:[^()]|\([^()]*\))*)\)", r"(\1).parse::<f32>().unwrap()", s)
    s = re.sub(r"std::sort\((\w+)\.begin\(\),\s*\1\.end\(\)\)", r"\1.sort()", s)
    s = re.sub(r"^\s*testing_not_equals_bug\s*=.*;\s*$", "", s, flags=re.M)
    s = re.sub(r"std::set<(?:int|size_t|uint32_t|int64_t|int32_t)>\s+(\w+)\s*=\s*\{([^{}]*)\}\s*;",
               r"let mut \1: std::collections::BTreeSet<i64> = [\2].into_iter().collect();", s)
    s = re.sub(r"std::sto(?:ul|ull)\(((?:[^()]|\([^()]*\))*)\)", r"(\1).parse::<u64>().unwrap()", s)
    s = re.sub(r"std::sto(?:l|ll)\(((?:[^()]|\([^()]*\))*)\)", r"(\1).parse::<i64>().unwrap()", s)
    # `std::map<std::string, std::string>`: a BTreeMap; `m["k"] = v;` inserts (C++ `operator[]`).
    maps = set(EXTRA_MAPS)
    def map_init(m):
        maps.add(m.group(1))
        pairs = []
        for item in split_top(m.group(2)):
            item = re.sub(r"//[^\n]*", "", item).strip()
            if not item:
                continue
            k, v = split_top(item.strip()[1:-1])
            pairs.append(f"(&*({k}), &*({v}))")
        return f"let mut {m.group(1)} = params(&[{', '.join(pairs)}]);"
    s = re.sub(r"std::map<std::string,\s*std::string>\s+(\w+)\s*=\s*\{((?:[^{};]|\{[^{}]*\})*)\}\s*;", map_init, s)
    def map_decl(m):
        vt = m.group(1)
        rust = "String" if vt == "std::string" else RUST_SCALAR.get(vt)
        if rust is None or rust == "&str":
            return m.group(0)
        maps.add(m.group(2))
        return f"let mut {m.group(2)}: std::collections::BTreeMap<String, {rust}> = Default::default();"
    s = re.sub(r"std::map<std::string,\s*([\w:]+)>\s+(\w+)\s*,\s*(\w+)\s*;",
               lambda m: f"std::map<std::string, {m.group(1)}> {m.group(2)};\n    std::map<std::string, {m.group(1)}> {m.group(3)};", s)
    s = re.sub(r"std::map<std::string,\s*([\w:]+)>\s+(\w+)\s*;", map_decl, s)
    def map_reassign(m):
        pairs = []
        for item in split_top(m.group(3)):
            item = re.sub(r"//[^\n]*", "", item).strip()
            if item:
                kv = split_top(item.strip()[1:-1])
                if len(kv) != 2:
                    return m.group(0)
                k, v = kv
                pairs.append(f"(&*({k}), &*({v}))")
        return f"{m.group(1)}{m.group(2)} = params(&[{', '.join(pairs)}]);"
    for name in maps:
        s = re.sub(r"^(\s*)(" + name + r")\s*=\s*\{((?:[^{};]|\{[^{}]*\})*)\}\s*;", map_reassign, s, flags=re.M)
    for name in maps:
        s = re.sub(r"(^|\{)(\s*)" + name + r"\[((?:[^\[\]\n]|\[[^\]\n]*\])+)\]\s*=\s*([^;]+);",
                   lambda m: f"{m.group(1)}{m.group(2)}{name}.insert(({m.group(3)}).to_string(), ({m.group(4)}).into());", s, flags=re.M)
    # Any other `std::vector<…> name = {…};` of numbers, bools or strings, nested or not.
    def typed_vector(m):
        cxx, name = m.group(1), m.group(2)
        start = m.end() - 1
        k, depth = start + 1, 1
        while depth:
            depth += {"{": 1, "}": -1}.get(s_[0][k], 0)
            k += 1
        inner = s_[0][start:k]
        if not s_[0][k:].lstrip().startswith(";"):
            return None
        scalar = re.sub(r"^(?:std::vector<)+|>+$", "", cxx)
        depth_n = cxx.count("std::vector<") + 1
        # One or two levels of strings have their own rules (`strs`, `Vec<Vec<String>>`).
        if scalar not in RUST_SCALAR or (scalar == "std::string" and depth_n < 3):
            return None
        body = vector_literal(inner, depth_n, RUST_SCALAR[scalar])
        rtype = "Vec<" * depth_n + RUST_SCALAR[scalar] + ">" * depth_n
        return (f"let mut {name}: {rtype} = {body};", k + len(s_[0][k:]) - len(s_[0][k:].lstrip()) + 1)
    out, i = [], 0
    s_ = [s]
    for m in re.finditer(r"(?<![<,])(?:const\s+)?std::vector<((?:std::vector<)*(?:[\w:]+)>*)>\s+(\w+)\s*=\s*\{", s):
        if m.start() < i:
            continue
        r = typed_vector(m)
        if r is None:
            continue
        out.append(s[i:m.start()] + r[0])
        i = r[1]
    out.append(s[i:])
    s = "".join(out)
    def empty_vector(m):
        cxx, name = m.group(1), m.group(2)
        scalar = re.sub(r"^(?:std::vector<)+|>+$", "", cxx)
        depth_n = cxx.count("std::vector<") + 1
        if scalar not in RUST_SCALAR or (scalar == "std::string" and depth_n < 3):
            return m.group(0)
        return f"let mut {name}: {'Vec<' * depth_n}{RUST_SCALAR[scalar]}{'>' * depth_n} = vec![];"
    s = re.sub(r"(?<![<,])(?<![<,]\s)std::vector<((?:std::vector<)*[\w:]+>*)>\s+(\w+)\s*;", empty_vector, s)
    # `std::vector<T>{…}` as a value (not a declaration), T a json, number, bool or nested vector of them.
    out, i = [], 0
    for m in re.finditer(r"std::vector<((?:std::vector<)*(?:nlohmann::json|float|double|int|size_t|int64_t|uint32_t|bool)>*)>\{", s):
        if m.start() < i:
            continue
        start = m.end() - 1
        k, depth = start + 1, 1
        while depth:
            depth += {"{": 1, "}": -1}.get(s[k], 0)
            k += 1
        cxx = m.group(1)
        scalar = re.sub(r"^(?:std::vector<)+|>+$", "", cxx)
        out.append(s[i:m.start()] + vector_literal(s[start:k], cxx.count("std::vector<") + 1, RUST_SCALAR[scalar]))
        i = k
    out.append(s[i:])
    s = "".join(out)
    # Loops counting down.
    s = re.sub(r"for\s*\(\s*(?:size_t|int|auto|uint32_t|uint64_t|int64_t|long)\s+(\w+)\s*=\s*([^;]+?)\s*;\s*\1\s*>=\s*([^;]+?)\s*;\s*(?:\1--|--\1)\s*\)\s*\{",
               r"for \1 in ((\3)..=(\2)).rev() {", s)
    s = re.sub(r"for\s*\(\s*(?:size_t|int|auto|uint32_t|uint64_t|int64_t|long)\s+(\w+)\s*=\s*([^;]+?)\s*;\s*\1\s*>\s*([^;]+?)\s*;\s*(?:\1--|--\1)\s*\)\s*\{",
               r"for \1 in ((\3) + 1..=(\2)).rev() {", s)
    # `(cond) ? a : b`, a string literal next to a non-literal made a String.
    def ternary(m):
        a, b = m.group(2).strip(), m.group(3).strip()
        # Innermost first: a branch that is still a `?:` waits for the next pass.
        if "?" in a or "?" in b:
            return m.group(0)
        lit = lambda x: re.fullmatch(r'"\x01\d+\x01"|\(if [^{}]* \{ "\x01\d+\x01" \} else \{ "\x01\d+\x01" \}\)', x) is not None
        if lit(a) != lit(b):
            a, b = (a + ".to_string()" if lit(a) else a), (b + ".to_string()" if lit(b) else b)
        return f"(if {m.group(1)} {{ {a} }} else {{ {b} }})"
    for _ in range(3):
        s = re.sub(r"(?<![\w.\])])\(((?:[^()?;]|\([^()]*\))*)\)\s*\?\s*(" + ATOM + r")\s*:\s*(" + ATOM + r")", ternary, s)
        s = re.sub(r"\(\s*([^()?;:]+?)\s*\?\s*(" + ATOM + r")\s*:\s*(" + ATOM + r")\s*\)", ternary, s)
    # `x = cond ? a : b;` / `return cond ? a : b;` with no parentheses around it.
    s = re.sub(r"((?<![=!<>])=(?!=)\s*|\breturn\s+)((?:[^;?{}()]|\([^()]*\))+?)\s*\?\s*(" + ATOM + r")\s*:\s*(" + ATOM + r")\s*;",
               lambda m: m.group(1) + ternary(re.match(r"(.*)\x00(.*)\x00(.*)", f"{m.group(2)}\x00{m.group(3)}\x00{m.group(4)}", re.S)) + ";", s)
    # A float times an index (C++ converts the integer).
    s = re.sub(r"(\b\d+\.\d+)\s*\*\s*([A-Za-z_]\w*)\b(?!\s*[(\[.])", r"\1 * (\2 as f64)", s)
    return s


def range_for(s):
    """`for (const auto& x : expr) {` → `for x in expr.iter() {`, `expr` with parentheses to any depth."""
    out, i = [], 0
    pat = re.compile(r"for\s*\(\s*(?:const\s+)?(?:auto|[\w:]+(?:<[^()]*?>)?)\s*(?:const\s*)?&?\s*(\w+)\s*:(?!:)\s*")
    while True:
        m = pat.search(s, i)
        if not m:
            out.append(s[i:])
            return "".join(out)
        # The `(` of the `for` is the last one before the match's variable.
        open_at = s.rindex("(", m.start(), m.start(1))
        k, depth = open_at + 1, 1
        while k < len(s) and depth:
            depth += {"(": 1, ")": -1}.get(s[k], 0)
            k += 1
        rest = s[k:]
        brace = re.match(r"\s*\{", rest)
        if not brace:
            out.append(s[i:m.end()])
            i = m.end()
            continue
        expr = s[m.end():k - 1].strip()
        out.append(s[i:m.start()] + f"for {m.group(1)} in {expr}.iter() {{")
        i = k + brace.end()


def c_for_without_init(s):
    """`for(; i < n; ++i) { body }` → `while i < n { body i += 1; }`."""
    pat = re.compile(r"for\s*\(\s*;\s*([^;]+?)\s*;\s*(?:\+\+(\w+)|(\w+)\+\+)\s*\)\s*\{")
    while True:
        m = pat.search(s)
        if not m:
            return s
        var = m.group(2) or m.group(3)
        k, depth = m.end(), 1
        while k < len(s) and depth:
            depth += {"{": 1, "}": -1}.get(s[k], 0)
            k += 1
        close = k - 1
        indent = re.search(r"([ \t]*)$", s[:m.start()]).group(1)
        s = s[:m.start()] + f"while {m.group(1)} {{" + s[m.end():close] + f"    {var} += 1;\n{indent}}}" + s[close + 1:]


STASH = []


def protect(s):
    """String literals → placeholders, so the rewrite rules never touch their contents."""
    out, i, n = [], 0, len(s)
    while i < n:
        if s.startswith("//", i):
            j = s.find("\n", i)
            j = n if j < 0 else j
            out.append(s[i:j])
            i = j
            continue
        if s.startswith('R"', i):
            k = s.index("(", i)
            delim = s[i + 2:k]
            j = s.index(")" + delim + '"', k)
            STASH.append(("raw", s[k + 1:j]))
            out.append('"\x01%d\x01"' % (len(STASH) - 1))
            i = j + len(delim) + 2
            continue
        if s[i] == "'" and i + 2 < n and (s[i + 1] != "\\" and s[i + 2] == "'" or s[i + 1] == "\\" and s[i + 3] == "'"):
            j = s.index("'", i + 2)
            out.append(s[i:j + 1])
            i = j + 1
            continue
        if s[i] == '"':
            j = i + 1
            while s[j] != '"':
                j += 2 if s[j] == "\\" else 1
            STASH.append(("str", s[i + 1:j]))
            out.append('"\x01%d\x01"' % (len(STASH) - 1))
            i = j + 1
            continue
        out.append(s[i])
        i += 1
    return "".join(out)


def restore(s):
    def repl(m):
        kind, body = STASH[int(m.group(1))]
        if kind == "raw":
            hashes = "#"
            while ('"' + hashes) in body:
                hashes += "#"
            return "r" + hashes + '"' + body + '"' + hashes
        return '"' + body + '"'
    return re.sub(r'"\x01(\d+)\x01"', repl, s)


def raw_strings(s):
    def repl(m):
        body = m.group(2)
        hashes = "#"
        while ('"' + hashes) in body:
            hashes += "#"
        return "r" + hashes + '"' + body + '"' + hashes
    return re.sub(r'R"(\w*)\((.*?)\)\1"', repl, s, flags=re.S)


def init_lists(s):
    """`{...}` initializer lists in expressions → Rust arrays; `{}` → EMPTY."""
    s = re.sub(r"spp::sparse_hash_set<(?:std::)?string>\s*(?:\(\)|\{\})", "EMPTY", s)
    s = re.sub(r"spp::sparse_hash_set<std::string>\{([^{}]*)\}", lambda m: "set(&[" + m.group(1) + "])", s)
    s = re.sub(r"std::vector<std::string>\(\)", "EMPTY", s)
    s = re.sub(r"std::vector<std::string>\(\{([^{}]*)\}\)", r"strs(&[\1])", s)
    s = re.sub(r"std::vector<std::string>\{([^{}]*)\}", r"strs(&[\1])", s)
    # Brace lists inside call arguments: after `(` or `,` (possibly with newlines).
    # (`json!({})` is an object.)
    s = re.sub(r"(?<!json!)([(,]\s*)\{\s*\}", r"\1EMPTY", s)
    s = re.sub(r"(?<!json!)([(,]\s*)\{([^{}]*)\}", lambda m: m.group(1) + "[" + m.group(2) + "]", s)
    return s


DECL_TYPES = r"(?:nlohmann::json|auto|const auto&|auto&|size_t|int|uint32_t|uint64_t|int64_t|int32_t|bool|float|double|Option<[^=;]*?>|std::string|Collection\s*\*|std::shared_ptr<Collection>)"


def concat_chains(s):
    """`"a" + x + "b" + y`: a std::string concatenation (at least one string literal) is one `format!`."""
    lit = re.compile(r'"\x01\d+\x01"')
    pat = re.compile(r"(?<![\w.\])\x01])(" + ATOM + r")((?:\s*\+\s*(?:" + ATOM + r"))+)")
    def repl(m):
        terms = [m.group(1)] + re.findall(r"\+\s*(" + ATOM + r")", m.group(2))
        if not any(lit.fullmatch(t.strip()) for t in terms):
            return m.group(0)
        STASH.append(("str", "{}" * len(terms)))
        return 'format!("\x01%d\x01", ' % (len(STASH) - 1) + ", ".join(t.strip() for t in terms) + ")"
    return pat.sub(repl, s)


def statements(body):
    s = protect(merge_literals(body))
    s = re.sub(r"^\s*LOG\(\w+\).*?;\s*$", "", s, flags=re.M)
    s = re.sub(r'std::ifstream\s+(\w+)\(\s*std::string\(ROOT_DIR\)\s*\+\s*"([^"]+)"\s*\)\s*;', r'let \1 = fixture_lines("\2");', s)
    # json accessors first: the operand patterns below do not read templates.
    s = re.sub(r"\.get<std::string>\(\)", ".s()", s)
    s = re.sub(r"\.get<std::vector<std::string>>\(\)", ".sv()", s)
    s = re.sub(r"\.get<(?:int|(?:std::)?size_t|(?:std::)?(?:uint32_t|uint64_t|int64_t|int32_t)|long|unsigned|unsigned long|uint16_t)>\(\)", ".i()", s)
    s = re.sub(r"\.get<(?:float|double)>\(\)", ".f()", s)
    s = re.sub(r"\.get<bool>\(\)", ".b()", s)
    s = re.sub(r"\.get<std::vector<float>>\(\)", ".fv()", s)
    s = concat_chains(s)
    s = json_temporaries(s)
    s = json_literals(s)
    s = json_push_backs(s)
    s = cxx_rules(s)
    s = json_call_args(s)
    # A std::string assigned a json value (`id = doc["id"];`) converts it.
    for name in set(re.findall(r"\bstd::string\s+(\w+)\s*[;=]", s)):
        s = re.sub(r"^(\s*)" + name + r'\s*=\s*(\w+(?:\[[^\]\n]+\]|\.at\([^()]*\))*\["\x01\d+\x01"\])\s*;', r"\1" + name + r" = \2.s();", s, flags=re.M)
    # `s += x` on a std::string appends.
    for name in set(re.findall(r"\bstd::string\s+(\w+)\s*[;=]", s)):
        s = re.sub(r"^(\s*)" + name + r"\s*\+=\s*([^;]+);", lambda m: f"{m.group(1)}{name}.push_str(&({m.group(2)}));", s, flags=re.M)
    json_vars = set(re.findall(r"\bnlohmann::json\s+(\w+)", s)) | set(re.findall(r"\bauto\s+(\w+)\s*=\s*(?:nlohmann::json|\"\x01\d+\x01\"_json)", s))
    # timing for logs, and C++ stream reads of fixtures
    s = re.sub(r"^[^;\n]*std::chrono[^;]*;\s*$", "", s, flags=re.M)
    s = re.sub(r"std::stringstream\s+(\w+)\s*;\s*\n\s*\1\s*<<\s*(\w+)\.rdbuf\(\)\s*;", r'let \1 = \2.join("\\n");', s)
    s = re.sub(r"(\w+)\.str\(\)", r"\1", s)
    s = re.sub(r"import_res_to_json\((\w+)\)", r"import_res_to_json(&\1)", s)
    s = re.sub(r"const\s+Option<(?:[^<>]|<[^<>]*>)*>\s*&\s*(\w+)\s*=", r"let \1 =", s)
    s = re.sub(r"std::vector<std::string>\s+(\w+)\s*,\s*(\w+)\s*;", r"let mut \1: Vec<String> = vec![];\n    let mut \2: Vec<String> = vec![];", s)
    s = re.sub(r"std::vector<std::vector<std::string>>\s+(\w+)\s*;", r"let mut \1: Vec<Vec<String>> = vec![];", s)
    s = re.sub(r"std::vector<char>\s+(\w+)\s*;", r"let mut \1: Vec<char> = vec![];", s)
    s = re.sub(r'("(?:[^"\\\n]|\\.)*")_json\b', r"parse(\1)", s)
    s = re.sub(r"([\w\]\)\.\[\]\"]+)\.find\(([^()]*)\)\s*!=\s*std::string::npos", r"\1.contains(\2)", s)
    s = re.sub(r"([\w\]\)\.\[\]\"]+)\.find\(([^()]*)\)\s*==\s*std::string::npos", r"!\1.contains(\2)", s)
    s = re.sub(r"std::set<std::string>\s+(\w+)\s*;", r"let mut \1 = std::collections::BTreeSet::<String>::new();", s)
    s = re.sub(r"std::set<std::string>\s+(\w+)\s*=\s*\{([^{}]*)\}\s*;", r"let mut \1 = set(&[\2]);", s)
    s = re.sub(r"\bconst\s+char\s*\*\s*(\w+)\s*=", r"std::string \1 =", s)
    # A json copied from another variable is a copy in C++ (a clone, not a move).
    json_names = set(re.findall(r"\bnlohmann::json\s+(\w+)", s))
    s = re.sub(r"\bnlohmann::json\s+(\w+)\s*=\s*(\w+)\s*;", r"let mut \1 = \2.clone();", s)
    s = re.sub(r"^(\s*)(\w+)\s*=\s*(\w+)\s*;", lambda m: f"{m.group(1)}{m.group(2)} = {m.group(3)}.clone();"
               if m.group(2) in json_names and m.group(3) in json_names else m.group(0), s, flags=re.M)
    s = re.sub(r"tsl::htrie_set<char>\(\)", "EMPTY", s)
    s = re.sub(r"tsl::htrie_set<char>\(\{([^{}]*)\}\)", r"[\1]", s)
    s = re.sub(r"Collection::prune_doc\(", "prune_doc!(", s)
    def nested_assign(m):
        body = re.sub(r"\{([^{}]*)\}", r"strs(&[\1])", m.group(3))
        return f"{m.group(1)}{m.group(2)} = vec![{body}];"
    s = re.sub(r"^(\s*)(\w+)\s*=\s*\{((?:\s*\{[^{}]*\}\s*,?)+)\s*\}\s*;", nested_assign, s, flags=re.M)
    s = re.sub(r"EmbedderManager::set_model_dir\(", "env.set_model_dir(", s)
    s = re.sub(r"std::filesystem::exists\(", "path_exists(", s)
    s = re.sub(r"validator_t::validate_embed_fields\((\w+),\s*([\w.()]+?)->get_embedding_fields\(\),\s*\2->get_schema\(\)",
               r"validate_embed_fields(&\1, &\2.get_embedding_fields(), &\2.get_schema()", s)
    s = re.sub(r"std::getenv\(([^()]*)\)\s*==\s*nullptr", r"std::env::var(\1).is_err()", s)
    s = re.sub(r"std::string\(\s*std::getenv\(([^()]*)\)\s*\)", r"std::env::var(\1).unwrap_or_default()", s)
    # `system(("mkdir -p " + path).c_str())`
    s = re.sub(r'system\(\(\s*("\x01\d+\x01")\s*\+\s*((?:[^()]|\([^()]*\))*)\)\.c_str\(\)\)', r'system(format!("{}{}", \1, \2))', s)
    # Fixture files.
    s = re.sub(r'std::ifstream\s+(\w+)\(\s*("\x01\d+\x01")\s*\)\s*;', r"let \1 = file_lines(\2);", s)
    s = re.sub(r'std::ifstream\s+(\w+)\(\s*std::string\(ROOT_DIR\)\s*\+\s*"([^"]+)"\s*\)\s*;', r'let \1 = fixture_lines("\2");', s)
    s = re.sub(r"while\s*\(\s*std::getline\(\s*(\w+)\s*,\s*(\w+)\s*\)\s*\)\s*\{", r"for \2 in \1.iter() {", s)
    s = re.sub(r"^\s*\w+\.close\(\)\s*;\s*$", "", s, flags=re.M)
    s = re.sub(r"^(\s*)std::string\s+json_line\s*;", r"\1let mut json_line = String::new();", s, flags=re.M)
    s = re.sub(r"spp::sparse_hash_set<std::string>\s+(\w+)\s*;", r"let \1 = EMPTY;", s)
    s = re.sub(r"spp::sparse_hash_set<std::string>\s+(\w+)\s*=\s*\{([^{}]*)\}\s*;", r"let mut \1 = set(&[\2]);", s)
    s = re.sub(r"std::vector<(?:size_t|int|uint32_t|int64_t|uint64_t|long)>\s+(\w+)\s*=\s*\{([^{}]*)\}\s*;", r"let mut \1: Vec<i64> = vec![\2];", s)
    s = re.sub(r"^\s*std::cout\s*<<.*?;\s*$", "", s, flags=re.M)
    s = re.sub(r"std::stoi\(([^()]*(?:\([^()]*\))?[^()]*)\)", r"(\1).parse::<i64>().unwrap()", s)
    s = re.sub(r'("\x01\d+\x01")\s*\+\s*std::to_string\(([^()]*)\)', r'format!("{}{}", \1, \2)', s)
    s = re.sub(r'std::to_string\(([^()]*)\)\s*\+\s*("\x01\d+\x01")', r'format!("{}{}", \1, \2)', s)
    # Nested string vectors.
    def nested(m):
        body = re.sub(r"\{([^{}]*)\}", r"strs(&[\1])", m.group(2))
        return f"let mut {m.group(1)}: Vec<Vec<String>> = vec![{body}];"
    s = re.sub(r"std::vector<std::vector<std::string>>\s+(\w+)\s*=\s*\{(.*?)\}\s*;", nested, s, flags=re.S)
    # The usual create-if-missing pattern.
    s = re.sub(
        r"Collection\s*\*\s*(\w+)\s*;\s*\n\s*\1\s*=\s*collectionManager\.get_collection\([^)]*\)\.get\(\)\s*;\s*\n\s*if\s*\(\s*\1\s*==\s*nullptr\s*\)\s*\{\s*\n\s*\1\s*=\s*(collectionManager\.create_collection\((?:[^;]*)\))\.get\(\)\s*;\s*\n\s*\}",
        r"let \1 = \2.get();", s)
    s = re.sub(
        r"Collection\s*\*\s*(\w+)\s*=\s*collectionManager\.get_collection\([^)]*\)\.get\(\)\s*;\s*\n\s*if\s*\(\s*\1\s*==\s*nullptr\s*\)\s*\{\s*\n\s*\1\s*=\s*(collectionManager\.create_collection\((?:[^;]*)\))\.get\(\)\s*;\s*\n\s*\}",
        r"let \1 = \2.get();", s)
    # The create-if-missing pattern with statements after the create (`x->set_synonym_sets(…);`).
    s = re.sub(
        r"(?:Collection\s*\*\s*)?(\w+)\s*=\s*collectionManager\.get_collection\([^)]*\)\.get\(\)\s*;\s*\n\s*if\s*\(\s*\1\s*==\s*nullptr\s*\)\s*\{\s*\n\s*\1\s*=\s*(collectionManager\.create_collection\((?:[^;]*)\))\.get\(\)\s*;[ \t]*\n((?:[ \t]*+(?!\})[^\n]*\n)+?)[ \t]*+\}",
        r"let \1 = \2.get();\n\3", s)
    # The create-if-missing pattern with a block (`auto op = …; ASSERT_TRUE(op.ok()); x = op.get();`).
    s = re.sub(
        r"(?:Collection\s*\*\s*)?(\w+)\s*=\s*collectionManager\.get_collection\([^)]*\)\.get\(\)\s*;\s*\n\s*if\s*\(\s*\1\s*==\s*nullptr\s*\)\s*\{\s*\n((?:(?!\n\s*\}).)*?)\n\s*\1\s*=\s*(\w+)\.get\(\)\s*;\s*\n\s*\}",
        r"\2\n    let \1 = \3.get();", s, flags=re.S)
    s = re.sub(r"\bCollection\s*\*\s*(\w+)\s*=", r"let mut \1 =", s)
    declared_apart = re.findall(r"^\s*Collection\s*\*\s*(\w+)\s*;\s*$", s, flags=re.M)
    # `Collection *x;` declared apart from the create-if-missing pattern.
    s = re.sub(r"^\s*Collection\s*\*\s*\w+\s*;\s*$", "", s, flags=re.M)
    s = re.sub(
        r"(\w+)\s*=\s*collectionManager\.get_collection\([^)]*\)\.get\(\)\s*;\s*\n\s*if\s*\(\s*\1\s*==\s*nullptr\s*\)\s*\{\s*\n\s*\1\s*=\s*(collectionManager\.create_collection\((?:[^;]*)\))\.get\(\)\s*;\s*\n\s*\}",
        r"let \1 = \2.get();", s)
    # Any other `Collection *x;` is declared by its first assignment.
    for name in declared_apart:
        if not re.search(r"\blet (?:mut )?" + name + r"\b", s):
            s = re.sub(r"^(\s*)" + name + r"\s*=(?!=)", r"\1let mut " + name + " =", s, count=1, flags=re.M)
    s = re.sub(r"create_collection\((\"[^\"]*\"|\w+),\s*(\d+),\s*(\w+)", r"create_collection(\1, \2, &\3", s)
    s = re.sub(r"create_collection\((\"[^\"]*\"|\w+),\s*(\d+),\s*(&\w+)\s*\)", r'create_collection(\1, \2, \3, "")', s)
    s = rewrite_add(s)
    s = re.sub(r"nlohmann::json::array\(\)", "json!([])", s)
    s = re.sub(r"nlohmann::json\(\)", "Value::Null", s)
    s = re.sub(r"CollectionManager::create_collection\((\w+)\)", r"env.create_collection_json(\1.clone())", s)
    s = re.sub(r"\bget_text\(", "get_text(&words, ", s)
    # `StringUtils::split` appends to the vector it is given (string_utils.h:33).
    s = re.sub(r"StringUtils::split\(([^,]+),\s*(\w+),\s*([^)]+)\)", r"\2.extend(split(&\1, \3))", s)
    s = re.sub(r"(\w+)\.count\(([^()]*)\)\s*>\s*0", r"\1.contains(&\2)", s)
    s = re.sub(r"(\w+)\.count\(([^()]*)\)\s*==\s*0", r"!\1.contains(&\2)", s)
    s = re.sub(r"^(\s*)if\s*\(([^\n{]+)\)\s+([^{\n][^\n]*;)\s*$", r"\1if \2 { \3 }", s, flags=re.M)
    s = re.sub(r"nlohmann::json::object\(\)", "json!({})", s)
    s = re.sub(r"^(\s*)std::string\s+(\w+)\s*;", r"\1let mut \2 = String::new();", s, flags=re.M)
    s = re.sub(r"const\s+Index\s*\*\s*(\w+)\s*=", r"let \1 =", s)
    s = re.sub(r"((?:\w+(?:\(\))?\.)*\w+(?:\(\))?)->search\(", r"search!(\1, ", s)
    # A call whose arguments start on the next line: no space left at the end of the line (rustfmt refuses it).
    s = re.sub(r"(search!\([^,\n]+,) \n", r"\1\n", s)
    s = s.replace("->", ".")
    s = rewrite_add(s)
    s = rewrite_call(s, ".update_matching_filter(", borrow=(1, 2), defaults=["", "", "", "true", "1000"])
    s = re.sub(r"std::set<std::string>\{([^{}]*)\}", r"set(&[\1])", s)
    # `std::set<std::string> x{"a", "b"};`
    s = re.sub(r"std::set<std::string>\s+(\w+)\s*\{([^{};]*)\}\s*;", r"let mut \1 = set(&[\2]);", s)
    # `auto x(expr);`
    s = re.sub(r"\bauto\s+(\w+)\(([^;]*)\)\s*;", r"let mut \1 = \2;", s)
    # `x++;` / `++x;` as statements.
    s = re.sub(r"^(\s*)(\w+)\+\+\s*;", r"\1\2 += 1;", s, flags=re.M)
    s = re.sub(r"^(\s*)\+\+(\w+)\s*;", r"\1\2 += 1;", s, flags=re.M)
    s = rewrite_call(s, ".parse_search_query(", borrow=(0, 9, 10), borrow_mut=(1, 2, 3, 4),
                     defaults=["", "", "", "", "", "", "", '""', "None", "&[]", "&[]"])
    # A member copied into a variable is a copy in C++ (`x = field.symbols_to_index;`).
    s = re.sub(r"^(\s*)(\w+)\s*=\s*(\w+\.\w+)\s*;", r"\1\2 = \3.clone();", s, flags=re.M)
    s = re.sub(r"(\w+)\.add_many\((\w+),\s*(\w+)((?:,[^;]*?)?)\)\s*;", lambda m: f"{m.group(1)}.add_many(&mut {m.group(2)}, &mut {m.group(3)}, vec![" + ", ".join("Arg::from((" + a + ").clone())" for a in split_top(m.group(4)[1:]) if a) + "]);", s)
    s = re.sub(r"(=\s*)(\w+)\.add_many\((\w+),\s*(\w+)((?:,[^;]*?)?)\)\s*;", lambda m: f"{m.group(1)}{m.group(2)}.add_many(&mut {m.group(3)}, &mut {m.group(4)}, vec![" + ", ".join("Arg::from((" + a + ").clone())" for a in split_top(m.group(5)[1:]) if a) + "]);", s)
    s = re.sub(r"collectionManager\.", "env.", s)
    s = re.sub(r"\.get<std::string>\(\)", ".s()", s)
    s = re.sub(r"\.get<(?:int|(?:std::)?size_t|(?:std::)?(?:uint32_t|uint64_t|int64_t|int32_t)|long|unsigned|unsigned long|uint16_t)>\(\)", ".i()", s)
    s = re.sub(r"\.get<(?:float|double)>\(\)", ".f()", s)
    s = re.sub(r"\.get<std::vector<float>>\(\)", ".fv()", s)
    s = re.sub(r"\.get<bool>\(\)", ".b()", s)
    s = s.replace(".c_str()", "")
    s = re.sub(r"\(\s*(?:unsigned long|size_t|int|uint32_t|long)\s*\)\s*", "", s)
    s = re.sub(r"\.at\(([^()]*)\)", r"[\1]", s)
    s = re.sub(r"nlohmann::json::parse\(", "parse(&", s)
    s = re.sub(r"std::to_string\(((?:[^()]|\([^()]*\))*)\)", r"(\1).to_string()", s)
    s = re.sub(r"\bfield\(", "field!(", s)
    s = init_lists(s)
    # for loops
    INT = r"(?:size_t|int|auto|uint32_t|uint64_t|int64_t|int32_t|uint16_t|long|unsigned)"
    s = re.sub(r"for\s*\(\s*" + INT + r"\s+(\w+)\s*=\s*(-?\w+)\s*;\s*\1\s*<\s*([^;]+?)\s*;\s*(?:\1\+\+|\+\+\1)\s*\)\s*\{",
               r"for \1 in \2..\3 {", s)
    s = re.sub(r"for\s*\(\s*" + INT + r"\s+(\w+)\s*=\s*(\w+)\s*;\s*\1\s*<=\s*([^;]+?)\s*;\s*(?:\1\+\+|\+\+\1)\s*\)\s*\{",
               r"for \1 in \2..=\3 {", s)
    s = re.sub(r"for\s*\(\s*" + INT + r"\s+(\w+)\s*=\s*(\w+)\s*;\s*\1\s*<\s*([^;]+?)\s*;\s*\1\s*\+=\s*(\w+)\s*\)\s*\{",
               r"for \1 in (\2..\3).step_by(\4) {", s)
    s = range_for(s)
    s = c_for_without_init(s)
    # declarations
    s = re.sub(r"std::vector<std::string>\s+(\w+)\s*=?\s*\{([^{};]*)\}\s*;", r"let mut \1: Vec<String> = strs(&[\2]);", s)
    s = re.sub(r"std::vector<std::string>\s+(\w+)\s*;", r"let mut \1: Vec<String> = vec![];", s)
    s = re.sub(r"std::vector<std::string>\s+(\w+)\s*=\s*([^{;][^;]*);", r"let mut \1: Vec<String> = \2;", s)
    s = re.sub(r"std::vector<sort_by>\s+(\w+)\s*=\s*\{(.*?)\}\s*;", r"let mut \1: Vec<SortBy> = vec![\2];", s, flags=re.S)
    s = re.sub(r"std::vector<sort_by>\s+(\w+)\s*;", r"let mut \1: Vec<SortBy> = vec![];", s)
    s = re.sub(r"std::vector<facet>\s+(\w+)\s*;", r"let mut \1: Vec<Facet> = vec![];", s)
    # Nested-field internals: `field::flatten_doc`, `compact_nested_fields`, a `tsl::htrie_map<char, field>`.
    s = re.sub(r"\bstd::vector<field>\s+(\w+)\s*;", r"let mut \1: Vec<ts_schema::Field> = vec![];", s)
    s = re.sub(r"\btsl::htrie_map<char,\s*field>\s+(\w+)\s*;", r"let mut \1: Vec<ts_schema::Field> = vec![];", s)
    s = re.sub(r"\b(\w+)\.emplace\(\s*\"[^\"]*\"\s*,\s*(field!?\((?:[^()]|\([^()]*\))*\))\s*\)\s*;", r"\1.push(\2.to_field());", s)
    s = re.sub(r"\bfield::flatten_doc\(\s*(\w+)\s*,\s*get_nested_map\((\w+)\)\s*,", r"field::flatten_doc(&mut \1, &get_nested_map(&\2),", s)
    s = re.sub(r"\bfield::flatten_doc\(\s*(\w+)\s*,\s*(\w+)\s*,", r"field::flatten_doc(&mut \1, &\2,", s)
    s = re.sub(r"(\bfield::flatten_doc\([^;]*,\s*(?:true|false)\s*,\s*)(\w+)\s*\)", r"\1&mut \2)", s)
    s = re.sub(r"\bfield::compact_nested_fields\(\s*(\w+)\s*\)", r"field::compact_nested_fields(&mut \1)", s)
    s = re.sub(r"\b(ASSERT_TRUE|ASSERT_FALSE)\((\w+(?:\[\d+\])?)\.nested_array\)", r"\1((\2.nested_array != 0))", s)
    s = re.sub(r"\bstd::sort\((\w+)\.begin\(\),\s*\1\.end\(\),\s*\[\]\s*\(field&\s*a,\s*field&\s*b\)\s*\{\s*return\s+a\.name\s*<\s*b\.name;\s*\}\);",
               r"\1.sort_by(|a, b| a.name.cmp(&b.name));", s)
    s = re.sub(r"\bnlohmann::json\(\s*nullptr\s*\)", "Value::Null", s)
    s = re.sub(r"(\w+(?:\[\w+\])?)\.type\b(?!\s*\()", r"\1.type_", s)
    s = re.sub(r"\bStringUtils::begins_with\(\s*([^,()]+)\s*,\s*([^()]+?)\s*\)", r"\1.starts_with(\2)", s)
    # Structs declared with their defaults, and the static parse(json, out) of v31's rule types.
    s = re.sub(r"\b(synonym_t|curation_t)\s+(\w+)\s*,\s*(\w+)\s*;", r"let mut \2 = \1::default();\n    let mut \3 = \1::default();", s)
    s = re.sub(r"\b(synonym_t|curation_t)\s+(\w+)\s*;", r"let mut \2 = \1::default();", s)
    s = re.sub(r"(\.upsert_curation_item\(\s*[^,()]+,\s*)(\w+)\s*\)", r"\1&\2)", s)
    # `coll->alter(schema_changes)` takes the payload by reference (and rewrites it).
    s = re.sub(r"(\.alter\()\s*(\w+)\s*\)", r"\1&mut \2)", s)
    s = re.sub(r"\bCurationIndexManager\s*&\s*(\w+)\s*=\s*(\w+)\s*;", r"let \1 = &\2;", s)
    s = re.sub(r"\bCurationIndexManager::get_instance\(\)", "env.curation_manager()", s)
    s = re.sub(r"\bStopwordsManager::get_instance\(\)", "env.stopwords_manager()", s)
    s = re.sub(r"(\.upsert_stopword\(\s*[^,()]+,\s*)(\w+)\s*\)", r"\1&\2)", s)
    s = re.sub(r"\bcuration_t::parse\(\s*(\w+)\s*,\s*([^,()]+?)\s*,\s*(\w+)\s*\)", r"curation_t::parse(&\1, \2, &mut \3)", s)
    s = re.sub(r"\bcuration_t::parse\(\s*(\w+)\s*,\s*([^,()]+?)\s*,\s*(\w+)\s*,", r"curation_t::parse_with(&\1, \2, &mut \3,", s)
    s = re.sub(r"\b(?:Synonym|Curation)IndexManager\s*&\s*(\w+)\s*=\s*(?=env\.(?:synonym|curation)_manager\(\))", r"let \1 = ", s)
    s = re.sub(r"\b(?:Synonym|Curation)IndexManager\s*&\s*(\w+)\s*=\s*(?=(?:Synonym|Curation)IndexManager::get_instance\(\))", r"let \1 = ", s)
    s = re.sub(r"\bSynonymIndexManager\s*&\s*(\w+)\s*=\s*(\w+)\s*;", r"let \1 = &\2;", s)
    s = re.sub(r"\bSynonymIndexManager::get_instance\(\)", "env.synonym_manager()", s)
    s = re.sub(r"(\.get_synonym\([^,()]+,\s*)(\w+)\)", r"\1&mut \2)", s)
    s = re.sub(r"(\.add_synonym\(\s*\w+)\s*\)", r"\1, true)", s)
    s = re.sub(r"\.add_synonym_index\(([^,()]+)\)", r".add_empty_synonym_index(\1)", s)
    s = re.sub(r"\.list_synonym_items\(([^,()]+)\)", r".list_synonym_items(\1, 0, 0)", s)
    s = re.sub(r"\bstd::move\((\w+)\)", r"\1", s)
    s = re.sub(r"\bSynonymIndex\s+(\w+)\s*\(\s*store\s*,\s*(\"[^\"]*\"|\w+)\s*\)\s*;", r"let \1 = env.synonym_index(\2);", s)
    s = re.sub(r"\bCurationIndex\s+(\w+)\s*\(\s*store\s*,\s*(\"[^\"]*\"|\w+)\s*\)\s*;", r"let \1 = env.curation_index(\2);", s)
    s = re.sub(r"\bsynonym_t::parse\(\s*(\w+)\s*,\s*(\w+)\s*\)", r"synonym_t::parse(&\1, &mut \2)", s)
    s = re.sub(r"(\.synonym_reduction\(\s*(?:\[[^\]]*\]|\{[^{}]*\}|\w+)\s*,\s*[^,()]+,\s*)(\w+)", r"\1&mut \2", s)
    s = re.sub(r"(\.parse_facet\([^;]*?,\s*)(\w+)\)", r"\1&mut \2)", s)
    s = re.sub(r"std::vector<field>\s+(\w+)\s*=\s*\{(.*?)\}\s*;", r"let mut \1: Vec<F> = vec![\2];", s, flags=re.S)
    s = re.sub(r'\bstd::string\s+(\w+)\s*=\s*([^;]*\["[^;]*\])\s*;', r"let mut \1 = (\2).s();", s)
    s = re.sub(r"\bstd::string\s+(\w+)\s*=\s*([^;]*)\s*;", r"let mut \1 = (\2).to_string();", s)
    s = re.sub(r"\b(?:int|size_t|uint32_t|uint64_t|int64_t|long)[ \t]+(\w+)\s*=\s*(\w+(?:\[[^;\]]*\])+)\s*;", r"let mut \1 = \2.i();", s)
    s = re.sub(r"\bbool[ \t]+(\w+)\s*=\s*(\w+(?:\[[^;\]]*\])+)\s*;", r"let mut \1 = \2.b();", s)
    s = re.sub(r"\b(?:float|double)[ \t]+(\w+)\s*=\s*(\w+(?:\[[^;\]]*\])+)\s*;", r"let mut \1 = \2.f();", s)
    s = re.sub(r"\bstd::vector<nlohmann::json>\s+(\w+)\s*=", r"let mut \1 =", s)
    s = re.sub(r"\bnlohmann::json\s+(\w+)\s*,\s*(\w+)\s*;", r"let mut \1 = json!({});\n    let mut \2 = json!({});", s)
    s = re.sub(r"\bnlohmann::json\s+(\w+)\s*;", r"let mut \1 = json!({});", s)
    s = re.sub(r"\bnlohmann::json\s+(\w+)\s*=\s*(\w+\[[^;]*\])\s*;", r"let mut \1 = \2.clone();", s)
    s = re.sub(r"\b" + DECL_TYPES + r"[ \t]+(\w+)\s*=", r"let mut \1 =", s)
    # assignment of a brace list: `ids = {"a", "b"};` (a set stays a set)
    sets = set(re.findall(r"let (?:mut )?(\w+) = set\(", s))
    def brace_assign(m):
        items = [y for y in (re.sub(r"//[^\n]*", "", x).strip() for x in split_top(m.group(3))) if y]
        if m.group(2) in sets:
            rhs = f"set(&[{m.group(3)}])"
        elif items and all(re.fullmatch(r'"\x01\d+\x01"', x) for x in items):
            rhs = f"strs(&[{m.group(3)}])"
        else:
            rhs = f"vec![{m.group(3)}]"
        return f"{m.group(1)}{m.group(2)} = {rhs};"
    s = re.sub(r"^(\s*)(\w+)\s*=\s*\{([^{};]*)\}\s*;", brace_assign, s, flags=re.M)
    # json member assignment: doc["k"] = v;
    s = re.sub(r"=\s*nullptr\s*;", "= Value::Null;", s)
    s = re.sub(r'^(\s*)(\w+(?:\["[^"]*"\])+)\s*=\s*\{([^{}:;]*)\}\s*;', r"\1\2 = json!([\3]);", s, flags=re.M)
    s = re.sub(r'^(\s*)(\w+(?:\["[^"]*"\])+)\s*=\s*(Value::Null)\s*;', r"\1\2 = \3;", s, flags=re.M)
    s = re.sub(r'^(\s*)(\w+(?:\["[^"]*"\])+)\s*=\s*(?!Value::Null)([^;=][^;]*);', r"\1\2 = json!(\3);", s, flags=re.M)
    # json! types a bare integer literal as i32: wider ones get a suffix.
    s = re.sub(r'(json!\([^;]*)', lambda m: re.sub(r'(?<![\w".])(\d{10,})(?![\w"])', r"\1i64", m.group(1)), s)
    # assertions
    s = drop_gtest_messages(s)
    s = re.sub(r"(\]|\))\.type\b(?!\s*\()", r"\1.type_", s)
    s = re.sub(r"\bfind_doc_by_id\(\s*(\w+)\s*,", r"find_doc_by_id(&\1,", s)
    s = re.sub(r"\bStringUtils::randstring\(", "randstring(", s)
    s = re.sub(r"\.length\(\)", ".len()", s)
    s = re.sub(r"\bstd::string::npos\b", "None", s)
    s = re.sub(r"\bstatic_cast<(?:float|double)>\(\s*(\w+)\s*\)", r"(\1 as f64)", s)
    s = re.sub(r"\b(?:ASSERT|EXPECT)_EQ\(\s*nullptr\s*,\s*([^;]*)\)\s*;", r"assert!(\1.is_none());", s)
    s = re.sub(r"\b(?:ASSERT|EXPECT)_NE\(\s*nullptr\s*,\s*([^;]*)\)\s*;", r"assert!(\1.is_some());", s)
    s = re.sub(r"\b(?:ASSERT|EXPECT)_(?:EQ|STREQ)\(", "assert_eq!(", s)
    s = re.sub(r"\b(?:ASSERT|EXPECT)_(?:NE|STRNE)\(", "assert_ne!(", s)
    s = re.sub(r"\b(?:ASSERT|EXPECT)_TRUE\(", "assert!(", s)
    s = re.sub(r"\b(?:ASSERT|EXPECT)_FALSE\(", "assert!(!", s)
    for op, sym in (("GT", ">"), ("LT", "<"), ("GE", ">="), ("LE", "<=")):
        s = re.sub(r"\b(?:ASSERT|EXPECT)_" + op + r"\(([^,;]+),\s*([^;]+)\)\s*;", r"assert!((\1) " + sym + r" (\2));", s)
    s = re.sub(r"\b(?:ASSERT|EXPECT)_(?:FLOAT|DOUBLE)_EQ\(", "assert_float_eq(", s)
    s = rewrite_call(s, "assert_float_eq(", borrow=())
    s = re.sub(r"assert_float_eq\(([^;]*)\);", lambda m: "assert_float_eq(" + ", ".join(
        ("&" + a if re.search(r"\]$", a.strip()) else a) for a in split_top(m.group(1))) + ");", s)
    s = re.sub(r"\b(?:ASSERT|EXPECT)_NEAR\(", "assert_near(", s)
    s = re.sub(r"if\s*\((.*)\)\s*\{", r"if \1 {", s)
    # gtest failure messages (`ASSERT_TRUE(x) << "why";`) are dropped.
    s = re.sub(r"^(\s*assert(?:_eq|_ne)?!\((?:[^;\"]|\"(?:[^\"\\\\]|\\\\.)*\")*?\))\s*<<[^;]*;", r"\1;", s, flags=re.M | re.S)
    s = re.sub(r"\.remove_if_found\(([^()]*?),\s*true\)", r".remove_if_found(\1)", s)
    # `ASSERT_TRUE(doc["k"])` on a json bool.
    s = re.sub(r'\bassert!\((!?)([A-Za-z_]\w*(?:\[[^\]\n]+\])*\["\x01\d+\x01"\](?:\[[^\]\n]+\])*)\);', r"assert!(\1\2.b());", s)
    # A failed op says why (gtest's `<< op.error()`).
    s = re.sub(r"\bassert!\((\w+)\.ok\(\)\);", r'assert!(\1.ok(), "{}", \1.error());', s)
    s = re.sub(r"env\.create_collection\((\w+)\)", r"env.create_collection_json(\1.clone())", s)
    s = re.sub(r"env\.create_collection\((parse\((?:.|\n)*?\))\)\.get\(\)", r"env.create_collection_json(\1).get()", s)
    s = re.sub(r'^(\s*)(\w+)\s*=\s*("(?:[^"\\\n]|\\.)*")\s*;', r"\1\2 = \3.to_string();", s, flags=re.M)
    def long_create(m):
        args = split_top(m.group(1))
        if len(args) <= 4:
            return m.group(0)
        rest = ", ".join("Arg::from((" + a + ").clone())" for a in args[4:])
        if re.fullmatch(r"[A-Za-z_]\w*", args[2].strip()):
            args[2] = "&" + args[2].strip()
        return "env.create_collection_with(" + ", ".join(args[:4]) + ", vec![" + rest + "])"
    s = re.sub(r"env\.create_collection\(((?:[^()]|\([^()]*\))*)\)", long_create, s)
    s = re.sub(r"=\s*nullptr\s*;", "= Value::Null;", s)
    # A json member compared with nullptr: nlohmann's null.
    s = re.sub(r"(\w+(?:\[[^\]\n]+\])+)\s*==\s*nullptr\b", r"\1.is_null()", s)
    s = re.sub(r"(\w+(?:\[[^\]\n]+\])+)\s*!=\s*nullptr\b", r"!\1.is_null()", s)
    s = re.sub(r"\bnullptr\b", "None", s)
    s = re.sub(r"^(\s*let mut \w+ = \w+(?:\(\))?(?:\.\w+\(\))*(?:\[[^;\]]*\])+)\s*;", r"\1.clone();", s, flags=re.M)
    s = re.sub(r"^(\s*)(\w+)\s*=\s*([a-z_]\w*)\s*;", r"\1\2 = \3.clone();", s, flags=re.M)
    s = s.replace("std::vector<std::string>", "Vec<String>")
    # A json member set from any expression (`doc[key] = v;` on a json variable).
    for name in json_vars:
        s = re.sub(r"^(\s*)(" + name + r"(?:\[[^\]\n]+\])+)\s*=[ \t]*(?![ \t]|json!|Value::Null|parse\()([^;=][^;]*);",
                   r"\1\2 = json!(\3);", s, flags=re.M)
    s = re.sub(r"env\.get_collection\(([^()]*)\)\.(?!get\(\)|is_none|is_some|unwrap)(\w+)\(", r"env.get_collection(\1).unwrap().\2(", s)
    # `get_collection(x).get()`: the pointer, null when there is no such collection.
    s = re.sub(r"env\.get_collection\(([^()]*)\)\.get\(\)(?=\.is_none\(\)|\.is_some\(\))", r"env.get_collection(\1)", s)
    s = re.sub(r"env\.get_collection\(([^()]*)\)\.get\(\)", r"env.get_collection(\1).unwrap()", s)
    # `{}` as a call argument: an empty list.
    s = re.sub(r"(?<!!)([(,](?:\s|//[^\n]*)*)\{\}(?=\s*[,)])", r"\1EMPTY", s)
    # A wide integer literal passed to a search or compared as a float (a bare literal would be an i32).
    s = re.sub(r"((?:search!|assert_float_eq)\([^;]*)", lambda m: re.sub(r'(?<![\w".\x01])(\d{10,})(?![\w"\x01.])', r"\1i64", m.group(1)), s)
    # `size_t a = 0, b = 0;`
    s = re.sub(r"\blet mut (\w+) = ([^,;=]+),\s*(\w+)\s*=\s*([^,;=]+);", r"let mut \1 = \2; let mut \3 = \4;", s)
    # <random>: `std::mt19937 gen(seed);`, `std::uniform_int_distribution<> d(a, b);`, `d(gen)`.
    s = re.sub(r"std::mt19937\s+(\w+)\(([^;]*)\)\s*;", r"let mut \1 = Mt19937::new(\2);", s)
    s = re.sub(r"\bstd::vector<float>\(\)", "Vec::<f32>::new()", s)
    s = re.sub(r"\bCollectionManager::get_instance\(\)", "collectionManager", s)
    s = re.sub(r"\bEmbedderManager::get_instance\(\)", "env.embedder_manager()", s)
    # `std::uniform_real_distribution<> d(a, b);`.
    for name in re.findall(r"std::uniform_real_distribution<[^>]*>\s*(\w+)\(", s):
        s = re.sub(r"std::uniform_real_distribution<[^>]*>\s*" + name + r"\(([^,;]*),([^;]*)\)\s*;", "let " + name + r" = UniformRealDistribution::new((\1) as f64, (\2) as f64);", s)
        s = re.sub(r"\b" + name + r"\((\w+)\)", name + r".sample(&mut \1)", s)
    s = re.sub(r"std::uniform_int_distribution<[^>]*>(\w+)\(", r"std::uniform_int_distribution<> \1(", s)
    # C's `srand(...)` / `rand()` / `RAND_MAX`.
    s = re.sub(r"^\s*srand\s*\([^;]*\)\s*;", "", s, flags=re.M)
    s = re.sub(r"static_cast\s*<\s*float\s*>\s*\(\s*rand\(\)\s*\)\s*/\s*static_cast\s*<\s*float\s*>\s*\(\s*RAND_MAX\s*\)", "c_rand_unit()", s)
    # `std::vector<float> v(n, x);`, `std::vector<float> v(n);`, `std::vector<float> v = j["k"];`.
    s = re.sub(r"\bstd::vector<float>\s+(\w+)\(([^,;()]+),\s*([^;()]+)\)\s*;", r"let mut \1: Vec<f32> = vec![(\3) as f32; (\2) as usize];", s)
    s = re.sub(r"\bstd::vector<float>\s+(\w+)\(([^,;()]+)\)\s*;", r"let mut \1: Vec<f32> = vec![0.0; (\2) as usize];", s)
    s = re.sub(r"\bstd::vector<float>\s+(\w+)\s*=\s*([^;{]*\])\s*;", r"let mut \1: Vec<f32> = (\2).fv();", s)
    # A default-seeded engine (5489) reseeded with `rng.seed(s)`.
    s = re.sub(r"std::mt19937\s+(\w+)\s*;", r"let mut \1 = Mt19937::new(5489);", s)
    s = re.sub(r"^(\s*)(\w+)\.seed\(([^;]*)\)\s*;", r"\1\2 = Mt19937::new(\3);", s, flags=re.M)
    for name in re.findall(r"std::uniform_real_distribution<[^>]*>\s+(\w+)\s*;", s):
        s = re.sub(r"std::uniform_real_distribution<[^>]*>\s+" + name + r"\s*;", "let " + name + " = UniformRealDistribution::new(0.0, 1.0);", s)
        s = re.sub(r"\b" + name + r"\((\w+)\)", name + r".sample(&mut \1)", s)
    for name in re.findall(r"std::uniform_int_distribution<[^>]*>\s+(\w+)\(", s):
        s = re.sub(r"std::uniform_int_distribution<[^>]*>\s+" + name + r"\(([^;]*)\)\s*;", "let " + name + r" = UniformIntDistribution::new(\1);", s)
        s = re.sub(r"\b" + name + r"\((\w+)\)", name + r".sample(&mut \1)", s)
    # A whole vector passed as `{v}` to a search is copied.
    vecs = set(re.findall(r"let mut (\w+): Vec<", s))
    s = re.sub(r"(search!\([^;]*)", lambda m: re.sub(r"\[(\w+)\]", lambda k: f"[{k.group(1)}.clone()]" if k.group(1) in vecs else k.group(0), m.group(1)), s)
    # `static_cast<int>(j[...])` on a json number.
    s = re.sub(r"static_cast<(?:int|size_t|int64_t|uint32_t|long)>\((\w+(?:\[[^\]\n]+\])+)\)", r"\1.i()", s)
    # A struct member looked up in a set is borrowed.
    s = re.sub(r"\.count\((\w+\[[^\]\n]+\]\.\w+)\)", r".count(&\1)", s)
    # `field` members on a `std::vector<field>` element.
    for name in set(re.findall(r"let mut (\w+): Vec<F>", s)):
        s = re.sub(r"\b(" + name + r"\[[^\]\n]+\])\.(name|type)\b(?!\s*\()", r"\1.\2()", s)
    # Rust keywords used as C++ names.
    s = re.sub(r"\bgen\b(?=\s*[(;,)\]=]|\s*\.)", "r#gen", s)
    # `ASSERT_EQ(x.size(), j["n"].get<size_t>())`: a size against a json integer.
    s = re.sub(r"assert_eq!\(([^;]*?\.size\(\)), ([^;]*?\.i\(\))\);", r"assert_eq!(\1 as i64, \2);", s)
    s = re.sub(r"assert_eq!\(([^;]*?\.i\(\)), ([^;]*?\.size\(\))\);", r"assert_eq!(\1, \2 as i64);", s)
    s = re.sub(r"env\.do_search\(([\w.]+),\s*(\w+(?:\[\d+\])?),\s*(\w+),\s*\w+\)", r"env.do_search_into(&mut \1, &\2, &mut \3)", s)
    s = re.sub(r"\bsort_by\((\[[^\]]*\]),\s*(\[[^\]]*\]),", r"sort_by_eval(&\1, &\2,", s)
    # A json element added to a `Vec<String>` (C++ converts it to std::string).
    for name in set(re.findall(r"let mut (\w+): Vec<String>", s)):
        s = re.sub(name + r"\.(push_back|emplace_back)\((\w+(?:\[[^\]\n]+\])+)\)", name + r".\1(\2.s())", s)
    # Collection names in variables are borrowed (C++ `const std::string&`).
    s = re.sub(r"env\.create_collection\(([A-Za-z_]\w*),", r"env.create_collection(&\1,", s)
    s = re.sub(r"env\.drop_collection\(([A-Za-z_]\w*)\)", r"env.drop_collection(&\1)", s)
    # A map read with a variable key.
    for name in set(re.findall(r"let mut (\w+): std::collections::BTreeMap<", s)):
        s = re.sub(r"\b" + name + r"\[([A-Za-z_]\w*)\]", name + r"[&\1]", s)
    # `str.erase(n)` keeps the first `n` bytes; `ASSERT_TRUE(set.count(x))` asks for a non-zero count.
    s = re.sub(r"\.erase\((\d+)\);", r".truncate(\1);", s)
    s = re.sub(r"\bassert!\((!?)(\w+)\.count\(([^()]*)\)\)", r"assert!(\1(\2.count(\3) != 0))", s)
    # `set.insert(x)` copies `x` in C++.
    s = re.sub(r"\.insert\(([A-Za-z_]\w*)\);", r".insert(\1.clone());", s)
    # `j[…][0][…] = v;`: nlohmann grows an array written past its end.
    s = re.sub(r'^(\s*)((\w+)(?:\["\x01\d+\x01"\])*)\[(\d+)\]((?:\[[^\]\n]+\])*\s*=[^=])',
               lambda m: (f"{m.group(1)}{'*' if m.group(5).lstrip().startswith('=') else ''}cxx_at(&mut {m.group(2)}, {m.group(4)}){m.group(5)}"
                          if m.group(3) in json_vars else m.group(0)),
               s, flags=re.M)
    # `0.345f`: a float literal.
    s = re.sub(r"\b(\d+\.\d*)f\b", r"\1", s)
    # `nullptr` inside a json literal is null.
    prev = None
    while prev != s:
        prev = s
        s = re.sub(r"(json!\((?:[^;()]|\([^;()]*\))*?)\bNone\b", r"\1null", s)
    # `ASSERT_EQ(n, x.size())` with `n` an integer variable.
    s = re.sub(r"\bassert_eq!\((\w+),\s*([^;]*?\.size\(\))\);", r"assert_eq!(\1 as usize, \2);", s)
    # An integer past i32 compared with a JSON value (`ASSERT_EQ(578730123365189753, res["text_match"])`).
    s = re.sub(r"\bassert_eq!\((\d{10,})\s*,", lambda m: f"assert_eq!({m.group(1)}{'i64' if int(m.group(1)) > 2**31 - 1 else ''},", s)
    # A wide integer (suffixed `i64` above) plus an index.
    s = re.sub(r"(\b\d+i64)\s*\+\s*([A-Za-z_]\w*)\b(?!\s*[(\[.])", r"\1 + (\2 as i64)", s)
    # `"literal" + value`: std::string concatenation.
    s = re.sub(r'("\x01\d+\x01")\s*\+\s*([A-Za-z_][\w.]*(?:\([^()]*\))?(?:\[[^\]]*\])*(?:\.[A-Za-z_]\w*(?:\([^()]*\))?)*)',
               r'format!("{}{}", \1, \2)', s)
    # A json member set from a variable: `doc["k"] = name;`.
    s = re.sub(r'^(\s*)(\w+(?:\["\x01\d+\x01"\]|\[\d+\])+)\s*=\s*([A-Za-z_]\w*)\s*;', r"\1\2 = json!(\3.clone());", s, flags=re.M)
    s = s.replace("json!(EMPTY)", "json!([])")
    s = s.replace("\x02", "{").replace("\x03", "}")
    return restore(s)


PRELUDE = ""
# `std::map<std::string, std::string>` members of a fixture (`EXTRA_MAPS` of hand/STEM.py).
EXTRA_MAPS = []


def restart_idiom(body, prelude=""):
    """The fixture's restart (`collectionManager.dispose(); delete store; store = new Store(…);
    collectionManager.init(…); collectionManager.load(…);`) → `env.restart();`, after dropping what borrows the
    old manager (the collections and create ops declared before it)."""
    pat = re.compile(r"env\.dispose\(\);\s*delete store;((?:(?!env\.dispose)[^;]*;)*?)\s*store = new Store\([^;]*\);\s*env\.init\([^;]*\);\s*(?:(?:let (?:mut )?)?(\w+) = )?env\.load\([^;]*\);(?:\s*assert!\(\2\.ok\(\)[^;]*\);)?")
    out, i, helds = [], 0, []
    for m in pat.finditer(body):
        before = body[:m.start()]
        held = []
        if not helds:
            for v in re.findall(r"(?m)^    let (?:mut )?(\w+)(?::[^=]*)? = (?:env\.(?:create_collection\w*|get_collection)\(|\w+\.get\(\);)", before):
                if v not in held:
                    held.append(v)
            # A collection the prelude made (`setup(&env)`) holds the store too; it goes when not used afterwards.
            prelude_vars = re.findall(r"\blet (?:mut )?(\w+) = setup\(&env\);", prelude)
            for tup in re.findall(r"\blet \(([^)]*)\) = setup\(&env\);", prelude):
                prelude_vars += [x.strip().removeprefix("mut ").strip() for x in tup.split(",")]
            for v in prelude_vars:
                # Not used after the restart, or assigned again before any use.
                use = re.search(r"\b" + v + r"\b", body[m.end():]) if v else None
                if v and v not in held and (not use or re.match(r"\s*=[^=]", body[m.end() + use.end():])):
                    held.append(v)
        else:
            # A later restart: what the previous one dropped is gone; what was (re)bound since holds the manager.
            for v in re.findall(r"(?m)^(?:    let (?:mut )?|[ \t]*)(\w+)(?::[^=]*)? = (?:env\.(?:create_collection\w*|get_collection)\(|\w+\.get\(\);)", body[i:m.start()]):
                if v not in held:
                    held.append(v)
        drops = "".join(f"drop({v});\n    " for v in held)
        # The index managers are views of the manager: the ones used after the restart are taken again.
        after = body[m.end():]
        rebind = ""
        for name, method in re.findall(r"\blet (?:mut )?(\w+) = env\.(\w+_manager)\(\);", prelude + "\n" + before):
            if re.search(r"\b" + name + r"\b", after) and f"let {name} = env.{method}();" not in rebind:
                rebind += f"\n    let {name} = env.{method}();"
        # A load result kept in a variable stays one (the restart always loads).
        if m.group(2) and re.search(r"\b" + m.group(2) + r"\b", after):
            rebind += f"\n    let {m.group(2)}: Op<bool> = Op::ok_with(true);"
        out.append(body[i:m.start()] + drops + m.group(1).strip() + ("\n    " if m.group(1).strip() else "") + "env.restart();" + rebind)
        helds.append(held)
        i = m.end()
    out.append(body[i:])
    result = "".join(out)
    # A dropped variable assigned again after its restart is a new binding (the old one borrowed the old
    # manager): the first assignment after each restart becomes a `let mut`.
    pos = 0
    for held in helds:
        at = result.find("env.restart();", pos)
        if at < 0:
            break
        pos = at + len("env.restart();")
        rest = result[pos:]
        for v in held:
            rest = re.sub(r"(?m)^([ \t]*)" + v + r" = ", lambda mm, v=v: mm.group(1) + "let mut " + v + " = ", rest, count=1)
        result = result[:pos] + rest
    return result


def main():
    global PRELUDE, EXTRA_MAPS
    args = sys.argv[1:]
    cpp_rules = []
    fixture_preludes = {}
    while args and args[0].startswith("--"):
        a = args.pop(0)
        if a.startswith("--prelude="):
            PRELUDE = a[len("--prelude="):]
        elif a.startswith("--rules="):
            # A file's own C++ rewrites (`CPP_RULES` of hand/STEM.py: (regex, replacement)), e.g. fixture
            # helpers that need the test's `env`. Applied to each test body before the conversion.
            import os
            import runpy
            if os.path.exists(a[len("--rules="):]):
                hand = runpy.run_path(a[len("--rules="):])
                cpp_rules = hand.get("CPP_RULES", [])
                # A file with several fixtures: the prelude of each (`FIXTURE_PRELUDES` of hand/STEM.py).
                fixture_preludes = hand.get("FIXTURE_PRELUDES", {})
                EXTRA_MAPS = hand.get("EXTRA_MAPS", [])
    src = open(args[0], encoding="utf-8").read()
    want = set(args[1:])
    all_blocks = list(blocks(src))
    counts = {}
    for _, name, _ in all_blocks:
        counts[name] = counts.get(name, 0) + 1
    for fixture, name, body in all_blocks:
        if want and name not in want:
            continue
        print("#[test]")
        if name.startswith("DISABLED_"):
            print('#[ignore = "disabled in v31"]')
        # A name used by two fixtures of the file gets its fixture's name in front (inventory.py does the same).
        fn_name = f"{fixture}_{name}" if counts[name] > 1 else name
        print(f"fn {fn_name}() {{")
        prelude = fixture_preludes.get(fixture, PRELUDE)
        for pattern, repl in cpp_rules:
            body = re.sub(pattern, repl, body, flags=re.S)
        converted = restart_idiom(statements(body).rstrip(), prelude or "")
        print(f"    let {'mut ' if 'env.restart()' in converted else ''}env = Env::new();")
        if prelude:
            print(f"    {prelude}")
        print(converted)
        print("}\n")


if __name__ == "__main__":
    main()
