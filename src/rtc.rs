//! Phrase 16/20: "A kernel should know what time it is."
//!
//! Reads the CMOS/RTC clock (ports 0x70/0x71): wall-clock date and time,
//! handling BCD encoding and 12-hour mode, and re-reading until the value
//! is stable so a mid-update readout can't tear.

use x86_64::instructions::port::Port;

/// A wall-clock reading from the RTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl DateTime {
    /// Formatted as `YYYY-MM-DD HH:MM:SS`.
    pub fn as_string(&self) -> alloc::string::String {
        alloc::format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            self.year,
            self.month,
            self.day,
            self.hour,
            self.minute,
            self.second
        )
    }
}

/// Reads one CMOS register through ports 0x70/0x71.
fn read_register(reg: u8) -> u8 {
    unsafe {
        let mut select = Port::new(0x70);
        let mut data = Port::new(0x71);
        select.write(reg);
        data.read()
    }
}

fn bcd_to_binary(value: u8) -> u8 {
    (value & 0x0f) + ((value / 0x10) * 10)
}

/// Reads the RTC until two consecutive readings agree, so the clock
/// cannot be caught mid-update.
pub fn datetime() -> DateTime {
    let mut last = read_once();
    loop {
        let next = read_once();
        if next == last {
            return next;
        }
        last = next;
    }
}

fn read_once() -> DateTime {
    // wait for the update-in-progress flag to clear
    while read_register(0x0A) & 0x80 != 0 {}

    let mut second = read_register(0x00);
    let mut minute = read_register(0x02);
    let mut hour = read_register(0x04);
    let mut day = read_register(0x07);
    let mut month = read_register(0x08);
    let mut year = read_register(0x09);
    let mut century = read_register(0x32);
    let status_b = read_register(0x0B);

    let is_bcd = status_b & 0x04 == 0;
    let is_24h = status_b & 0x02 != 0;

    if is_bcd {
        second = bcd_to_binary(second);
        minute = bcd_to_binary(minute);
        hour = bcd_to_binary(hour & 0x7f);
        day = bcd_to_binary(day);
        month = bcd_to_binary(month);
        year = bcd_to_binary(year);
        century = if century != 0 { bcd_to_binary(century) } else { 0 };
    }

    if !is_24h {
        let pm = hour & 0x80 != 0;
        hour %= 12;
        if pm {
            hour += 12;
        }
    }

    let full_year = if century != 0 {
        (century as u16) * 100 + year as u16
    } else {
        2000u16 + year as u16
    };

    DateTime {
        year: full_year,
        month,
        day,
        hour,
        minute,
        second,
    }
}

#[test_case]
fn test_rtc_clock_is_sane() {
    // the VM clock is synced to the host; a reading before ~2024 means
    // the BCD/century decoding is broken
    let dt = datetime();
    assert!(dt.year >= 2024, "implausible year: {}", dt.year);
    assert!((1..=12).contains(&dt.month), "implausible month: {}", dt.month);
    assert!((1..=31).contains(&dt.day), "implausible day: {}", dt.day);
    assert!(dt.hour < 24 && dt.minute < 60 && dt.second < 60);
}
