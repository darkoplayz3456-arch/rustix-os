//! Rustix — a tiny operating system kernel written in Rust.
//!
//! Phrase 11/20: "An operating system without a shell is a demo, not a
//! home."
//! The keyboard echo becomes a shell: prompt, line editing, dispatch.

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
    unsafe { rustix::heap::init_from_boot_info(boot_info) }.expect("heap initialization failed");
    serial_println!("Rustix v0.0.11 (phrase 11/20) boot log");
    serial_println!("phrase: \"An operating system without a shell is a demo, not a home.\"");
    rustix::vga::clear_screen(rustix::vga::Color::Black, rustix::vga::Color::Black);
    println!("Rustix v0.0.11 (phrase 11/20)");
    println!("\"An operating system without a shell is a demo, not a home.\"");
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
    println!("Shell online. Type a command (commands arrive in phrase 12).");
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

/// This function is called on panic.
#[cfg(not(test))]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    println!("KERNEL PANIC: {}", info);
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
