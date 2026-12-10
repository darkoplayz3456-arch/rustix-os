//! Rustix — a tiny operating system kernel written in Rust.
//!
//! Phrase 19/20: "Booting should tell the story of how the machine got
//! there."
//! The boot log now tells the story: every phrase, in order, over serial;
//! the shell can replay it with `phrases`.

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
    serial_println!("Rustix v{} (phrase 19/20) boot log", rustix::VERSION);
    serial_println!("phrase: \"Booting should tell the story of how the machine got there.\"");
    serial_println!(
        "booted at {} UTC",
        rustix::rtc::datetime().as_string()
    );
    serial_println!("--- how this kernel was built, one phrase per commit ---");
    for (num, text) in rustix::PHRASES {
        serial_println!("[phrase {}] {}", num, text);
    }
    serial_println!("---------------------------------------------------------");
    rustix::vga::clear_screen(rustix::vga::Color::Black, rustix::vga::Color::Black);
    println!("Rustix v{} (phrase 19/20)", rustix::VERSION);
    println!("\"Booting should tell the story of how the machine got there.\"");
    println!();
    println!("  Welcome to Rustix - a tiny operating system in Rust.");
    println!("  Heap online, keyboard live, filesystem mounted, clock ticking.");
    println!("  Type 'help' for commands, 'phrases' for this kernel's story.");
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
