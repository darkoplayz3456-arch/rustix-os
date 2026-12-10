//! Rustix — a tiny operating system kernel written in Rust.
//!
//! Phrase 09/20: "A heap turns memory into possibility."
//! Paging init, frame allocator, and a bump-allocated heap: `Box`, `Vec`
//! and friends now work inside the kernel.

#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(rustix::test_runner)]
#![reexport_test_harness_main = "test_main"]

extern crate alloc;

use alloc::{boxed::Box, vec::Vec};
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
    serial_println!("Rustix v0.0.9 (phrase 09/20) boot log");
    serial_println!("phrase: \"A heap turns memory into possibility.\"");
    rustix::vga::clear_screen(rustix::vga::Color::Black, rustix::vga::Color::Black);
    println!("Rustix v0.0.9 (phrase 09/20)");
    println!("\"A heap turns memory into possibility.\"");
    println!();
    println!("Heap online (512 KiB, bump allocator). Box and Vec work now:");
    let heap_box = Box::new(41.5);
    let mut heap_vec = Vec::new();
    heap_vec.push(1);
    heap_vec.push(2);
    heap_vec.push(3);
    println!("Box on the heap: {:?}, Vec on the heap: {:?}", heap_box, heap_vec);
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
