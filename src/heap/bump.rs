//! The bump allocator: hands out memory linearly from the heap start.
//!
//! Kept for reference and history: phrase 09 ran on this allocator; the
//! linked-list allocator took over in phrase 10.
//!
//! Deallocation only works when *all* allocations are freed (the pointer
//! rewinds to the heap start); otherwise memory is never reclaimed.

#![allow(dead_code)]

use super::{Locked, align_up};
use alloc::alloc::{GlobalAlloc, Layout};
use core::ptr::NonNull;

pub struct BumpAllocator {
    heap_start: usize,
    heap_end: usize,
    next: usize,
    allocations: usize,
}

impl BumpAllocator {
    /// Creates a new empty bump allocator (ready for `init`).
    pub const fn new() -> Self {
        BumpAllocator {
            heap_start: 0,
            heap_end: 0,
            next: 0,
            allocations: 0,
        }
    }

    /// Initialize the allocator with the given heap bounds.
    ///
    /// This function is unsafe because the caller must guarantee that the
    /// given heap bounds are valid and that the heap is unused. This method
    /// must be called only once.
    pub unsafe fn init(&mut self, heap_start: usize, heap_size: usize) {
        self.heap_start = heap_start;
        self.heap_end = heap_start.checked_add(heap_size).expect("heap overflow");
        self.next = heap_start;
        self.allocations = 0;
    }

    /// Bump-allocates the given layout, or returns `None` when out of memory.
    fn alloc(&mut self, layout: Layout) -> Option<NonNull<u8>> {
        let alloc_start = align_up(self.next, layout.align());
        let alloc_end = alloc_start.checked_add(layout.size())?;
        if alloc_end > self.heap_end {
            None // out of memory
        } else {
            self.next = alloc_end;
            self.allocations += 1;
            Some(NonNull::new(alloc_start as *mut u8).unwrap())
        }
    }

    /// Deallocates by rewinding to the heap start only when *all* previous
    /// allocations are freed; otherwise the memory is simply not reclaimed.
    fn dealloc(&mut self, _ptr: NonNull<u8>, _layout: Layout) {
        self.allocations -= 1;
        if self.allocations == 0 {
            self.next = self.heap_start;
        }
    }
}

unsafe impl GlobalAlloc for Locked<BumpAllocator> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        self.lock().alloc(layout).map_or(core::ptr::null_mut(), |a| a.as_ptr())
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe {
            self.lock().dealloc(NonNull::new_unchecked(ptr), layout)
        }
    }
}
