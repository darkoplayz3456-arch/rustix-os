//! Phrase 22/31: "Randomness is already inside the machine."
//!
//! A xorshift64* generator seeded from the CPU's timestamp counter
//! (RDTSC). Not cryptographic — but real, hardware-seeded randomness,
//! good enough for shell demos, jitter and sampling.

use core::arch::x86_64::_rdtsc;

/// A xorshift64* generator state.
pub struct Rng {
    state: u64,
}

/// The global generator, lazily seeded from RDTSC on first use.
static RNG: spin::Mutex<Option<Rng>> = spin::Mutex::new(None);

/// Seeds a fresh generator from the timestamp counter, mixed so that
/// consecutive boots (and near-simultaneous calls) diverge.
pub fn from_tsc() -> Rng {
    let tsc = unsafe { _rdtsc() };
    let mixed = (tsc ^ (tsc << 21)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    Rng {
        state: mixed | 1, // never zero: xorshift has a zero fixed point
    }
}

impl Rng {
    /// Next raw 64-bit value (xorshift64*).
    pub fn next(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

/// Next 64-bit random number from the global generator.
pub fn next_u64() -> u64 {
    let mut guard = RNG.lock();
    let rng = guard.get_or_insert_with(from_tsc);
    rng.next()
}

/// Random number in `0..max` (uniform enough for demos; no bias police).
///
/// `max` of 0 yields 0 by convention.
pub fn below(max: u64) -> u64 {
    if max == 0 {
        0
    } else {
        next_u64() % max
    }
}

#[test_case]
fn test_rng_stream_is_not_stuck() {
    // xorshift64* never repeats its output on consecutive calls
    let a = next_u64();
    let b = next_u64();
    assert_ne!(a, b, "consecutive xorshift outputs must differ");
}

#[test_case]
fn test_rng_below_stays_in_range() {
    for _ in 0..1000 {
        let v = below(10);
        assert!(v < 10, "below(10) returned {}", v);
    }
    assert_eq!(below(0), 0);
}
