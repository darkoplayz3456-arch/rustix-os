//! Phrase 30/31: "The mouse completes the desk."
//!
//! A PS/2 mouse driver: the 8042 controller is configured to route the
//! auxiliary port to IRQ 12, three-byte packets are accumulated in the
//! interrupt handler and decoded into cursor deltas, and the cursor is
//! mapped onto the 80x25 text grid. Try moving the mouse, then `mouse`.

use spin::Mutex;
use x86_64::instructions::port::Port;
use x86_64::instructions::interrupts;

/// Screen dimensions in text cells (the cursor lives on the text grid).
const SCREEN_W: i16 = 80;
const SCREEN_H: i16 = 25;

/// One decoded PS/2 mouse packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Packet {
    pub dx: i16,
    pub dy: i16,
    pub left: bool,
    pub right: bool,
}

/// Pure packet decoder: byte 0 carries sign+button bits, bytes 1/2 the
/// 9-bit two's-complement deltas.
pub fn decode_packet(bytes: [u8; 3]) -> Packet {
    let flags = bytes[0];
    let x = bytes[1] as i16;
    let y = bytes[2] as i16;
    let dx = if flags & 0x10 != 0 { x - 256 } else { x };
    let dy = if flags & 0x20 != 0 { y - 256 } else { y };
    Packet {
        dx,
        dy,
        left: flags & 0x01 != 0,
        right: flags & 0x02 != 0,
    }
}

/// Partial packet accumulation state (interrupt handler fills this).
struct PacketState {
    bytes: [u8; 3],
    n: usize,
}

/// Cursor position on the text grid + button state.
pub struct MouseState {
    pub x: i16,
    pub y: i16,
    pub left: bool,
    pub right: bool,
}

static PACKET: Mutex<PacketState> = Mutex::new(PacketState { bytes: [0; 3], n: 0 });
static STATE: Mutex<MouseState> = Mutex::new(MouseState {
    x: 40,
    y: 12,
    left: false,
    right: false,
});

/// Called from the mouse IRQ with one raw controller byte.
pub fn on_byte(byte: u8) {
    let mut packet = PACKET.lock();
    if packet.n == 0 {
        // 0xFA is the controller ACK; any byte without bit 3 set is noise
        if byte == 0xFA || byte & 0x08 == 0 {
            return;
        }
    }
    let idx = packet.n;
    packet.bytes[idx] = byte;
    packet.n = idx + 1;
    if idx + 1 == 3 {
        let p = decode_packet(packet.bytes);
        packet.n = 0;
        let mut state = STATE.lock();
        state.x = (state.x + p.dx).clamp(0, SCREEN_W - 1);
        state.y = (state.y - p.dy).clamp(0, SCREEN_H - 1);
        state.left = p.left;
        state.right = p.right;
    }
}

/// Reads a snapshot of the cursor state (interrupt-safe).
pub fn state() -> MouseState {
    interrupts::without_interrupts(|| {
        let s = STATE.lock();
        MouseState {
            x: s.x,
            y: s.y,
            left: s.left,
            right: s.right,
        }
    })
}

/// Waits until the 8042 input buffer is free.
fn wait_write() {
    unsafe {
        let mut status = Port::<u8>::new(0x64);
        for _ in 0..100_000 {
            if status.read() & 0x02 == 0 {
                return;
            }
        }
    }
}

/// Waits until the 8042 output buffer has data.
fn wait_read() {
    unsafe {
        let mut status = Port::<u8>::new(0x64);
        for _ in 0..100_000 {
            if status.read() & 0x01 != 0 {
                return;
            }
        }
    }
}

/// Writes a controller command byte to port 0x64.
fn command(byte: u8) {
    wait_write();
    unsafe { Port::<u8>::new(0x64).write(byte) };
}

/// Writes a data byte to port 0x60.
fn data(byte: u8) {
    wait_write();
    unsafe { Port::<u8>::new(0x60).write(byte) };
}

/// Configures the 8042 for the PS/2 auxiliary (mouse) port: enable the
/// port, turn on IRQ 12 in the command byte, start data reporting.
pub fn init() {
    // drain any stale output bytes first
    unsafe {
        let mut status = Port::<u8>::new(0x64);
        let mut out = Port::<u8>::new(0x60);
        for _ in 0..1000 {
            if status.read() & 0x01 == 0 {
                break;
            }
            out.read();
        }
    }
    command(0xA8); // enable auxiliary port
    command(0x20); // read controller configuration byte
    wait_read();
    let config = unsafe { Port::<u8>::new(0x60).read() };
    let config = (config | 0x03) & !0x20; // IRQ1+IRQ12 on, mouse clock on
    command(0x60); // write controller configuration byte
    data(config);
    command(0xD4); // next byte goes to the mouse, not the keyboard
    data(0xF4); // enable data reporting
}

#[test_case]
fn test_decode_packet_positive() {
    let p = decode_packet([0b0000_1001, 10, 20]);
    assert_eq!(p.dx, 10);
    assert_eq!(p.dy, 20);
    assert!(p.left);
    assert!(!p.right);
}

#[test_case]
fn test_decode_packet_negative_and_buttons() {
    // sign bits set for both axes: deltas are two's-complement 9-bit values
    let p = decode_packet([0b0011_0110, 0xFC, 0x80]);
    assert_eq!(p.dx, -4);
    assert_eq!(p.dy, -128);
    assert!(!p.left);
    assert!(p.right);
}

#[test_case]
fn test_cursor_moves_and_clamps() {
    interrupts::without_interrupts(|| {
        // simulate three packets; cursor stays inside the text grid
        for _ in 0..1000 {
            on_byte(0b0000_1000);
            on_byte(100);
            on_byte(0);
        }
        let s = state();
        assert!((0..=SCREEN_W - 1).contains(&s.x));
        assert!((0..=SCREEN_H - 1).contains(&s.y));
    });
}
