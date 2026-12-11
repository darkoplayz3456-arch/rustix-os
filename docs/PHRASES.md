# The phrases

Rustix was built the only honest way a kernel can be built: **one working
layer at a time**. Every commit in `main` adds exactly one thing and carries
one phrase. Nothing was added all at once — each phrase compiles and boots
before the next one begins.

```sh
git log --oneline        # the growth story, one line per phrase
cargo test               # every layer still verified, on the metal
```

| # | Phrase | Added | Where it lives |
|---|--------|-------|-----------------|
| 01 | Every OS begins as a program that refuses to crash. | bootable no_std kernel: raw VGA write, halt loop, panic handler | `src/main.rs` |
| 02 | If you can write one byte to a screen, you can write a line. | VGA writer: wrapping, scrolling, colors, `print!`/`println!` | `src/vga.rs` |
| 03 | The serial port is the kernel's window into the world. | COM1 output via `uart_16550`, mirrored boot banner | `src/serial.rs` |
| 04 | Unverified software is just hope with a build system. | lib/bin split, custom test framework, QEMU exit codes, `cargo test` | `src/lib.rs` |
| 05 | A kernel that cannot catch its own faults cannot catch anyone else's. | GDT + TSS (double-fault IST stack), IDT with breakpoint/double-fault handlers | `src/gdt.rs`, `src/interrupts.rs` |
| 06 | When memory is missing, the kernel must say exactly where. | page-fault handler: CR2 address + error code | `src/interrupts.rs` |
| 07 | Time begins when the first timer interrupt fires. | 8259 PIC remap, PIT timer IRQ, tick counter, timer test | `src/interrupts.rs` |
| 08 | An operating system that ignores its keyboard hears nothing. | PS/2 IRQ handler, const-built scancode ring buffer, echo loop | `src/input.rs` |
| 09 | A heap turns memory into possibility. | page-table access, boot-info frame allocator, 512 KiB heap, bump allocator, Box/Vec | `src/mem.rs`, `src/heap.rs`, `src/heap/bump.rs` |
| 10 | Freed memory should become usable memory. | linked-list free-list allocator, heap stats, reclaim test | `src/heap/linked_list.rs` |
| 11 | An operating system without a shell is a demo, not a home. | shell: prompt, typing/backspace/enter line editing, dispatch skeleton | `src/shell.rs` |
| 12 | Commands are the verbs of an operating system. | `help`, `echo`, `clear`, `uptime`, `about` | `src/shell.rs` |
| 13 | Files make an operating system a home. | in-memory VFS tree, `mkdir`/`touch`/`ls`/`cd`/`pwd`, cwd tracking | `src/fs.rs` |
| 14 | Data worth writing deserves to be read back. | `echo >` and `>>` redirection, `cat`, `rm`, write/read/rm test | `src/fs.rs`, `src/shell.rs` |
| 15 | Processes give the kernel a heartbeat. | process table (shell = pid 1), timer-driven tick accounting, `spawn`/`ps`/`kill` | `src/proc.rs` |
| 16 | A kernel should know what time it is. | CMOS RTC driver (BCD, 12h, tear-safe reads), `date`, sanity test | `src/rtc.rs` |
| 17 | A kernel should know its own machine. | `free`, `meminfo` (BIOS memory map), `uname`, `rustfetch`, VERSION const | `src/mem.rs`, `src/shell.rs` |
| 18 | Graceful exits are part of the contract. | `reboot` (8042 pulse), `poweroff` (QEMU/Bochs ACPI ports), `halt`, red panic screen | `src/power.rs`, `src/vga.rs` |
| 19 | Booting should tell the story of how the machine got there. | boot log prints all 20 phrases, shell `phrases` command, MOTD | `src/lib.rs`, `src/main.rs` |
| 20 | Software is a journey, not a monument. | README, this document, `run.sh`/`build.sh`, GitHub Actions CI, v0.1.0 | `README.md`, `docs/`, `run.sh`, `.github/` |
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

## What comes after phrase 20 (if there is a next twenty)

- preemption and userspace processes with real context switching
- syscalls and a C-ABI boundary
- demand paging backed by the page-fault handler from phrase 06
- a real block-device filesystem with an initrd
- SMP bring-up, and a Rust async executor for kernel tasks

The point of the twenty phrases is the method, not the milestone: a kernel
that grows one verified layer at a time never has an "impossible" step.

## Phrase 32 — "The desktop is the home screen: one click to everything."

The kernel boots into a home screen. An animated splash (staged progress,
spinner, under two seconds) hands over to a text-mode desktop: wallpaper with
a faint brand mark, a Windows 11-inspired centered taskbar (Start, Search,
pinned Files/Monitor/Settings, live RTC clock), and a Start menu with a
working search filter, slide-up animation, app descriptions, and an
always-visible "Exit to shell" row. Windows open as panels with focused
title strips and [X] close boxes. A transient welcome toast appears once and
never nags. Themes arrive from /etc/theme.rsc; docs/UX-RESEARCH.md documents
which Windows/Linux patterns were copied and which dark patterns were
refused. Boot bug found on the way: Esc decodes to Unicode 0x1B with the
Us104 layout, so Ctrl+Esc now lives in the Unicode path (the shell editor's
dead Esc check got the same fix). E2E drives the whole flow over the QEMU
monitor; on-metal tests cover the taskbar layout, single-instance launches,
focus-on-close, menu filtering, and the shell exit.

## Phrase 33 — "Windows that move make the desktop feel alive."

The window manager lands: windows minimize ([–] button or Ctrl+Down, the
Win+Down habit), restore by relaunching, close with a shrink animation, open
with a grow animation (four frames each — motion as feedback, not
decoration). Title bars drag with the mouse (press-move-release), clicks
raise z-order, plain Tab cycles focus, and Alt+Tab opens a switcher overlay
that commits when Alt releases. The taskbar learns three states per pinned
app: closed (plain), open (accent), minimized (dimmed inverse). Found and
fixed on the way: raise() moves a window in the z-order vector, so the
switcher must capture the window's name before raising it, not after.
E2E drives open/minimize/restore/move/Alt+Tab/close end to end.

## Phrase 34 — "Apps are the rooms of the home screen."

The windows become real apps. Files browses the in-memory filesystem
(directory listing, mouse row selection, Enter descends / opens a read-only
viewer, Backspace goes up). Monitor is the task manager: uptime, wall clock,
heap usage, the process table, PCI device count — rendered live on every
repaint. Notes loads /notes.txt, takes typing with a blinking caret, and F2
persists it back (the same file the shell can cat). Calc is a classic
immediate-execution calculator whose keyboard and mouse paths share one
press() function; division by zero shows an honest error. Boot seeds the
filesystem with /home, /home/user and a welcome /notes.txt so the desktop
has a home to show. On-metal tests cover calc chains (7+3=10, 10*2=20,
division by zero), Files navigation round-trips, and Notes type-and-save.

## Phrase 35 — "A desktop should feel like yours — and remember it."

Personalization lands: the Settings app applies the four theme presets
(Midnight/Terminal/Amber/Paper) live from the keyboard or the mouse, cycles
four wallpaper patterns (dots/blocks/waves/plain), and persists both to
/etc/theme.rsc — plain lines a user can cat. Every change gives instant
feedback (wallpaper repaints, toast confirms) and everything is revertible
in one click, the explicit anti-dark-pattern rule from the research. A
first-run welcome overlay shows the six shortcuts that matter exactly once
(writes /var/firstboot, never nags again). Found and fixed: /notes.txt
seeding moved into Desktop::enter() (idempotent) so Files and Notes never
boot without their file.
