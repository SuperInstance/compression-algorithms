//! LZ77 sliding window compression.

use crate::{CodecError, MAX_LEN};
use serde::{Deserialize, Serialize};

/// LZ77 codec using sliding window compression.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lz77Codec {
    /// Window size for back-references.
    pub window_size: usize,
    /// Maximum match length.
    pub max_match_len: usize,
    /// Minimum match length (shorter matches are stored as literals).
    pub min_match_len: usize,
}

impl Default for Lz77Codec {
    fn default() -> Self {
        Lz77Codec {
            window_size: 4096,
            max_match_len: 258,
            min_match_len: 3,
        }
    }
}

/// A token in LZ77: either a literal byte or a (distance, length) back-reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Lz77Token {
    Literal(u8),
    Reference { distance: usize, length: usize },
}

impl Lz77Codec {
    pub fn new(window_size: usize) -> Self {
        Lz77Codec {
            window_size,
            max_match_len: 258,
            min_match_len: 3,
        }
    }

    /// Encode data into a sequence of LZ77 tokens.
    pub fn encode(&self, data: &[u8]) -> Vec<Lz77Token> {
        if data.is_empty() {
            return Vec::new();
        }

        let mut tokens = Vec::new();
        let mut pos = 0;

        while pos < data.len() {
            let window_start = pos.saturating_sub(self.window_size);
            let (best_dist, best_len) = self.find_match(data, pos, window_start);

            if best_len >= self.min_match_len.max(1) {
                tokens.push(Lz77Token::Reference {
                    distance: best_dist,
                    length: best_len,
                });
                pos += best_len;
            } else {
                tokens.push(Lz77Token::Literal(data[pos]));
                pos += 1;
            }
        }

        tokens
    }

    fn find_match(&self, data: &[u8], pos: usize, window_start: usize) -> (usize, usize) {
        let mut best_dist = 0;
        let mut best_len = 0;
        let max_len = self.max_match_len.min(data.len() - pos);

        for i in window_start..pos {
            // A match may run past `pos`: the decoder copies byte by byte.
            let mut len = 0;
            while len < max_len && data[i + len] == data[pos + len] {
                len += 1;
            }
            if len > best_len {
                best_len = len;
                best_dist = pos - i;
            }
        }

        (best_dist, best_len)
    }

    /// Decode LZ77 tokens back to data.
    pub fn decode(&self, tokens: &[Lz77Token]) -> Result<Vec<u8>, CodecError> {
        let mut result = Vec::new();

        for token in tokens {
            match *token {
                Lz77Token::Literal(b) => {
                    if result.len() >= MAX_LEN {
                        return Err(CodecError::TooLong);
                    }
                    result.push(b);
                }
                Lz77Token::Reference { distance, length } => {
                    if distance == 0 || distance > result.len() {
                        return Err(CodecError::Invalid("reference outside the output"));
                    }
                    if length > MAX_LEN - result.len() {
                        return Err(CodecError::TooLong);
                    }
                    let start = result.len() - distance;
                    for i in 0..length {
                        let b = result[start + i];
                        result.push(b);
                    }
                }
            }
        }

        Ok(result)
    }

    /// Encode to bytes: a literal is `0x00, byte`; a reference is
    /// `0x80 | dist_hi, dist_lo, length`.
    ///
    /// The format holds distances up to 32767 and lengths up to 255, so the
    /// codec's limits are capped to those here.
    pub fn encode_to_bytes(&self, data: &[u8]) -> Vec<u8> {
        let fitted = Lz77Codec {
            window_size: self.window_size.min(0x7FFF),
            max_match_len: self.max_match_len.min(255),
            min_match_len: self.min_match_len,
        };
        let mut result = Vec::new();
        for token in &fitted.encode(data) {
            match token {
                Lz77Token::Literal(b) => {
                    result.push(0);
                    result.push(*b);
                }
                Lz77Token::Reference { distance, length } => {
                    result.push((distance >> 8) as u8 | 0x80);
                    result.push((distance & 0xFF) as u8);
                    result.push(*length as u8);
                }
            }
        }
        result
    }

    /// Decode the output of [`Lz77Codec::encode_to_bytes`].
    pub fn decode_bytes(&self, bytes: &[u8]) -> Result<Vec<u8>, CodecError> {
        let mut tokens = Vec::new();
        let mut rest = bytes;
        while !rest.is_empty() {
            match rest {
                [0, b, tail @ ..] => {
                    tokens.push(Lz77Token::Literal(*b));
                    rest = tail;
                }
                [hi, lo, len, tail @ ..] if *hi >= 0x80 => {
                    tokens.push(Lz77Token::Reference {
                        distance: ((*hi as usize & 0x7F) << 8) | *lo as usize,
                        length: *len as usize,
                    });
                    rest = tail;
                }
                _ => return Err(CodecError::Invalid("cut off or unknown token")),
            }
        }
        self.decode(&tokens)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lz77_roundtrip() {
        let codec = Lz77Codec::default();
        let data = b"abcabcabcabcabc".to_vec();
        let tokens = codec.encode(&data);
        let decoded = codec.decode(&tokens).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_lz77_empty() {
        let codec = Lz77Codec::default();
        let tokens = codec.encode(&[]);
        assert!(tokens.is_empty());
        let decoded = codec.decode(&tokens).unwrap();
        assert!(decoded.is_empty());
    }

    #[test]
    fn test_lz77_no_repetition() {
        let codec = Lz77Codec::default();
        let data = b"abcdefghij".to_vec();
        let tokens = codec.encode(&data);
        let decoded = codec.decode(&tokens).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_lz77_all_same() {
        let codec = Lz77Codec::default();
        let data = vec![42; 1000];
        let tokens = codec.encode(&data);
        let decoded = codec.decode(&tokens).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_lz77_small_window() {
        let codec = Lz77Codec::new(16);
        let data = b"the cat in the hat sat on the mat".to_vec();
        let tokens = codec.encode(&data);
        let decoded = codec.decode(&tokens).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_lz77_encode_bytes() {
        let codec = Lz77Codec::default();
        let data = b"aabaabaab".to_vec();
        let bytes = codec.encode_to_bytes(&data);
        assert!(!bytes.is_empty());
    }
}
