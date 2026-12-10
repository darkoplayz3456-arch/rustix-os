//! Phrase 08/20: "An operating system that ignores its keyboard hears
//! nothing."
//!
//! The keyboard interrupt handler pushes scancodes into a fixed-size ring
//! buffer (const-built, no heap needed); the rest of the kernel pops from
//! it and decodes keys with the pc-keyboard state machine.

use spin::Mutex;
use x86_64::instructions::interrupts;

/// Ring buffer capacity: enough to survive brief bursts of typing.
const QUEUE_SIZE: usize = 100;

/// A fixed-size FIFO for scancodes, built with `const fn` so the interrupt
/// handler can use it before the heap exists.
pub struct ScancodeBuffer {
    buf: [u8; QUEUE_SIZE],
    head: usize,
    len: usize,
}

impl ScancodeBuffer {
    pub const fn new() -> Self {
        ScancodeBuffer {
            buf: [0; QUEUE_SIZE],
            head: 0,
            len: 0,
        }
    }

    /// Pushes a scancode; returns false if the buffer is full (dropped).
    fn push(&mut self, scancode: u8) -> bool {
        if self.len == QUEUE_SIZE {
            return false;
        }
        let tail = (self.head + self.len) % QUEUE_SIZE;
        self.buf[tail] = scancode;
        self.len += 1;
        true
    }

    /// Pops the oldest scancode, if any.
    fn pop(&mut self) -> Option<u8> {
        if self.len == 0 {
            return None;
        }
        let scancode = self.buf[self.head];
        self.head = (self.head + 1) % QUEUE_SIZE;
        self.len -= 1;
        Some(scancode)
    }
}

/// The global scancode queue, written by the keyboard IRQ handler.
static SCANCODE_QUEUE: Mutex<ScancodeBuffer> = Mutex::new(ScancodeBuffer::new());

/// Called by the keyboard interrupt handler. Must not block or allocate.
pub fn add_scancode(scancode: u8) {
    let mut queue = SCANCODE_QUEUE.lock();
    if queue.push(scancode) {
        // delivered; the next poll will pick it up
    } else {
        crate::serial_println!("WARNING: scancode queue full; dropping keyboard input");
    }
}

/// Pops one scancode, interrupt-safe (the handler cannot preempt us while
/// we hold the lock, because interrupts are masked around the critical
/// section).
pub fn pop_scancode() -> Option<u8> {
    interrupts::without_interrupts(|| SCANCODE_QUEUE.lock().pop())
}

#[test_case]
fn test_scancode_ring_buffer() {
    let mut buf = ScancodeBuffer::new();
    assert_eq!(buf.pop(), None);
    assert!(buf.push(1));
    assert!(buf.push(2));
    assert_eq!(buf.pop(), Some(1));
    assert_eq!(buf.pop(), Some(2));
    // fill to capacity, then verify overflow is rejected, not corrupted
    for i in 0..QUEUE_SIZE {
        assert!(buf.push(i as u8));
    }
    assert!(!buf.push(0xff));
    assert_eq!(buf.pop(), Some(0));
    assert!(buf.push(0xaa));
}
