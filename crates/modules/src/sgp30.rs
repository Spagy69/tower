//! Sensirion SGP30 (the VOC Tag): its commands, the answers to them and the baseline.
//!
//! Written from the datasheet (version 1.0, May 2020). A command is two bytes, MSB first; an
//! answer is 16-bit words, MSB first, each followed by its own CRC-8 (the SHT30's: polynomial
//! 0x31, init 0xFF). Each word's CRC is checked on its own: a word with a bad CRC refuses the
//! whole answer, as half an answer is not a reading.

use crate::Invalid;
use crate::crc::crc8;

/// `sgp30_iaq_init`: starts the air quality algorithm. Send it once after every power-up or
/// reset of the part; for the next 15 s the answers are a fixed 400 ppm and 0 ppb.
pub const IAQ_INIT: [u8; 2] = [0x20, 0x03];
/// `sgp30_measure_iaq`: one air quality measurement. Send it once a second, at a regular
/// interval: the part's baseline compensation counts on it.
pub const MEASURE_IAQ: [u8; 2] = [0x20, 0x08];
/// `sgp30_get_iaq_baseline`: the baseline the part has learnt.
pub const GET_BASELINE: [u8; 2] = [0x20, 0x15];
/// `sgp30_set_iaq_baseline`: restores a baseline read earlier.
pub const SET_BASELINE: [u8; 2] = [0x20, 0x1E];
/// `sgp30_get_feature_set`: the product type and version, to tell an SGP30 on the bus.
pub const GET_FEATURE_SET: [u8; 2] = [0x20, 0x2F];

// The longest each command takes before its answer can be read (the datasheet's table 10, the
// maximum column; the baseline's two match Sensirion's own driver, `embedded-sgp`). The part
// does not answer before then: the caller waits, the driver does not.

/// After `IAQ_INIT`, in milliseconds.
pub const INIT_MS: u64 = 10;
/// After `MEASURE_IAQ`, in milliseconds.
pub const MEASURE_MS: u64 = 12;
/// After `GET_BASELINE` or `SET_BASELINE`, in milliseconds.
pub const BASELINE_MS: u64 = 10;
/// After `GET_FEATURE_SET`, in milliseconds.
pub const FEATURE_SET_MS: u64 = 10;

/// The datasheet's output ranges (its table 2): an answer outside them is not a reading.
const CO2EQ_PPM: core::ops::RangeInclusive<u16> = 400..=60000;
const TVOC_PPB_MAX: u16 = 60000;

/// One air quality reading, in the part's own units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Air {
    /// Equivalent CO2 (eCO2), in parts per million.
    pub co2eq_ppm: u16,
    /// Total volatile organic compounds, in parts per billion.
    pub tvoc_ppb: u16,
}

/// The answer to `MEASURE_IAQ`: `[CO2eq msb, CO2eq lsb, CRC, TVOC msb, TVOC lsb, CRC]`.
pub fn decode_air(answer: &[u8; 6]) -> Result<Air, Invalid> {
    let co2eq_ppm = word(answer[0], answer[1], answer[2])?;
    let tvoc_ppb = word(answer[3], answer[4], answer[5])?;
    if !CO2EQ_PPM.contains(&co2eq_ppm) || tvoc_ppb > TVOC_PPB_MAX {
        return Err(Invalid::Unexpected);
    }
    Ok(Air { co2eq_ppm, tvoc_ppb })
}

/// The baseline of the part's compensation algorithm, what it has learnt of clean air. Read it
/// with `GET_BASELINE`, keep it, and after a power-up or reset restore it with `SET_BASELINE`
/// (after `IAQ_INIT`), so the part does not learn again from nothing. Named fields, as the part
/// sends the two words in one order and takes them in the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Baseline {
    /// The CO2eq signal's baseline (a raw value of the part, not ppm).
    pub co2eq: u16,
    /// The TVOC signal's baseline (a raw value of the part, not ppb).
    pub tvoc: u16,
}

/// The answer to `GET_BASELINE`: `[CO2eq msb, CO2eq lsb, CRC, TVOC msb, TVOC lsb, CRC]`.
pub fn decode_baseline(answer: &[u8; 6]) -> Result<Baseline, Invalid> {
    Ok(Baseline {
        co2eq: word(answer[0], answer[1], answer[2])?,
        tvoc: word(answer[3], answer[4], answer[5])?,
    })
}

/// `SET_BASELINE` with its parameters: `[command, TVOC msb, TVOC lsb, CRC, CO2eq msb, CO2eq lsb,
/// CRC]`. TVOC comes first here, the other order than `GET_BASELINE`'s answer.
pub fn encode_set_baseline(baseline: Baseline) -> [u8; 8] {
    let (t, c) = (baseline.tvoc.to_be_bytes(), baseline.co2eq.to_be_bytes());
    [
        SET_BASELINE[0],
        SET_BASELINE[1],
        t[0],
        t[1],
        crc8(&t, 0xFF),
        c[0],
        c[1],
        crc8(&c, 0xFF),
    ]
}

/// The answer to `GET_FEATURE_SET`: the feature set number, once its product type (the top four
/// bits) says SGP30. Another part answering at the address is `Invalid::Unexpected`.
pub fn decode_feature_set(answer: &[u8; 3]) -> Result<u16, Invalid> {
    let set = word(answer[0], answer[1], answer[2])?;
    if set >> 12 != SGP30_PRODUCT_TYPE {
        return Err(Invalid::Unexpected);
    }
    Ok(set)
}

/// The product type of an SGP30 in its feature set (the datasheet's table 9).
const SGP30_PRODUCT_TYPE: u16 = 0;

/// One word of an answer, once its CRC matches.
fn word(msb: u8, lsb: u8, crc: u8) -> Result<u16, Invalid> {
    if crc8(&[msb, lsb], 0xFF) != crc {
        return Err(Invalid::Crc);
    }
    Ok(u16::from_be_bytes([msb, lsb]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An answer as the part sends it: each word MSB first, followed by its own CRC.
    fn answer(co2eq: u16, tvoc: u16) -> [u8; 6] {
        let (c, t) = (co2eq.to_be_bytes(), tvoc.to_be_bytes());
        [c[0], c[1], crc8(&c, 0xFF), t[0], t[1], crc8(&t, 0xFF)]
    }

    fn air(co2eq_ppm: u16, tvoc_ppb: u16) -> Air {
        Air { co2eq_ppm, tvoc_ppb }
    }

    /// The codes of the datasheet's table 10, sent MSB first.
    #[test]
    fn commands_match_the_datasheet() {
        assert_eq!(u16::from_be_bytes(IAQ_INIT), 0x2003);
        assert_eq!(u16::from_be_bytes(MEASURE_IAQ), 0x2008);
        assert_eq!(u16::from_be_bytes(GET_BASELINE), 0x2015);
        assert_eq!(u16::from_be_bytes(SET_BASELINE), 0x201E);
        assert_eq!(u16::from_be_bytes(GET_FEATURE_SET), 0x202F);
    }

    #[test]
    fn decodes_the_air_quality() {
        // The first answers after iaq_init, byte for byte: 400 ppm (0x0190, CRC 0x4C) and
        // 0 ppb (0x0000, CRC 0x81).
        let warming_up = [0x01, 0x90, 0x4C, 0x00, 0x00, 0x81];
        assert_eq!(decode_air(&warming_up), Ok(air(400, 0)));
        // CO2eq comes first, TVOC second.
        assert_eq!(decode_air(&answer(1234, 567)), Ok(air(1234, 567)));
    }

    /// A flipped bit anywhere, in either word or in either CRC, refuses the whole answer.
    #[test]
    fn checks_the_crc_of_each_word() {
        for byte in 0..6 {
            let mut a = answer(1234, 567);
            a[byte] ^= 0x01;
            assert_eq!(decode_air(&a), Err(Invalid::Crc), "bit flipped in byte {byte}");
        }
    }

    /// The datasheet's ranges: CO2eq 400 to 60000 ppm, TVOC 0 to 60000 ppb.
    #[test]
    fn refuses_values_out_of_range() {
        assert_eq!(decode_air(&answer(399, 0)), Err(Invalid::Unexpected));
        assert_eq!(decode_air(&answer(60001, 0)), Err(Invalid::Unexpected));
        assert_eq!(decode_air(&answer(400, 60001)), Err(Invalid::Unexpected));
        assert_eq!(decode_air(&answer(400, 0)), Ok(air(400, 0)));
        assert_eq!(decode_air(&answer(60000, 60000)), Ok(air(60000, 60000)));
    }

    /// The part answers CO2eq first but takes TVOC first: the set command swaps the words.
    #[test]
    fn baseline_words_are_swapped_on_set() {
        let set = encode_set_baseline(Baseline {
            co2eq: 0x1234,
            tvoc: 0xABCD,
        });
        assert_eq!(set[..2], SET_BASELINE);
        assert_eq!(set[2..4], [0xAB, 0xCD], "TVOC first");
        assert_eq!(set[5..7], [0x12, 0x34], "CO2eq second");
    }

    /// A baseline read and written back unchanged: the set command carries the get answer's
    /// two words, each with its CRC, in the other order.
    #[test]
    fn baseline_round_trip() {
        let got = answer(0x8F2A, 0x9D17);
        let baseline = decode_baseline(&got).unwrap();
        assert_eq!(
            baseline,
            Baseline {
                co2eq: 0x8F2A,
                tvoc: 0x9D17
            }
        );
        let set = encode_set_baseline(baseline);
        assert_eq!(set[2..5], got[3..6], "TVOC and its CRC");
        assert_eq!(set[5..8], got[0..3], "CO2eq and its CRC");
    }

    #[test]
    fn baseline_checks_both_crcs() {
        for byte in 0..6 {
            let mut a = answer(0x8F2A, 0x9D17);
            a[byte] ^= 0x01;
            assert_eq!(
                decode_baseline(&a),
                Err(Invalid::Crc),
                "bit flipped in byte {byte}"
            );
        }
    }

    fn feature_set(word: u16) -> [u8; 3] {
        let w = word.to_be_bytes();
        [w[0], w[1], crc8(&w, 0xFF)]
    }

    /// The top four bits are the product type, 0 for an SGP30 (the datasheet's table 9); the
    /// rest is the version, 0x0022 on the parts the datasheet describes.
    #[test]
    fn feature_set_of_an_sgp30() {
        assert_eq!(decode_feature_set(&feature_set(0x0022)), Ok(0x0022));
        assert_eq!(decode_feature_set(&feature_set(0x1022)), Err(Invalid::Unexpected));
        let mut a = feature_set(0x0022);
        a[2] ^= 0x01;
        assert_eq!(decode_feature_set(&a), Err(Invalid::Crc));
    }
}
