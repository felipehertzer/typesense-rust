#!/bin/sh
# Regenerates src/translit_table.rs and data/v31_tokens.txt from the official v31 image.
#
# gen/oracle.cpp is built as a shared library and LD_PRELOADed into /opt/typesense-server in a
# throwaway container (--rm, --network none). Its constructor calls v31's own libiconv and
# Tokenizer, prints, and exits before the server starts.
#
#   IMAGE    v31 image (default typesense/typesense:31.0.rc25)
#   BUILDER  image with g++ for the same arch and glibc <= the v31 image's 2.35. Default
#            ubuntu:22.04, where g++ is installed with apt-get first.
#   FUZZ     number of seeded fuzz cases in data/v31_tokens.txt (default 3000)
set -eu

IMAGE=${IMAGE:-typesense/typesense:31.0.rc25}
BUILDER=${BUILDER:-}
FUZZ=${FUZZ:-3000}

GEN=$(cd "$(dirname "$0")" && pwd)
CRATE=$(dirname "$GEN")
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

compile='g++ -std=c++17 -O2 -Wall -Wextra -shared -fPIC -o /w/oracle.so /g/oracle.cpp'
if [ -z "$BUILDER" ]; then
    docker run --rm -v "$GEN":/g:ro -v "$WORK":/w ubuntu:22.04 sh -c \
        "apt-get update -qq && apt-get install -y -qq g++ >/dev/null && $compile"
else
    docker run --rm -v "$GEN":/g:ro -v "$WORK":/w --entrypoint sh "$BUILDER" -c "$compile"
fi

IMAGE_ID=$(docker image inspect --format '{{.Id}}' "$IMAGE")

oracle() {
    docker run --rm --network none -e LD_PRELOAD=/w/oracle.so -e TS_ORACLE="$1" \
        -e TS_ORACLE_IMAGE="$IMAGE ($IMAGE_ID)" \
        -e TS_ORACLE_CASES=/g/cases.txt -e TS_ORACLE_FUZZ="$FUZZ" \
        -v "$WORK":/w -v "$GEN":/g:ro "$IMAGE"
}

# The table must not depend on call history: one cd per code point, one cd for all (in both
# orders, as a Tokenizer reuses its cd) and every odd result replayed between probes.
oracle iconv-fresh > "$WORK/fresh.txt"
oracle iconv-shared > "$WORK/shared.txt"
oracle iconv-reverse > "$WORK/reverse.txt"
cmp "$WORK/fresh.txt" "$WORK/shared.txt"
cmp "$WORK/fresh.txt" "$WORK/reverse.txt"
oracle iconv-pairs | tee "$WORK/pairs.txt" | tail -n 1
grep -q ' 0 mismatches$' "$WORK/pairs.txt"

# The real Tokenizer on "a<cp>b" for every scalar must agree with the table.
oracle check | tee "$WORK/check.txt"
grep -q ' 0 mismatches$' "$WORK/check.txt"

oracle rust > "$CRATE/src/translit_table.rs"
mkdir -p "$CRATE/data"
oracle tokens > "$CRATE/data/v31_tokens.txt"
awk '{print $2}' "$WORK/fresh.txt" | sort | uniq -c
