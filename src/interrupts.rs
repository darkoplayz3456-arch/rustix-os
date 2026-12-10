//! Phrase 05/20 (part two): the Interrupt Descriptor Table.
//!
//! CPU exceptions now land in real handlers instead of triple-faulting the
//! machine: breakpoints are logged, double faults get their own stack.

use crate::{gdt, println};
use lazy_static::lazy_static;
use x86_64::structures::idt::{InterruptDescriptorTable, InterruptStackFrame};

lazy_static! {
    /// The kernel IDT. Handlers are registered lazily, once, on first boot.
    static ref IDT: InterruptDescriptorTable = {
        let mut idt = InterruptDescriptorTable::new();
        idt.breakpoint.set_handler_fn(breakpoint_handler);
        unsafe {
            idt.double_fault
                .set_handler_fn(double_fault_handler)
                .set_stack_index(gdt::DOUBLE_FAULT_IST_INDEX);
        }
        idt
    };
}

/// Loads the IDT into the CPU.
pub fn init_idt() {
    IDT.load();
}

/// A breakpoint (`int3`) is a debugging aid, not a crash.
extern "x86-interrupt" fn breakpoint_handler(stack_frame: InterruptStackFrame) {
    println!("EXCEPTION: BREAKPOINT\n{:#?}", stack_frame);
}

/// A double fault means the fault handler itself faulted; the kernel cannot
/// continue, but it reports clearly instead of resetting the machine.
extern "x86-interrupt" fn double_fault_handler(
    stack_frame: InterruptStackFrame,
    _error_code: u64,
) -> ! {
    panic!("EXCEPTION: DOUBLE FAULT\n{:#?}", stack_frame);
}

#[test_case]
fn test_breakpoint_exception() {
    // invoke a breakpoint exception; returning from it proves the IDT works
    x86_64::instructions::interrupts::int3();
}
