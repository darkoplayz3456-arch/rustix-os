//! Phrase 11/20: "An operating system without a shell is a demo, not a
//! home."
//!
//! The shell: a prompt, line editing (typing, backspace, enter), and a
//! dispatch point where every later phrase bolts on new commands.

use crate::fs;
use crate::print;
use crate::println;
use crate::serial_println;
use alloc::string::String;
use alloc::vec::Vec;
use pc_keyboard::{DecodedKey, HandleControl, Keyboard, ScancodeSet1, layouts};

/// Which input mode the shell is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Normal command shell.
    Shell,
    /// `edit <file>`: lines are appended to the buffer until `.` saves.
    Edit,
}

/// State of an active editing session.
pub struct EditSession {
    /// Target file path, exactly as typed by the user.
    pub file: String,
    /// Lines so far (starts from the file's existing content, if any).
    pub buffer: Vec<String>,
}

/// The kernel shell. Owns the PS/2 decode state machine, the line buffer,
/// the current working directory, the command history, and the editor.
pub struct Shell {
    keyboard: Keyboard<layouts::Us104Key, ScancodeSet1>,
    line: String,
    cwd: Vec<String>,
    history: Vec<String>,
    hist_index: Option<usize>,
    mode: Mode,
    edit: Option<EditSession>,
    /// Set by the `desktop` command; the main loop reads and resets it.
    desktop_request: bool,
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
            cwd: Vec::new(),
            history: Vec::new(),
            hist_index: None,
            mode: Mode::Shell,
            edit: None,
            desktop_request: false,
        }
    }

    /// Takes the pending desktop request (set by the `desktop` command).
    pub fn take_desktop_request(&mut self) -> bool {
        core::mem::replace(&mut self.desktop_request, false)
    }

    /// Feeds one raw scancode into the shell (decoding happens here so the
    /// whole input path stays in one place).
    pub fn process_scancode(&mut self, scancode: u8) {
        let key = match self.keyboard.add_byte(scancode) {
            Ok(Some(key_event)) => self.keyboard.process_keyevent(key_event),
            _ => None,
        };
        if self.mode == Mode::Edit {
            self.edit_key(key);
        } else {
            self.shell_key(key);
        }
    }

    /// Key handling inside `edit <file>` mode.
    fn edit_key(&mut self, key: Option<DecodedKey>) {
        match key {
            Some(DecodedKey::Unicode('\n')) => {
                let entered = core::mem::take(&mut self.line);
                let entered = String::from(entered.trim_end());
                if entered == "." {
                    self.edit_save();
                } else if entered == ":q" || entered == ":d" {
                    println!();
                    println!("edit: discarded.");
                    self.mode = Mode::Shell;
                    self.edit = None;
                    self.show_prompt();
                } else {
                    if let Some(session) = self.edit.as_mut() {
                        session.buffer.push(entered);
                    }
                    println!();
                }
            }
            Some(DecodedKey::Unicode('\u{8}')) => {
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
            // pc_keyboard's Us104Key decodes Esc to Unicode 0x1B (not
            // RawKey(Escape)), so both spellings must be handled here
            Some(DecodedKey::RawKey(pc_keyboard::KeyCode::Escape))
            | Some(DecodedKey::Unicode('\x1b')) => {
                println!();
                println!("edit: discarded (Esc).");
                self.mode = Mode::Shell;
                self.edit = None;
                self.show_prompt();
            }
            _ => {}
        }
    }

    /// Saves the edit buffer back to the filesystem and leaves edit mode.
    fn edit_save(&mut self) {
        let session = match self.edit.take() {
            Some(s) => s,
            None => return,
        };
        let content = session.buffer.join("\n");
        match fs::write_file(&self.cwd, &session.file, &content, false) {
            Ok(()) => {
                println!();
                println!(
                    "edit: saved {} lines to {}",
                    session.buffer.len(),
                    session.file
                );
            }
            Err(e) => {
                println!();
                println!("edit: {}: {}", session.file, e);
            }
        }
        self.mode = Mode::Shell;
        self.show_prompt();
    }

    /// Key handling in normal shell mode.
    fn shell_key(&mut self, key: Option<DecodedKey>) {
        match key {
            Some(DecodedKey::Unicode('\n')) => {
                let line = core::mem::take(&mut self.line);
                if !line.trim().is_empty() {
                    self.history.push(line.clone());
                }
                self.hist_index = None;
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
            Some(DecodedKey::RawKey(pc_keyboard::KeyCode::ArrowUp)) => {
                // walk backwards through history
                if !self.history.is_empty() {
                    let idx = match self.hist_index {
                        None => self.history.len() - 1,
                        Some(i) => i.saturating_sub(1),
                    };
                    self.hist_index = Some(idx);
                    let recalled = self.history[idx].clone();
                    self.redraw_line(&recalled);
                }
            }
            Some(DecodedKey::RawKey(pc_keyboard::KeyCode::ArrowDown)) => {
                // walk forwards: past the newest entry restores the empty line
                match self.hist_index {
                    Some(i) if i + 1 < self.history.len() => {
                        self.hist_index = Some(i + 1);
                        let recalled = self.history[i + 1].clone();
                        self.redraw_line(&recalled);
                    }
                    Some(_) => {
                        self.hist_index = None;
                        self.redraw_line("");
                    }
                    None => {}
                }
            }
            _ => {}
        }
    }

    /// Replaces the current input line on screen and in the buffer.
    fn redraw_line(&mut self, new_line: &str) {
        for _ in 0..self.line.len() {
            print!("\u{8} \u{8}");
        }
        self.line.clear();
        self.line.push_str(new_line);
        print!("{}", new_line);
    }

    /// Prints the prompt for the current mode.
    pub fn show_prompt(&self) {
        match (&self.mode, &self.edit) {
            (Mode::Edit, Some(session)) => print!("edit({})> ", session.file),
            _ => print!("rustix> "),
        }
    }

    /// Enters the line editor: loads the file (if it exists), appends new
    /// lines until `.`, then saves. `:q` or Esc discards.
    fn cmd_edit(&mut self, path: &str) {
        if path.is_empty() {
            println!("edit: usage: edit <file>");
            return;
        }
        let target = fs::resolve(&self.cwd, path);
        match fs::kind_at(&target) {
            Some(fs::Kind::Dir) => {
                println!("edit: {}: is a directory", path);
                return;
            }
            _ => {}
        }
        let buffer: Vec<String> = match fs::read_file(&self.cwd, path) {
            Ok(text) => text.lines().map(String::from).collect(),
            Err(_) => Vec::new(),
        };
        println!(
            "edit: {} - type lines, '.' on its own line saves, ':q' or Esc discards",
            path
        );
        self.mode = Mode::Edit;
        self.edit = Some(EditSession {
            file: String::from(path),
            buffer,
        });
    }

    /// Executes one completed input line (interactive path).
    fn run_line(&mut self, line: &str) {
        println!();
        serial_println!("shell: {:?}", line);
        self.exec_line(line);
    }

    /// Runs one command line: parsing + dispatch. Also used by the init
    /// system to execute /etc/init.rsh at boot, and by tests.
    pub fn exec_line(&mut self, line: &str) {
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let cmd = parts.next().unwrap_or("");
        let args = parts.next().unwrap_or("").trim();
        match cmd {
            "help" => self.cmd_help(),
            "echo" => self.cmd_echo(args),
            "clear" => {
                crate::vga::clear_screen(crate::vga::Color::Black, crate::vga::Color::Black)
            }
            "cat" => match fs::read_file(&self.cwd, args) {
                Ok(text) => println!("{}", text),
                Err(e) => println!("cat: {}: {}", args, e),
            },
            "rm" => {
                if let Err(e) = fs::rm(&self.cwd, args) {
                    println!("rm: {}: {}", args, e);
                }
            }
            "uptime" => {
                let ticks = crate::interrupts::ticks();
                let secs = ticks as f64 / crate::interrupts::TICKS_PER_SECOND;
                println!("up {:.1} seconds ({} timer ticks)", secs, ticks);
            }
            "sleep" => match args.split_whitespace().next().unwrap_or("").parse::<u64>() {
                Ok(ms) => {
                    println!("sleeping {} ms...", ms);
                    crate::interrupts::sleep_ms(ms);
                    println!("awake.");
                }
                Err(_) => println!("sleep: usage: sleep <milliseconds>"),
            },
            "random" => {
                let max = args
                    .split_whitespace()
                    .next()
                    .unwrap_or("100")
                    .parse::<u64>()
                    .unwrap_or(100);
                println!(
                    "{} (xorshift64*, seeded from RDTSC)",
                    crate::rng::below(max)
                );
            }
            "cpuinfo" => {
                let info = crate::cpu::info();
                println!("vendor : {}", info.vendor);
                if !info.brand.is_empty() {
                    println!("brand  : {}", info.brand);
                }
                println!("flags  : {}", info.features.join(" "));
            }
            "lspci" => {
                for d in crate::pci::scan() {
                    println!(
                        "{} {}: vendor=0x{:04x} device=0x{:04x}",
                        d.address(),
                        d.class_name(),
                        d.vendor_id,
                        d.device_id
                    );
                }
            }
            "date" => {
                let dt = crate::rtc::datetime();
                println!("{} (UTC, read from the CMOS RTC)", dt.as_string());
            }
            "free" => {
                let (total, free) = crate::heap::stats();
                let used = total.saturating_sub(free);
                println!(
                    "heap: total {} KiB | used {} KiB | free {} KiB",
                    total / 1024,
                    used / 1024,
                    free / 1024
                );
            }
            "meminfo" => {
                let regions = crate::mem::regions();
                let mut usable = 0u64;
                println!("BIOS memory map ({} regions):", regions.len());
                for (start, end, kind) in regions {
                    if kind == "usable" {
                        usable += end - start;
                    }
                    println!("  {:>012x}-{:>012x}  {}", start, end, kind);
                }
                println!("usable RAM: {} MiB", usable / 1024 / 1024);
            }
            "uname" => {
                println!(
                    "Rustix rustix {} x86_64 no_std (softfloat)",
                    crate::VERSION
                );
            }
            "rustfetch" => {
                let (_, free) = crate::heap::stats();
                let ticks = crate::interrupts::ticks();
                println!("        _ _ _   _  _   ");
                println!("  _ __ (_) | | | (_)_ __ ");
                println!(" | '_ \\| | | | | | | '_ \\");
                println!(" | |_) | | | |_| | | | | |");
                println!(" | .__/|_|_|\\__, |_|_| |_|");
                println!(" |_|        |___/          rustix v{}", crate::VERSION);
                println!("  kernel : rustix {} (x86_64, no_std, Rust)", crate::VERSION);
                println!("  uptime : {:.0} s ({} timer ticks)", ticks as f64 / crate::interrupts::TICKS_PER_SECOND, ticks);
                println!("  procs  : {} kernel-space processes", crate::proc::count());
                println!("  heap   : {} KiB free of 512 KiB", free / 1024);
                println!("  date   : {}", crate::rtc::datetime().as_string());
            }
            "pwd" => println!("{}", fs::display(&self.cwd)),
            "cd" => match self.cmd_cd(args) {
                Ok(()) => {}
                Err(e) => println!("cd: {}", e),
            },
            "ls" => match fs::ls(&self.cwd, args) {
                Ok(entries) => {
                    for (name, is_dir) in entries {
                        if is_dir {
                            println!("{}/", name);
                        } else {
                            println!("{}", name);
                        }
                    }
                }
                Err(e) => println!("ls: {}", e),
            },
            "mkdir" => {
                if let Err(e) = fs::mkdir(&self.cwd, args) {
                    println!("mkdir: {}", e);
                }
            }
            "touch" => {
                if let Err(e) = fs::touch(&self.cwd, args) {
                    println!("touch: {}", e);
                }
            }
            "edit" => self.cmd_edit(args),
            "desktop" => {
                println!("entering the home screen (Ctrl+Esc opens Start)...");
                self.desktop_request = true;
            },
            "mouse" => {
                let m = crate::mouse::state();
                println!(
                    "cursor at ({}, {}) on the 80x25 text grid | buttons: {}{}",
                    m.x,
                    m.y,
                    if m.left { "LEFT " } else { "" },
                    if m.right { "RIGHT" } else { "none " }
                );
                println!("(move the mouse, then run 'mouse' again)");
            }
            "ps" => {
                println!(" PID  NAME             STATE       CPU-TICKS");
                for (pid, name, state, ticks) in crate::proc::ps() {
                    println!("{:>4}  {:<16} {:<11} {:>9}", pid, name, state.as_str(), ticks);
                }
            }
            "spawn" => {
                if args.is_empty() {
                    println!("spawn: usage: spawn <name>");
                } else {
                    let pid = crate::proc::spawn(args);
                    println!("spawned '{}' as pid {}", args, pid);
                }
            }
            "kill" => match args.parse::<u32>() {
                Ok(pid) => {
                    if let Err(e) = crate::proc::kill(pid) {
                        println!("kill: {}", e);
                    }
                }
                Err(_) => println!("kill: usage: kill <pid>"),
            },
            "reboot" => crate::power::reboot(),
            "poweroff" | "shutdown" => crate::power::poweroff(),
            "halt" => crate::power::halt(),
            "phrases" => {
                println!("Rustix was built slowly, one phrase per commit:");
                for (num, text) in crate::PHRASES {
                    println!("  [{}] {}", num, text);
                }
            }
            "status" => {
                let ticks = crate::interrupts::ticks();
                let (heap_total, heap_free) = crate::heap::stats();
                println!(
                    "  kernel : rustix v{} ({} phrases)",
                    crate::VERSION,
                    crate::PHRASES.len()
                );
                println!(
                    "  uptime : {:.1} s ({} timer ticks)",
                    ticks as f64 / crate::interrupts::TICKS_PER_SECOND,
                    ticks
                );
                println!("  clock  : {} UTC", crate::rtc::datetime().as_string());
                println!(
                    "  procs  : {} in table (shell = pid 1)",
                    crate::proc::count()
                );
                println!(
                    "  heap   : {} / {} KiB free",
                    heap_free / 1024,
                    heap_total / 1024
                );
                println!("  pci    : {} devices on bus 0", crate::pci::scan().len());
            }
            "demo" => {
                use crate::vga::Color;
                use crate::vga::Color::*;
                crate::vga::clear_screen(Color::Black, Color::Black);
                crate::vga::draw_panel(6, 1, 44, 5, " Rustix UI toolkit (phrase 29) ", LightCyan, Color::Black);
                let (total, free) = crate::heap::stats();
                let used_pct = ((total - free) * 100 / total.max(1)) as usize;
                crate::vga::draw_panel(6, 7, 44, 5, " heap ", LightGreen, Color::Black);
                crate::vga::draw_progress(9, 9, 38, used_pct, Yellow, Color::Black);
                crate::vga::write_text_at(9, 10, "used / 512 KiB kernel heap", LightGray, Color::Black);
                let rnd = crate::rng::below(101) as usize;
                crate::vga::draw_panel(6, 13, 44, 5, " demo load (from phrase 22 rng) ", Pink, Color::Black);
                crate::vga::draw_progress(9, 15, 38, rnd, LightRed, Color::Black);
                crate::vga::write_text_at(
                    6,
                    20,
                    "demo: press Enter for a fresh prompt, 'help' for commands",
                    LightGray,
                    Color::Black,
                );
            }
            _ => println!(
                "rustix: unknown command: '{}'. Type 'help' for the command list.",
                cmd
            ),
        }
    }

    /// Changes directory; no argument goes to the root.
    fn cmd_cd(&mut self, path: &str) -> Result<(), &'static str> {
        let target = if path.is_empty() {
            Vec::new()
        } else {
            fs::resolve(&self.cwd, path)
        };
        match fs::kind_at(&target) {
            Some(fs::Kind::Dir) => {
                self.cwd = target;
                Ok(())
            }
            Some(fs::Kind::File) => Err("not a directory"),
            None => Err("no such file or directory"),
        }
    }

    /// `echo text` prints; `echo text > file` writes; `>>` appends.
    fn cmd_echo(&self, args: &str) {
        if let Some((text, target)) = args.split_once(" >>") {
            match fs::write_file(&self.cwd, target.trim(), text.trim(), true) {
                Ok(()) => {}
                Err(e) => println!("echo: {}: {}", target.trim(), e),
            }
        } else if let Some((text, target)) = args.split_once(" >") {
            match fs::write_file(&self.cwd, target.trim(), text.trim(), false) {
                Ok(()) => {}
                Err(e) => println!("echo: {}: {}", target.trim(), e),
            }
        } else {
            println!("{}", args);
        }
    }

    /// Lists every command the shell knows, grouped by phrase.
    fn cmd_help(&self) {
        println!("Rustix shell commands:");
        println!("  help              show this command list");
        println!("  echo <text>       print text; '> file' writes, '>>' appends");
        println!("  cat <file>        print a file's contents");
        println!("  rm <path>         remove a file (or an empty directory)");
        println!("  clear             clear the screen");
        println!("  uptime            seconds since boot, from timer ticks");
        println!("  sleep <ms>        pause the shell for a while");
        println!("  random [max]      a hardware-seeded random number");
        println!("  history           previous commands (also: Up / Down keys)");
        println!("  edit <file>       mini editor: type lines, '.' saves, Esc quits");
        println!("  status            one-screen kernel dashboard");
        println!("  demo              draw panels and progress bars");
        println!("  mouse             cursor position on the text grid");
        println!("  cpuinfo           vendor, brand and CPU feature flags");
        println!("  lspci             list devices on the PCI bus");
        println!("  date              wall-clock time from the CMOS RTC");
        println!("  free / meminfo    heap usage / BIOS memory map");
        println!("  uname / rustfetch kernel identity / system summary");
        println!("  pwd / cd / ls     where am I / go there / list a directory");
        println!("  mkdir / touch     create a directory / create an empty file");
        println!("  ps / spawn / kill list processes / create one / stop one");
        println!("  desktop           return to the home screen (the GUI)");
        println!("  reboot / poweroff / halt   leave politely");
        println!("  phrases           the phrases this kernel was built with");
        println!("  about             what this kernel is and how it was built");
    }

    /// Kernel self-description.
    fn cmd_about(&self) {
        println!("Rustix v{} - a tiny operating system kernel written in Rust.", crate::VERSION);
        println!("Boots from its own disk image into a home screen with a taskbar,");
        println!("a Start menu and apps; underneath: VGA console, PS/2 keyboard,");
        println!("PIT timer, PIC interrupts, a free-list heap, an in-memory");
        println!("filesystem, a process table, and this shell.");
        println!("Built slowly, one phrase per commit, {} phrases so far.", crate::PHRASES.len());
    }
}

#[test_case]
fn test_exec_line_dispatch_fs_commands() {
    // regression guard: every filesystem command must stay wired into the
    // dispatch (this broke once during a refactor)
    let mut shell = Shell::new();
    let empty: Vec<String> = Vec::new();
    shell.exec_line("mkdir /dispatch-test");
    assert_eq!(
        fs::kind_at(&[String::from("dispatch-test")]),
        Some(fs::Kind::Dir)
    );
    shell.exec_line("echo hi > /dispatch-test/f.txt");
    assert_eq!(
        fs::read_file(&empty, "/dispatch-test/f.txt"),
        Ok(String::from("hi"))
    );
    shell.exec_line("rm /dispatch-test/f.txt");
    shell.exec_line("rm /dispatch-test");
    assert_eq!(fs::kind_at(&[String::from("dispatch-test")]), None);
}
