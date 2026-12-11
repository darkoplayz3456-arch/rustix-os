//! Phrase 02/20: "If you can write one byte to a screen, you can write a line."
//!
//! A proper VGA text-mode driver: scrolling, newlines, colors, and
//! `print!` / `println!` macros the whole kernel can use.

use core::fmt;
use lazy_static::lazy_static;
use spin::Mutex;
use volatile::Volatile;

lazy_static! {
    /// The global VGA text writer used by `print!` / `println!`.
    pub static ref WRITER: Mutex<Writer> = Mutex::new(Writer {
        column_position: 0,
        color_code: ColorCode::new(Color::Yellow, Color::Black),
        buffer: unsafe { &mut *(0xb8000 as *mut Buffer) },
    });
}

/// The standard 16-color VGA text palette.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Color {
    Black = 0,
    Blue = 1,
    Green = 2,
    Cyan = 3,
    Red = 4,
    Magenta = 5,
    Brown = 6,
    LightGray = 7,
    DarkGray = 8,
    LightBlue = 9,
    LightGreen = 10,
    LightCyan = 11,
    LightRed = 12,
    Pink = 13,
    Yellow = 14,
    White = 15,
}

/// A foreground/background color pair packed into one byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct ColorCode(u8);

impl ColorCode {
    pub const fn new(foreground: Color, background: Color) -> Self {
        ColorCode((background as u8) << 4 | (foreground as u8))
    }
}

/// One screen character: an ASCII byte plus a color attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
struct ScreenChar {
    ascii_character: u8,
    color_code: ColorCode,
}

const BUFFER_HEIGHT: usize = 25;
const BUFFER_WIDTH: usize = 80;

/// The VGA text buffer (80x25 characters starting at 0xb8000).
#[repr(transparent)]
struct Buffer {
    chars: [[Volatile<ScreenChar>; BUFFER_WIDTH]; BUFFER_HEIGHT],
}

/// Writes ASCII text to the VGA text buffer with wrapping and scrolling.
pub struct Writer {
    column_position: usize,
    color_code: ColorCode,
    buffer: &'static mut Buffer,
}

impl Writer {
    /// Writes a single byte, wrapping at the end of the line.
    pub fn write_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => self.new_line(),
            byte => {
                if self.column_position >= BUFFER_WIDTH {
                    self.new_line();
                }
                let row = BUFFER_HEIGHT - 1;
                let col = self.column_position;
                let color_code = self.color_code;
                self.buffer.chars[row][col].write(ScreenChar {
                    ascii_character: byte,
                    color_code,
                });
                self.column_position += 1;
            }
        }
    }

    /// Writes a string; non-printable ASCII bytes become the `■` glyph (0xfe).
    pub fn write_string(&mut self, s: &str) {
        for byte in s.bytes() {
            match byte {
                0x20..=0x7e | b'\n' => self.write_byte(byte),
                _ => self.write_byte(0xfe),
            }
        }
    }

    /// Shifts every line up by one and clears the last row.
    fn new_line(&mut self) {
        for row in 1..BUFFER_HEIGHT {
            for col in 0..BUFFER_WIDTH {
                let character = self.buffer.chars[row][col].read();
                self.buffer.chars[row - 1][col].write(character);
            }
        }
        self.clear_row(BUFFER_HEIGHT - 1);
        self.column_position = 0;
    }

    /// Overwrites one row with spaces in the current color.
    fn clear_row(&mut self, row: usize) {
        let blank = ScreenChar {
            ascii_character: b' ',
            color_code: self.color_code,
        };
        for col in 0..BUFFER_WIDTH {
            self.buffer.chars[row][col].write(blank);
        }
    }

    /// Sets the color used for subsequent writes.
    pub fn set_color(&mut self, foreground: Color, background: Color) {
        self.color_code = ColorCode::new(foreground, background);
    }
}

impl fmt::Write for Writer {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.write_string(s);
        Ok(())
    }
}

impl Writer {
    /// Writes one character directly at (col, row) without moving the
    /// cursor: the primitive behind the panel/progress widgets below.
    fn write_char_at(&mut self, col: usize, row: usize, byte: u8, color: ColorCode) {
        if col < BUFFER_WIDTH && row < BUFFER_HEIGHT {
            self.buffer.chars[row][col].write(ScreenChar {
                ascii_character: byte,
                color_code: color,
            });
        }
    }
}

/// Writes one cell directly at (col, row): the primitive behind the
/// desktop renderer (phrase 32).
pub fn write_cell(col: usize, row: usize, byte: u8, fg: Color, bg: Color) {
    if col < BUFFER_WIDTH && row < BUFFER_HEIGHT {
        WRITER.lock().write_char_at(col, row, byte, ColorCode::new(fg, bg));
    }
}

/// Writes one cell with a pre-packed color pair (avoids recomputing).
pub fn write_cell_code(col: usize, row: usize, byte: u8, color: ColorCode) {
    if col < BUFFER_WIDTH && row < BUFFER_HEIGHT {
        WRITER.lock().write_char_at(col, row, byte, color);
    }
}

/// Fills the whole screen with one background color, leaving the cursor
/// parked at home: how the desktop clears before a full repaint.
pub fn fill(background: Color) {
    let mut writer = WRITER.lock();
    writer.color_code = ColorCode::new(background, background);
    for row in 0..BUFFER_HEIGHT {
        writer.clear_row(row);
    }
    writer.column_position = 0;
}

/// Draws a horizontal strip of one color across row `row` (title bars,
/// taskbar): a row-sized fill that does not touch any other row.
pub fn fill_row(row: usize, background: Color) {
    if row >= BUFFER_HEIGHT {
        return;
    }
    let mut writer = WRITER.lock();
    let saved = writer.color_code;
    writer.color_code = ColorCode::new(background, background);
    writer.clear_row(row);
    writer.color_code = saved;
}

/// Draws a bordered panel with a title: the kernel's first UI widget.
/// Pure ASCII (`+`, `-`, `|`), drawn straight into the text buffer.
pub fn draw_panel(x: usize, y: usize, w: usize, h: usize, title: &str, fg: Color, bg: Color) {
    if w < 4 || h < 3 || x + w > BUFFER_WIDTH || y + h > BUFFER_HEIGHT {
        return;
    }
    let mut writer = WRITER.lock();
    let color = ColorCode::new(fg, bg);
    for row in y..y + h {
        for col in x..x + w {
            let edge = row == y || row == y + h - 1 || col == x || col == x + w - 1;
            let vertical_edge = (col == x || col == x + w - 1) && !(row == y || row == y + h - 1);
            let byte = if vertical_edge {
                b'|'
            } else if edge {
                b'-'
            } else {
                b' '
            };
            writer.write_char_at(col, row, byte, color);
        }
    }
    writer.write_char_at(x, y, b'+', color);
    writer.write_char_at(x + w - 1, y, b'+', color);
    writer.write_char_at(x, y + h - 1, b'+', color);
    writer.write_char_at(x + w - 1, y + h - 1, b'+', color);
    for (i, b) in title.bytes().take(w - 4).enumerate() {
        writer.write_char_at(x + 2 + i, y, b, color);
    }
}

/// Draws a progress bar of total width `w`: `[####     ]  40%`.
pub fn draw_progress(x: usize, y: usize, w: usize, pct: usize, fg: Color, bg: Color) {
    if w < 8 || x + w > BUFFER_WIDTH || y >= BUFFER_HEIGHT {
        return;
    }
    let mut writer = WRITER.lock();
    let color = ColorCode::new(fg, bg);
    let inner = w - 7; // brackets + 4-char percent field
    let pct = pct.min(100);
    let filled = inner * pct / 100;
    writer.write_char_at(x, y, b'[', color);
    for i in 0..inner {
        let byte = if i < filled { b'#' } else { b' ' };
        writer.write_char_at(x + 1 + i, y, byte, color);
    }
    writer.write_char_at(x + 1 + inner, y, b']', color);
    let text = alloc::format!("{:>4}%", pct);
    for (i, b) in text.bytes().enumerate() {
        writer.write_char_at(x + 2 + inner + i, y, b, color);
    }
}

/// Writes a text line at a fixed screen position (no cursor movement, no
/// scrolling): labels and footnotes for panels.
pub fn write_text_at(x: usize, y: usize, text: &str, fg: Color, bg: Color) {
    let mut writer = WRITER.lock();
    let color = ColorCode::new(fg, bg);
    for (i, b) in text.bytes().take(BUFFER_WIDTH - x).enumerate() {
        writer.write_char_at(x + i, y, b, color);
    }
}

/// Clears the whole screen in the given color pair.
pub fn clear_screen(foreground: Color, background: Color) {
    WRITER.lock().set_color(foreground, background);
    for _ in 0..BUFFER_HEIGHT {
        WRITER.lock().write_byte(b'\n');
    }
    WRITER.lock().column_position = 0;
}

/// Full-screen red panic display: impossible to miss.
pub fn panic_screen(message: &str) {
    clear_screen(Color::White, Color::Red);
    _print(format_args!(
        "KERNEL PANIC\n{}\n\nThe kernel has halted. Reboot the machine or reset your emulator.\n",
        message
    ));
}

/// Like `print!` in the standard library, but writes to the VGA buffer.
#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => ($crate::vga::_print(format_args!($($arg)*)));
}

/// Like `println!` in the standard library, but writes to the VGA buffer.
#[macro_export]
macro_rules! println {
    () => ($crate::print!("\n"));
    ($($arg:tt)*) => ($crate::print!("{}\n", format_args!($($arg)*)));
}

/// Prints a formatted string to the VGA buffer and mirrors it to the
/// serial console, so headless runs (and CI) see everything on screen.
#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    use core::fmt::Write;
    use x86_64::instructions::interrupts;

    interrupts::without_interrupts(|| {
        WRITER.lock().write_fmt(args).unwrap();
        crate::serial::_print(args);
    });
}
