//! Phrase 06/20: "When memory is missing, the kernel must say exactly where."
//! (06) Page faults now report the accessed address and error code before
//! halting, instead of dying silently.

use crate::{gdt, hlt_loop, println};
use lazy_static::lazy_static;
use x86_64::structures::idt::{
    InterruptDescriptorTable, InterruptStackFrame, PageFaultErrorCode,
};

lazy_static! {
    /// The kernel IDT. Handlers are registered lazily, once, on first boot.
    static ref IDT: InterruptDescriptorTable = {
        let mut idt = InterruptDescriptorTable::new();
        idt.breakpoint.set_handler_fn(breakpoint_handler);
        idt.page_fault.set_handler_fn(page_fault_handler);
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

/// Page faults print the accessed address (CR2) and the error code, then
/// halt. A future phase can back demand-paged memory onto this handler.
extern "x86-interrupt" fn page_fault_handler(
    stack_frame: InterruptStackFrame,
    error_code: PageFaultErrorCode,
) {
    use x86_64::registers::control::Cr2;

    println!("EXCEPTION: PAGE FAULT");
    println!("Accessed Address: {:?}", Cr2::read());
    println!("Error Code: {:?}", error_code);
    println!("{:#?}", stack_frame);
    hlt_loop();
}

#[test_case]
fn test_breakpoint_exception() {
    // invoke a breakpoint exception; returning from it proves the IDT works
    x86_64::instructions::interrupts::int3();
}
