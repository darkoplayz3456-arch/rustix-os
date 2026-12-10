//! Rustix — a tiny operating system kernel written in Rust.
//!
//! Phrase 03/20: "The serial port is the kernel's window into the world."
//! The kernel now logs over COM1: `qemu ... -serial stdio` shows the boot
//! log on the host, making headless runs and CI possible.

#![no_std]
#![no_main]

mod serial;
mod vga;

use bootloader::{BootInfo, entry_point};
use core::panic::PanicInfo;
use x86_64::instructions::hlt;

entry_point!(kernel_main);

fn kernel_main(_boot_info: &'static BootInfo) -> ! {
    sprintln!("Rustix v0.0.3 (phrase 03/20) boot log");
    sprintln!("phrase: \"The serial port is the kernel's window into the world.\"");
    vga::clear_screen(vga::Color::Black, vga::Color::Black);
    println!("Rustix v0.0.3 (phrase 03/20)");
    println!("\"The serial port is the kernel's window into the world.\"");
    println!();
    println!("This banner is mirrored over COM1 - run with -serial stdio to see it.");
    hlt_loop();
}

/// The kernel's idle state: park the CPU until the next interrupt arrives.
fn hlt_loop() -> ! {
    loop {
        hlt();
    }
}

/// This function is called on panic.
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    println!("KERNEL PANIC: {}", info);
    hlt_loop();
}
