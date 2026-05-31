use std::pin::Pin;
use std::task::{Context, Poll};

use futures_io::{AsyncRead, AsyncWrite};

pub fn measure_popcount_ratio(data: &[u8]) -> f64 {
    if data.is_empty() {
        return 0.5;
    }
    let total_bits = (data.len() * 8) as f64;
    let ones: u64 = data.iter().map(|&b| b.count_ones() as u64).sum();
    ones as f64 / total_bits
}

pub fn shannon_entropy(data: &[u8]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let len = data.len() as f64;
    let mut freq = [0u64; 256];
    for &b in data {
        freq[b as usize] += 1;
    }
    -freq
        .iter()
        .filter(|&&c| c > 0)
        .map(|&c| {
            let p = c as f64 / len;
            p * p.log2()
        })
        .sum::<f64>()
}

pub fn build_low_entropy_header(block_seq: u32, payload_len: u16, target_ratio: f64) -> Vec<u8> {
    let padding_len = payload_len as usize;
    let mut pad = Vec::with_capacity(8 + padding_len);

    pad.extend_from_slice(&block_seq.to_be_bytes());
    pad.extend_from_slice(&payload_len.to_be_bytes());

    let ones_needed = (target_ratio * padding_len as f64 * 8.0).round() as usize;
    let mut bytes: Vec<u8> = (0..padding_len)
        .map(|i| if (i * 8) < ones_needed { 0xFF } else { 0x00 })
        .collect();

    let current_ratio = measure_popcount_ratio(&bytes);
    let diff = target_ratio - current_ratio;
    if diff.abs() > 0.01 {
        let total_bits = (padding_len * 8) as f64;
        let additional_ones = (diff * total_bits).round() as i64;
        if additional_ones > 0 {
            let flip_count = additional_ones as usize;
            for i in 0..padding_len.min(flip_count / 8 + 1) {
                bytes[i] = 0xFF;
            }
        }
    }

    pad.extend_from_slice(&bytes);
    pad
}

fn strip_header(data: &[u8]) -> Option<(u32, u16, &[u8])> {
    if data.len() < 8 {
        return None;
    }
    let block_seq = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
    let payload_len = u16::from_be_bytes([data[4], data[5]]);
    let header_len = 6 + payload_len as usize;
    if data.len() < header_len {
        return None;
    }
    let body = &data[header_len..];
    Some((block_seq, payload_len, body))
}

pub struct ObfuscatedStream<S> {
    inner: S,
    remaining_obfuscated: usize,
    read_buffer: Vec<u8>,
    read_offset: usize,
    target_ratio: f64,
    block_seq: u32,
}

impl<S> ObfuscatedStream<S> {
    pub fn new(inner: S, obfuscated_packet_count: usize) -> Self {
        Self {
            inner,
            remaining_obfuscated: obfuscated_packet_count,
            read_buffer: Vec::new(),
            read_offset: 0,
            target_ratio: 0.35,
            block_seq: 0,
        }
    }

    pub fn with_target_ratio(mut self, ratio: f64) -> Self {
        self.target_ratio = ratio.clamp(0.1, 0.45);
        self
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for ObfuscatedStream<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut [u8],
    ) -> Poll<std::io::Result<usize>> {
        if !self.read_buffer.is_empty() {
            let available = self.read_buffer.len() - self.read_offset;
            let to_read = available.min(buf.len());
            buf[..to_read]
                .copy_from_slice(&self.read_buffer[self.read_offset..self.read_offset + to_read]);
            self.read_offset += to_read;
            if self.read_offset >= self.read_buffer.len() {
                self.read_buffer.clear();
                self.read_offset = 0;
            }
            return Poll::Ready(Ok(to_read));
        }

        match Pin::new(&mut self.inner).poll_read(cx, buf) {
            Poll::Ready(Ok(n)) => {
                if n == 0 {
                    return Poll::Ready(Ok(0));
                }
                if self.remaining_obfuscated > 0 {
                    self.remaining_obfuscated -= 1;
                    let data = &buf[..n];
                    if let Some((_seq, _pad_len, body)) = strip_header(data) {
                        let body_len = body.len();
                        self.read_buffer = body.to_vec();
                        self.read_offset = 0;
                        let to_read = body_len.min(buf.len());
                        buf[..to_read].copy_from_slice(&self.read_buffer[..to_read]);
                        self.read_offset = to_read;
                        if self.read_offset >= body_len {
                            self.read_buffer.clear();
                            self.read_offset = 0;
                        }
                        return Poll::Ready(Ok(to_read));
                    }
                }
                Poll::Ready(Ok(n))
            }
            other => other,
        }
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for ObfuscatedStream<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        if self.remaining_obfuscated > 0 {
            self.remaining_obfuscated -= 1;
            let header = build_low_entropy_header(
                self.block_seq,
                buf.len() as u16,
                self.target_ratio,
            );
            self.block_seq += 1;
            let mut obfuscated = header;
            obfuscated.extend_from_slice(buf);
            Pin::new(&mut self.inner).poll_write(cx, &obfuscated)
        } else {
            Pin::new(&mut self.inner).poll_write(cx, buf)
        }
    }

    fn poll_flush(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_close(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_close(cx)
    }
}

pub fn verify_popcount_skew(data: &[u8]) -> Result<(f64, f64), String> {
    let ratio = measure_popcount_ratio(data);
    let entropy = shannon_entropy(data);

    if (ratio - 0.5).abs() < 0.01 {
        return Err(format!(
            "Popcount ratio {:.4} too close to 50/50 (within 1% tolerance)",
            ratio
        ));
    }
    Ok((ratio, entropy))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::Rng;

    #[test]
    fn test_popcount_ratio_random_data() {
        let mut rng = rand::thread_rng();
        let data: Vec<u8> = (0..1024).map(|_| rng.gen()).collect();
        let ratio = measure_popcount_ratio(&data);
        assert!(
            (ratio - 0.5).abs() < 0.05,
            "Random data should be near 50/50, got {ratio}"
        );
    }

    #[test]
    fn test_popcount_ratio_low_entropy() {
        let data = vec![0x00u8; 1024];
        let ratio = measure_popcount_ratio(&data);
        assert!((ratio - 0.0).abs() < 0.001, "All zeros should be 0 ratio");
        let entropy = shannon_entropy(&data);
        assert!(entropy.abs() < 0.1, "All zeros should have near-0 entropy");
    }

    #[test]
    fn test_popcount_ratio_high_entropy() {
        let data = vec![0xFFu8; 1024];
        let ratio = measure_popcount_ratio(&data);
        assert!((ratio - 1.0).abs() < 0.001, "All 0xFF should be 1.0 ratio");
    }

    #[test]
    fn test_obfuscated_header_skews_ratio() {
        let header = build_low_entropy_header(0, 64, 0.35);
        let (ratio, entropy) = verify_popcount_skew(&header).unwrap();
        assert!(
            (ratio - 0.35).abs() < 0.05,
            "Header should target 0.35 ratio, got {ratio}"
        );
        assert!(entropy < 7.5, "Entropy should be lowered, got {entropy}");
    }

    #[test]
    fn test_obfuscated_header_skews_ratio_alternative() {
        let header = build_low_entropy_header(0, 128, 0.40);
        let (ratio, _entropy) = verify_popcount_skew(&header).unwrap();
        assert!(
            (ratio - 0.40).abs() < 0.05,
            "Header should target 0.40 ratio, got {ratio}"
        );
    }

    #[test]
    fn test_header_roundtrip() {
        let payload = b"hello world this is test data";
        let header = build_low_entropy_header(42, payload.len() as u16, 0.35);
        let mut packet = header.clone();
        packet.extend_from_slice(payload);

        let stripped = strip_header(&packet);
        assert!(stripped.is_some(), "Should strip header successfully");
        let (seq, pad_len, body) = stripped.unwrap();
        assert_eq!(seq, 42, "Block sequence should match");
        assert_eq!(pad_len as usize, payload.len(), "Padding length should match");
        assert_eq!(body, payload, "Payload should be intact after stripping");
    }

    #[test]
    fn test_five_blocks_skew_check() {
        for block in 0..5 {
            let header = build_low_entropy_header(block, 256, 0.35);
            let ratio = measure_popcount_ratio(&header);
            assert!(
                (ratio - 0.5).abs() > 0.01,
                "Block {block} ratio {ratio:.4} must not be 50/50"
            );
        }
    }
}
