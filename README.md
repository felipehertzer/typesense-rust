# typesense-rust

A Rust implementation of the [Typesense](https://github.com/typesense/typesense) search server. It serves the
Typesense v31 HTTP API (same routes, parameters and JSON) and passes Typesense's own C++ test suite, ported to Rust.

This project is not affiliated with or endorsed by Typesense, Inc. "Typesense" is a trademark of Typesense, Inc. and
is used here only to say which program this one derives from and is compatible with.

## License

This program is a derivative work of Typesense, Copyright Typesense, Inc. and contributors, released under the
GNU General Public License v3.0. It is released under the same license: see [LICENSE](LICENSE).

- **Origin.** Rewritten in Rust in November 2026 from the Typesense source at commit `8532fc29` (the v31
  development line), and checked request by request against the Typesense 31.0.rc25 release.
- **Changes.** Where it behaves differently from Typesense is listed under
  [Differences from Typesense v31](#differences-from-typesense-v31).
- **Ported tests.** `crates/ts-v31-tests` translates Typesense's C++ tests (`test/*.cpp`), and its `fixtures/` holds
  files copied from the Typesense repository; both are under the same license.
- **Third-party code.** `vendor/http` is a patched copy of the `http` crate (MIT or Apache-2.0, its license files
  are beside it). `crates/ts-snowball/algorithms` holds the Snowball project's stemming algorithms (BSD-3-Clause)
  and `crates/ts-text/data/kakasi` the KAKASI dictionaries (GPL-2.0 or later), both as Typesense uses them. Every
  other dependency is under its own license (`Cargo.lock`).

If you distribute binaries of this program, the GPL-3.0 requires you to offer the corresponding source code as well.

## What it covers

- Collections, documents (import, export, update and delete by filter), aliases, presets, stopwords and API keys,
  scoped keys included.
- Search and multi-search (union too): typo and prefix matching, filters, facets, `group_by`, sorting, joins across
  collections, synonym and curation sets, stemming dictionaries.
- Vector, hybrid and image search, with built-in models and remote embedders.
- Analytics, conversations, natural-language search, personalization and rate limits.
- Clustering over Raft, snapshots and metrics.

It opens a Typesense v31 data directory. Once it has written to one, Typesense can no longer open it (the store uses
a newer RocksDB file format). The in-memory index is also saved under `<data-dir>/index`, so a restart loads it
instead of rebuilding it from the stored documents.

## Build and run

You need a Rust toolchain (edition 2024), `clang` (for the RocksDB bindings) and, for some locales, ICU (`libicu`;
point `TS_ICU_LIB_DIR` at it if it is not in a standard place).

```bash
cargo build --release
./target/release/typesense-server --data-dir /var/lib/typesense --api-key=change-me
```

It takes Typesense's command-line options, configuration file and `TYPESENSE_*` environment variables. The Docker
image is a drop-in for `typesense/typesense` (port 8108, no entrypoint arguments):

```bash
docker build -t typesense-rust .
docker run -p 8108:8108 -e TYPESENSE_API_KEY=change-me -e TYPESENSE_DATA_DIR=/data -v "$PWD/data:/data" typesense-rust
```

## Tests

```bash
cargo test --workspace
```

- **Typesense's C++ suite.** 1,611 of its 1,800 tests are ported and pass. The other 189 test C++ internals that have
  no counterpart here, such as the ART tree or `spp` hash maps; the behaviour they pin down was checked against v31
  directly.
- **This server's own tests.** 486 unit and integration tests.
- **Regenerating the port.** `crates/ts-v31-tests` is generated from Typesense's `test/*.cpp` by `port.py` plus the
  hand edits in `hand/`, so regenerating it needs a Typesense checkout:

  ```bash
  V31_SRC=/path/to/typesense bash crates/ts-v31-tests/regen.sh
  ```

## Benchmarks

Every API endpoint, 294 cases, on the same machine and the same data, Typesense 31.0.rc25 (release binary) against
this server (release build).

- **Machine.** AMD Ryzen 9 4900H (8 cores, 16 threads), 32 GB, Debian 13 under WSL2.
- **Data.** 100,000 documents with text, nested and vector fields, plus a collection of 20,000 for the write cases.
- **Method.** Each case runs 3 rounds, alternating the two servers, one server busy at a time.
  - Time: the best round's median wall time per request.
  - CPU: the server's own CPU time per request, every thread included.
  - Peak: the most memory above the starting resident size that the case needed.

| | Typesense 31.0.rc25 | typesense-rust | ratio |
|---|---:|---:|---:|
| time, all 294 cases | 38,424 ms | 6,632 ms | 0.17× |
| server CPU, all cases | 53,499 ms | 13,111 ms | 0.25× |
| peak memory, all cases | 4,265 MB | 1,263 MB | 0.30× |
| idle CPU | 3.7 ms/s | 0.6 ms/s | 0.17× |
| resident memory at start | 83 MB | 27 MB | 0.33× |

By area:

| area | cases | time | CPU |
|---|---:|---:|---:|
| searches | 172 | 0.23× | 0.22× |
| documents | 19 | 0.25× | 0.34× |
| collections | 9 | 0.08× | 0.34× |
| personalization | 5 | 0.10× | 0.08× |
| conversations, NL search models | 12 | 0.05–0.09× | 0.20–0.32× |
| keys, aliases, presets, stopwords, sets, analytics, limits | 61 | 0.17–0.37× | 0.18–0.54× |
| server (health, metrics, stats, debug, snapshots) | 13 | 0.34× | 0.08× |
| proxy | 3 | 0.84× | 0.68× |

Some single cases (milliseconds per request; times for the `10k` cases are for the whole request):

| case | Typesense | typesense-rust | ratio |
|---|---:|---:|---:|
| search, one word | 7.11 | 2.88 | 0.41× |
| search, phrase | 8.00 | 3.64 | 0.45× |
| search, `q=*` | 9.26 | 3.52 | 0.38× |
| search, 2 typos | 10.57 | 5.34 | 0.51× |
| facets on a numeric field | 92.33 | 15.69 | 0.17× |
| `group_by` with facets | 38.45 | 15.18 | 0.39× |
| sort by a string field | 36.97 | 7.90 | 0.21× |
| vector search (`k`) | 3.17 | 1.05 | 0.33× |
| import, 10k new documents | 1,915 | 1,042 | 0.54× |
| export, 10k documents | 816 | 35 | 0.04× |
| delete by filter, ~1,000 documents | 827 | 167 | 0.20× |
| add a field to 10k documents | 1,002 | 115 | 0.11× |
| drop a field from 10k documents | 1,003 | 50 | 0.05× |

No case is slower. Where the report shows more peak memory, Typesense's resident size shrank during the case, but
for the stemmed alter of 10k documents: 8.2 MB against 8.0 (Typesense's own figure was 12.1 and 8.1 in the passes
before). One case shows a little more CPU, within the measurement's spread:

- **`POST /operations/db/compact`**: 0.5 ms against 0.3. After its first call a compaction has nothing to do, and
  Typesense's own figure for it went from 0.0 to 0.4 ms between passes. A compaction that rewrites files costs
  ~15% more here: the store's files get bloom filters (point reads skip the files that cannot hold a key;
  Typesense's store has none), which it writes again.

### Built-in embedding models and an application's tests

Docker on an Apple M-series Mac (Linux arm64, 16 CPUs), against the `typesense/typesense:30.2` image. One run each
on a machine that was not idle, so the times are approximate; CPU and memory vary less.

Importing 400 documents into a collection that embeds them with `ts/all-MiniLM-L12-v2` (`batch_size` 40):

| documents | | Typesense 30.2 | typesense-rust |
|---|---|---:|---:|
| ~700-word documents (cut at 512 tokens) | time | 25.3 s | 19.0 s |
| | server CPU | 387 s | 142 s |
| | peak memory | 641 MiB | 322 MiB |
| 15–400 words | time | 11.1 s | 10.3 s |
| | server CPU | 160 s | 60 s |
| | peak memory | 476 MiB | 337 MiB |

The test suite of an application that uses Typesense for search, joins and embeddings (several thousand tests in 4
processes), with the same results on both servers:

| | Typesense 30.2 | typesense-rust |
|---|---:|---:|
| wall time | 2:12 | 2:00 |
| server CPU | 28.2 s | 5.5 s |
| peak memory | 339 MiB | 275 MiB |

## Differences from Typesense v31

Routes, parameters, response shapes and error messages are Typesense's, including the JSON parser's own wording for
a body that does not parse. The differences fall into five groups.

**Exact where v31 approximates.**

- `group_by` `found` is the exact number of groups; v31 returns a LogLog estimate.
- Facets under `group_by` count every matching group, not only the top 250.
- Every `facet_strategy` counts every value.
- Typo and prefix candidates are the most frequent completions; v31 cuts its trie walk early.
- A vector search under a filter that leaves fewer than 2,000 documents computes exact distances.
- A flat vector search keeps `k` and `distance_threshold`.

**Deterministic where v31 depends on load or thread order.**

- Ties at the `max_facet_values` cut, the order of joined documents and of equal-score highlights are fixed.
- The HNSW graph is the same on any number of threads.
- Lists of aliases, presets, stopwords and sets are ordered by name.
- A document's embedding does not depend on the other documents in its import batch.

**Bugs fixed.**

- *Imports and deletes.* Multi-byte characters are no longer lost at the chunk boundaries of an import body. A
  delete by filter no longer fails and leaves a `null` document behind.
- *Async references.* A GET no longer hangs once an async reference's target is deleted. A document referenced from
  inside an `object[]` (`author.id` of `author: object[]`) before it exists can be created, and points the
  referencing objects at it; deleting it again leaves those objects pointing at nothing.
- *Restarts.* Migrated synonyms survive a second restart. Rate-limit rules survive a restart with their limits.
- *Rate-limit endpoints.* `PUT /limits/:id` works, and `POST /limits` with an empty list is a 400 instead of a crash.
- *Sorting and filters.* `_text_match:asc` sorts ascending, and `!$Coll(...)` negates a join.
- *`store: false` fields.* Their values leave the index on update and delete, and survive a rebuild and a restart.
- *Stemming dictionaries.* Re-importing a word gives it its new root.
- *Schema changes.* A change the schema check refuses changes nothing. v31 checks it after applying it, so it stayed
  applied in memory, unsaved, and every later change was refused with it.
- *Documents the schema no longer accepts.* A stored document that fails to index at start-up is logged and counted
  in the collection summary (`num_unindexed_documents`) instead of silently missing from searches; a full upsert
  indexes it again.
- *Clusters.* `known_applied_index` in `/status` counts an entry once its write has finished, so a client that waits
  for a follower to reach an index then reads every write up to it there. v31 reports braft's index, which counts a
  document write once it is queued for indexing: Typesense's own API tests wait for that index before every read of
  a follower, and could still read it without the write.
- *Reported upstream.* The bugs in these Typesense issues and pull requests are fixed here: #1815, #2145, #2351,
  #2434, #2518, #2594, #2653, #2672, #2699, #2803, #2828, #2852, #2877, #2936, #2947, #2991, #3004, #3026, #3037,
  #3066, #3104, #3107, #3118, #3122, #3123, #3128, #3129, #3140, #3193, #3195, #3196, #3201, #3210 and #3214.

**Not in Typesense.**

- `boolean_query`: `AND`, `OR`, `NOT`, phrases, wildcards, `NEAR/n`, `ONEAR/n` and `ATLEAST/n`, `field:` prefixes,
  `caseSensitive:` and `ingress:` (a text's first paragraph). The same expressions work in `filter_by` as
  `field:(expr)`. These results rank exactly as `q` ranks them; ordered by `sort_by` fields alone (with `q` empty or
  `*`), they are not scored, and `_text_match` in `sort_by` asks for the score.
- Field options `case_sensitive` (also index each word as written) and `ingress` (also index the first paragraph).
- Joins can name the reference field when a collection has two references to the same collection:
  `$people.editor_id(name:=Ann)`, in `filter_by`, `include_fields`, `sort_by` and `facet_by`.
- Accent folding for the `es`, `pt`, `fr`, `it` and `ca` locales. Each field of a multi-field query is tokenized and
  stemmed with its own settings.

**Different on purpose.**

- JSON nested deeper than 128 arrays or objects is refused as bad JSON (400), as serde_json and Elasticsearch
  refuse it. v31's nlohmann parser builds any depth; a Rust value that deep is dropped recursively, and a ~100 KB
  body of `[` sent to `/multi_search` without a key (its body is read for the searches' own keys) overflowed a
  worker thread's stack and stopped the server.
- An English possessive is also indexed as its word, at the same position: `Deloitte’s` and `Deloitte's` are found
  by `deloitte` as well as by v31's `deloittes` (Elasticsearch's `english_possessive` filter, apostrophes `'`, `’`
  and `＇`; the default locale and `en`, and every `case_sensitive` field's spellings). v31 drops the apostrophe and
  keeps the `s`, so `Deloitte` found `Deloitte’s` only in a stemmed field, and never case-sensitively. Queries are
  read as in v31, so `McDonalds` still finds `McDonald's`. An apostrophe in `symbols_to_index` or
  `token_separators` is left as v31 has it.
- In the `ru`, `uk`, `be`, `bg` and `el` locales every letter keeps a token of its own (typesense#3216). v31 strips
  the diacritics of ICU's `Any-Latin`, so ш, щ and с were all `s`, ж was `z`, я was `a`, ь and ъ were dropped,
  η was `e` and ω `o`: with typos off "сарики" found "шарики". The letters are still written in ASCII, since typo
  distance counts bytes: Cyrillic as GOST 7.79 System B with its marks as an `h` before the letter (ш `hs`, ж
  `hz`, ч `hc`, х `x`, я `ya`, ь `q`), Greek as Beta Code (η `h`, θ `q`, ψ `y`, ω `w`). No code starts another, so a
  prefix finds only the words it starts (`кас` finds `касса`, not `каша`); `тест` still finds `test`. Folded on
  purpose: Russian `ё` is `е`, as it is mostly written; Greek accents, breathings, the diaeresis and final sigma, as
  Elasticsearch's `greek_lowercase`; `sr` is Latin without diacritics as Elasticsearch's `serbian_normalization`
  (шума, šuma and suma are one word, as Serbian Latin is typed), with ђ, љ, њ, џ as `dj`, `lj`, `nj`, `dz` where
  v31 had `d`, `l`, `n`, `d`. A Cyrillic or Greek letter with no code (Kazakh `қ`) stays as it is.
- `write-priority-max-percentage` is accepted and checked but has no effect: searches read a copy of the index that
  writes never change, so writes never hold searches back and there is nothing to limit.
- A request body is read into memory up to `max-request-body-size` (`TYPESENSE_MAX_REQUEST_BODY_SIZE`, default 100
  MiB, as Elasticsearch's `http.max_content_length`). A larger one is a 413 before it is read, with or without a key;
  v31 reads a body of any size before it checks the key. An import streams and has no limit. A body that breaks off
  is a 400 instead of being handled as an empty one.
- The bootstrap key, the health key and scoped-key signatures are compared in constant time. v31 compares them with
  `==`, which stops at the first byte that differs.
- On Linux the memory metrics come from jemalloc as in v31, but `resident` is the process's resident size: jemalloc's
  figure counts pages it reserved but never touched and leaves out the memory-mapped index files.
