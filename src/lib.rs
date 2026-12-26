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
pub use lz77::Lz77Codec;
pub use lzw::LzwCodec;
pub use mtf::MtfTransform;
pub use rle::RleCodec;
