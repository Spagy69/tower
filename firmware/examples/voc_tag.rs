//! voc_tag: log the VOC Tag's eCO2 and TVOC once a second, and keep its baseline in EEPROM.
//!
//! The SGP30 measures once a second at a regular interval: a `Ticker`, so the interval does not
//! grow by the measurement's 12 ms. For 15 s after `iaq_init` the part answers a fixed 400 ppm
//! and 0 ppb, logged as `warming up`. Three answers missing in a row are taken as a reset of the
//! part, which is then started again.
//!
//! The baseline is what the part has learnt of clean air, and it is lost with its power. This
//! example keeps it: read from EEPROM and written to the part after `iaq_init`, then read from
//! the part and saved once an hour. With no baseline to restore, the first is saved after 12 h,
//! as Sensirion asks: a younger one is not learnt yet.
//!
//! Limitation: a saved baseline older than a week should be dropped (Sensirion), but the Core
//! Module has no wall clock (its RTC starts at zero on every boot), so the age is not known and
//! a board powered off for longer restores a stale baseline. An app with real time keeps the
//! time of saving with the baseline and drops it when it is too old.
//!
//!   just flash example voc_tag     (then: tower logs)

#![no_std]
#![no_main]

use embassy_time::{Duration, Instant, Ticker, Timer};
use log::{error, info, warn};
use tower::i2c::{I2cBus, RawI2c};
use tower::sgp30::{self, Baseline, Error, Sgp30};
use tower::storage::{NS_APP, Scoped};
use tower::{app, board::Board};

/// The baseline in the app's EEPROM namespace: CO2eq then TVOC, each `u16` little-endian.
const KEY_BASELINE: u8 = 0x20;
/// Seconds after `iaq_init` with the part's fixed answers.
const WARM_UP_S: u32 = 15;
/// Seconds between two saves of the baseline.
const SAVE_EVERY_S: u32 = 3600;
/// Seconds the part learns before its first baseline may be saved.
const LEARN_S: u32 = 12 * 3600;
/// Missing answers in a row after which the part is started again.
const MISSES_TO_RESTART: u32 = 3;
/// Waited beyond each command's duration, and the retries of a read the part still refuses
/// (as `tower::climate_module` does).
const MARGIN: Duration = Duration::from_millis(5);
const RETRY: Duration = Duration::from_millis(10);
const RETRIES: usize = 4;

/// The I2C error of the board's bus.
type BusError = embassy_stm32::i2c::Error;

/// Send a command, then sleep until it is done (`ms` and the margin). The bus rests after the
/// write, so the ATSHA204A on it sleeps again.
async fn send(
    bus: I2cBus,
    ms: u64,
    command: impl FnOnce(&mut Sgp30<&mut RawI2c>) -> Result<(), BusError>,
) -> Result<(), BusError> {
    let start = Instant::now();
    let sent = bus.raw(|b| command(&mut Sgp30::new(b)));
    bus.rest().await;
    Timer::at(start + Duration::from_millis(ms) + MARGIN).await;
    sent
}

/// Read the answer to the last command. The part refuses the read (a NACK) while it is still
/// busy: such a read is tried again a little later; a wrong answer is not.
async fn answer<T>(
    bus: I2cBus,
    read: impl Fn(&mut Sgp30<&mut RawI2c>) -> Result<T, Error<BusError>>,
) -> Result<T, Error<BusError>> {
    let mut result = bus.raw(|b| read(&mut Sgp30::new(b)));
    for _ in 1..RETRIES {
        if !matches!(result, Err(Error::Bus(_))) {
            break;
        }
        Timer::after(RETRY).await;
        result = bus.raw(|b| read(&mut Sgp30::new(b)));
    }
    bus.rest().await;
    result
}

/// The baseline saved in EEPROM, if there is one of the right size.
fn load(kv: Scoped) -> Option<Baseline> {
    let mut bytes = [0u8; 4];
    match kv.get_bytes(KEY_BASELINE, &mut bytes) {
        Ok(Some(4)) => Some(Baseline {
            co2eq: u16::from_le_bytes([bytes[0], bytes[1]]),
            tvoc: u16::from_le_bytes([bytes[2], bytes[3]]),
        }),
        Ok(_) => None,
        Err(e) => {
            error!(target: "sgp30", "baseline not loaded: {e}");
            None
        }
    }
}

/// `iaq_init`, then the saved baseline written back. Whether one was restored.
async fn start(bus: I2cBus, kv: Scoped) -> bool {
    if let Err(e) = send(bus, sgp30::INIT_MS, |s| s.init()).await {
        error!(target: "sgp30", "not started (I2C {e:?})");
        return false;
    }
    let Some(baseline) = load(kv) else {
        info!(target: "sgp30", "started, no saved baseline (the first is saved after 12 h)");
        return false;
    };
    match send(bus, sgp30::BASELINE_MS, |s| s.set_baseline(baseline)).await {
        Ok(()) => {
            info!(
                target: "sgp30",
                "started, baseline restored (CO2eq 0x{:04x}, TVOC 0x{:04x})",
                baseline.co2eq, baseline.tvoc
            );
            true
        }
        Err(e) => {
            warn!(target: "sgp30", "started, baseline not restored (I2C {e:?})");
            false
        }
    }
}

/// Read the part's baseline and save it in EEPROM.
async fn save(bus: I2cBus, kv: Scoped) {
    let read = match send(bus, sgp30::BASELINE_MS, |s| s.request_baseline()).await {
        Ok(()) => answer(bus, |s| s.read_baseline()).await,
        Err(e) => Err(Error::Bus(e)),
    };
    let baseline = match read {
        Ok(baseline) => baseline,
        Err(e) => {
            warn!(target: "sgp30", "baseline not read ({e:?})");
            return;
        }
    };
    let [c0, c1] = baseline.co2eq.to_le_bytes();
    let [t0, t1] = baseline.tvoc.to_le_bytes();
    match kv.set_bytes(KEY_BASELINE, &[c0, c1, t0, t1]) {
        Ok(()) => info!(
            target: "sgp30",
            "baseline saved (CO2eq 0x{:04x}, TVOC 0x{:04x})",
            baseline.co2eq, baseline.tvoc
        ),
        Err(e) => error!(target: "sgp30", "baseline not saved: {e}"),
    }
}

async fn run(b: Board) {
    let bus = I2cBus::share(b.tmp112.release());
    let kv = b.kv.scope(NS_APP);

    // The feature set tells an SGP30 from no part, or from another part at 0x58.
    let found = match send(bus, sgp30::FEATURE_SET_MS, |s| s.request_feature_set()).await {
        Ok(()) => answer(bus, |s| s.read_feature_set()).await,
        Err(e) => Err(Error::Bus(e)),
    };
    match found {
        Ok(set) => info!(target: "sgp30", "found, feature set 0x{set:04x}"),
        Err(Error::Bus(_)) => {
            error!(target: "sgp30", "no answer at 0x58 (is the VOC Tag plugged in?)");
            return;
        }
        Err(Error::Data(e)) => {
            error!(target: "sgp30", "the part at 0x58 is not an SGP30: {e}");
            return;
        }
    }

    let mut restored = start(bus, kv).await;
    let mut seconds: u32 = 0; // since iaq_init
    let mut misses: u32 = 0;
    let mut ticker = Ticker::every(Duration::from_secs(1));
    loop {
        ticker.next().await;
        seconds += 1;

        let air = match send(bus, sgp30::MEASURE_MS, |s| s.trigger()).await {
            Ok(()) => answer(bus, |s| s.read()).await,
            Err(e) => Err(Error::Bus(e)),
        };
        match air {
            Ok(air) => {
                misses = 0;
                let note = if seconds <= WARM_UP_S { " (warming up)" } else { "" };
                info!(target: "sgp30", "eCO2 {} ppm, TVOC {} ppb{note}", air.co2eq_ppm, air.tvoc_ppb);
            }
            Err(Error::Data(e)) => warn!(target: "sgp30", "measurement refused: {e}"),
            Err(Error::Bus(_)) => {
                misses += 1;
                warn!(target: "sgp30", "no answer ({misses} in a row)");
                if misses >= MISSES_TO_RESTART {
                    warn!(target: "sgp30", "taken as reset, starting again");
                    restored = start(bus, kv).await;
                    seconds = 0;
                    misses = 0;
                }
            }
        }

        if seconds > 0 && seconds.is_multiple_of(SAVE_EVERY_S) && (restored || seconds >= LEARN_S) {
            save(bus, kv).await;
        }
    }
}

app!(run);
