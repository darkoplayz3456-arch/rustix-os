//! Rustix — a tiny operating system kernel written in Rust.
//!
//! Phrase 02/20: "If you can write one byte to a screen, you can write a line."
//! The kernel now has a real VGA text driver with scrolling, wrapping,
//! colors, and `print!` / `println!` macros.

#![no_std]
#![no_main]

mod vga;

use bootloader::{BootInfo, entry_point};
use core::panic::PanicInfo;
use x86_64::instructions::hlt;

entry_point!(kernel_main);

fn kernel_main(_boot_info: &'static BootInfo) -> ! {
    vga::clear_screen(vga::Color::Black, vga::Color::Black);
    println!("Rustix v0.0.2 (phrase 02/20)");
    println!("\"If you can write one byte to a screen, you can write a line.\"");
    println!();
    println!("The VGA writer now scrolls, wraps and colors.");
    println!("A very long line to prove that wrapping works at column 80 and beyond, so here we go with plenty of extra text to push past the edge of the screen width for sure.");
    println!();
    println!("Everything the kernel prints from now on goes through this writer.");
    hlt_loop();
}

/// The kernel's idle state: park the CPU until the next interrupt arrives.
fn hlt_loop() -> ! {
    loop {
        hlt();
    }
}

/// This function is called on panic.
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    println!("KERNEL PANIC: {}", info);
    hlt_loop();
}
