//! Rustix — a tiny operating system kernel written in Rust.
//!
//! Phrase 04/20: "Unverified software is just hope with a build system."
//! The kernel binary now carries a test harness that boots and runs tests
//! on the metal: `cargo test` builds a boot image and runs it in QEMU.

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
    serial_println!("Rustix v0.0.4 (phrase 04/20) boot log");
    serial_println!("phrase: \"Unverified software is just hope with a build system.\"");
    rustix::vga::clear_screen(rustix::vga::Color::Black, rustix::vga::Color::Black);
    println!("Rustix v0.0.4 (phrase 04/20)");
    println!("\"Unverified software is just hope with a build system.\"");
    println!();
    println!("The kernel now tests itself: cargo test boots it in QEMU.");
    println!();
    println!("[ booting into the halt loop; tests run via cargo test ]");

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
