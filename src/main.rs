//! Rustix — a tiny operating system kernel written in Rust.
//!
//! Phrase 07/20: "Time begins when the first timer interrupt fires."
//! PIC remapped, PIT ticking, and the kernel counts every tick.

#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(rustix::test_runner)]
#![reexport_test_harness_main = "test_main"]

use bootloader::{BootInfo, entry_point};
use core::panic::PanicInfo;
use rustix::println;
use rustix::serial_println;
use x86_64::instructions::hlt;

entry_point!(kernel_main);

fn kernel_main(_boot_info: &'static BootInfo) -> ! {
    rustix::init();
    serial_println!("Rustix v0.0.7 (phrase 07/20) boot log");
    serial_println!("phrase: \"Time begins when the first timer interrupt fires.\"");
    rustix::vga::clear_screen(rustix::vga::Color::Black, rustix::vga::Color::Black);
    println!("Rustix v0.0.7 (phrase 07/20)");
    println!("\"Time begins when the first timer interrupt fires.\"");
    println!();
    println!("PIC remapped; PIT timer interrupt enabled (about 18.2 Hz).");
    let t0 = rustix::interrupts::ticks();
    for _ in 0..1_000_000 {
        x86_64::instructions::hlt();
    }
    println!(
        "Waited a while: {} timer ticks so far.",
        rustix::interrupts::ticks() - t0
    );

    #[cfg(test)]
    test_main();

    hlt_loop();
}

/// The kernel's idle state: park the CPU until the next interrupt arrives.
fn hlt_loop() -> ! {
    loop {
        hlt();
    }
}

/// This function is called on panic.
#[cfg(not(test))]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    println!("KERNEL PANIC: {}", info);
    hlt_loop();
}

#[cfg(test)]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    rustix::test_panic_handler(info)
}

#[test_case]
fn trivial_assertion() {
    assert_eq!(1, 1);
}
