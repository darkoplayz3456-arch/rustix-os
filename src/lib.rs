//! The Rustix kernel library: modules shared by the kernel binary and the
//! on-metal test framework.
//!
//! Phrase 04/20: "Unverified software is just hope with a build system."
//! `cargo test` now runs real tests *inside the booted kernel* on QEMU:
//! the test runner reports over serial and exits QEMU with a status code.

#![no_std]
#![cfg_attr(test, no_main)]
#![feature(custom_test_frameworks)]
#![feature(abi_x86_interrupt)]
#![test_runner(crate::test_runner)]
#![reexport_test_harness_main = "test_main"]

pub mod fs;
pub mod gdt;
pub mod heap;
pub mod input;
pub mod interrupts;
pub mod mem;
pub mod power;
pub mod proc;
pub mod rtc;
pub mod serial;
pub mod shell;
pub mod vga;

extern crate alloc;

use core::panic::PanicInfo;

/// Kernel version, bumped with every phrase.
pub const VERSION: &str = "0.0.18";

/// Brings the kernel to a state where CPU exceptions and hardware
/// interrupts are handled: GDT/TSS, IDT, PIC remapping, then enable.
pub fn init() {
    gdt::init();
    interrupts::init_idt();
    unsafe { interrupts::PICS.lock().initialize() };
    x86_64::instructions::interrupts::enable();
}

/// The kernel's idle state: park the CPU until the next interrupt arrives.
pub fn hlt_loop() -> ! {
    loop {
        x86_64::instructions::hlt();
    }
}

/// Anything runnable as a test: prints its own name, then "[ok]" on success.
pub trait Testable {
    fn run(&self);
}

impl<T> Testable for T
where
    T: Fn(),
{
    fn run(&self) {
        crate::serial_print!("{}...\t", core::any::type_name::<T>());
        self();
        crate::serial_println!("[ok]");
    }
}

/// Runs all tests over serial, then exits QEMU with a success code.
pub fn test_runner(tests: &[&dyn Testable]) {
    crate::serial_println!("Running {} tests", tests.len());
    for test in tests {
        test.run();
    }
    exit_qemu(QemuExitCode::Success);
}

/// Panic path for tests: report and exit QEMU with a failure code.
pub fn test_panic_handler(info: &PanicInfo) -> ! {
    crate::serial_println!("[failed]\n");
    crate::serial_println!("Error: {}\n", info);
    exit_qemu(QemuExitCode::Failed);
    hlt_loop();
}

/// Exit codes written to the `isa-debug-exit` QEMU device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum QemuExitCode {
    Success = 0x10,
    Failed = 0x11,
}

/// Exits QEMU through the isa-debug-exit device (requires `-device
/// isa-debug-exit,iobase=0xf4,iosize=0x04`, wired up in Cargo.toml).
pub fn exit_qemu(exit_code: QemuExitCode) {
    use x86_64::instructions::port::Port;

    unsafe {
        let mut port = Port::new(0xf4);
        port.write(exit_code as u32);
    }
}

#[test_case]
fn trivial_assertion() {
    assert_eq!(1, 1);
}

#[cfg(test)]
use bootloader::{BootInfo, entry_point};

// Entry point for `cargo test`: boots the kernel straight into test mode.
#[cfg(test)]
entry_point!(test_kernel_main);

#[cfg(test)]
fn test_kernel_main(boot_info: &'static BootInfo) -> ! {
    init();
    // tests use Box/Vec, so the heap must exist in test runs too
    unsafe { heap::init_from_boot_info(boot_info) }.expect("heap init failed");
    test_main();
    hlt_loop();
}

#[cfg(test)]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    test_panic_handler(info)
}
