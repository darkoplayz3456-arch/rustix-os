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

pub mod cpu;
pub mod desktop;
pub mod fs;
pub mod gdt;
pub mod heap;
pub mod input;
pub mod interrupts;
pub mod mem;
pub mod mouse;
pub mod pci;
pub mod power;
pub mod proc;
pub mod rng;
pub mod rtc;
pub mod serial;
pub mod shell;
pub mod theme;
pub mod vga;

extern crate alloc;

use core::panic::PanicInfo;

/// Kernel version, bumped with every phrase.
pub const VERSION: &str = "0.2.4";

/// The phrases this kernel was built with, one per commit, in order.
/// Booting logs them; `phrases` lists them in the shell.
pub const PHRASES: [(&str, &str); 35] = [
    ("01", "Every OS begins as a program that refuses to crash."),
    ("02", "If you can write one byte to a screen, you can write a line."),
    ("03", "The serial port is the kernel's window into the world."),
    ("04", "Unverified software is just hope with a build system."),
    ("05", "A kernel that cannot catch its own faults cannot catch anyone else's."),
    ("06", "When memory is missing, the kernel must say exactly where."),
    ("07", "Time begins when the first timer interrupt fires."),
    ("08", "An operating system that ignores its keyboard hears nothing."),
    ("09", "A heap turns memory into possibility."),
    ("10", "Freed memory should become usable memory."),
    ("11", "An operating system without a shell is a demo, not a home."),
    ("12", "Commands are the verbs of an operating system."),
    ("13", "Files make an operating system a home."),
    ("14", "Data worth writing deserves to be read back."),
    ("15", "Processes give the kernel a heartbeat."),
    ("16", "A kernel should know what time it is."),
    ("17", "A kernel should know its own machine."),
    ("18", "Graceful exits are part of the contract."),
    ("19", "Booting should tell the story of how the machine got there."),
    ("20", "Software is a journey, not a monument."),
    ("21", "A kernel that can wait can schedule."),
    ("22", "Randomness is already inside the machine."),
    ("23", "The kernel should name its CPU."),
    ("24", "Every device announces itself on the PCI bus."),
    ("25", "Configuration belongs in files, not in code."),
    ("26", "A shell that remembers is a shell that respects you."),
    ("27", "Text deserves a real editor."),
    ("28", "A kernel dashboard beats a guessing game."),
    ("29", "Colors are the kernel's first UI toolkit."),
    ("30", "The mouse completes the desk."),
    ("31", "A release is a promise kept."),
    ("32", "The desktop is the home screen: one click to everything."),
    ("33", "Windows that move make the desktop feel alive."),
    ("34", "Apps are the rooms of the home screen."),
    ("35", "A desktop should feel like yours - and remember it."),
];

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
