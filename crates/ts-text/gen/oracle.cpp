// LD_PRELOAD oracle for typesense-server v31 (typesense/typesense:31.0.rc25).
//
// v31 links GNU libiconv 1.17 statically (WORKSPACE:310-314) and calls libiconv_open/libiconv,
// not glibc iconv (disassembly of Tokenizer::Tokenizer and Tokenizer::next). So this library runs
// inside the real binary: it finds v31's own libiconv and Tokenizer functions in the binary's
// .symtab, calls them from a constructor, prints the result and exits before main() starts.
// LC_CTYPE stays the built-in "C", the same as the server process (no LANG/LC_* in the image).
//
// TS_ORACLE selects the output:
//   iconv-fresh | iconv-shared | iconv-reverse   one line per scalar >= 0x80:
//                                                CP ERRNO CONSUMED WRITTEN OUTBUF(5 bytes, hex)
//   iconv-pairs     replays every E2BIG/EINVAL code point around probes on one cd
//   rust            src/translit_table.rs
//   check           runs Tokenizer on "a<cp>b" for every scalar and compares with the table
//   tokens          data/v31_tokens.txt from the cases in TS_ORACLE_CASES plus seeded fuzz
#include <elf.h>
#include <fcntl.h>
#include <link.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>

#include <cerrno>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <string>
#include <vector>

namespace {

constexpr uint32_t MAX_CP = 0x10FFFF;

uintptr_t g_bias = 0;
int bias_cb(dl_phdr_info* info, size_t, void* data) {
    *static_cast<uintptr_t*>(data) = info->dlpi_addr;  // first entry is the main program
    return 1;
}

void* resolve(const char* name) {
    static const uint8_t* base = nullptr;
    if (!base) {
        int fd = open("/proc/self/exe", O_RDONLY);
        struct stat st;
        if (fd < 0 || fstat(fd, &st) != 0) { perror("exe"); _exit(2); }
        base = static_cast<const uint8_t*>(mmap(nullptr, st.st_size, PROT_READ, MAP_PRIVATE, fd, 0));
        if (base == MAP_FAILED) { perror("mmap"); _exit(2); }
        dl_iterate_phdr(bias_cb, &g_bias);
    }
    auto eh = reinterpret_cast<const Elf64_Ehdr*>(base);
    auto sh = reinterpret_cast<const Elf64_Shdr*>(base + eh->e_shoff);
    for (int s = 0; s < eh->e_shnum; s++) {
        if (sh[s].sh_type != SHT_SYMTAB) continue;
        auto syms = reinterpret_cast<const Elf64_Sym*>(base + sh[s].sh_offset);
        auto strtab = reinterpret_cast<const char*>(base + sh[sh[s].sh_link].sh_offset);
        size_t n = sh[s].sh_size / sizeof(Elf64_Sym);
        for (size_t k = 0; k < n; k++) {
            if (syms[k].st_value != 0 && strcmp(strtab + syms[k].st_name, name) == 0) {
                return reinterpret_cast<void*>(g_bias + syms[k].st_value);
            }
        }
    }
    fprintf(stderr, "symbol not found: %s\n", name);
    _exit(2);
}

// v31 functions. The by-value shared_ptr<Stemmer> is passed by address (Itanium C++ ABI).
using iconv_open_fn = void* (*)(const char*, const char*);
using iconv_fn = size_t (*)(void*, char**, size_t*, char**, size_t*);
using iconv_close_fn = int (*)(void*);
using ctor_fn = void (*)(void*, const std::string&, bool, bool, const std::string&, const std::vector<char>&,
                         const std::vector<char>&, std::shared_ptr<void>*, bool, bool);
using dtor_fn = void (*)(void*);
using next_fn = bool (*)(void*, std::string&, size_t&, size_t&, size_t&);
using norm_fn = std::string (*)(const std::string&);

iconv_open_fn x_open;
iconv_fn x_iconv;
iconv_close_fn x_close;
ctor_fn t_ctor;
dtor_fn t_dtor;
next_fn t_next;
norm_fn t_norm;

void load_symbols() {
    x_open = reinterpret_cast<iconv_open_fn>(resolve("libiconv_open"));
    x_iconv = reinterpret_cast<iconv_fn>(resolve("libiconv"));
    x_close = reinterpret_cast<iconv_close_fn>(resolve("libiconv_close"));
    t_ctor = reinterpret_cast<ctor_fn>(resolve(
        "_ZN9TokenizerC1ERKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEEbbS7_RKSt6vectorIcS4_ESB_"
        "St10shared_ptrI7StemmerEbb"));
    t_dtor = reinterpret_cast<dtor_fn>(resolve("_ZN9TokenizerD1Ev"));
    t_next = reinterpret_cast<next_fn>(
        resolve("_ZN9Tokenizer4nextERNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEERmS7_S7_"));
    t_norm = reinterpret_cast<norm_fn>(
        resolve("_ZN9Tokenizer25normalize_ascii_no_spacesERKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE"));
}

bool is_scalar(uint32_t cp) { return cp < 0xD800 || cp > 0xDFFF; }

std::string utf8(uint32_t cp) {
    std::string s;
    if (cp < 0x80) {
        s += char(cp);
    } else if (cp < 0x800) {
        s += char(0xC0 | (cp >> 6));
        s += char(0x80 | (cp & 0x3F));
    } else if (cp < 0x10000) {
        s += char(0xE0 | (cp >> 12));
        s += char(0x80 | ((cp >> 6) & 0x3F));
        s += char(0x80 | (cp & 0x3F));
    } else {
        s += char(0xF0 | (cp >> 18));
        s += char(0x80 | ((cp >> 12) & 0x3F));
        s += char(0x80 | ((cp >> 6) & 0x3F));
        s += char(0x80 | (cp & 0x3F));
    }
    return s;
}

// ---------------------------------------------------------------- iconv

struct Conv {
    int err;
    unsigned consumed, written;
    unsigned char out[5];
    bool operator==(const Conv& o) const {
        return err == o.err && consumed == o.consumed && written == o.written && memcmp(out, o.out, 5) == 0;
    }
};

std::vector<Conv> g_conv;

void* open_cd() {
    void* cd = x_open("ASCII//TRANSLIT", "UTF-8");  // tokenizer.cpp:32
    if (cd == reinterpret_cast<void*>(-1)) { perror("libiconv_open"); _exit(2); }
    return cd;
}

// tokenizer.cpp:320-328
Conv convert(void* cd, uint32_t cp) {
    std::string in = utf8(cp);
    char inbuf[5] = {};
    memcpy(inbuf, in.data(), in.size());
    char outbuf[5] = {};
    size_t outsize = sizeof(outbuf), insize = in.size();
    char* outptr = outbuf;
    char* inptr = inbuf;
    errno = 0;
    x_iconv(cd, &inptr, &insize, &outptr, &outsize);
    Conv c;
    c.err = errno;
    c.consumed = unsigned(in.size() - insize);
    c.written = unsigned(sizeof(outbuf) - outsize);
    memcpy(c.out, outbuf, 5);
    return c;
}

void run_iconv(const char* mode) {
    g_conv.assign(MAX_CP + 1, Conv{});
    bool fresh = strcmp(mode, "fresh") == 0, reverse = strcmp(mode, "reverse") == 0;
    void* shared = open_cd();
    for (uint32_t k = 0x80; k <= MAX_CP; k++) {
        uint32_t cp = reverse ? MAX_CP - (k - 0x80) : k;
        if (!is_scalar(cp)) continue;
        if (fresh) {
            void* cd = open_cd();
            g_conv[cp] = convert(cd, cp);
            x_close(cd);
        } else {
            g_conv[cp] = convert(shared, cp);
        }
    }
    x_close(shared);
}

const char* err_name(int e) {
    switch (e) {
        case 0: return "OK";
        case EILSEQ: return "EILSEQ";
        case E2BIG: return "E2BIG";
        case EINVAL: return "EINVAL";
        default: return "OTHER";
    }
}

void print_raw() {
    for (uint32_t cp = 0x80; cp <= MAX_CP; cp++) {
        if (!is_scalar(cp)) continue;
        const Conv& c = g_conv[cp];
        printf("%06X %s %u %u %02x%02x%02x%02x%02x\n", cp, err_name(c.err), c.consumed, c.written, c.out[0],
               c.out[1], c.out[2], c.out[3], c.out[4]);
    }
}

bool odd(const Conv& c) { return c.err != 0 && c.err != EILSEQ; }

void print_pairs() {
    static const uint32_t probes[] = {0x00E0, 0x00DF, 0x00BD, 0x00A5, 0x2019, 0x0141, 0x00F8, 0x4F60,
                                      0x0BA4, 0x1F600, 0x00C5, 0x2122, 0x01C4, 0xFB03, 0x3392};
    unsigned long n_odd = 0, seqs = 0, bad = 0;
    for (uint32_t w = 0x80; w <= MAX_CP; w++) {
        if (!is_scalar(w) || !odd(g_conv[w])) continue;
        n_odd++;
        for (uint32_t p : probes) {
            void* cd = open_cd();
            Conv a = convert(cd, w), b = convert(cd, p), c = convert(cd, w);
            x_close(cd);
            seqs++;
            if (!(a == g_conv[w]) || !(b == g_conv[p]) || !(c == g_conv[w])) {
                bad++;
                printf("mismatch: %06X then %06X\n", w, p);
            }
        }
    }
    printf("pairs: %lu odd code points, %lu sequences, %lu mismatches\n", n_odd, seqs, bad);
}

// The bytes tokenizer.cpp:334-349 appends for one code point; EILSEQ keeps the original (:330-332).
std::string expected_piece(uint32_t cp) {
    const Conv& c = g_conv[cp];
    if (c.err == EILSEQ) return utf8(cp);
    std::string s;
    for (unsigned char b : c.out) {
        bool ascii = b < 0x80;
        if (!ascii || isalnum(b)) s += char(ascii ? tolower(b) : b);
    }
    return s;
}

void rust_str(const unsigned char* out) {
    putchar('"');
    for (int i = 0; i < 5; i++) {
        unsigned char b = out[i];
        if (b == 0) continue;  // NUL is never kept (tokenizer.cpp:341)
        if (b == '"' || b == '\\') printf("\\%c", b);
        else if (b >= 0x20 && b < 0x7F) putchar(b);
        else printf("\\x%02x", b);
    }
    putchar('"');
}

void print_rust() {
    unsigned long listed = 0, eilseq = 0, e2big = 0, einval = 0;
    for (uint32_t cp = 0x80; cp <= MAX_CP; cp++) {
        if (!is_scalar(cp)) continue;
        const Conv& c = g_conv[cp];
        if (c.err == EILSEQ) { eilseq++; continue; }
        if (c.err != 0 && c.err != E2BIG && c.err != EINVAL) {
            fprintf(stderr, "unexpected errno %d at %06X\n", c.err, cp);
            _exit(3);
        }
        for (unsigned char b : c.out) {
            if (b >= 0x80) { fprintf(stderr, "non-ASCII output at %06X\n", cp); _exit(3); }
        }
        listed++;
        e2big += c.err == E2BIG;
        einval += c.err == EINVAL;
    }
    printf("// @generated by gen/gen.sh (gen/oracle.cpp). Do not edit.\n");
    printf("//\n");
    printf("// GNU libiconv 1.17 as linked into typesense-server v31 (typesense/typesense:31.0.rc25),\n");
    printf("// iconv_open(\"ASCII//TRANSLIT\", \"UTF-8\"), LC_CTYPE \"C\", one code point per call into a\n");
    printf("// zeroed 5-byte outbuf (src/tokenizer.cpp:320-328). _libiconv_version 0x0111.\n");
    if (getenv("TS_ORACLE_IMAGE")) printf("// Image: %s\n", getenv("TS_ORACLE_IMAGE"));
    printf("// Scalars >= 0x80: %lu listed (%lu of them E2BIG, %lu EINVAL), %lu EILSEQ (not listed).\n", listed,
           e2big, einval, eilseq);
    printf("// Each entry is what iconv left in outbuf, NULs removed.\n\n");
    printf("pub(crate) static TRANSLIT: &[(u32, &str)] = &[\n");
    int col = 0;
    for (uint32_t cp = 0x80; cp <= MAX_CP; cp++) {
        if (!is_scalar(cp) || g_conv[cp].err == EILSEQ) continue;
        if (col == 0) printf("   ");
        printf(" (0x%04X, ", cp);
        rust_str(g_conv[cp].out);
        printf("),");
        if (++col == 6) { putchar('\n'); col = 0; }
    }
    if (col) putchar('\n');
    printf("];\n");
}

// ---------------------------------------------------------------- tokenizer

struct Case {
    bool normalize = true, no_op = false, placeholder = false;
    std::string symbols, separators, text;
};

struct Tok {
    std::string text;
    size_t index, start, end;
};

std::vector<Tok> tokenize(const Case& c) {
    void* obj = aligned_alloc(64, 1 << 14);
    memset(obj, 0, 1 << 14);
    std::string locale;
    std::vector<char> symbols(c.symbols.begin(), c.symbols.end());
    std::vector<char> separators(c.separators.begin(), c.separators.end());
    std::shared_ptr<void> stemmer;
    t_ctor(obj, c.text, c.normalize, c.no_op, locale, symbols, separators, &stemmer, c.placeholder, true);
    std::vector<Tok> toks;
    std::string token;
    size_t index = 0, start = 0, end = 0;  // as the callers declare them (index.cpp:1340)
    while (t_next(obj, token, index, start, end)) {
        toks.push_back({token, index, start, end});
        if (toks.size() > (1u << 20)) { fprintf(stderr, "runaway\n"); _exit(3); }
    }
    t_dtor(obj);
    free(obj);
    return toks;
}

void check_tokenizer() {
    unsigned long checked = 0, bad = 0;
    for (uint32_t cp = 0x80; cp <= MAX_CP; cp++) {
        if (!is_scalar(cp)) continue;
        Case c;
        c.text = "a" + utf8(cp) + "b";
        std::vector<Tok> toks = tokenize(c);
        std::string want = "a" + expected_piece(cp) + "b";
        checked++;
        if (toks.size() != 1 || toks[0].text != want || toks[0].start != 0 || toks[0].end != c.text.size() - 1) {
            if (++bad <= 20) printf("mismatch at %06X\n", cp);
        }
    }
    printf("check: %lu code points, %lu mismatches\n", checked, bad);
}

std::string escape(const std::string& s) {
    std::string o;
    for (unsigned char b : s) {
        if (b == '\\') o += "\\\\";
        else if (b == '\t') o += "\\t";
        else if (b == '\n') o += "\\n";
        else if (b == '\r') o += "\\r";
        else if (b < 0x20 || b == 0x7F) {
            char buf[5];
            snprintf(buf, sizeof buf, "\\x%02x", b);
            o += buf;
        } else o += char(b);
    }
    return o;
}

std::string unescape(const std::string& s) {
    std::string o;
    for (size_t i = 0; i < s.size(); i++) {
        if (s[i] != '\\' || i + 1 == s.size()) { o += s[i]; continue; }
        char n = s[++i];
        if (n == 't') o += '\t';
        else if (n == 'n') o += '\n';
        else if (n == 'r') o += '\r';
        else if (n == 'x' && i + 2 < s.size()) { o += char(strtol(s.substr(i + 1, 2).c_str(), nullptr, 16)); i += 2; }
        else o += n;
    }
    return o;
}

std::vector<std::string> split_tabs(const std::string& line) {
    std::vector<std::string> f;
    size_t from = 0;
    for (;;) {
        size_t t = line.find('\t', from);
        f.push_back(line.substr(from, t == std::string::npos ? std::string::npos : t - from));
        if (t == std::string::npos) return f;
        from = t + 1;
    }
}

uint64_t g_rng = 0x9E3779B97F4A7C15ull;
uint64_t rnd() {
    g_rng ^= g_rng << 13;
    g_rng ^= g_rng >> 7;
    g_rng ^= g_rng << 17;
    return g_rng;
}
uint32_t pick(uint32_t n) { return uint32_t(rnd() % n); }

// Code points the fuzzer draws from: ASCII, whitespace, Latin, typography, symbols, CJK, emoji,
// combining marks, compatibility forms, and anything at random.
uint32_t fuzz_cp() {
    static const char* ascii_punct = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";
    static const uint32_t ws[] = {' ', '\t', '\n', '\r', 0x0B, 0x0C, 0x00};
    static const uint32_t special[] = {
        0x00A0, 0x00AD, 0x00BD, 0x00BC, 0x00A5, 0x00A9, 0x00AE, 0x00B2, 0x00B5, 0x00BA, 0x00C5, 0x00C6,
        0x00D0, 0x00D8, 0x00DE, 0x00DF, 0x00E0, 0x00E9, 0x00F1, 0x00F6, 0x00F8, 0x00FC, 0x00FE, 0x0110,
        0x0127, 0x0131, 0x0141, 0x0142, 0x0152, 0x0153, 0x017F, 0x01C4, 0x01F1, 0x0218, 0x1E9E, 0x2010,
        0x2013, 0x2014, 0x2018, 0x2019, 0x201A, 0x201C, 0x201D, 0x201E, 0x2022, 0x2026, 0x2032, 0x2033,
        0x20AC, 0x2122, 0x2153, 0x2160, 0x2169, 0x2460, 0x3000, 0x3001, 0x3002, 0x33AF, 0x3392, 0xFB01,
        0xFB03, 0xFF21, 0xFF41, 0xFF10, 0x200B, 0x200C, 0x200D, 0xFEFF, 0xFE0F, 0x0301, 0x0308, 0x0327,
        0x1F600, 0x1F44D, 0x1F3FD, 0x2764, 0x1F1E6, 0x1F1FA, 0x00B7, 0x02BC, 0x0391, 0x03B1, 0x0416,
        0x0436, 0x05D0, 0x0627, 0x0915, 0x0E01, 0x4F60, 0x597D, 0x3042, 0x30A2, 0xAC00, 0x1100, 0x0BA4};
    switch (pick(10)) {
        case 0: case 1: case 2: return 'a' + pick(26) - (pick(3) == 0 ? 32 : 0);
        case 3: return '0' + pick(10);
        case 4: return uint32_t(ascii_punct[pick(32)]);
        case 5: return ws[pick(pick(4) == 0 ? 7 : 3)];
        case 6: case 7: return special[pick(sizeof(special) / sizeof(special[0]))];
        case 8: return 0x80 + pick(0x2F80);  // Latin, Greek, Cyrillic, ..., General Punctuation
        default: {
            uint32_t cp;
            do { cp = 0x80 + pick(MAX_CP - 0x80 + 1); } while (!is_scalar(cp));
            return cp;
        }
    }
}

Case fuzz_case() {
    static const char* symbol_pool = "-_.'\"&@#+/ {}*:";
    Case c;
    c.normalize = pick(5) != 0;
    c.no_op = pick(25) == 0;
    c.placeholder = pick(8) == 0;
    if (pick(3) == 0) for (unsigned n = pick(4) + 1; n; n--) c.symbols += symbol_pool[pick(16)];
    if (pick(3) == 0) for (unsigned n = pick(4) + 1; n; n--) c.separators += symbol_pool[pick(16)];
    for (unsigned n = pick(24); n; n--) c.text += utf8(fuzz_cp());
    return c;
}

void print_case(const Case& c) {
    printf("C\t%d\t%d\t%d\t%s\t%s\t%s\n", c.normalize, c.no_op, c.placeholder, escape(c.symbols).c_str(),
           escape(c.separators).c_str(), escape(c.text).c_str());
    for (const Tok& t : tokenize(c)) {
        printf("T\t%zu\t%zu\t%zu\t%s\n", t.index, t.start, t.end, escape(t.text).c_str());
    }
    std::string norm = t_norm(c.text);
    printf("N\t%s\n", escape(norm).c_str());
}

void print_tokens() {
    printf("# @generated by gen/gen.sh (gen/oracle.cpp): real typesense-server v31 Tokenizer, locale \"\".\n");
    if (getenv("TS_ORACLE_IMAGE")) printf("# Image: %s\n", getenv("TS_ORACLE_IMAGE"));
    printf("# C normalize no_op is_placeholder symbols_to_index separators text\n");
    printf("# T token_index start_index end_index token   (Tokenizer::next, tokenizer.cpp:97)\n");
    printf("# N Tokenizer::normalize_ascii_no_spaces(text)  (tokenizer.cpp:405)\n");
    const char* path = getenv("TS_ORACLE_CASES");
    FILE* f = path ? fopen(path, "r") : nullptr;
    if (!f) { fprintf(stderr, "TS_ORACLE_CASES not readable\n"); _exit(2); }
    char* line = nullptr;
    size_t cap = 0;
    ssize_t len;
    unsigned long curated = 0;
    while ((len = getline(&line, &cap, f)) > 0) {
        std::string l(line, size_t(len));
        if (!l.empty() && l.back() == '\n') l.pop_back();
        if (l.empty() || l[0] == '#') continue;
        std::vector<std::string> f6 = split_tabs(l);
        if (f6.size() != 6) { fprintf(stderr, "bad case line: %s\n", l.c_str()); _exit(2); }
        Case c;
        c.normalize = f6[0] == "1";
        c.no_op = f6[1] == "1";
        c.placeholder = f6[2] == "1";
        c.symbols = unescape(f6[3]);
        c.separators = unescape(f6[4]);
        c.text = unescape(f6[5]);
        print_case(c);
        curated++;
    }
    fclose(f);
    unsigned long n = strtoul(getenv("TS_ORACLE_FUZZ") ? getenv("TS_ORACLE_FUZZ") : "0", nullptr, 10);
    for (unsigned long k = 0; k < n; k++) print_case(fuzz_case());
    fprintf(stderr, "tokens: %lu curated, %lu fuzz cases\n", curated, n);
}

__attribute__((constructor)) void oracle_main() {
    const char* mode = getenv("TS_ORACLE");
    if (!mode) return;
    load_symbols();
    if (strncmp(mode, "iconv-", 6) == 0 && strcmp(mode, "iconv-pairs") != 0) {
        run_iconv(mode + 6);
        print_raw();
    } else if (strcmp(mode, "iconv-pairs") == 0) {
        run_iconv("fresh");
        print_pairs();
    } else if (strcmp(mode, "rust") == 0) {
        run_iconv("shared");
        print_rust();
    } else if (strcmp(mode, "check") == 0) {
        run_iconv("shared");
        check_tokenizer();
    } else if (strcmp(mode, "tokens") == 0) {
        print_tokens();
    } else {
        fprintf(stderr, "unknown TS_ORACLE mode: %s\n", mode);
        _exit(1);
    }
    fflush(stdout);
    _exit(0);
}

}  // namespace
