//! Phrase 18/20: "Graceful exits are part of the contract."
//!
//! A kernel should be able to leave politely: `reboot` pulses the 8042
//! keyboard-controller reset line; `poweroff` tries the standard emulator
//! power-down ports (QEMU ACPI, Bochs) and the isa-debug-exit device used
//! by the test framework, then halts as a last resort.

use crate::{hlt_loop, serial_println};
use x86_64::instructions::port::Port;

/// Reboots the machine by pulsing the 8042 reset line (0xFE to port 0x64).
pub fn reboot() -> ! {
    serial_println!("rebooting...");
    unsafe {
        // wait until the input buffer is empty before commanding the 8042
        let mut status = Port::<u8>::new(0x64);
        let mut command = Port::<u8>::new(0x64);
        for _ in 0..100_000 {
            if status.read() & 0x02 == 0 {
                break;
            }
        }
        command.write(0xFE); // 8042 pulse-reset
    }
    // the reset line may take a moment; if we are still here, spin
    hlt_loop()
}

/// Powers the machine down: QEMU ACPI PM1a first, then Bochs, then the
/// isa-debug-exit test device; on hardware without those, halts.
pub fn poweroff() -> ! {
    serial_println!("powering off...");
    unsafe {
        // QEMU (piix4/q35 ACPI): PM1a control S5 at port 0x604
        let mut qemu = Port::<u16>::new(0x604);
        qemu.write(0x2000);
        // Bochs and older QEMU: port 0xB004
        let mut bochs = Port::<u16>::new(0xB004);
        bochs.write(0x2000);
        // the isa-debug-exit device wired for `cargo test` (exit code 0x10)
        crate::exit_qemu(crate::QemuExitCode::Success);
    }
    serial_println!("ACPI poweroff unavailable on this machine; halting instead.");
    hlt_loop()
}

/// Stops the kernel without powering down: parks the CPU forever.
pub fn halt() -> ! {
    serial_println!("halting: all interrupts stay enabled, CPU parked with hlt.");
    hlt_loop()
}
