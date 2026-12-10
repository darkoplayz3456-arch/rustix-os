//! Rustix — a tiny operating system kernel written in Rust.
//!
//! Phrase 08/20: "An operating system that ignores its keyboard hears
//! nothing."
//! PS/2 scancodes are queued by the IRQ handler and decoded into real
//! characters — the kernel echoes what you type.

#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(rustix::test_runner)]
#![reexport_test_harness_main = "test_main"]

use bootloader::{BootInfo, entry_point};
use core::panic::PanicInfo;
use pc_keyboard::{DecodedKey, HandleControl, Keyboard, ScancodeSet1, layouts};
use rustix::print;
use rustix::println;
use rustix::serial_println;
use x86_64::instructions::hlt;

entry_point!(kernel_main);

fn kernel_main(_boot_info: &'static BootInfo) -> ! {
    rustix::init();
    serial_println!("Rustix v0.0.8 (phrase 08/20) boot log");
    serial_println!("phrase: \"An operating system that ignores its keyboard hears nothing.\"");
    rustix::vga::clear_screen(rustix::vga::Color::Black, rustix::vga::Color::Black);
    println!("Rustix v0.0.8 (phrase 08/20)");
    println!("\"An operating system that ignores its keyboard hears nothing.\"");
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
