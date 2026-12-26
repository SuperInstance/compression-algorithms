//! Run-length encoding (RLE).

use crate::{CodecError, MAX_LEN};
use serde::{Deserialize, Serialize};

/// RLE codec for encoding and decoding.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RleCodec;

impl RleCodec {
    /// Encode data using run-length encoding.
    /// Output format: pairs of (count, value). Runs > 255 are split.
    pub fn encode(data: &[u8]) -> Vec<u8> {
        if data.is_empty() {
            return Vec::new();
        }
        let mut result = Vec::new();
        let mut current = data[0];
        let mut count: u8 = 1;

        for &b in &data[1..] {
            if b == current && count < 255 {
                count += 1;
            } else {
                result.push(count);
                result.push(current);
                current = b;
                count = 1;
            }
        }
        result.push(count);
        result.push(current);
        result
    }

    /// Decode run-length encoded data.
    pub fn decode(data: &[u8]) -> Result<Vec<u8>, CodecError> {
        if data.len() & 1 != 0 {
            return Err(CodecError::Invalid("a count has no value"));
        }
        let mut result = Vec::new();
        for pair in data.chunks(2) {
            let count = pair[0] as usize;
            if count == 0 {
                return Err(CodecError::Invalid("run of length 0"));
            }
            if count > MAX_LEN - result.len() {
                return Err(CodecError::TooLong);
            }
            result.resize(result.len() + count, pair[1]);
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rle_basic() {
        let data = vec![1, 1, 1, 2, 2, 3];
        let encoded = RleCodec::encode(&data);
        let decoded = RleCodec::decode(&encoded).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_rle_empty() {
        let encoded = RleCodec::encode(&[]);
        assert!(encoded.is_empty());
    }

    #[test]
    fn test_rle_single() {
        let data = vec![42];
        let encoded = RleCodec::encode(&data);
        let decoded = RleCodec::decode(&encoded).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_rle_long_run() {
        let data = vec![7; 300];
        let encoded = RleCodec::encode(&data);
        let decoded = RleCodec::decode(&encoded).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_rle_alternating() {
        let data = vec![1, 2, 1, 2, 1, 2];
        let encoded = RleCodec::encode(&data);
        let decoded = RleCodec::decode(&encoded).unwrap();
        assert_eq!(decoded, data);
    }
}
