//! Phrase 09/20: "A heap turns memory into possibility."
//!
//! The kernel heap: a fixed virtual region (512 KiB) mapped onto frames
//! from the bootloader memory map, served by a bump allocator for now.
//! `Box`, `Vec`, `BTreeMap` and friends become usable kernel-side.

use crate::mem;
use x86_64::{
    VirtAddr,
    structures::paging::{
        FrameAllocator, Mapper, Page, PageTableFlags, Size4KiB, mapper::MapToError,
    },
};

pub mod bump;
pub mod linked_list;

/// Virtual start address of the kernel heap (chosen well away from
/// everything the bootloader maps).
pub const HEAP_START: usize = 0x_4444_4444_0000;
/// Size of the kernel heap: 512 KiB.
pub const HEAP_SIZE: usize = 512 * 1024;

/// The global allocator: a free-list allocator that reuses freed memory.
#[global_allocator]
static ALLOCATOR: Locked<linked_list::LinkedListAllocator> =
    Locked::new(linked_list::LinkedListAllocator::new());

/// Returns (heap_size, free_bytes) so commands like `free` can report it.
pub fn stats() -> (usize, usize) {
    let free = ALLOCATOR.lock().free_bytes();
    (HEAP_SIZE, free)
}

/// Maps all heap pages and hands the region to the allocator.
pub fn init_heap(
    mapper: &mut impl Mapper<Size4KiB>,
    frame_allocator: &mut impl FrameAllocator<Size4KiB>,
) -> Result<(), MapToError<Size4KiB>> {
    let page_range = {
        let heap_start = VirtAddr::new(HEAP_START as u64);
        let heap_end = heap_start + HEAP_SIZE as u64 - 1u64;
        let heap_start_page = Page::containing_address(heap_start);
        let heap_end_page = Page::containing_address(heap_end);
        Page::range_inclusive(heap_start_page, heap_end_page)
    };

    for page in page_range {
        let frame = frame_allocator
            .allocate_frame()
            .ok_or(MapToError::FrameAllocationFailed)?;
        let flags = PageTableFlags::PRESENT | PageTableFlags::WRITABLE;
        unsafe { mapper.map_to(page, frame, flags, frame_allocator)?.flush() };
    }

    unsafe {
        ALLOCATOR.lock().init(HEAP_START, HEAP_SIZE);
    }

    Ok(())
}

/// Convenience wrapper used by the kernel entry point: builds the mapper
/// and frame allocator from the boot info, then initializes the heap.
///
/// # Safety
/// Must be called exactly once, from the boot entry point.
pub unsafe fn init_from_boot_info(
    boot_info: &'static bootloader::BootInfo,
) -> Result<(), MapToError<Size4KiB>> {
    use x86_64::VirtAddr as V;
    let phys_mem_offset = V::new(boot_info.physical_memory_offset);
    let mut mapper = unsafe { mem::init(phys_mem_offset) };
    let mut frame_allocator = unsafe { mem::BootInfoFrameAllocator::init(&boot_info.memory_map) };
    init_heap(&mut mapper, &mut frame_allocator)
}

/// A wrapper around spin::Mutex to permit trait implementations.
pub struct Locked<A> {
    inner: spin::Mutex<A>,
}

impl<A> Locked<A> {
    pub const fn new(inner: A) -> Self {
        Locked {
            inner: spin::Mutex::new(inner),
        }
    }

    pub fn lock(&self) -> spin::MutexGuard<'_, A> {
        self.inner.lock()
    }
}

/// Align the given address `addr` upwards to alignment `align`.
///
/// Requires that `align` is a power of two.
pub fn align_up(addr: usize, align: usize) -> usize {
    (addr + align - 1) & !(align - 1)
}

#[test_case]
fn test_heap_allocation() {
    use alloc::vec::Vec;
    // allocate a lot; the allocator must hand out sequential memory
    let mut heap_values = Vec::new();
    for i in 0..500 {
        heap_values.push(i);
    }
    assert_eq!(heap_values.len(), 500);
    for (i, value) in heap_values.iter().enumerate() {
        assert_eq!(i as u64, *value);
    }
}

#[test_case]
fn test_heap_deallocation_reclaims_memory() {
    use alloc::boxed::Box;
    let (_, free_before) = stats();
    {
        let _big = Box::new([0u8; 4096]);
        let (_, free_during) = stats();
        assert!(free_during < free_before, "allocation must reduce free bytes");
    } // dropped here -> back on the free list
    let (_, free_after) = stats();
    assert!(free_after >= free_before, "freed memory must be reusable");
}
