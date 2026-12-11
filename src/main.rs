//! Rustix — a tiny operating system kernel written in Rust.
//!
//! The kernel grows one phrase per commit; the banner at boot always
//! shows the latest phrase, and the PHRASES table in lib.rs is the log.

#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(rustix::test_runner)]
#![reexport_test_harness_main = "test_main"]

extern crate alloc;

use bootloader::{BootInfo, entry_point};
use core::panic::PanicInfo;
use rustix::println;
use rustix::serial_println;
use x86_64::instructions::hlt;

entry_point!(kernel_main);

fn kernel_main(boot_info: &'static BootInfo) -> ! {
    rustix::init();
    unsafe { rustix::mem::record_memory_map(boot_info) };
    unsafe { rustix::heap::init_from_boot_info(boot_info) }.expect("heap initialization failed");
    rustix::mouse::init();
    rustix::proc::init();

    // The banner always shows the latest phrase: the kernel's identity is
    // its own build history.
    let (num, phrase) = rustix::PHRASES.last().copied().unwrap_or(("00", "unknown"));
    serial_println!("Rustix v{} (phrase {}/{}) boot log", rustix::VERSION, num, rustix::PHRASES.len());
    serial_println!("phrase: \"{}\"", phrase);
    serial_println!("booted at {} UTC", rustix::rtc::datetime().as_string());
    serial_println!("--- how this kernel was built, one phrase per commit ---");
    for (n, text) in rustix::PHRASES {
        serial_println!("[phrase {}] {}", n, text);
    }
    serial_println!("---------------------------------------------------------");
    rustix::vga::clear_screen(rustix::vga::Color::Black, rustix::vga::Color::Black);
    println!("Rustix v{} (phrase {} of {})", rustix::VERSION, num, rustix::PHRASES.len());
    println!("\"{}\"", phrase);
    println!();
    println!("  Welcome to Rustix - a tiny operating system in Rust.");
    println!("  Heap online, keyboard live, filesystem mounted, clock ticking.");
    println!("  Type 'help' for commands, 'phrases' for this kernel's story.");
    println!();

    // Phrase 25: the init system. Configuration lives in files: /etc/motd
    // is the message of the day, /etc/init.rsh runs at every boot.
    let mut shell = rustix::shell::Shell::new();
    let empty: alloc::vec::Vec<alloc::string::String> = alloc::vec::Vec::new();
    let _ = rustix::fs::write_file(
        &empty,
        "/etc/motd",
        "Welcome to Rustix - the tiny OS that grows one phrase at a time.",
        false,
    );
    let _ = rustix::fs::write_file(
        &empty,
        "/etc/init.rsh",
        "echo [init] boot tasks complete\nuptime\necho [init] type 'help' to explore",
        false,
    );
    if let Ok(motd) = rustix::fs::read_file(&empty, "/etc/motd") {
        println!("{}", motd);
        println!();
    }
    if let Ok(script) = rustix::fs::read_file(&empty, "/etc/init.rsh") {
        serial_println!("--- init: executing /etc/init.rsh ---");
        for line in script.lines() {
            serial_println!("[init] {}", line);
            shell.exec_line(line);
        }
        serial_println!("--- init done ---");
    }

    // Phrase 34: the desktop's apps need somewhere to live. The Files app
    // browses this tree; the Notes app edits /notes.txt.
    let empty: alloc::vec::Vec<alloc::string::String> = alloc::vec::Vec::new();
    let _ = rustix::fs::mkdir(&empty, "/home");
    let _ = rustix::fs::mkdir(&empty, "/home/user");
    let _ = rustix::fs::write_file(
        &empty,
        "/notes.txt",
        "Welcome to Rustix Notes!\nType here and press F2 to save.\n",
        false,
    );

    #[cfg(test)]
    test_main();

    // Phrase 32: boot to the home screen, not a prompt. The splash is the
    // startup animation (staged progress, under two seconds), then the
    // desktop takes over; the shell stays one Start-menu click away.
    rustix::desktop::splash();
    let mut desktop = rustix::desktop::Desktop::new();
    desktop.enter();

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Frontend {
        Desktop,
        Shell,
    }
    let mut frontend = Frontend::Desktop;
    loop {
        match frontend {
            Frontend::Desktop => {
                desktop.poll_mouse();
                match rustix::input::pop_scancode() {
                    Some(scancode) => desktop.process_scancode(scancode),
                    None => {
                        desktop.on_idle();
                        hlt();
                    }
                }
                if desktop.exit_to_shell {
                    desktop.exit_to_shell = false;
                    rustix::vga::clear_screen(rustix::vga::Color::Black, rustix::vga::Color::Black);
                    println!("rustix shell - type 'desktop' for the home screen, 'help' for commands");
                    shell.show_prompt();
                    frontend = Frontend::Shell;
                }
            }
            Frontend::Shell => {
                match rustix::input::pop_scancode() {
                    Some(scancode) => {
                        shell.process_scancode(scancode);
                        if shell.take_desktop_request() {
                            desktop.enter();
                            frontend = Frontend::Desktop;
                        }
                    }
                    None => hlt(),
                }
            }
        }
    }
}

/// This function is called on panic: full-screen red, then halt.
#[cfg(not(test))]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    rustix::vga::panic_screen(&alloc::format!("{}", info));
    rustix::hlt_loop();
}

#[cfg(test)]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    rustix::test_panic_handler(info)
}

#[test_case]
fn trivial_assertion() {
    assert_eq!(1, 1);
}
