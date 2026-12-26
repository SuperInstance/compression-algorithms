//! Burrows-Wheeler Transform (BWT) and inverse.

use crate::CodecError;
use serde::{Deserialize, Serialize};

/// BWT transform for data rearrangement (used in compression pipelines).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BwtTransform;

impl BwtTransform {
    /// Apply the Burrows-Wheeler Transform.
    /// Returns (transformed_data, original_index).
    pub fn forward(data: &[u8]) -> (Vec<u8>, usize) {
        if data.is_empty() {
            return (Vec::new(), 0);
        }

        let n = data.len();
        let mut indices: Vec<usize> = (0..n).collect();

        // Sort rotations by their first 1, 2, 4, ... bytes (prefix
        // doubling), so repetitive data does not cost n^2 comparisons.
        let mut rank: Vec<usize> = data.iter().map(|&b| b as usize).collect();
        let mut next = vec![0; n];
        let mut width = 1;
        loop {
            let key = |i: usize| (rank[i], rank[(i + width) % n]);
            indices.sort_unstable_by_key(|&i| key(i));
            next[indices[0]] = 0;
            for w in indices.windows(2) {
                next[w[1]] = next[w[0]] + usize::from(key(w[0]) != key(w[1]));
            }
            let distinct = next[indices[n - 1]] + 1;
            std::mem::swap(&mut rank, &mut next);
            if distinct == n || width >= n {
                break;
            }
            width *= 2;
        }

        let mut transformed = Vec::with_capacity(n);
        let mut original_index = 0;

        for (rank, &start) in indices.iter().enumerate() {
            transformed.push(data[(start + n - 1) % n]);
            if start == 0 {
                original_index = rank;
            }
        }

        (transformed, original_index)
    }

    /// Apply the inverse BWT.
    ///
    /// An index outside the data is an error. Not every byte string is the
    /// transform of something, and that is not checked.
    pub fn inverse(data: &[u8], original_index: usize) -> Result<Vec<u8>, CodecError> {
        if original_index >= data.len().max(1) {
            return Err(CodecError::Invalid("index outside the data"));
        }
        if data.is_empty() {
            return Ok(Vec::new());
        }

        let n = data.len();

        // Build the T (transform vector) using the standard algorithm
        let mut counts = vec![0usize; 256];
        for &b in data {
            counts[b as usize] += 1;
        }

        // Cumulative counts (first occurrence of each byte in sorted column)
        let mut first_occurrence = vec![0usize; 256];
        let mut sum = 0;
        for i in 0..256 {
            first_occurrence[i] = sum;
            sum += counts[i];
        }

        // Build LF mapping
        let mut lf = vec![0usize; n];
        let mut occ = vec![0usize; 256];
        for i in 0..n {
            let b = data[i] as usize;
            lf[i] = first_occurrence[b] + occ[b];
            occ[b] += 1;
        }

        // Reconstruct original
        let mut result = vec![0u8; n];
        let mut idx = original_index;
        for i in (0..n).rev() {
            result[i] = data[idx];
            idx = lf[idx];
        }

        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bwt_banana() {
        let data = b"banana".to_vec();
        let (transformed, idx) = BwtTransform::forward(&data);
        let recovered = BwtTransform::inverse(&transformed, idx).unwrap();
        assert_eq!(recovered, data);
    }

    #[test]
    fn test_bwt_empty() {
        let (t, idx) = BwtTransform::forward(&[]);
        assert!(t.is_empty());
        let recovered = BwtTransform::inverse(&t, idx).unwrap();
        assert!(recovered.is_empty());
    }

    #[test]
    fn test_bwt_single() {
        let data = b"A".to_vec();
        let (t, idx) = BwtTransform::forward(&data);
        let recovered = BwtTransform::inverse(&t, idx).unwrap();
        assert_eq!(recovered, data);
    }

    #[test]
    fn test_bwt_repeated() {
        let data = b"AAAAAA".to_vec();
        let (t, idx) = BwtTransform::forward(&data);
        let recovered = BwtTransform::inverse(&t, idx).unwrap();
        assert_eq!(recovered, data);
    }

    #[test]
    fn test_bwt_abracadabra() {
        let data = b"abracadabra".to_vec();
        let (t, idx) = BwtTransform::forward(&data);
        let recovered = BwtTransform::inverse(&t, idx).unwrap();
        assert_eq!(recovered, data);
    }

    #[test]
    fn test_bwt_binary() {
        let data: Vec<u8> = (0..=50).map(|i| i % 7).collect();
        let (t, idx) = BwtTransform::forward(&data);
        let recovered = BwtTransform::inverse(&t, idx).unwrap();
        assert_eq!(recovered, data);
    }
}
