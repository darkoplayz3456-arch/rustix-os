# Rustix

**A tiny operating system kernel written entirely in Rust — built slowly, one
phrase per commit, thirty-one phrases in total.**

```
        _ _ _   _  _
  _ __ (_) | | | (_)_ __ 
 | '_ \| | | | | | | '_ \
 | |_) | | | |_| | | | | |
 | .__/|_._|\__, |_|_| |_|
 |_|        |___/       v0.2.0
```

Rustix boots from its own disk image on x86_64, drives a VGA text console,
reads a PS/2 keyboard and mouse, ticks a PIT timer through remapped 8259
PICs, handles CPU faults with real handlers, allocates a heap with a
free-list allocator, mounts an in-memory filesystem, keeps a process table,
reads the CMOS clock, enumerates the PCI bus, runs /etc/init.rsh at boot,
offers a text editor and panel-drawing UI toolkit, and drops you into an
interactive shell with command history.

## What this is (and honestly isn't)

This is **not** Linux rewritten in Rust. The real Linux kernel is roughly 30
million lines of C developed over 30+ years; that cannot be produced in one
go, by one person, or by an AI in an afternoon. What *is* possible — and what
this repository is — is a **real, bootable, from-scratch OS kernel in Rust**,
started the only way a kernel can be started: in dependency order, one
working layer at a time. The kernel reports its own phrase count at boot —
currently **31 phrases**.

Every commit in the `main` branch history adds exactly one thing and carries
one of the phrases below. `git log --oneline` shows the whole growth
story, and the kernel itself retells it at boot (`phrases` command).

| # | Phrase | What it added |
|---|--------|----------------|
| 01 | Every OS begins as a program that refuses to crash. | bootable `no_std` kernel, VGA text, halt loop |
| 02 | If you can write one byte to a screen, you can write a line. | VGA writer: scrolling, colors, `print!`/`println!` |
| 03 | The serial port is the kernel's window into the world. | COM1 logging (`uart_16550`) |
| 04 | Unverified software is just hope with a build system. | on-metal test framework, `cargo test` boots QEMU |
| 05 | A kernel that cannot catch its own faults cannot catch anyone else's. | GDT/TSS (double-fault IST), IDT, breakpoint + double fault handlers |
| 06 | When memory is missing, the kernel must say exactly where. | page-fault handler reporting CR2 + error code |
| 07 | Time begins when the first timer interrupt fires. | PIC remap, PIT timer, tick counter |
| 08 | An operating system that ignores its keyboard hears nothing. | PS/2 driver, allocation-free scancode ring buffer |
| 09 | A heap turns memory into possibility. | paging init, frame allocator, 512 KiB heap, bump allocator |
| 10 | Freed memory should become usable memory. | free-list allocator + heap stats |
| 11 | An operating system without a shell is a demo, not a home. | shell: prompt, line editing, dispatch |
| 12 | Commands are the verbs of an operating system. | `help`, `echo`, `clear`, `uptime`, `about` |
| 13 | Files make an operating system a home. | in-memory VFS: `mkdir`, `touch`, `ls`, `cd`, `pwd` |
| 14 | Data worth writing deserves to be read back. | `echo >` / `>>` redirection, `cat`, `rm` |
| 15 | Processes give the kernel a heartbeat. | process table (shell = pid 1), `spawn`/`ps`/`kill` |
| 16 | A kernel should know what time it is. | CMOS RTC (BCD/12h-safe, tear-free), `date` |
| 17 | A kernel should know its own machine. | `free`, `meminfo`, `uname`, `rustfetch` |
| 18 | Graceful exits are part of the contract. | `reboot` (8042), `poweroff` (ACPI ports), red panic screen |
| 19 | Booting should tell the story of how the machine got there. | boot log prints all 20 phrases, MOTD |
| 20 | Software is a journey, not a monument. | docs, CI, `run.sh`/`build.sh`, this README |
| 21 | A kernel that can wait can schedule. | `sleep_ms` built on PIT ticks + `hlt`, `sleep` command |
| 22 | Randomness is already inside the machine. | xorshift64* RNG seeded from RDTSC, `random` command |
| 23 | The kernel should name its CPU. | CPUID vendor/brand/flags, `cpuinfo` command |
| 24 | Every device announces itself on the PCI bus. | config-space enumeration via 0xCF8/0xCFC, `lspci` command |
| 25 | Configuration belongs in files, not in code. | init system: /etc/motd + /etc/init.rsh executed at boot |
| 26 | A shell that remembers is a shell that respects you. | command history with Up/Down recall, `history` command |
| 27 | Text deserves a real editor. | `edit <file>` mode: load, append, save with `.`, Esc discards |
| 28 | A kernel dashboard beats a guessing game. | `status`: kernel, uptime, clock, procs, heap, PCI in one screen |
| 29 | Colors are the kernel's first UI toolkit. | VGA panels, progress bars, fixed-position text, `demo` command |
| 30 | The mouse completes the desk. | PS/2 mouse: 8042 aux init, IRQ 12 packets, screen-grid cursor, `mouse` |
| 31 | A release is a promise kept. | v0.2.0: docs, on-metal tests, E2E verification, GitHub CI |

See [docs/PHRASES.md](docs/PHRASES.md) for the full story.

## Run it

### Prerequisites

- A nightly Rust toolchain: `rustup`, then
  `rustup toolchain install nightly --profile minimal --component rust-src llvm-tools-preview`
- `cargo install bootimage`
- [QEMU](https://www.qemu.org/) (9.x or later works; `apt install qemu-system-x86`,
  `brew install qemu`, or `winget install Software.Qemu`)

### Option A — build and run yourself

```sh
cargo bootimage --release          # builds target/x86_64-rustix/release/bootimage-rustix.bin
./run.sh                           # boots it in QEMU (a VGA window opens)
```

With serial logging in the same terminal: `SERIAL=1 ./run.sh`
(headless: `./run.sh --display none`).

### Option B — run the prebuilt image

A ready-made `bootimage-rustix.bin` ships in [`release/`](release/) — no Rust
toolchain needed, only QEMU:

```sh
qemu-system-x86_64 -drive format=raw,file=release/bootimage-rustix.bin
```

On real hardware (x86_64 with legacy BIOS boot): write the image to a USB
stick, e.g. `sudo dd if=release/bootimage-rustix.bin of=/dev/sdX` — at your
own risk.

### The shell

Once booted you get a `rustix> ` prompt. Useful keys and commands:

```
help            list all commands          clear         clear the screen
echo hi         print text                 uptime        seconds since boot
date            CMOS wall-clock time       free/meminfo  heap + RAM map
uname/rustfetch kernel identity/summary    about         what this kernel is
mkdir docs      create a directory         touch a.txt   create an empty file
ls / cd / pwd   explore the filesystem     cat a.txt     read a file back
echo hi > a.txt write a file               echo hi >> a.txt append
rm a.txt        remove a file              phrases       the kernel's phrase story
edit a.txt      line editor ('.' saves)    history       previous commands
random [max]    hardware-seeded number     cpuinfo       CPU vendor and flags
lspci           list PCI devices           status        kernel dashboard
demo            draw panels and bars       mouse         cursor position
sleep <ms>      pause the shell            spawn/kill    process table
ps              list processes             spawn worker  add a process entry
kill 2          stop a process             reboot        8042 reset
poweroff        ACPI/emulator power-down   halt          park the CPU
```

Backspace edits the current line. Type nonsense to see the error path.

### Tests on the metal

```sh
cargo test
```

This builds a test boot image, boots it in QEMU, and runs the kernel's own
tests **inside the booted kernel**: heap allocation + reclamation, the
scancode ring buffer, breakpoint exception handling, timer tick advance,
VFS round-trips, file write/read/remove, process lifecycle, and RTC
sanity. Results arrive over serial; QEMU exits with a proper status code.

## Repository layout

```
src/
  main.rs        kernel entry: boot sequence, boot story, shell loop
  lib.rs         modules, init(), test framework, the 20 phrases
  vga.rs         VGA text driver (scrolling, colors, panic screen)
  serial.rs      COM1 logging
  gdt.rs         GDT + TSS with double-fault IST stack
  interrupts.rs  IDT, PICs, PIT timer, PS/2 IRQ
  input.rs       scancode ring buffer (no heap needed)
  mem.rs         page-table access, frame allocator, memory map report
  heap.rs        heap mapping, global allocator, stats
  heap/bump.rs   bump allocator (kept from phrase 09)
  heap/linked_list.rs  free-list allocator (phrase 10)
  fs.rs          in-memory VFS tree
  shell.rs       the shell: line editor + command dispatch
  proc.rs        process table + scheduler tick accounting
  rtc.rs         CMOS RTC clock
  power.rs       reboot / poweroff / halt
x86_64-rustix.json  custom target (no OS services, soft-float)
.cargo/config.toml  build-std for core/alloc, bootimage runner
```

## Design notes

- The kernel targets `x86_64-unknown-none` with `-mmx,-sse,+soft-float`,
  red zone disabled, `panic-strategy: abort` — the classic freestanding
  kernel target.
- `build-std` builds `core`/`compiler_builtins`/`alloc` from source for the
  custom target (`rust-src` component required).
- The keyboard path never allocates: the IRQ handler pushes scancodes into
  a const-built ring buffer; decoding happens in task context.
- Every `println!` mirrors to COM1 (serial console): headless runs and CI
  see exactly what the VGA screen shows.
- The process table is honest about what it is: cooperative kernel-space
  tasks with scheduler tick accounting — not preemption. Real preemption,
  userspace, syscalls, and storage drivers are the next twenty phrases.
- Patterns follow the well-known *"Writing an OS in Rust"* series by
  Philipp Oppermann (blog_os), adapted and extended; crates: `bootloader`,
  `x86_64`, `pic8259`, `pc-keyboard`, `uart_16550`, `spin`, `volatile`,
  `lazy_static`.

## Push it to GitHub

See [PUSH.md](PUSH.md) for the exact commands. Two rules it will repeat:
**never commit a token** into the repository, and revoke any token you have
ever pasted into a chat.

## License

MIT — see [LICENSE](LICENSE).
