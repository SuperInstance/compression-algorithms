//! LZW compression: dictionary-based encode/decode.

use crate::{CodecError, MAX_LEN};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// LZW codec for dictionary-based compression.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LzwCodec {
    /// Initial dictionary size. Only 256 (one entry per byte) is supported.
    pub initial_dict_size: usize,
    /// Largest dictionary, 256 to 2^24. It stops growing when full.
    pub max_dict_size: usize,
}

impl Default for LzwCodec {
    fn default() -> Self {
        LzwCodec {
            initial_dict_size: 256,
            max_dict_size: 4096,
        }
    }
}

impl LzwCodec {
    pub fn new(max_dict_size: usize) -> Self {
        LzwCodec {
            initial_dict_size: 256,
            max_dict_size,
        }
    }

    fn check(&self) -> Result<(), CodecError> {
        if self.initial_dict_size != 256 || !(256..=1 << 24).contains(&self.max_dict_size) {
            return Err(CodecError::Invalid("unsupported dictionary size"));
        }
        Ok(())
    }

    /// Encode data using LZW. Returns a vector of dictionary indices.
    pub fn encode(&self, data: &[u8]) -> Result<Vec<usize>, CodecError> {
        self.check()?;
        let Some((&first, rest)) = data.split_first() else {
            return Ok(Vec::new());
        };

        // A longer entry is (code of its prefix, last byte).
        let mut dict: HashMap<(usize, u8), usize> = HashMap::new();
        let mut next_code = 256;
        let mut result = Vec::new();
        let mut current = first as usize;

        for &b in rest {
            if let Some(&code) = dict.get(&(current, b)) {
                current = code;
            } else {
                result.push(current);
                if next_code < self.max_dict_size {
                    dict.insert((current, b), next_code);
                    next_code += 1;
                }
                current = b as usize;
            }
        }
        result.push(current);
        Ok(result)
    }

    /// Decode LZW-encoded indices back to data.
    pub fn decode(&self, codes: &[usize]) -> Result<Vec<u8>, CodecError> {
        self.check()?;
        const BAD: CodecError = CodecError::Invalid("code not in the dictionary");
        let Some((&first, rest)) = codes.split_first() else {
            return Ok(Vec::new());
        };

        let mut dict: Vec<Vec<u8>> = (0..=255u8).map(|b| vec![b]).collect();
        let mut prev = dict.get(first).ok_or(BAD)?.clone();
        let mut result = prev.clone();

        for &code in rest {
            let entry = if let Some(e) = dict.get(code) {
                e.clone()
            } else if code == dict.len() && code < self.max_dict_size {
                // Special case: code not yet in dictionary
                let mut e = prev.clone();
                e.push(prev[0]);
                e
            } else {
                return Err(BAD);
            };

            if entry.len() > MAX_LEN - result.len() {
                return Err(CodecError::TooLong);
            }
            result.extend_from_slice(&entry);

            if dict.len() < self.max_dict_size {
                let mut new_entry = prev;
                new_entry.push(entry[0]);
                dict.push(new_entry);
            }

            prev = entry;
        }

        Ok(result)
    }

    /// Encode to packed bytes (variable-width codes).
    pub fn encode_bytes(&self, data: &[u8]) -> Result<Vec<u8>, CodecError> {
        let codes = self.encode(data)?;
        let bit_width = self.code_bit_width();
        let mut bits = Vec::new();
        for code in codes {
            for i in (0..bit_width).rev() {
                bits.push(((code >> i) & 1) as u8);
            }
        }
        let mut packed = Vec::with_capacity(bits.len().div_ceil(8));
        for chunk in bits.chunks(8) {
            let mut byte = 0u8;
            for (i, &bit) in chunk.iter().enumerate() {
                if bit == 1 {
                    byte |= 1 << (7 - i);
                }
            }
            packed.push(byte);
        }
        Ok(packed)
    }

    /// Decode the output of [`LzwCodec::encode_bytes`].
    pub fn decode_bytes(&self, packed: &[u8]) -> Result<Vec<u8>, CodecError> {
        self.check()?;
        let width = self.code_bit_width();
        let mut codes = Vec::new();
        let (mut held, mut bits) = (0u64, 0);
        for &byte in packed {
            held = (held << 8) | byte as u64;
            bits += 8;
            if bits >= width {
                bits -= width;
                codes.push((held >> bits) as usize);
                held &= (1 << bits) - 1;
            }
        }
        // What is left over is padding: under a byte, all zero.
        if bits >= 8 || held != 0 {
            return Err(CodecError::Invalid("cut off or damaged padding"));
        }
        self.decode(&codes)
    }

    fn code_bit_width(&self) -> usize {
        let mut width = 8;
        let mut max_val = 256;
        while max_val < self.max_dict_size {
            width += 1;
            max_val *= 2;
        }
        width
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lzw_roundtrip() {
        let codec = LzwCodec::default();
        let data = b"ABABABABABABABAB".to_vec();
        let encoded = codec.encode(&data).unwrap();
        let decoded = codec.decode(&encoded).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_lzw_empty() {
        let codec = LzwCodec::default();
        let encoded = codec.encode(&[]).unwrap();
        assert!(encoded.is_empty());
        let decoded = codec.decode(&[]).unwrap();
        assert!(decoded.is_empty());
    }

    #[test]
    fn test_lzw_repetitive() {
        let codec = LzwCodec::default();
        let data = b"AAAAAAA".to_vec();
        let encoded = codec.encode(&data).unwrap();
        let decoded = codec.decode(&encoded).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_lzw_binary() {
        let codec = LzwCodec::default();
        let data: Vec<u8> = (0..=255).collect();
        let encoded = codec.encode(&data).unwrap();
        let decoded = codec.decode(&encoded).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_lzw_special_case() {
        // Test the special case where code == next_code during decode
        let codec = LzwCodec::default();
        let data = b"ABABABA".to_vec();
        let encoded = codec.encode(&data).unwrap();
        let decoded = codec.decode(&encoded).unwrap();
        assert_eq!(decoded, data);
    }
}
