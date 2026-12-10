//! Rustix — a tiny operating system kernel written in Rust.
//!
//! Phrase 10/20: "Freed memory should become usable memory."
//! A free-list allocator replaces the bump allocator: dropped allocations
//! return to the heap, and the kernel can report its own memory stats.

#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(rustix::test_runner)]
#![reexport_test_harness_main = "test_main"]

extern crate alloc;

use alloc::boxed::Box;
use bootloader::{BootInfo, entry_point};
use core::panic::PanicInfo;
use pc_keyboard::{DecodedKey, HandleControl, Keyboard, ScancodeSet1, layouts};
use rustix::print;
use rustix::println;
use rustix::serial_println;
use x86_64::instructions::hlt;

entry_point!(kernel_main);

fn kernel_main(boot_info: &'static BootInfo) -> ! {
    rustix::init();
    unsafe { rustix::heap::init_from_boot_info(boot_info) }.expect("heap initialization failed");
    serial_println!("Rustix v0.0.10 (phrase 10/20) boot log");
    serial_println!("phrase: \"Freed memory should become usable memory.\"");
    rustix::vga::clear_screen(rustix::vga::Color::Black, rustix::vga::Color::Black);
    println!("Rustix v0.0.10 (phrase 10/20)");
    println!("\"Freed memory should become usable memory.\"");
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
    println!("PS/2 keyboard driver online - type something!");
    println!();

    #[cfg(test)]
    test_main();

    // Decode scancodes from the queue and echo the characters typed.
    let mut keyboard = Keyboard::new(
        ScancodeSet1::new(),
        layouts::Us104Key,
        HandleControl::Ignore,
    );
    loop {
        match rustix::input::pop_scancode() {
            Some(scancode) => {
                if let Ok(Some(key_event)) = keyboard.add_byte(scancode) {
                    if let Some(key) = keyboard.process_keyevent(key_event) {
                        match key {
                            DecodedKey::Unicode(character) => print!("{}", character),
                            DecodedKey::RawKey(_key) => {}
                        }
                    }
                }
            }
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
