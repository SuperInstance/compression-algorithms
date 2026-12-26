//! # compression-algorithms
//!
//! Compression algorithms, readable in Rust.
//!
//! Includes: Huffman coding, RLE, LZW, BWT, Move-to-front, Arithmetic coding,
//! Delta encoding, LZ77, and Shannon entropy bounds.

pub mod arithmetic;
pub mod bwt;
pub mod delta;
pub mod entropy;
/// The largest output any decoder here will produce (64 MiB).
pub const MAX_LEN: usize = 1 << 26;

/// Why input was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecError {
    /// The data holds a symbol that the table or dictionary does not have.
    UnknownSymbol(u8),
    /// The encoded input is not something the encoder can produce.
    Invalid(&'static str),
    /// The output would be larger than [`MAX_LEN`].
    TooLong,
}

impl std::fmt::Display for CodecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownSymbol(b) => write!(f, "symbol {b} is not in the table"),
            Self::Invalid(why) => write!(f, "invalid input: {why}"),
            Self::TooLong => write!(f, "output would exceed {MAX_LEN} items"),
        }
    }
}

impl std::error::Error for CodecError {}

pub mod huffman;
pub mod lz77;
pub mod lzw;
pub mod mtf;
pub mod rle;

pub use arithmetic::ArithmeticCoder;
pub use bwt::BwtTransform;
pub use delta::DeltaCodec;
pub use entropy::Entropy;
pub use huffman::{HuffmanCoder, HuffmanNode};
pub use lz77::{Lz77Codec, Lz77Token};
pub use lzw::LzwCodec;
pub use mtf::MtfTransform;
pub use rle::RleCodec;

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
