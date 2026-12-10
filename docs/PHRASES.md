# The twenty phrases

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

## What comes after phrase 20 (if there is a next twenty)

- preemption and userspace processes with real context switching
- syscalls and a C-ABI boundary
- demand paging backed by the page-fault handler from phrase 06
- a real block-device filesystem with an initrd
- SMP bring-up, and a Rust async executor for kernel tasks

The point of the twenty phrases is the method, not the milestone: a kernel
that grows one verified layer at a time never has an "impossible" step.
