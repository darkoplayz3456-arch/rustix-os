//! Phrase 24/31: "Every device announces itself on the PCI bus."
//!
//! Walks the PCI configuration space through ports 0xCF8/0xCFC and lists
//! every device that answers with a real vendor ID: bus, device, function,
//! vendor/device IDs and the class the hardware claims for itself.
//! Read-only: real hardware enumeration, no side effects.

use alloc::vec::Vec;
use x86_64::instructions::port::Port;

/// One device found on the bus.
#[derive(Debug, Clone, Copy)]
pub struct Device {
    pub bus: u8,
    pub device: u8,
    pub function: u8,
    pub vendor_id: u16,
    pub device_id: u16,
    pub class_code: u8,
    pub subclass: u8,
}

impl Device {
    /// Human-readable class name for common PCI class codes.
    pub fn class_name(&self) -> &'static str {
        match self.class_code {
            0x00 => "unclassified",
            0x01 => "mass storage",
            0x02 => "network",
            0x03 => "display",
            0x04 => "multimedia",
            0x05 => "memory controller",
            0x06 => "bridge",
            0x07 => "communication",
            0x08 => "generic system peripheral",
            0x09 => "input device",
            0x0A => "docking station",
            0x0B => "processor",
            0x0C => "serial bus controller",
            0xFF => "unassigned",
            _ => "other",
        }
    }

    /// Canonical PCI address, like `00:02.0`.
    pub fn address(&self) -> alloc::string::String {
        alloc::format!(
            "{:02x}:{:02x}.{}",
            self.bus,
            self.device,
            self.function
        )
    }
}

/// Reads one 32-bit word of PCI configuration space.
fn read_config(bus: u8, device: u8, function: u8, offset: u8) -> u32 {
    let address = 0x8000_0000
        | ((bus as u32) << 16)
        | ((device as u32) << 11)
        | ((function as u32) << 8)
        | ((offset & 0xFC) as u32);
    unsafe {
        let mut ctrl = Port::new(0xCF8);
        let mut data = Port::new(0xCFC);
        ctrl.write(address);
        data.read()
    }
}

/// Scans bus 0 (QEMU's default machine hangs every device there) and
/// returns every device whose vendor ID is not the all-ones sentinel.
pub fn scan() -> Vec<Device> {
    let mut found = Vec::new();
    for device in 0..32 {
        for function in 0..8 {
            let vendor = read_config(0, device, function, 0x00) & 0xFFFF;
            if vendor == 0xFFFF {
                continue;
            }
            let ids = read_config(0, device, function, 0x00);
            let class_word = read_config(0, device, function, 0x08);
            found.push(Device {
                bus: 0,
                device,
                function,
                vendor_id: (ids & 0xFFFF) as u16,
                device_id: (ids >> 16) as u16,
                class_code: ((class_word >> 24) & 0xFF) as u8,
                subclass: ((class_word >> 16) & 0xFF) as u8,
            });
        }
    }
    found
}

#[test_case]
fn test_pci_finds_devices() {
    // QEMU's i440fx machine always presents at least an ISA bridge and
    // the VGA device; a scan finding nothing means the config-space
    // access is broken.
    let devices = scan();
    assert!(!devices.is_empty(), "PCI scan found no devices");
    assert!(
        devices.iter().any(|d| d.class_code == 0x03 || d.class_code == 0x06),
        "expected at least a display or bridge device"
    );
}
