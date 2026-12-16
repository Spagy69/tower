//! Sensirion SGP30 air quality sensor driver (the VOC Tag), HAL-independent over
//! [`embedded_hal::i2c::I2c`].
//!
//! The part answers a command only once it is done: every operation is a command written now
//! and an answer read after the command's duration ([`INIT_MS`], [`MEASURE_MS`],
//! [`BASELINE_MS`], [`FEATURE_SET_MS`]); a read before then is refused on the bus (a NACK). The
//! driver never waits, the caller does, so the MCU can sleep meanwhile and the shared bus can
//! rest (see [`I2cBus::rest`](crate::i2c::I2cBus::rest)). The commands and the answers' CRCs
//! and ranges are [`tower_modules::sgp30`]'s.
//!
//! In use: [`init`](Sgp30::init) once after power-up, then [`trigger`](Sgp30::trigger) and
//! [`read`](Sgp30::read) once a second at a regular interval (the part's compensation counts on
//! it); the first 15 s read a fixed 400 ppm and 0 ppb. The baseline the part learns is lost
//! with its power: read it now and then and restore it after the next
//! [`init`](Sgp30::init) with [`set_baseline`](Sgp30::set_baseline).

use embedded_hal::i2c::I2c;
use tower_modules::Invalid;
use tower_modules::sgp30 as codec;

pub use tower_modules::sgp30::{Air, BASELINE_MS, Baseline, FEATURE_SET_MS, INIT_MS, MEASURE_MS};

/// The SGP30's address; the part has no address pin.
pub const ADDR: u8 = 0x58;

/// An answer that could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error<E> {
    /// The bus transfer failed (a NACK while the part is still busy, or no part).
    Bus(E),
    /// The part answered, but a CRC does not match or the answer cannot be the SGP30's.
    Data(Invalid),
}

/// An SGP30 on an I²C bus.
pub struct Sgp30<I2C> {
    i2c: I2C,
}

impl<I2C: I2c> Sgp30<I2C> {
    pub fn new(i2c: I2C) -> Self {
        Self { i2c }
    }

    /// Start the air quality algorithm; measure after [`INIT_MS`]. Once after every power-up
    /// or reset of the part: a second one throws away what the algorithm has learnt.
    pub fn init(&mut self) -> Result<(), I2C::Error> {
        self.i2c.write(ADDR, &codec::IAQ_INIT)
    }

    /// Start a measurement; read it with [`read`](Self::read) after [`MEASURE_MS`].
    pub fn trigger(&mut self) -> Result<(), I2C::Error> {
        self.i2c.write(ADDR, &codec::MEASURE_IAQ)
    }

    /// The measurement started last: eCO2 in ppm and TVOC in ppb.
    pub fn read(&mut self) -> Result<Air, Error<I2C::Error>> {
        let mut answer = [0u8; 6];
        self.i2c.read(ADDR, &mut answer).map_err(Error::Bus)?;
        codec::decode_air(&answer).map_err(Error::Data)
    }

    /// Ask for the baseline; read it with [`read_baseline`](Self::read_baseline) after
    /// [`BASELINE_MS`].
    pub fn request_baseline(&mut self) -> Result<(), I2C::Error> {
        self.i2c.write(ADDR, &codec::GET_BASELINE)
    }

    /// The baseline asked for last.
    pub fn read_baseline(&mut self) -> Result<Baseline, Error<I2C::Error>> {
        let mut answer = [0u8; 6];
        self.i2c.read(ADDR, &mut answer).map_err(Error::Bus)?;
        codec::decode_baseline(&answer).map_err(Error::Data)
    }

    /// Restore a baseline read earlier, after [`init`](Self::init) and its [`INIT_MS`]; the next
    /// command after [`BASELINE_MS`]. Only a baseline the part gave: another value misleads its
    /// compensation.
    pub fn set_baseline(&mut self, baseline: Baseline) -> Result<(), I2C::Error> {
        self.i2c.write(ADDR, &codec::encode_set_baseline(baseline))
    }

    /// Ask for the feature set; read it with [`read_feature_set`](Self::read_feature_set) after
    /// [`FEATURE_SET_MS`].
    pub fn request_feature_set(&mut self) -> Result<(), I2C::Error> {
        self.i2c.write(ADDR, &codec::GET_FEATURE_SET)
    }

    /// The feature set asked for last; an answer that is not an SGP30's is
    /// `Error::Data(Invalid::Unexpected)`, which tells the part from another at the address.
    pub fn read_feature_set(&mut self) -> Result<u16, Error<I2C::Error>> {
        let mut answer = [0u8; 3];
        self.i2c.read(ADDR, &mut answer).map_err(Error::Bus)?;
        codec::decode_feature_set(&answer).map_err(Error::Data)
    }

    /// Release the bus.
    pub fn release(self) -> I2C {
        self.i2c
    }
}
