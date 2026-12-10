//! Phrase 07/20: "Time begins when the first timer interrupt fires."
//! (07) The 8259 PICs are remapped, the PIT timer is enabled, and every
//! tick is counted — the kernel has a heartbeat and can measure uptime.

use crate::{gdt, hlt_loop, println};
use core::sync::atomic::{AtomicU64, Ordering};
use lazy_static::lazy_static;
use pic8259::ChainedPics;
use x86_64::structures::idt::{
    InterruptDescriptorTable, InterruptStackFrame, PageFaultErrorCode,
};

pub const PIC_1_OFFSET: u8 = 32;
pub const PIC_2_OFFSET: u8 = PIC_1_OFFSET + 8;

/// IRQ lines as IDT vectors after remapping (Timer = 32, Keyboard = 33,
/// Mouse = 44).
#[derive(Debug, Clone, Copy)]
#[repr(u8)]
pub enum InterruptIndex {
    Timer = PIC_1_OFFSET,
    Keyboard,
    Mouse = PIC_1_OFFSET + 12,
}

impl InterruptIndex {
    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

/// The two cascaded 8259 PICs, remapped to vectors 32-47.
pub static PICS: spin::Mutex<ChainedPics> =
    spin::Mutex::new(unsafe { ChainedPics::new(PIC_1_OFFSET, PIC_2_OFFSET) });

/// Total timer interrupts since boot. The PIT runs at its BIOS default
/// frequency of about 18.2065 Hz.
static TIMER_TICKS: AtomicU64 = AtomicU64::new(0);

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
        idt[InterruptIndex::Timer.as_u8()].set_handler_fn(timer_interrupt_handler);
        idt[InterruptIndex::Keyboard.as_u8()].set_handler_fn(keyboard_interrupt_handler);
        idt[InterruptIndex::Mouse.as_u8()].set_handler_fn(mouse_interrupt_handler);
        idt
    };
}

/// Loads the IDT into the CPU.
pub fn init_idt() {
    IDT.load();
}

/// Number of timer ticks since boot.
pub fn ticks() -> u64 {
    TIMER_TICKS.load(Ordering::Relaxed)
}

/// Approximate PIT frequency (Hz) set by the BIOS: 1.193182 MHz / 65536.
pub const TICKS_PER_SECOND: f64 = 18.2065;

/// Sleeps for at least `ms` milliseconds by halting between timer ticks
/// (real power saving while waiting). Pure integer math: the PIT runs at
/// 18.2065 Hz, i.e. 182065 ticks per 10_000 seconds.
pub fn sleep_ms(ms: u64) {
    let target = ticks() + (ms.saturating_mul(182065) / 10_000_000).max(1);
    while ticks() < target {
        x86_64::instructions::hlt();
    }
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

/// Every timer tick is counted and accounted to running processes;
/// end-of-interrupt is sent back to the PIC so the next can arrive.
extern "x86-interrupt" fn timer_interrupt_handler(_stack_frame: InterruptStackFrame) {
    TIMER_TICKS.fetch_add(1, Ordering::Relaxed);
    crate::proc::scheduler_tick();
    unsafe {
        PICS.lock()
            .notify_end_of_interrupt(InterruptIndex::Timer.as_u8());
    }
}

/// Reads the scancode from the PS/2 controller and queues it for the rest
/// of the kernel; decoding happens outside interrupt context.
extern "x86-interrupt" fn keyboard_interrupt_handler(_stack_frame: InterruptStackFrame) {
    use x86_64::instructions::port::Port;

    let mut port = Port::new(0x60);
    let scancode: u8 = unsafe { port.read() };
    crate::input::add_scancode(scancode);

    unsafe {
        PICS.lock()
            .notify_end_of_interrupt(InterruptIndex::Keyboard.as_u8());
    }
}

/// Reads one byte of a PS/2 mouse packet from the auxiliary port.
extern "x86-interrupt" fn mouse_interrupt_handler(_stack_frame: InterruptStackFrame) {
    use x86_64::instructions::port::Port;

    let mut port = Port::new(0x60);
    let byte: u8 = unsafe { port.read() };
    crate::mouse::on_byte(byte);

    unsafe {
        PICS.lock()
            .notify_end_of_interrupt(InterruptIndex::Mouse.as_u8());
    }
}

#[test_case]
fn test_breakpoint_exception() {
    // invoke a breakpoint exception; returning from it proves the IDT works
    x86_64::instructions::interrupts::int3();
}

#[test_case]
fn test_timer_ticks_advance() {
    // wait (sleeping between interrupts) until at least one timer tick lands
    let start = ticks();
    for _ in 0..10_000_000 {
        x86_64::instructions::hlt();
        if ticks() > start {
            return;
        }
    }
    panic!("timer did not tick");
}

#[test_case]
fn test_sleep_ms_advances_ticks() {
    let before = ticks();
    sleep_ms(120); // ~2-3 ticks at 18.2 Hz
    let after = ticks();
    assert!(after > before, "sleep must span at least one timer tick");
}
