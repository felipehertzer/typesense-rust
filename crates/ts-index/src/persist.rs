//! Little-endian binary helpers for the index snapshot (`Index::save` / `Index::load`).

use roaring::RoaringBitmap;
use std::io::{self, Read, Write};
pub use ts_vector::persist::{get_bytes, get_f32s, get_len, get_u32s, get_u64, put_bytes, put_f32s, put_u32s, put_u64};

pub fn bad(what: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.into())
}

pub fn put_u8(w: &mut dyn Write, v: u8) -> io::Result<()> {
    w.write_all(&[v])
}

pub fn get_u8(r: &mut dyn Read) -> io::Result<u8> {
    let mut b = [0u8; 1];
    r.read_exact(&mut b)?;
    Ok(b[0])
}

pub fn put_u32(w: &mut dyn Write, v: u32) -> io::Result<()> {
    w.write_all(&v.to_le_bytes())
}

pub fn get_u32(r: &mut dyn Read) -> io::Result<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

pub fn put_i64(w: &mut dyn Write, v: i64) -> io::Result<()> {
    put_u64(w, v as u64)
}

pub fn get_i64(r: &mut dyn Read) -> io::Result<i64> {
    Ok(get_u64(r)? as i64)
}

pub fn put_i64s(w: &mut dyn Write, v: &[i64]) -> io::Result<()> {
    put_u64(w, v.len() as u64)?;
    for x in v {
        put_i64(w, *x)?;
    }
    Ok(())
}

pub fn get_i64s(r: &mut dyn Read) -> io::Result<Vec<i64>> {
    let n = get_len(r)?;
    (0..n).map(|_| get_i64(r)).collect()
}

pub fn put_str(w: &mut dyn Write, s: &str) -> io::Result<()> {
    put_bytes(w, s.as_bytes())
}

pub fn get_str(r: &mut dyn Read) -> io::Result<String> {
    String::from_utf8(get_bytes(r)?).map_err(|_| bad("string is not UTF-8"))
}

pub fn put_bitmap(w: &mut dyn Write, b: &RoaringBitmap) -> io::Result<()> {
    let mut buf = Vec::with_capacity(b.serialized_size());
    b.serialize_into(&mut buf)?;
    put_bytes(w, &buf)
}

pub fn get_bitmap(r: &mut dyn Read) -> io::Result<RoaringBitmap> {
    RoaringBitmap::deserialize_from(get_bytes(r)?.as_slice())
}

/// Where an index snapshot is read from (`Index::load`): a stream, or the snapshot file mapped in memory, from which the
/// posting blocks are not copied but referenced (`postings::Data::Shared`). Reads as a stream either way.
///
/// A mapped file is mapped in windows of `WINDOW` bytes starting every `STEP` bytes (made when first needed), so any
/// block shorter than `WINDOW - STEP` lies whole in the window of its first byte and its offset there fits a `u32`,
/// whatever the file's size.
pub struct Source<'a> {
    kind: SourceKind<'a>,
}

const WINDOW: u64 = 1 << 32;
const STEP: u64 = 1 << 31;

enum SourceKind<'a> {
    Stream(&'a mut dyn Read),
    Mapped { file: std::fs::File, size: u64, windows: Vec<Option<std::sync::Arc<crate::postings::Buf>>>, pos: u64 },
}

impl<'a> Source<'a> {
    pub fn stream(r: &'a mut dyn Read) -> Self {
        Source { kind: SourceKind::Stream(r) }
    }

    /// The file at `path` mapped. It must not be written in place while mapped: index snapshots are written to a
    /// temporary name and renamed, and copied by hard links.
    pub fn map_file(path: &std::path::Path) -> io::Result<Source<'static>> {
        let file = std::fs::File::open(path)?;
        let size = file.metadata()?.len();
        Ok(Source { kind: SourceKind::Mapped { file, size, windows: Vec::new(), pos: 0 } })
    }

    /// `get_bytes` as a block's data: a range of the mapping when mapped, else read into the heap.
    pub fn data(&mut self) -> io::Result<crate::postings::Data> {
        let n = get_len(self)?;
        match &mut self.kind {
            SourceKind::Stream(r) => {
                let mut v = vec![0u8; n];
                r.read_exact(&mut v)?;
                Ok(crate::postings::Data::Owned(v))
            }
            SourceKind::Mapped { file, size, windows, pos } => {
                if *pos + n as u64 > *size {
                    return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
                }
                let start = *pos;
                *pos += n as u64;
                if n as u64 > WINDOW - STEP {
                    // Longer than a window can hold past its step: read it (no block is near this size).
                    let mut v = vec![0u8; n];
                    read_at(file, start, &mut v)?;
                    return Ok(crate::postings::Data::Owned(v));
                }
                let (map, at) = window(file, *size, windows, start)?;
                Ok(crate::postings::Data::Shared { buf: map, start: at as u32, len: n as u32 })
            }
        }
    }
}

/// The window holding the byte at `pos` (mapped when first needed) and `pos`'s offset in it.
fn window(
    file: &std::fs::File,
    size: u64,
    windows: &mut Vec<Option<std::sync::Arc<crate::postings::Buf>>>,
    pos: u64,
) -> io::Result<(std::sync::Arc<crate::postings::Buf>, u64)> {
    let w = (pos / STEP) as usize;
    if windows.len() <= w {
        windows.resize(w + 1, None);
    }
    if windows[w].is_none() {
        let start = w as u64 * STEP;
        let len = WINDOW.min(size - start) as usize;
        // SAFETY: an index snapshot is never changed after it was renamed into place (see `map_file`).
        let map = unsafe { memmap2::MmapOptions::new().offset(start).len(len).map(file) }?;
        windows[w] = Some(std::sync::Arc::new(crate::postings::Buf::Map(map)));
    }
    Ok((windows[w].clone().expect("mapped above"), pos - w as u64 * STEP))
}

fn read_at(file: &std::fs::File, pos: u64, buf: &mut [u8]) -> io::Result<()> {
    use std::os::unix::fs::FileExt;
    file.read_exact_at(buf, pos)
}

impl Read for Source<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match &mut self.kind {
            SourceKind::Stream(r) => r.read(buf),
            SourceKind::Mapped { file, size, windows, pos } => {
                if *pos >= *size {
                    return Ok(0);
                }
                // Copied from the window of `pos` (the reads of the snapshot's small fields would each be a syscall).
                let (map, at) = window(file, *size, windows, *pos)?;
                let n = buf.len().min(map.len() - at as usize);
                buf[..n].copy_from_slice(&map[at as usize..at as usize + n]);
                *pos += n as u64;
                Ok(n)
            }
        }
    }
}
