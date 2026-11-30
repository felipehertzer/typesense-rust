//! v31 `WhisperModel::read_wav` (src/aq_model.cpp) over its dr_wav (`drwav_init_memory`,
//! `drwav_read_pcm_frames_s16`): a RIFF, RIFX, RF64, Wave64 or AIFF/AIFC file of 16-bit PCM, mono or stereo, at
//! 16 kHz, as samples in [-1, 1) (stereo averaged).
//!
//! Deviation: dr_wav also opens 16-bit files of other encodings (IEEE float, A-law, µ-law), which v31 then reads
//! as silence or noise; here they are refused like any other unsupported audio.

const PCM: u16 = 0x1;
const EXTENSIBLE: u16 = 0xFFFE;
const ADPCM: u16 = 0x2;

const W64_RIFF: [u8; 16] =
    [0x72, 0x69, 0x66, 0x66, 0x2E, 0x91, 0xCF, 0x11, 0xA5, 0xD6, 0x28, 0xDB, 0x04, 0xC1, 0x00, 0x00];
const W64_WAVE: [u8; 16] =
    [0x77, 0x61, 0x76, 0x65, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A];
const W64_FMT: [u8; 16] =
    [0x66, 0x6D, 0x74, 0x20, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A];
const W64_FACT: [u8; 16] =
    [0x66, 0x61, 0x63, 0x74, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A];
const W64_DATA: [u8; 16] =
    [0x64, 0x61, 0x74, 0x61, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Container {
    Riff,
    Rifx,
    W64,
    Rf64,
    Aiff,
}

impl Container {
    fn big_endian(self) -> bool {
        matches!(self, Container::Rifx | Container::Aiff)
    }
}

/// A memory stream with dr_wav's read and seek rules (a seek past the end fails).
struct Stream<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Stream<'_> {
    fn read(&mut self, n: usize) -> &[u8] {
        let end = (self.pos + n).min(self.data.len());
        let out = &self.data[self.pos..end];
        self.pos = end;
        out
    }

    fn read_exact(&mut self, n: usize) -> Option<&[u8]> {
        let b = self.read(n);
        (b.len() == n).then_some(b)
    }

    fn seek_forward(&mut self, n: u64) -> bool {
        match usize::try_from(n).ok().and_then(|n| self.pos.checked_add(n)) {
            Some(p) if p <= self.data.len() => {
                self.pos = p;
                true
            }
            _ => false,
        }
    }
}

fn u16_ex(b: &[u8], c: Container) -> u16 {
    if c.big_endian() { u16::from_be_bytes([b[0], b[1]]) } else { u16::from_le_bytes([b[0], b[1]]) }
}

fn u32_ex(b: &[u8], c: Container) -> u32 {
    if c.big_endian() {
        u32::from_be_bytes([b[0], b[1], b[2], b[3]])
    } else {
        u32::from_le_bytes([b[0], b[1], b[2], b[3]])
    }
}

fn u64_le(b: &[u8]) -> u64 {
    u64::from_le_bytes(b[..8].try_into().expect("8 bytes"))
}

/// `drwav_aiff_extented_to_s64`: an 80-bit extended float as an integer.
fn extended_to_i64(d: &[u8]) -> i64 {
    let exp_raw = u16::from_be_bytes([d[0], d[1]]);
    let significand = u64::from_be_bytes(d[2..10].try_into().expect("8 bytes"));
    let sign = exp_raw >> 15 == 1;
    let exponent = (exp_raw & 0x7FFF) as i64;
    if exponent == 0 && significand == 0 {
        return 0;
    }
    if exponent == 0x7FFF {
        return if sign { i64::MIN } else { i64::MAX };
    }
    let e = exponent - 16383;
    if e > 63 {
        return if sign { i64::MIN } else { i64::MAX };
    }
    if e < 1 {
        return 0;
    }
    let v = (significand >> (63 - e)) as i64;
    if sign { -v } else { v }
}

struct Chunk {
    id: [u8; 16],
    size: u64,
    padding: u64,
}

fn read_chunk_header(s: &mut Stream, c: Container) -> Option<Chunk> {
    let mut id = [0u8; 16];
    if c == Container::W64 {
        id.copy_from_slice(s.read_exact(16)?);
        let size = u64_le(s.read_exact(8)?).wrapping_sub(24);
        Some(Chunk { id, size, padding: size % 8 })
    } else {
        id[..4].copy_from_slice(s.read_exact(4)?);
        let size = u32_ex(s.read_exact(4)?, c) as u64;
        Some(Chunk { id, size, padding: size % 2 })
    }
}

fn is(chunk: &Chunk, c: Container, fourcc: [u8; 4], guid: &[u8; 16]) -> bool {
    if c == Container::W64 { &chunk.id == guid } else { chunk.id[..4] == fourcc }
}

/// The PCM samples of a 16-bit 16 kHz mono or stereo file, or None.
pub fn read_wav(data: &[u8]) -> Option<Vec<f32>> {
    let mut s = Stream { data, pos: 0 };
    let riff = s.read_exact(4)?;
    let c = match riff {
        b"RIFF" => Container::Riff,
        b"RIFX" => Container::Rifx,
        b"riff" => {
            if s.read_exact(12)? != &W64_RIFF[4..] {
                return None;
            }
            Container::W64
        }
        b"RF64" => Container::Rf64,
        b"FORM" => Container::Aiff,
        _ => return None,
    };
    let mut aifc = false;
    match c {
        Container::Riff | Container::Rifx | Container::Rf64 => {
            let size = s.read_exact(4)?;
            if c == Container::Rf64 {
                if u32::from_le_bytes(size.try_into().ok()?) != 0xFFFF_FFFF {
                    return None;
                }
            } else if u32_ex(size, c) < 36 {
                return None;
            }
            if s.read_exact(4)? != b"WAVE" {
                return None;
            }
        }
        Container::W64 => {
            if u64_le(s.read_exact(8)?) < 80 || s.read_exact(16)? != W64_WAVE {
                return None;
            }
        }
        Container::Aiff => {
            if u32::from_be_bytes(s.read_exact(4)?.try_into().ok()?) < 18 {
                return None;
            }
            match s.read_exact(4)? {
                b"AIFF" => {}
                b"AIFC" => aifc = true,
                _ => return None,
            }
        }
    }
    let mut data_size: u64 = 0;
    let mut fact_frames: u64 = 0;
    if c == Container::Rf64 {
        let h = read_chunk_header(&mut s, c)?;
        if &h.id[..4] != b"ds64" {
            return None;
        }
        let mut remaining = h.size + h.padding;
        if !s.seek_forward(8) {
            return None;
        }
        remaining = remaining.checked_sub(8)?;
        data_size = u64_le(s.read_exact(8)?);
        remaining = remaining.checked_sub(8)?;
        fact_frames = u64_le(s.read_exact(8)?);
        remaining = remaining.checked_sub(8)?;
        if !s.seek_forward(remaining) {
            return None;
        }
    }
    // fmt: format tag, channels, sample rate, block align, bits per sample.
    let mut fmt: Option<(u16, u16, u32, u16, u16)> = None;
    let mut sub_format_tag: Option<u16> = None;
    let mut aiff_frames: u64 = 0;
    let mut aiff_le = false;
    let mut data_pos: Option<usize> = None;
    while let Some(h) = read_chunk_header(&mut s, c) {
        if is(&h, c, *b"fmt ", &W64_FMT) && c != Container::Aiff {
            let f = s.read_exact(16)?;
            let (tag, channels, rate) = (u16_ex(&f[0..], c), u16_ex(&f[2..], c), u32_ex(&f[4..], c));
            let (align, bits) = (u16_ex(&f[12..], c), u16_ex(&f[14..], c));
            sub_format_tag = None;
            if h.size > 16 {
                let ext = u16_ex(s.read_exact(2)?, c);
                let mut read_so_far = 18u64;
                if ext > 0 {
                    if tag == EXTENSIBLE {
                        if ext != 22 {
                            return None;
                        }
                        let e = s.read_exact(22)?;
                        sub_format_tag = Some(u16_ex(&e[6..], c));
                    } else if !s.seek_forward(ext as u64) {
                        return None;
                    }
                    read_so_far += ext as u64;
                }
                if !s.seek_forward(h.size.checked_sub(read_so_far)?) {
                    return None;
                }
            }
            fmt = Some((tag, channels, rate, align, bits));
            if h.padding > 0 && !s.seek_forward(h.padding) {
                break;
            }
            continue;
        }
        if is(&h, c, *b"data", &W64_DATA) && c != Container::Aiff {
            data_pos = Some(s.pos);
            if c != Container::Rf64 {
                data_size = h.size;
            }
            break;
        }
        if is(&h, c, *b"fact", &W64_FACT) && c != Container::Aiff {
            let mut size = h.size;
            match c {
                Container::Riff | Container::Rifx => {
                    let n = u32_ex(s.read_exact(4)?, c);
                    size = size.checked_sub(4)?;
                    fact_frames = if fmt.map(|f| f.0) == Some(ADPCM) { n as u64 } else { 0 };
                }
                Container::W64 => {
                    fact_frames = u64_le(s.read_exact(8)?);
                    size = size.checked_sub(8)?;
                }
                _ => {}
            }
            if !s.seek_forward(size + h.padding) {
                break;
            }
            continue;
        }
        if c == Container::Aiff && &h.id[..4] == b"COMM" {
            let n = if aifc { 24 } else { 18 };
            if (aifc && h.size < n) || (!aifc && h.size != n) {
                return None;
            }
            let d = s.read_exact(n as usize)?;
            let channels = u16_ex(&d[0..], c);
            let frames = u32_ex(&d[2..], c);
            let mut bits = u16_ex(&d[6..], c);
            let rate = extended_to_i64(&d[8..18]);
            if !(0..=0xFFFF_FFFF).contains(&rate) {
                return None;
            }
            if aifc {
                match &d[18..22] {
                    b"NONE" | b"raw " => {}
                    b"sowt" => aiff_le = true,
                    // Float, A-law, µ-law and IMA ADPCM: not 16-bit PCM.
                    _ => return None,
                }
            }
            aiff_frames = frames as u64;
            bits += bits & 7;
            let align = (channels as u32 * bits as u32 / 8) as u16;
            fmt = Some((PCM, channels, rate as u32, align, bits));
            if aifc && !s.seek_forward(h.size - n) {
                return None;
            }
            continue;
        }
        if c == Container::Aiff && &h.id[..4] == b"SSND" {
            let ob = s.read_exact(8)?;
            let offset = u32_ex(ob, c);
            if !s.seek_forward(offset as u64) {
                return None;
            }
            data_pos = Some(s.pos);
            data_size = h.size;
            break;
        }
        if !s.seek_forward(h.size + h.padding) {
            break;
        }
    }
    let (tag, channels, rate, align, bits) = fmt?;
    let data_pos = data_pos?;
    if rate == 0 || rate > 384_000 || channels == 0 || channels > 256 || bits == 0 || bits > 64 || align == 0 {
        return None;
    }
    let tag = if tag == EXTENSIBLE { sub_format_tag.unwrap_or(0) } else { tag };
    // v31's requirements, and 16-bit PCM (see the deviation above).
    if tag != PCM || !(channels == 1 || channels == 2) || bits != 16 || rate != 16_000 {
        return None;
    }
    let frame_bytes = channels as usize * 2;
    if data_size == 0xFFFF_FFFF && matches!(c, Container::Riff | Container::Rifx) {
        data_size = (data.len() - data_pos) as u64;
    }
    let frames = if fact_frames != 0 {
        fact_frames
    } else if aiff_frames != 0 {
        aiff_frames
    } else {
        data_size / frame_bytes as u64
    };
    let frames = usize::try_from(frames).ok()?;
    // `drwav_read_pcm_frames_s16` fills what the data chunk holds; the rest stays silent.
    let available = (data.len() - data_pos).min(usize::try_from(data_size).unwrap_or(usize::MAX)) / frame_bytes;
    let read = frames.min(available);
    let big = c.big_endian() && !aiff_le;
    let sample = |i: usize| -> i32 {
        let b = &data[data_pos + i * 2..data_pos + i * 2 + 2];
        (if big { i16::from_be_bytes([b[0], b[1]]) } else { i16::from_le_bytes([b[0], b[1]]) }) as i32
    };
    let mut pcm = vec![0f32; frames];
    for (i, v) in pcm.iter_mut().enumerate().take(read) {
        *v = if channels == 1 {
            sample(i) as f32 / 32768.0
        } else {
            (sample(2 * i) + sample(2 * i + 1)) as f32 / 65536.0
        };
    }
    Some(pcm)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(channels: u16, rate: u32, bits: u16, samples: &[i16]) -> Vec<u8> {
        let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut v = b"RIFF".to_vec();
        v.extend((36 + data.len() as u32).to_le_bytes());
        v.extend(b"WAVEfmt ");
        v.extend(16u32.to_le_bytes());
        v.extend(PCM.to_le_bytes());
        v.extend(channels.to_le_bytes());
        v.extend(rate.to_le_bytes());
        v.extend((rate * channels as u32 * 2).to_le_bytes());
        v.extend((channels * 2).to_le_bytes());
        v.extend(bits.to_le_bytes());
        v.extend(b"LIST");
        v.extend(3u32.to_le_bytes());
        v.extend([1, 2, 3, 0]);
        v.extend(b"data");
        v.extend((data.len() as u32).to_le_bytes());
        v.extend(data);
        v
    }

    #[test]
    fn mono_and_stereo() {
        assert_eq!(read_wav(&wav(1, 16000, 16, &[16384, -32768])), Some(vec![0.5, -1.0]));
        assert_eq!(read_wav(&wav(2, 16000, 16, &[16384, 16384, -32768, 0])), Some(vec![0.5, -0.5]));
    }

    #[test]
    fn refuses_what_v31_refuses() {
        assert_eq!(read_wav(&wav(1, 44100, 16, &[1, 2])), None);
        assert_eq!(read_wav(&wav(3, 16000, 16, &[1, 2, 3])), None);
        assert_eq!(read_wav(b"test"), None);
        assert_eq!(read_wav(b""), None);
    }
}
