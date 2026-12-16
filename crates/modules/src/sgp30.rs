//! Sensirion SGP30 (the VOC Tag): its commands and the answer to an air quality measurement.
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
}
