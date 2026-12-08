//! ICU for the locales v31 tokenizes with it (tokenizer.cpp:45-238): word breaks (`BreakIterator`),
//! transliteration (`Traditional-Simplified` for zh, `Any-Latin;Latin-ASCII` for what `romanize` leaves), NFKD (ko)
//! and NFKC (th) normalization, case folding. The ICU C libraries are loaded at run time (`libicuuc`,
//! `libicui18n`; `TS_ICU_LIB_DIR` names their folder), so a build without ICU still runs: those locales then
//! answer that the locale is not supported.

use libloading::Library;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CString, c_char, c_void};
use std::sync::OnceLock;

type UErrorCode = i32;

#[repr(C)]
struct UParseError {
    line: i32,
    offset: i32,
    pre_context: [u16; 16],
    post_context: [u16; 16],
}

type BrkOpen = unsafe extern "C" fn(i32, *const c_char, *const u16, i32, *mut UErrorCode) -> *mut c_void;
type BrkStep = unsafe extern "C" fn(*mut c_void) -> i32;
type BrkClose = unsafe extern "C" fn(*mut c_void);
type BrkSetText = unsafe extern "C" fn(*mut c_void, *const u16, i32, *mut UErrorCode);
type TransOpen =
    unsafe extern "C" fn(*const u16, i32, i32, *const u16, i32, *mut UParseError, *mut UErrorCode) -> *mut c_void;
type TransChars = unsafe extern "C" fn(*const c_void, *mut u16, *mut i32, i32, i32, *mut i32, *mut UErrorCode);
type NormInstance = unsafe extern "C" fn(*mut UErrorCode) -> *const c_void;
type Normalize = unsafe extern "C" fn(*const c_void, *const u16, i32, *mut u16, i32, *mut UErrorCode) -> i32;
type FoldCase = unsafe extern "C" fn(*mut u16, i32, *const u16, i32, u32, *mut UErrorCode) -> i32;

/// The ICU functions the tokenizer uses.
pub struct Icu {
    _uc: Library,
    _i18n: Library,
    brk_open: BrkOpen,
    brk_first: BrkStep,
    brk_next: BrkStep,
    brk_close: BrkClose,
    brk_set_text: BrkSetText,
    trans_open: TransOpen,
    trans_chars: TransChars,
    nfkd: NormInstance,
    nfkc: NormInstance,
    normalize: Normalize,
    fold_case: FoldCase,
}

// SAFETY: `Icu` holds the two library handles and C function pointers into them, nothing tied to a thread; ICU's C
// API is thread-safe for these calls, and the objects they make (break iterators, transliterators) are kept per thread
// (`WORD_BREAKERS`, `TRANSLITERATORS`), never shared.
unsafe impl Send for Icu {}
// SAFETY: as for `Send`: shared references only read the handles and pointers.
unsafe impl Sync for Icu {}

fn candidate_dirs() -> Vec<std::path::PathBuf> {
    let mut v = Vec::new();
    if let Ok(d) = std::env::var("TS_ICU_LIB_DIR") {
        v.push(d.into());
    }
    for d in [
        "/opt/homebrew/opt/icu4c@78/lib",
        "/opt/homebrew/opt/icu4c/lib",
        "/usr/local/opt/icu4c/lib",
        "/usr/lib/x86_64-linux-gnu",
        "/usr/lib/aarch64-linux-gnu",
        "/usr/lib",
        "/usr/local/lib",
    ] {
        v.push(d.into());
    }
    v
}

fn open(dir: &std::path::Path, base: &str, version: u32) -> Option<Library> {
    let names = [
        format!("lib{base}.{version}.dylib"),
        format!("lib{base}.so.{version}"),
        format!("lib{base}.dylib"),
        format!("lib{base}.so"),
    ];
    names.iter().find_map(|n| {
        let p = dir.join(n);
        // SAFETY: loading ICU runs its initializers, which have no requirements on the caller.
        if p.exists() { unsafe { Library::new(&p) }.ok() } else { None }
    })
}

fn load() -> Option<Icu> {
    for dir in candidate_dirs() {
        for version in (60..=90).rev() {
            let Some(uc) = open(&dir, "icuuc", version) else { continue };
            let Some(i18n) = open(&dir, "icui18n", version) else { continue };
            let suffix = format!("_{version}");
            macro_rules! sym {
                ($lib:expr, $name:literal, $t:ty) => {{
                    let with = format!("{}{}\0", $name, suffix);
                    let plain = format!("{}\0", $name);
                    // SAFETY: `$t` is the C signature ICU declares for the symbol (unicode/ubrk.h, utrans.h, unorm2.h,
                    // ustring.h); the library outlives the pointer, kept in the same `Icu`.
                    let found = unsafe { $lib.get::<$t>(with.as_bytes()) };
                    // SAFETY: as above, the same symbol without the version suffix.
                    match found.or_else(|_| unsafe { $lib.get::<$t>(plain.as_bytes()) }) {
                        Ok(s) => *s,
                        Err(_) => continue,
                    }
                }};
            }
            let icu = Icu {
                brk_open: sym!(uc, "ubrk_open", BrkOpen),
                brk_first: sym!(uc, "ubrk_first", BrkStep),
                brk_next: sym!(uc, "ubrk_next", BrkStep),
                brk_close: sym!(uc, "ubrk_close", BrkClose),
                brk_set_text: sym!(uc, "ubrk_setText", BrkSetText),
                trans_open: sym!(i18n, "utrans_openU", TransOpen),
                trans_chars: sym!(i18n, "utrans_transUChars", TransChars),
                nfkd: sym!(uc, "unorm2_getNFKDInstance", NormInstance),
                nfkc: sym!(uc, "unorm2_getNFKCInstance", NormInstance),
                normalize: sym!(uc, "unorm2_normalize", Normalize),
                fold_case: sym!(uc, "u_strFoldCase", FoldCase),
                _uc: uc,
                _i18n: i18n,
            };
            return Some(icu);
        }
    }
    None
}

/// The ICU libraries, when found.
pub fn icu() -> Option<&'static Icu> {
    static ICU: OnceLock<Option<Icu>> = OnceLock::new();
    ICU.get_or_init(load).as_ref()
}

thread_local! {
    static TRANSLITERATORS: RefCell<HashMap<String, usize>> = RefCell::new(HashMap::new());
    /// A word break iterator per locale, given each text in turn (`ubrk_setText`): opening one per text was a sixth
    /// of a search on a `pt` field (its rules loaded and its text converted again each time, highlights included).
    static WORD_BREAKERS: RefCell<HashMap<String, usize>> = RefCell::new(HashMap::new());
}

impl Icu {
    /// The word boundaries of `text` (`BreakIterator::createWordInstance(locale)`), as UTF-16 offsets.
    pub fn word_breaks(&self, locale: &str, text: &[u16]) -> Vec<usize> {
        let bi = WORD_BREAKERS.with(|m| {
            *m.borrow_mut().entry(locale.to_string()).or_insert_with(|| {
                let loc = CString::new(locale).unwrap_or_default();
                let mut status = 0;
                // SAFETY: `ubrk_open(UBRK_WORD, locale, NULL, 0, &status)`: a NUL-terminated locale, no text yet.
                let bi = unsafe { (self.brk_open)(1, loc.as_ptr(), std::ptr::null(), 0, &raw mut status) };
                if bi.is_null() || status > 0 {
                    if !bi.is_null() {
                        // SAFETY: `bi` came from `ubrk_open` and is closed once, here.
                        unsafe { (self.brk_close)(bi) };
                    }
                    0
                } else {
                    bi as usize
                }
            })
        }) as *mut c_void;
        if bi.is_null() {
            return vec![0, text.len()];
        }
        let mut status = 0;
        // SAFETY: `bi` is this thread's open iterator; ICU keeps the pointer to `text` (no copy), read only by the
        // `ubrk_first`/`ubrk_next` below while `text` is borrowed, and replaced by the next `ubrk_setText`.
        unsafe { (self.brk_set_text)(bi, text.as_ptr(), text.len() as i32, &raw mut status) };
        if status > 0 {
            return vec![0, text.len()];
        }
        // SAFETY: the iterator was given `text` just above.
        let mut out = vec![unsafe { (self.brk_first)(bi) }.max(0) as usize];
        loop {
            // SAFETY: as for `ubrk_first`.
            let p = unsafe { (self.brk_next)(bi) };
            if p < 0 {
                break;
            }
            out.push(p as usize);
        }
        out
    }

    /// `Transliterator::createInstance(id)->transliterate(text)` (one transliterator per thread and id).
    pub fn transliterate(&self, id: &str, text: &[u16]) -> Vec<u16> {
        let t = TRANSLITERATORS.with(|m| {
            *m.borrow_mut().entry(id.to_string()).or_insert_with(|| {
                let id16: Vec<u16> = id.encode_utf16().collect();
                let mut pe = UParseError { line: 0, offset: 0, pre_context: [0; 16], post_context: [0; 16] };
                let mut status = 0;
                // SAFETY: `utrans_openU(id, len, UTRANS_FORWARD, NULL, 0, &parse_error, &status)` with `id16` alive.
                let t = unsafe {
                    (self.trans_open)(
                        id16.as_ptr(),
                        id16.len() as i32,
                        0,
                        std::ptr::null(),
                        0,
                        &raw mut pe,
                        &raw mut status,
                    )
                };
                if status > 0 { 0 } else { t as usize }
            })
        });
        if t == 0 {
            return text.to_vec();
        }
        let mut cap = text.len() * 4 + 16;
        loop {
            let mut buf = vec![0u16; cap];
            buf[..text.len()].copy_from_slice(text);
            let mut len = text.len() as i32;
            let mut limit = len;
            let mut status = 0;
            // SAFETY: `utrans_transUChars` on this thread's transliterator, in `buf` (capacity `cap`, the text's `len`
            // units first); a result longer than `cap` answers U_BUFFER_OVERFLOW_ERROR and is retried bigger.
            unsafe {
                (self.trans_chars)(
                    t as *const c_void,
                    buf.as_mut_ptr(),
                    &raw mut len,
                    cap as i32,
                    0,
                    &raw mut limit,
                    &raw mut status,
                );
            }
            if status == 15 {
                // U_BUFFER_OVERFLOW_ERROR
                cap *= 2;
                continue;
            }
            if status > 0 {
                return text.to_vec();
            }
            buf.truncate(len as usize);
            return buf;
        }
    }

    fn normalize_with(&self, inst: NormInstance, text: &[u16]) -> Option<Vec<u16>> {
        let mut status = 0;
        // SAFETY: `unorm2_getNFK?Instance(&status)` returns a static normalizer ICU owns (never freed).
        let n = unsafe { inst(&raw mut status) };
        if n.is_null() || status > 0 {
            return None;
        }
        let mut cap = text.len() * 4 + 16;
        loop {
            let mut buf = vec![0u16; cap];
            let mut status = 0;
            // SAFETY: `unorm2_normalize` reads `text` and writes at most `cap` units to `buf` (the length it needs comes
            // back with U_BUFFER_OVERFLOW_ERROR and is retried).
            let len = unsafe {
                (self.normalize)(n, text.as_ptr(), text.len() as i32, buf.as_mut_ptr(), cap as i32, &raw mut status)
            };
            if status == 15 {
                cap = len as usize + 1;
                continue;
            }
            if status > 0 {
                return None;
            }
            buf.truncate(len as usize);
            return Some(buf);
        }
    }

    pub fn nfkd(&self, text: &[u16]) -> Option<Vec<u16>> {
        self.normalize_with(self.nfkd, text)
    }

    pub fn nfkc(&self, text: &[u16]) -> Option<Vec<u16>> {
        self.normalize_with(self.nfkc, text)
    }

    /// `UnicodeString::foldCase()` (default options).
    pub fn fold_case(&self, text: &[u16]) -> Vec<u16> {
        let mut cap = text.len() * 3 + 16;
        loop {
            let mut buf = vec![0u16; cap];
            let mut status = 0;
            // SAFETY: `u_strFoldCase(dest, cap, src, len, U_FOLD_CASE_DEFAULT, &status)`: writes at most `cap` units to
            // `buf`, reads `text`; overflow is answered and retried as above.
            let len = unsafe {
                (self.fold_case)(buf.as_mut_ptr(), cap as i32, text.as_ptr(), text.len() as i32, 0, &raw mut status)
            };
            if status == 15 {
                cap = len as usize + 1;
                continue;
            }
            if status > 0 {
                return text.to_vec();
            }
            buf.truncate(len as usize);
            return buf;
        }
    }
}
