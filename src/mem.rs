//! Phrase 09/20 (part one): paging access.
//!
//! Builds an `OffsetPageTable` over the active page tables using the
//! bootloader's physical-memory mapping, so the kernel can map pages for
//! the heap; and walks the bootloader memory map as a frame allocator.

use bootloader::bootinfo::{MemoryMap, MemoryRegionType};
use spin::Mutex;
use x86_64::{
    PhysAddr, VirtAddr,
    structures::paging::{FrameAllocator, OffsetPageTable, PageTable, PhysFrame, Size4KiB},
};

/// A copy of the bootloader's memory map reference, recorded at boot so
/// `meminfo` can report the machine's RAM layout.
static MEMORY_MAP: Mutex<Option<&'static MemoryMap>> = Mutex::new(None);

/// Records the boot memory map for later reporting.
///
/// # Safety
/// `boot_info` must be the (unique, `'static`) boot info the bootloader
/// handed to the kernel entry point.
pub unsafe fn record_memory_map(boot_info: &'static bootloader::BootInfo) {
    *MEMORY_MAP.lock() = Some(&boot_info.memory_map);
}

/// Short human-readable name for a memory map region type.
fn region_type_name(region_type: &MemoryRegionType) -> &'static str {
    use MemoryRegionType::*;
    match region_type {
        Usable => "usable",
        InUse => "in use",
        Reserved => "reserved",
        AcpiReclaimable => "acpi reclaimable",
        AcpiNvs => "acpi nvs",
        BadMemory => "bad memory",
        Kernel => "kernel",
        PageTable => "page table",
        Bootloader => "bootloader",
        _ => "other",
    }
}

/// Iterates over all recorded memory regions as (start, end, type name).
pub fn regions() -> alloc::vec::Vec<(u64, u64, &'static str)> {
    let map = MEMORY_MAP.lock();
    match map.as_ref() {
        Some(map) => map
            .iter()
            .map(|r| (r.range.start_addr(), r.range.end_addr(), region_type_name(&r.region_type)))
            .collect(),
        None => alloc::vec::Vec::new(),
    }
}

/// Initialize a new OffsetPageTable.
///
/// This function is unsafe because the caller must guarantee that the
/// complete physical memory is mapped to virtual memory at the passed
/// `physical_memory_offset`. This function must be called only once to
/// avoid aliasing `&mut` references (which is undefined behavior).
pub unsafe fn init(physical_memory_offset: VirtAddr) -> OffsetPageTable<'static> {
    unsafe {
        let level_4_table = active_level_4_table(physical_memory_offset);
        OffsetPageTable::new(level_4_table, physical_memory_offset)
    }
}

/// Returns a mutable reference to the active level 4 table.
///
/// See `init` for the caller obligations that make this safe.
unsafe fn active_level_4_table(physical_memory_offset: VirtAddr) -> &'static mut PageTable {
    use x86_64::registers::control::Cr3;

    let (level_4_table_frame, _) = Cr3::read();

    let phys = level_4_table_frame.start_address();
    let virt = physical_memory_offset + phys.as_u64();
    let page_table_ptr: *mut PageTable = virt.as_mut_ptr();

    unsafe { &mut *page_table_ptr }
}

/// A FrameAllocator that returns usable frames from the bootloader's
/// memory map, in the order the map lists them.
pub struct BootInfoFrameAllocator {
    memory_map: &'static MemoryMap,
    next: usize,
}

impl BootInfoFrameAllocator {
    /// Create a FrameAllocator from the passed memory map.
    ///
    /// This function is unsafe because the caller must guarantee that all
    /// frames marked `USABLE` in the map are really unused.
    pub unsafe fn init(memory_map: &'static MemoryMap) -> Self {
        BootInfoFrameAllocator {
            memory_map,
            next: 0,
        }
    }

    /// Iterator over all usable frames in the memory map.
    fn usable_frames(&self) -> impl Iterator<Item = PhysFrame> {
        let regions = self.memory_map.iter();
        let usable_regions = regions.filter(|r| r.region_type == MemoryRegionType::Usable);
        let addr_ranges = usable_regions.map(|r| r.range.start_addr()..r.range.end_addr());
        let frame_addresses = addr_ranges.flat_map(|r| r.step_by(4096));
        frame_addresses.map(|addr| PhysFrame::containing_address(PhysAddr::new(addr)))
    }
}

unsafe impl FrameAllocator<Size4KiB> for BootInfoFrameAllocator {
    fn allocate_frame(&mut self) -> Option<PhysFrame> {
        let frame = self.usable_frames().nth(self.next);
        self.next += 1;
        frame
    }
}
