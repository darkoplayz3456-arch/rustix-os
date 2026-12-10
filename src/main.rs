//! Rustix — a tiny operating system kernel written in Rust.
//!
//! Phrase 05/20: "A kernel that cannot catch its own faults cannot catch
//! anyone else's."
//! GDT/TSS with a double-fault IST stack, and an IDT with real handlers:
//! breakpoints and double faults no longer reset the machine.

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
    serial_println!("Rustix v0.0.5 (phrase 05/20) boot log");
    serial_println!("phrase: \"A kernel that cannot catch its own faults cannot catch anyone else's.\"");
    rustix::vga::clear_screen(rustix::vga::Color::Black, rustix::vga::Color::Black);
    println!("Rustix v0.0.5 (phrase 05/20)");
    println!("\"A kernel that cannot catch its own faults cannot catch anyone else's.\"");
    println!();
    println!("GDT/TSS loaded; IDT handles breakpoint + double fault.");
    println!("A deliberate int3 was thrown during tests and survived.");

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
