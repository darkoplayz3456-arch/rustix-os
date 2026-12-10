//! Rustix — a tiny operating system kernel written in Rust.
//!
//! Phrase 18/20: "Graceful exits are part of the contract."
//! reboot (8042), poweroff (QEMU/Bochs ACPI ports), halt, red panic screen.

#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(rustix::test_runner)]
#![reexport_test_harness_main = "test_main"]

extern crate alloc;

use alloc::boxed::Box;
use bootloader::{BootInfo, entry_point};
use core::panic::PanicInfo;
use rustix::println;
use rustix::serial_println;
use x86_64::instructions::hlt;

entry_point!(kernel_main);

fn kernel_main(boot_info: &'static BootInfo) -> ! {
    rustix::init();
    unsafe { rustix::mem::record_memory_map(boot_info) };
    unsafe { rustix::heap::init_from_boot_info(boot_info) }.expect("heap initialization failed");
    rustix::proc::init();
    serial_println!("Rustix v{} (phrase 17/20) boot log", rustix::VERSION);
    serial_println!("phrase: \"A kernel should know its own machine.\"");
    serial_println!(
        "booted at {} UTC",
        rustix::rtc::datetime().as_string()
    );
    rustix::vga::clear_screen(rustix::vga::Color::Black, rustix::vga::Color::Black);
    println!("Rustix v{} (phrase 17/20)", rustix::VERSION);
    println!("\"Graceful exits are part of the contract.\"");
    println!();
    println!("Heap online (512 KiB, free-list allocator).");
    let (_, free_before) = rustix::heap::stats();
    let big = Box::new([0u8; 16384]);
    let (_, free_during) = rustix::heap::stats();
    drop(big);
    let (_, free_after) = rustix::heap::stats();
    println!(
        "Allocated 16 KiB and dropped it: free {} -> {} -> {} bytes.",
        free_before, free_during, free_after
    );
    println!();
    println!("Shell online - try 'rustfetch', 'ps', 'mkdir docs' or 'help'.");
    println!();

    #[cfg(test)]
    test_main();

    let mut shell = rustix::shell::Shell::new();
    shell.show_prompt();
    loop {
        match rustix::input::pop_scancode() {
            Some(scancode) => shell.process_scancode(scancode),
            None => hlt(),
        }
    }
}

/// This function is called on panic: full-screen red, then halt.
#[cfg(not(test))]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    rustix::vga::panic_screen(&alloc::format!("{}", info));
    rustix::hlt_loop();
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
