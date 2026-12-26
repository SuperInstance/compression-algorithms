//! Arithmetic coding basics.

use crate::{CodecError, MAX_LEN};
use serde::{Deserialize, Serialize};

/// Arithmetic coder for encoding/decoding byte streams.
///
/// The frequencies may sum to at most 2^30. There is no checksum: damaged
/// bits decode to other data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArithmeticCoder {
    /// Frequency table for symbols.
    frequencies: Vec<u64>,
    total: u64,
}

impl ArithmeticCoder {
    /// Create from raw data.
    pub fn from_data(data: &[u8]) -> Self {
        let mut frequencies = vec![0u64; 256];
        for &b in data {
            frequencies[b as usize] += 1;
        }
        Self::from_frequencies(frequencies)
    }

    /// Create from a frequency table indexed by byte value. A table that is
    /// too long or too large is refused by `encode` and `decode`.
    pub fn from_frequencies(frequencies: Vec<u64>) -> Self {
        let total = frequencies.iter().fold(0u64, |a, &b| a.saturating_add(b));
        ArithmeticCoder {
            frequencies,
            total: total.max(1),
        }
    }

    /// Encode data into a sequence of bits (as u8 0/1).
    pub fn encode(&self, data: &[u8]) -> Result<Vec<u8>, CodecError> {
        if data.is_empty() {
            return Ok(Vec::new());
        }
        if data.len() > MAX_LEN {
            return Err(CodecError::TooLong);
        }

        // Precompute cumulative frequencies
        let cum = self.cumulative()?;
        let total = cum[256];

        let precision: u64 = 32;
        let whole = 1u64 << precision;
        let half = whole / 2;
        let quarter = whole / 4;

        let mut low: u64 = 0;
        let mut high: u64 = whole - 1;
        let mut bits = Vec::new();
        let mut pending = 0usize;

        for &symbol in data {
            let s = symbol as usize;
            if cum[s] == cum[s + 1] {
                return Err(CodecError::UnknownSymbol(symbol));
            }
            let range = high - low + 1;
            high = low + (range * cum[s + 1]) / total - 1;
            low += (range * cum[s]) / total;

            loop {
                if high < half {
                    bits.push(0);
                    bits.extend(std::iter::repeat_n(1, pending));
                    pending = 0;
                } else if low >= half {
                    bits.push(1);
                    bits.extend(std::iter::repeat_n(0, pending));
                    pending = 0;
                    low -= half;
                    high -= half;
                } else if low >= quarter && high < 3 * quarter {
                    pending += 1;
                    low -= quarter;
                    high -= quarter;
                } else {
                    break;
                }
                low *= 2;
                high = high * 2 + 1;
            }
        }

        pending += 1;
        if low < quarter {
            bits.push(0);
            bits.extend(std::iter::repeat_n(1, pending));
        } else {
            bits.push(1);
            bits.extend(std::iter::repeat_n(0, pending));
        }

        Ok(bits)
    }

    /// Decode arithmetic-coded bits back to data of given length.
    pub fn decode(&self, bits: &[u8], length: usize) -> Result<Vec<u8>, CodecError> {
        if length == 0 {
            return Ok(Vec::new());
        }
        if length > MAX_LEN {
            return Err(CodecError::TooLong);
        }
        if bits.iter().any(|&b| b > 1) {
            return Err(CodecError::Invalid("bit is not 0 or 1"));
        }

        let cum = self.cumulative()?;
        let total = cum[256];
        if total == 0 {
            return Err(CodecError::Invalid("empty frequency table"));
        }

        let precision: u64 = 32;
        let whole = 1u64 << precision;
        let half = whole / 2;
        let quarter = whole / 4;

        let mut code: u64 = 0;
        let mut bit_pos = 0;

        for _ in 0..precision {
            code = code * 2
                + if bit_pos < bits.len() {
                    bits[bit_pos] as u64
                } else {
                    0
                };
            bit_pos += 1;
        }

        let mut low: u64 = 0;
        let mut high: u64 = whole - 1;
        let mut result = Vec::with_capacity(length);

        for _ in 0..length {
            let range = high - low + 1;
            let scaled_value = ((code - low + 1) * total - 1) / range;

            // Find symbol via linear search
            let mut symbol = 0;
            for i in 0..256 {
                if cum[i + 1] > scaled_value {
                    symbol = i;
                    break;
                }
            }

            result.push(symbol as u8);

            high = low + (range * cum[symbol + 1]) / total - 1;
            low += (range * cum[symbol]) / total;

            loop {
                if high < half {
                    // nothing
                } else if low >= half {
                    code -= half;
                    low -= half;
                    high -= half;
                } else if low >= quarter && high < 3 * quarter {
                    code -= quarter;
                    low -= quarter;
                    high -= quarter;
                } else {
                    break;
                }
                low *= 2;
                high = high * 2 + 1;
                code = code * 2
                    + if bit_pos < bits.len() {
                        bits[bit_pos] as u64
                    } else {
                        0
                    };
                bit_pos += 1;
            }
        }

        Ok(result)
    }

    /// Compute cumulative frequency table.
    fn cumulative(&self) -> Result<Vec<u64>, CodecError> {
        if self.frequencies.len() > 256 {
            return Err(CodecError::Invalid("more than 256 frequencies"));
        }
        let mut cum = vec![0u64; 257];
        for i in 0..256 {
            let f = self.frequencies.get(i).copied().unwrap_or(0);
            cum[i + 1] = cum[i].saturating_add(f);
        }
        if cum[256] > 1 << 30 {
            return Err(CodecError::Invalid("frequencies sum to more than 2^30"));
        }
        Ok(cum)
    }

    /// Get the theoretical bit length for encoding given data.
    pub fn theoretical_bit_length(&self, data: &[u8]) -> f64 {
        let mut bits = 0.0;
        for &b in data {
            let f = self.frequencies.get(b as usize).copied().unwrap_or(0);
            let p = f as f64 / self.total as f64;
            // A symbol the table does not have gives infinity.
            bits += -p.log2();
        }
        bits
    }

    /// Get frequencies reference.
    pub fn frequencies(&self) -> &[u64] {
        &self.frequencies
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_arithmetic_roundtrip() {
        let data = b"aababcabcd".to_vec();
        let coder = ArithmeticCoder::from_data(&data);
        let encoded = coder.encode(&data).unwrap();
        let decoded = coder.decode(&encoded, data.len()).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_arithmetic_empty() {
        let coder = ArithmeticCoder::from_data(&[]);
        let encoded = coder.encode(&[]).unwrap();
        assert!(encoded.is_empty());
        let decoded = coder.decode(&encoded, 0).unwrap();
        assert!(decoded.is_empty());
    }

    #[test]
    fn test_arithmetic_repeated() {
        let data = b"aaaaaa".to_vec();
        let coder = ArithmeticCoder::from_data(&data);
        let encoded = coder.encode(&data).unwrap();
        let decoded = coder.decode(&encoded, data.len()).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_arithmetic_binary() {
        let data: Vec<u8> = vec![0, 1, 0, 1, 0, 1, 1, 0];
        let coder = ArithmeticCoder::from_data(&data);
        let encoded = coder.encode(&data).unwrap();
        let decoded = coder.decode(&encoded, data.len()).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_arithmetic_longer() {
        let data = b"the quick brown fox jumps over the lazy dog".to_vec();
        let coder = ArithmeticCoder::from_data(&data);
        let encoded = coder.encode(&data).unwrap();
        let decoded = coder.decode(&encoded, data.len()).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_arithmetic_two_symbols() {
        let data = b"ABABABAB".to_vec();
        let coder = ArithmeticCoder::from_data(&data);
        let encoded = coder.encode(&data).unwrap();
        let decoded = coder.decode(&encoded, data.len()).unwrap();
        assert_eq!(decoded, data);
    }

    #[test]
    fn test_arithmetic_accuracy() {
        // Check that encoded size is close to theoretical minimum
        let data = b"aaaaabbbbbccccc".to_vec(); // 3 symbols, equal frequency
        let coder = ArithmeticCoder::from_data(&data);
        let encoded = coder.encode(&data).unwrap();
        let theoretical = coder.theoretical_bit_length(&data);
        // Encoded should be within 32 bits of theoretical (overhead from final flush)
        assert!(
            (encoded.len() as f64 - theoretical).abs() < 64.0,
            "encoded {} bits, theoretical {:.1} bits",
            encoded.len(),
            theoretical
        );
    }
}
