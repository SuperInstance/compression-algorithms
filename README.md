# compression-algorithms

Compression algorithms, readable in Rust. Learn how your files get smaller.

## What's Inside

| Module | Algorithm | One-line summary |
|---|---|---|
| `huffman` | Huffman coding | Variable-length prefix codes from a frequency table |
| `rle` | Run-Length Encoding (RLE) | Collapse consecutive repeated bytes |
| `lzw` | Lempel-Ziv-Welch (LZW) | Dictionary compression that builds its codebook on the fly |
| `lz77` | LZ77 sliding window | Back-reference compression with a sliding window |
| `bwt` | Burrows-Wheeler Transform | Reversible permutation that clusters similar characters |
| `mtf` | Move-to-Front Transform | Converts BWT output into a stream of small integers |
| `arithmetic` | Arithmetic coding | Narrows an integer range per symbol and emits its bits |
| `delta` | Delta + ZigZag + VarInt | Stores differences between consecutive values |
| `entropy` | Shannon entropy & KL divergence | Theoretical lower bounds for lossless compression |

## Quick Start

```rust
use compression_algorithms::*;

// Huffman coding
let data = b"abracadabra";
let coder = HuffmanCoder::from_data(data);
let (packed, padding) = coder.encode_packed(data).unwrap();
let recovered = coder.decode_packed(&packed, padding).unwrap();
assert_eq!(recovered, data);

// Entropy analysis
let entropy = Entropy::shannon_entropy(data);
println!("Shannon entropy: {entropy:.3} bits/symbol");

// BWT → MTF → Huffman pipeline
let (bwt, idx) = BwtTransform::forward(data);
let mtf = MtfTransform::forward(&bwt);
let coder = HuffmanCoder::from_data(&mtf);
let (compressed, pad) = coder.encode_packed(&mtf).unwrap();
```

Encoders and decoders return a `CodecError` for input they cannot handle,
and no decoder produces more than 64 MiB. None of the formats carries a
checksum, so damaged input can decode to the wrong bytes. A Huffman or
arithmetic decoder needs the same table as the encoder. These are for
learning: none is a container file format.

## Install

```bash
cargo add compression-algorithms
```

## License

MIT
