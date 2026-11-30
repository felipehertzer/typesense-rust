//! The Snowball stemmers v31 uses (`sb_stemmer_new(language, NULL)` of libstemmer, snowball at v31's pin
//! 2c40f9d8, bazel/snowball.BUILD), in Rust. The algorithms are the pinned `.sbl` files themselves
//! (`algorithms/`), parsed once and run by an interpreter that does what the C code the Snowball compiler
//! generates from them does (`parser.rs` keeps the compiler's rewrites, `exec.rs` the C runtime's
//! primitives), so a word stems as it does in v31.

mod exec;
mod lexer;
mod parser;

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// libstemmer's modules (libstemmer/modules.txt): the algorithm and every name `sb_stemmer_new` takes for it.
pub const MODULES: &[(&str, &[&str])] = &[
    ("arabic", &["arabic", "ar", "ara"]),
    ("armenian", &["armenian", "hy", "hye", "arm"]),
    ("basque", &["basque", "eu", "eus", "baq"]),
    ("catalan", &["catalan", "ca", "cat"]),
    ("danish", &["danish", "da", "dan"]),
    ("dutch", &["dutch", "nl", "dut", "nld", "kraaij_pohlmann"]),
    ("english", &["english", "en", "eng"]),
    ("esperanto", &["esperanto", "eo", "epo"]),
    ("estonian", &["estonian", "et", "est"]),
    ("finnish", &["finnish", "fi", "fin"]),
    ("french", &["french", "fr", "fre", "fra"]),
    ("german", &["german", "de", "ger", "deu"]),
    ("greek", &["greek", "el", "gre", "ell"]),
    ("hindi", &["hindi", "hi", "hin"]),
    ("hungarian", &["hungarian", "hu", "hun"]),
    ("indonesian", &["indonesian", "id", "ind"]),
    ("irish", &["irish", "ga", "gle"]),
    ("italian", &["italian", "it", "ita"]),
    ("lithuanian", &["lithuanian", "lt", "lit"]),
    ("nepali", &["nepali", "ne", "nep"]),
    ("norwegian", &["norwegian", "no", "nor"]),
    ("polish", &["polish", "pl", "pol"]),
    ("persian", &["persian", "fa", "fas", "pers"]),
    ("portuguese", &["portuguese", "pt", "por"]),
    ("romanian", &["romanian", "ro", "rum", "ron"]),
    ("russian", &["russian", "ru", "rus"]),
    ("serbian", &["serbian", "sr", "srp"]),
    ("spanish", &["spanish", "es", "esl", "spa"]),
    ("swedish", &["swedish", "sv", "swe"]),
    ("tamil", &["tamil", "ta", "tam"]),
    ("turkish", &["turkish", "tr", "tur"]),
    ("yiddish", &["yiddish", "yi", "yid"]),
    ("porter", &["porter"]),
    ("dutch_porter", &["dutch_porter"]),
];

fn source(algorithm: &str) -> Option<&'static str> {
    macro_rules! algos {
        ($($name:literal),*) => {
            match algorithm {
                $($name => Some(include_str!(concat!("../algorithms/", $name, ".sbl"))),)*
                _ => None,
            }
        };
    }
    algos!(
        "arabic",
        "armenian",
        "basque",
        "catalan",
        "danish",
        "dutch",
        "english",
        "esperanto",
        "estonian",
        "finnish",
        "french",
        "german",
        "greek",
        "hindi",
        "hungarian",
        "indonesian",
        "irish",
        "italian",
        "lithuanian",
        "nepali",
        "norwegian",
        "polish",
        "persian",
        "portuguese",
        "romanian",
        "russian",
        "serbian",
        "spanish",
        "swedish",
        "tamil",
        "turkish",
        "yiddish",
        "porter",
        "dutch_porter"
    )
}

/// The algorithm `sb_stemmer_new(name)` picks, if any.
pub fn algorithm(name: &str) -> Option<&'static str> {
    MODULES.iter().find(|(_, names)| names.contains(&name)).map(|(a, _)| *a)
}

/// A parsed program and its id, which keys the stems cached for it (`STEMS`).
type Parsed = (Arc<parser::Program>, u64);

/// The next program's id: each one parsed gets its own (`from_source` too).
fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// The programs parsed so far, by algorithm.
fn program(algorithm: &'static str) -> Option<Parsed> {
    static PROGRAMS: OnceLock<Mutex<HashMap<&'static str, Parsed>>> = OnceLock::new();
    let programs = PROGRAMS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut g = programs.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(p) = g.get(algorithm) {
        return Some(p.clone());
    }
    let p = Arc::new(parser::parse(source(algorithm)?).unwrap_or_else(|e| panic!("{algorithm}.sbl: {e}")));
    let parsed = (p, next_id());
    g.insert(algorithm, parsed.clone());
    Some(parsed)
}

/// The stems one thread cached, a map per program (by id); each emptied when it holds `STEMS_CACHED` words.
type StemCache = Vec<(u64, rustc_hash::FxHashMap<Box<str>, Box<str>>)>;

/// Words cached per thread and program: about 1 MB a thread at most.
const STEMS_CACHED: usize = 1 << 14;

thread_local! {
    /// Stems worked out on this thread. Text repeats its words and the programs run interpreted: stemming
    /// three text fields of 8.9M documents in an alter spent 40% of its CPU in the program. Each
    /// thread's own, so indexing on every core takes no lock (v31 keeps 20 stems behind a mutex).
    static STEMS: RefCell<StemCache> = const { RefCell::new(Vec::new()) };
}

/// A stemmer (v31 `Stemmer` without a dictionary).
#[derive(Clone)]
pub struct Stemmer {
    prog: Arc<parser::Program>,
    stem: usize,
    id: u64,
}

impl std::fmt::Debug for Stemmer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Stemmer")
    }
}

impl Stemmer {
    /// `sb_stemmer_new(name, NULL)`: None for a name libstemmer does not know.
    pub fn new(name: &str) -> Option<Stemmer> {
        let (prog, id) = program(algorithm(name)?)?;
        let stem = prog.stem?;
        Some(Stemmer { prog, stem, id })
    }

    /// A stemmer from Snowball source (another version of an algorithm, for comparisons).
    pub fn from_source(src: &str) -> Result<Stemmer, String> {
        let prog = Arc::new(parser::parse(src)?);
        let stem = prog.stem.ok_or("no external stem")?;
        Ok(Stemmer { prog, stem, id: next_id() })
    }

    /// `sb_stemmer_stem`: the word's stem (the word itself when the program hits an invalid slice, where
    /// libstemmer would return NULL).
    pub fn stem(&self, word: &str) -> String {
        STEMS.with_borrow_mut(|cache| {
            let at = match cache.iter().position(|(id, _)| *id == self.id) {
                Some(at) => at,
                None => {
                    cache.push((self.id, rustc_hash::FxHashMap::default()));
                    cache.len() - 1
                }
            };
            let stems = &mut cache[at].1;
            if let Some(s) = stems.get(word) {
                return s.to_string();
            }
            let s = self.stem_uncached(word);
            if stems.len() >= STEMS_CACHED {
                stems.clear();
            }
            stems.insert(word.into(), s.as_str().into());
            s
        })
    }

    /// `stem` without the cache.
    fn stem_uncached(&self, word: &str) -> String {
        let mut env = exec::Env::new(&self.prog, word.as_bytes());
        env.call(self.stem);
        if env.error {
            return word.to_string();
        }
        String::from_utf8(env.p).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stem from the cache is the program's: words repeated past the cache's size (emptied and filled again), in
    /// two languages on one thread, and a program parsed again from the same source.
    #[test]
    fn cached_stems_are_the_programs() {
        let en = Stemmer::new("en").expect("english");
        let fr = Stemmer::new("fr").expect("french");
        let again = Stemmer::from_source(source("english").expect("source")).expect("parses");
        let words: Vec<String> = (0..STEMS_CACHED * 2 + 7)
            .map(|i| format!("{}{}", ["running", "banks", "nations", "généreusement", "contosos"][i % 5], i % 997))
            .collect();
        for round in 0..2 {
            for w in &words {
                assert_eq!(en.stem(w), en.stem_uncached(w), "{w} round {round}");
                assert_eq!(fr.stem(w), fr.stem_uncached(w), "{w} round {round}");
                assert_eq!(again.stem(w), en.stem_uncached(w), "{w} round {round}");
            }
        }
        assert_eq!(en.stem("running"), "run");
        assert_eq!(fr.stem("généreusement"), fr.stem_uncached("généreusement"));
    }

    #[test]
    fn every_algorithm_parses() {
        for (a, names) in MODULES {
            assert!(Stemmer::new(names[0]).is_some(), "{a}");
        }
        assert!(Stemmer::new("xx").is_none());
        assert!(Stemmer::new("English").is_none(), "names are case-sensitive in libstemmer");
    }

    #[test]
    fn english_porter2_basics() {
        let s = Stemmer::new("en").expect("english");
        for (w, e) in [
            ("running", "run"),
            ("generously", "generous"),
            ("consigned", "consign"),
            ("knightly", "knight"),
            ("skies", "sky"),
            ("dying", "die"),
            ("news", "news"),
            ("cats", "cat"),
            ("happiness", "happi"),
        ] {
            assert_eq!(s.stem(w), e, "{w}");
        }
    }
}
