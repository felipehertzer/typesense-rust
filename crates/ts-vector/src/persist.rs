//! Little-endian binary helpers for saving a graph and its store (the index snapshot).

use std::io::{self, Read, Write};

pub fn put_u64(w: &mut dyn Write, v: u64) -> io::Result<()> {
    w.write_all(&v.to_le_bytes())
}

pub fn put_u32s(w: &mut dyn Write, v: impl ExactSizeIterator<Item = u32>) -> io::Result<()> {
    put_u64(w, v.len() as u64)?;
    let mut buf = Vec::with_capacity(4096);
    for x in v {
        buf.extend_from_slice(&x.to_le_bytes());
        if buf.len() >= 4096 {
            w.write_all(&buf)?;
            buf.clear();
        }
    }
    w.write_all(&buf)
}

pub fn put_f32s(w: &mut dyn Write, v: &[f32]) -> io::Result<()> {
    put_u32s(w, v.iter().map(|x| x.to_bits()))
}

pub fn put_bytes(w: &mut dyn Write, v: &[u8]) -> io::Result<()> {
    put_u64(w, v.len() as u64)?;
    w.write_all(v)
}

pub fn get_u64(r: &mut dyn Read) -> io::Result<u64> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b)?;
    Ok(u64::from_le_bytes(b))
}

/// A length read from the file, refused when absurd (a damaged file must not allocate the machine).
pub fn get_len(r: &mut dyn Read) -> io::Result<usize> {
    let n = get_u64(r)?;
    if n > 1 << 40 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("length {n} out of range")));
    }
    Ok(n as usize)
}

pub fn get_u32s(r: &mut dyn Read) -> io::Result<Vec<u32>> {
    let n = get_len(r)?;
    let mut raw = vec![0u8; n * 4];
    r.read_exact(&mut raw)?;
    Ok(raw.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect())
}

pub fn get_f32s(r: &mut dyn Read) -> io::Result<Vec<f32>> {
    Ok(get_u32s(r)?.into_iter().map(f32::from_bits).collect())
}

pub fn get_bytes(r: &mut dyn Read) -> io::Result<Vec<u8>> {
    let n = get_len(r)?;
    let mut v = vec![0u8; n];
    r.read_exact(&mut v)?;
    Ok(v)
}
