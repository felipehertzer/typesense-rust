//! The model archives of the personalization routes (v31 `ArchiveUtils`, src/archive_utils.cpp): a tar,
//! gzip-compressed or not, sent as the request body.
//!
//! Deviations: v31 extracts through libarchive whatever it reads (links, any path); here only regular files and
//! directories are written, and an entry whose path leaves the destination (`..`, an absolute path) fails the
//! whole archive, so a model upload cannot write outside its model directory. Formats other than tar and
//! tar.gz (zip, xz, …), which libarchive also reads, are refused.

use flate2::read::MultiGzDecoder;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const BLOCK: usize = 512;

/// One entry of the archive: its path inside it, and its content for a regular file (None for a directory).
struct Entry {
    path: String,
    data: Option<Vec<u8>>,
}

fn reader(data: &[u8]) -> Box<dyn Read + '_> {
    if data.starts_with(&[0x1f, 0x8b]) { Box::new(MultiGzDecoder::new(data)) } else { Box::new(data) }
}

/// A NUL-terminated header field.
fn field(b: &[u8]) -> &[u8] {
    b.iter().position(|&c| c == 0).map_or(b, |n| &b[..n])
}

/// A size field: octal digits, or base-256 when the first byte has its high bit set (GNU, for large files).
fn number(b: &[u8]) -> Result<u64, String> {
    if b.first().is_some_and(|c| c & 0x80 != 0) {
        let mut n: u64 = u64::from(b[0] & 0x7f);
        for &c in &b[1..] {
            n = n.checked_mul(256).and_then(|n| n.checked_add(u64::from(c))).ok_or("size overflow")?;
        }
        return Ok(n);
    }
    let s = String::from_utf8_lossy(field(b));
    let s = s.trim_matches(|c: char| c == ' ' || c == '\0');
    if s.is_empty() {
        return Ok(0);
    }
    u64::from_str_radix(s, 8).map_err(|_| "bad size field".to_string())
}

fn read_exact_or_eof(r: &mut dyn Read, buf: &mut [u8]) -> Result<bool, String> {
    let mut got = 0;
    while got < buf.len() {
        match r.read(&mut buf[got..]) {
            Ok(0) if got == 0 => return Ok(false),
            Ok(0) => return Err("truncated archive".into()),
            Ok(n) => got += n,
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(true)
}

fn read_data(r: &mut dyn Read, size: u64) -> Result<Vec<u8>, String> {
    let mut data = Vec::with_capacity(size.min(1 << 30) as usize);
    r.take(size).read_to_end(&mut data).map_err(|e| e.to_string())?;
    if data.len() as u64 != size {
        return Err("truncated archive".into());
    }
    let pad = (BLOCK - (size as usize % BLOCK)) % BLOCK;
    let mut skip = vec![0u8; pad];
    if !read_exact_or_eof(r, &mut skip)? && pad > 0 {
        return Err("truncated archive".into());
    }
    Ok(data)
}

/// `path=` of a pax extended header (`<len> path=<value>\n` records).
fn pax_path(data: &[u8]) -> Option<String> {
    let mut rest = data;
    while !rest.is_empty() {
        let sp = rest.iter().position(|&c| c == b' ')?;
        let len: usize = std::str::from_utf8(&rest[..sp]).ok()?.parse().ok()?;
        if len == 0 || len > rest.len() {
            return None;
        }
        let record = &rest[sp + 1..len];
        let record = record.strip_suffix(b"\n").unwrap_or(record);
        if let Some(v) = record.strip_prefix(b"path=") {
            return Some(String::from_utf8_lossy(v).into_owned());
        }
        rest = &rest[len..];
    }
    None
}

/// Every entry of the archive, in order; links and special files are left out.
fn entries(data: &[u8], keep_data: bool) -> Result<Vec<Entry>, String> {
    let mut r = reader(data);
    let mut out = Vec::new();
    let mut header = [0u8; BLOCK];
    let mut long_name: Option<String> = None;
    loop {
        if !read_exact_or_eof(&mut *r, &mut header)? {
            break;
        }
        if header.iter().all(|&b| b == 0) {
            break;
        }
        let stored: u64 = header[148..156].iter().map(|&b| u64::from(b)).sum();
        let computed: u64 =
            header.iter().enumerate().map(|(i, &b)| if (148..156).contains(&i) { 32 } else { u64::from(b) }).sum();
        if number(&header[148..156])? != computed && stored != 0 {
            return Err("bad header checksum".into());
        }
        let size = number(&header[124..136])?;
        let kind = header[156];
        let mut name = String::from_utf8_lossy(field(&header[0..100])).into_owned();
        if &header[257..262] == b"ustar" {
            let prefix = String::from_utf8_lossy(field(&header[345..500])).into_owned();
            if !prefix.is_empty() {
                name = format!("{prefix}/{name}");
            }
        }
        match kind {
            b'L' => {
                let d = read_data(&mut *r, size)?;
                long_name = Some(String::from_utf8_lossy(field(&d)).into_owned());
            }
            b'x' => {
                let d = read_data(&mut *r, size)?;
                if let Some(p) = pax_path(&d) {
                    long_name = Some(p);
                }
            }
            b'0' | 0 | b'7' => {
                let path = long_name.take().unwrap_or(name);
                if keep_data {
                    let d = read_data(&mut *r, size)?;
                    out.push(Entry { path, data: Some(d) });
                } else {
                    std::io::copy(
                        &mut (&mut *r).take(size.div_ceil(BLOCK as u64) * BLOCK as u64),
                        &mut std::io::sink(),
                    )
                    .map_err(|e| e.to_string())?;
                    out.push(Entry { path, data: None });
                }
            }
            b'5' => {
                let path = long_name.take().unwrap_or(name);
                read_data(&mut *r, size)?;
                out.push(Entry { path, data: None });
            }
            _ => {
                long_name = None;
                read_data(&mut *r, size)?;
            }
        }
    }
    Ok(out)
}

/// `path` under `dest`, or None when it would leave it.
fn inside(dest: &Path, path: &str) -> Option<PathBuf> {
    let mut out = dest.to_path_buf();
    for c in Path::new(path.trim_start_matches('/')).components() {
        match c {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(out)
}

/// v31 `ArchiveUtils::verify_tar_gz_archive`: every header of the archive reads.
pub fn verify(data: &[u8]) -> bool {
    !data.is_empty() && entries(data, false).is_ok()
}

/// v31 `ArchiveUtils::extract_tar_gz_from_memory`: the archive's files written under `dest`. Nothing is
/// written unless every entry reads and stays inside `dest`.
pub fn extract(data: &[u8], dest: &Path) -> Result<(), String> {
    if data.is_empty() {
        return Err("empty archive".into());
    }
    let all = entries(data, true)?;
    let mut planned = Vec::with_capacity(all.len());
    for e in all {
        let to = inside(dest, &e.path).ok_or_else(|| format!("entry `{}` leaves the destination", e.path))?;
        planned.push((to, e.data));
    }
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for (to, data) in planned {
        match data {
            None => std::fs::create_dir_all(&to).map_err(|e| e.to_string())?,
            Some(d) => {
                if let Some(parent) = to.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::write(&to, d).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn header(name: &str, size: usize, kind: u8) -> [u8; BLOCK] {
        let mut h = [0u8; BLOCK];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[100..107].copy_from_slice(b"0000644");
        h[124..135].copy_from_slice(format!("{size:011o}").as_bytes());
        h[156] = kind;
        h[257..263].copy_from_slice(b"ustar\0");
        h[148..156].fill(b' ');
        let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
        h[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
        h
    }

    fn tar(files: &[(&str, &[u8], u8)]) -> Vec<u8> {
        let mut out = Vec::new();
        for (name, data, kind) in files {
            out.extend_from_slice(&header(name, data.len(), *kind));
            out.extend_from_slice(data);
            out.resize(out.len().div_ceil(BLOCK) * BLOCK, 0);
        }
        out.resize(out.len() + 2 * BLOCK, 0);
        out
    }

    fn gz(data: &[u8]) -> Vec<u8> {
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        e.write_all(data).expect("gzip");
        e.finish().expect("gzip")
    }

    #[test]
    fn extracts_files_of_tar_and_tar_gz() {
        let dir = std::env::temp_dir().join(format!("ts-embed-archive-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t = tar(&[
            ("sub/", b"", b'5'),
            ("sub/a.txt", b"hello", b'0'),
            ("b.txt", &[7u8; 700], b'0'),
            ("link", b"", b'2'),
        ]);
        for data in [t.clone(), gz(&t)] {
            assert!(verify(&data));
            extract(&data, &dir).expect("extract");
            assert_eq!(std::fs::read(dir.join("sub/a.txt")).expect("a"), b"hello");
            assert_eq!(std::fs::read(dir.join("b.txt")).expect("b"), vec![7u8; 700]);
            assert!(!dir.join("link").exists(), "links are not written");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn refuses_paths_outside_and_bad_data() {
        let dir = std::env::temp_dir().join(format!("ts-embed-archive-out-{}", std::process::id()));
        let t = tar(&[("ok.txt", b"x", b'0'), ("../escape.txt", b"x", b'0')]);
        assert!(extract(&gz(&t), &dir).is_err());
        assert!(!dir.exists(), "nothing written when an entry leaves the destination");
        assert!(!verify(b"This is an invalid ONNX model content"));
        assert!(extract(b"", &dir).is_err());
    }
}
