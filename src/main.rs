//! Rustix — a tiny operating system kernel written in Rust.
//!
//! Phrase 01/20: "Every OS begins as a program that refuses to crash."
//! A bare-bones kernel: it boots, writes one line to the VGA text buffer,
//! and then sleeps in a halt loop. Everything else grows from here.

#![no_std]
#![no_main]

use bootloader::{BootInfo, entry_point};
use core::panic::PanicInfo;
use x86_64::instructions::hlt;

entry_point!(kernel_main);

/// The VGA text-mode buffer lives at physical address 0xb8000: one byte for
/// the ASCII glyph, one byte for the color attribute, per screen character.
const VGA_BUFFER: *mut u8 = 0xb8000 as *mut u8;
const VGA_LIGHT_GREEN: u8 = 0x0a;

fn kernel_main(_boot_info: &'static BootInfo) -> ! {
    write_vga("Rustix v0.0.1 (phrase 01/20): a program that refuses to crash.");
    hlt_loop();
}

/// Writes a string straight into the VGA text buffer, top-left corner.
fn write_vga(text: &str) {
    for (i, byte) in text.bytes().enumerate() {
        unsafe {
            VGA_BUFFER.add(i * 2).write_volatile(byte);
            VGA_BUFFER.add(i * 2 + 1).write_volatile(VGA_LIGHT_GREEN);
        }
    }
}

/// The kernel's idle state: park the CPU until the next interrupt arrives,
/// which saves real power on hardware.
fn hlt_loop() -> ! {
    loop {
        hlt();
    }
}

/// This function is called on panic.
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    write_vga("KERNEL PANIC");
    hlt_loop();
}
