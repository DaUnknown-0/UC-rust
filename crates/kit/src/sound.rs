//! Ogg Vorbis to samples.
pub struct Pcm { pub samples: Vec<f32>, pub channels: u8, pub rate: u32 }
pub fn ogg(data: &[u8]) -> Result<Pcm, String> {
    let mut r = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(data)).map_err(|e| e.to_string())?;
    let (channels, rate) = (r.ident_hdr.audio_channels, r.ident_hdr.audio_sample_rate);
    let mut samples = Vec::new();
    while let Some(p) = r.read_dec_packet_generic::<lewton::samples::InterleavedSamples<f32>>().map_err(|e| e.to_string())? { samples.extend(p.samples); }
    // The last page says where the sound really ends.
    if let Some(end) = r.get_last_absgp() { samples.truncate((end as usize).saturating_mul(channels as usize)); }
    Ok(Pcm { samples, channels, rate })
}

/// Piece by piece into a buffer of the caller, for long pieces of music that somebody else collects.
pub struct Reader { ogg: lewton::inside_ogg::OggStreamReader<std::io::Cursor<Vec<u8>>>, piece: Vec<f32>, at: usize, left: u64, pub channels: u8, pub rate: u32, pub total: u64 }
impl Reader {
    /// `total`: samples of one channel, as the last page says.
    pub fn new(data: Vec<u8>) -> Result<Reader, String> {
        let end = data.windows(5).rposition(|w| w == b"OggS\0").and_then(|i| data.get(i + 6..i + 14)).ok_or("no page")?;
        let total = u64::from_le_bytes(end.try_into().unwrap());
        let ogg = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(data)).map_err(|e| e.to_string())?;
        let (channels, rate) = (ogg.ident_hdr.audio_channels, ogg.ident_hdr.audio_sample_rate);
        Ok(Reader { ogg, piece: Vec::new(), at: 0, left: total.saturating_mul(channels as u64), channels, rate, total })
    }
    /// All channels in turn. Less than asked for only at the end.
    pub fn read(&mut self, to: &mut [f32]) -> usize {
        let mut n = 0;
        while n < to.len() && self.left > 0 {
            if self.at == self.piece.len() {
                let Ok(Some(p)) = self.ogg.read_dec_packet_generic::<lewton::samples::InterleavedSamples<f32>>() else { self.left = 0; break };
                (self.piece, self.at) = (p.samples, 0);
                continue;
            }
            let k = (to.len() - n).min(self.piece.len() - self.at).min(self.left as usize);
            to[n..n + k].copy_from_slice(&self.piece[self.at..self.at + k]);
            (n, self.at, self.left) = (n + k, self.at + k, self.left - k as u64);
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn in_pieces_and_at_once() {
        let data = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../mods/uc_res/uc_reveal.ogg")).unwrap();
        let whole = ogg(&data).unwrap();
        let mut r = Reader::new(data).unwrap();
        assert_eq!((r.channels, r.rate, r.total as usize * r.channels as usize), (whole.channels, whole.rate, whole.samples.len()));
        let mut out = vec![0.0; whole.samples.len() + 100];
        let (mut n, mut step) = (0, 1);
        loop { let end = (n + step).min(out.len()); let k = r.read(&mut out[n..end]); if k == 0 { break; } n += k; step = step * 3 % 5000 + 1; }
        assert_eq!(&out[..n], &whole.samples[..]);
        assert!(Reader::new(vec![1, 2, 3]).is_err());
    }
}
