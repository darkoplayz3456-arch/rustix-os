//! Rustix — a tiny operating system kernel written in Rust.
//!
//! Phrase 06/20: "When memory is missing, the kernel must say exactly where."
//! Page faults now print the faulting address (CR2) and error code.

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
    serial_println!("Rustix v0.0.6 (phrase 06/20) boot log");
    serial_println!("phrase: \"When memory is missing, the kernel must say exactly where.\"");
    rustix::vga::clear_screen(rustix::vga::Color::Black, rustix::vga::Color::Black);
    println!("Rustix v0.0.6 (phrase 06/20)");
    println!("\"When memory is missing, the kernel must say exactly where.\"");
    println!();
    println!("Exceptions handled: breakpoint, double fault, page fault.");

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
