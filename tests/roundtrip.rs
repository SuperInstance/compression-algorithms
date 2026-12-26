//! Random round trips (fixed seed), a slow BWT to compare with, and refusals.
use compression_algorithms::*;

fn rnd(state: &mut u64, n: u64) -> u64 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
    (*state >> 33) % n
}

#[test]
fn every_codec_returns_what_it_was_given() {
    let mut s = 1;
    for case in 0..3000 {
        let symbols = 1 + rnd(&mut s, if case % 3 == 0 { 256 } else { 4 });
        let len = rnd(&mut s, if case % 100 == 0 { 3000 } else { 60 }) as usize;
        let data: Vec<u8> = (0..len).map(|_| rnd(&mut s, symbols) as u8).collect();

        let h = HuffmanCoder::from_data(&data);
        let (p, pad) = h.encode_packed(&data).unwrap();
        assert_eq!(h.decode_packed(&p, pad).unwrap(), data);

        let a = ArithmeticCoder::from_data(&data);
        let bits = a.encode(&data).unwrap();
        assert_eq!(a.decode(&bits, data.len()).unwrap(), data);

        let z = Lz77Codec::new(1 + rnd(&mut s, 100) as usize);
        assert_eq!(z.decode(&z.encode(&data)).unwrap(), data);
        assert_eq!(z.decode_bytes(&z.encode_to_bytes(&data)).unwrap(), data);

        let w = LzwCodec::new(256 + rnd(&mut s, 800) as usize);
        assert_eq!(w.decode(&w.encode(&data).unwrap()).unwrap(), data);
        assert_eq!(
            w.decode_bytes(&w.encode_bytes(&data).unwrap()).unwrap(),
            data
        );

        let (t, idx) = BwtTransform::forward(&data);
        let mut rot: Vec<Vec<u8>> = (0..len)
            .map(|i| [&data[i..], &data[..i]].concat())
            .collect();
        rot.sort();
        let slow: Vec<u8> = rot.iter().map(|r| r[len - 1]).collect();
        assert_eq!(t, slow);
        assert_eq!(BwtTransform::inverse(&t, idx).unwrap(), data);

        assert_eq!(RleCodec::decode(&RleCodec::encode(&data)).unwrap(), data);
        let d = DeltaCodec::encode_zigzag(&data);
        assert_eq!(DeltaCodec::decode_zigzag(&d, len).unwrap(), data);
    }
}

#[test]
fn input_that_cannot_be_handled_is_refused() {
    let h = HuffmanCoder::from_data(b"aab");
    assert_eq!(h.encode(b"z"), Err(CodecError::UnknownSymbol(b'z')));
    assert!(h.decode(&[2]).is_err());
    assert!(h.decode_packed(&[], 3).is_err());
    let one = HuffmanCoder::from_data(b"aaa");
    assert!(one.encode(&[0]).is_err() && one.decode(&[1]).is_err());
    let a = ArithmeticCoder::from_data(b"aab");
    assert!(a.encode(b"z").is_err() && a.decode(&[0], usize::MAX).is_err());
    let big = ArithmeticCoder::from_frequencies(vec![u64::MAX, 1]);
    assert!(big.encode(&[0]).is_err());
    let w = LzwCodec::default();
    assert!(w.decode(&[97, 9999]).is_err() && w.decode(&[300]).is_err());
    assert!(w.decode_bytes(&[1]).is_err());
    let z = Lz77Codec::default();
    let far = Lz77Token::Reference {
        distance: 1,
        length: 1,
    };
    assert!(z.decode(&[far]).is_err() && z.decode_bytes(&[0x80, 1]).is_err());
    let huge = Lz77Token::Reference {
        distance: 1,
        length: usize::MAX,
    };
    assert_eq!(
        z.decode(&[Lz77Token::Literal(1), huge]),
        Err(CodecError::TooLong)
    );
    assert!(BwtTransform::inverse(b"ab", 2).is_err());
    assert!(RleCodec::decode(&[1]).is_err());
    assert!(DeltaCodec::decode(&[i16::MAX, i16::MAX]).is_err());
    assert!(DeltaCodec::decode_zigzag(&[0x80], 1).is_err());
    assert!(DeltaCodec::decode_zigzag(&[0], usize::MAX).is_err());
    assert_eq!(BwtTransform::forward(&vec![7; 200_000]).0.len(), 200_000);
}

#[test]
fn huffman_codes_are_the_same_every_time() {
    let data: Vec<u8> = (0..=255).collect();
    let a = HuffmanCoder::from_data(&data);
    for _ in 0..20 {
        assert_eq!(a.codes(), HuffmanCoder::from_data(&data).codes());
    }
}
