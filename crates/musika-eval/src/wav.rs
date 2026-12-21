//! WAV schreiben: 16 Bit, Stereo, 44,1 kHz.
use crate::audio::{Buf, SR};

pub fn to_wav(buf: &Buf) -> Vec<u8> {
    let n = buf.len();
    let data = (n * 4) as u32;
    let mut v = Vec::with_capacity(44 + n * 4);
    v.extend(b"RIFF");
    v.extend((36 + data).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend(1u16.to_le_bytes());
    v.extend(2u16.to_le_bytes());
    v.extend((SR as u32).to_le_bytes());
    v.extend((SR as u32 * 4).to_le_bytes());
    v.extend(4u16.to_le_bytes());
    v.extend(16u16.to_le_bytes());
    v.extend(b"data");
    v.extend(data.to_le_bytes());
    for s in buf {
        for c in s {
            v.extend(((c.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
    }
    v
}
