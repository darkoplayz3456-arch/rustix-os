//! Phrase 11/20: "An operating system without a shell is a demo, not a
//! home."
//!
//! The shell: a prompt, line editing (typing, backspace, enter), and a
//! dispatch point where every later phrase bolts on new commands.

use crate::print;
use crate::println;
use crate::serial_println;
use alloc::string::String;
use pc_keyboard::{DecodedKey, HandleControl, Keyboard, ScancodeSet1, layouts};

/// The kernel shell. Owns the PS/2 decode state machine and the line buffer.
pub struct Shell {
    keyboard: Keyboard<layouts::Us104Key, ScancodeSet1>,
    line: String,
}

impl Shell {
    pub fn new() -> Self {
        Shell {
            keyboard: Keyboard::new(
                ScancodeSet1::new(),
                layouts::Us104Key,
                HandleControl::Ignore,
            ),
            line: String::new(),
        }
    }

    /// Feeds one raw scancode into the shell (decoding happens here so the
    /// whole input path stays in one place).
    pub fn process_scancode(&mut self, scancode: u8) {
        let key = match self.keyboard.add_byte(scancode) {
            Ok(Some(key_event)) => self.keyboard.process_keyevent(key_event),
            _ => None,
        };
        match key {
            Some(DecodedKey::Unicode('\n')) => {
                let line = core::mem::take(&mut self.line);
                self.run_line(&line);
                self.show_prompt();
            }
            Some(DecodedKey::Unicode('\u{8}')) => {
                // backspace: erase the last character on screen and buffer
                if self.line.pop().is_some() {
                    print!("\u{8} \u{8}");
                }
            }
            Some(DecodedKey::Unicode(c)) if c.is_ascii_graphic() || c == ' ' => {
                if self.line.len() < 200 {
                    self.line.push(c);
                    print!("{}", c);
                }
            }
            _ => {}
        }
    }

    /// Prints the prompt with its name and a fresh line.
    pub fn show_prompt(&self) {
        print!("rustix> ");
    }

    /// Executes one completed input line.
    fn run_line(&mut self, line: &str) {
        println!();
        serial_println!("shell: {:?}", line);
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let cmd = parts.next().unwrap_or("");
        let args = parts.next().unwrap_or("").trim();
        match cmd {
            "help" => self.cmd_help(),
            "echo" => println!("{}", args),
            "clear" => {
                crate::vga::clear_screen(crate::vga::Color::Black, crate::vga::Color::Black)
            }
            "uptime" => {
                let ticks = crate::interrupts::ticks();
                let secs = ticks as f64 / crate::interrupts::TICKS_PER_SECOND;
                println!("up {:.1} seconds ({} timer ticks)", secs, ticks);
            }
            "about" => self.cmd_about(),
            _ => println!(
                "rustix: unknown command: '{}'. Type 'help' for the command list.",
                cmd
            ),
        }
    }

    /// Lists every command the shell knows, grouped by phrase.
    fn cmd_help(&self) {
        println!("Rustix shell commands:");
        println!("  help              show this command list");
        println!("  echo <text>       print the text back");
        println!("  clear             clear the screen");
        println!("  uptime            seconds since boot, from timer ticks");
        println!("  about             what this kernel is and how it was built");
    }

    /// Kernel self-description.
    fn cmd_about(&self) {
        println!("Rustix v0.0.12 - a tiny operating system kernel written in Rust.");
        println!("Boots from its own disk image, runs a VGA console, PS/2 keyboard,");
        println!("PIT timer, PIC interrupts, a free-list heap, and this shell.");
        println!("Built slowly, one phrase per commit, 20 phrases in total.");
    }
}
