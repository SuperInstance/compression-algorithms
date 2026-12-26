# Changelog

## 0.2.0

- Fixed: LZ77 byte output cut long matches short. Huffman codes now depend only on the frequencies.
- Added `decode_bytes` for LZ77 and LZW.
- Encoders and decoders return `Result<_, CodecError>` and refuse input they cannot handle instead of dropping, guessing or panicking. Decoded output is capped at 64 MiB.
- Arithmetic coding rejects tables over 2^30. BWT no longer takes quadratic time on repetitive data.
- Licence is MIT.
