//! Phrase 15/20: "Processes give the kernel a heartbeat."
//!
//! A process table for kernel-space tasks. The shell registers itself as
//! pid 1; `spawn` adds entries, the timer interrupt accounts CPU ticks for
//! running entries, `ps` lists them, and `kill` removes them. This is a
//! cooperative model (no preemption between tasks yet) — the honest first
//! step toward real scheduling.

use crate::interrupts;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};
use spin::Mutex;
use x86_64::instructions::interrupts as x86_interrupts;

/// Lifecycle state of a process entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Running,
    Killed,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Running => "RUNNING",
            State::Killed => "KILLED",
        }
    }
}

/// One entry in the process table.
pub struct Process {
    pub name: String,
    pub state: State,
    /// Timer ticks accounted to this process by the scheduler tick.
    pub cpu_ticks: u64,
    /// Tick count when the process was spawned.
    pub spawned_at_tick: u64,
}

static NEXT_PID: AtomicU32 = AtomicU32::new(1);
static TABLE: Mutex<BTreeMap<u32, Process>> = Mutex::new(BTreeMap::new());

/// Registers the baseline kernel-space tasks (the shell is pid 1).
pub fn init() {
    spawn("shell");
    spawn("keyboard");
}

/// Spawns a new process entry and returns its pid.
pub fn spawn(name: &str) -> u32 {
    x86_interrupts::without_interrupts(|| {
        let pid = NEXT_PID.fetch_add(1, Ordering::Relaxed);
        TABLE.lock().insert(
            pid,
            Process {
                name: String::from(name),
                state: State::Running,
                cpu_ticks: 0,
                spawned_at_tick: interrupts::ticks(),
            },
        );
        pid
    })
}

/// Called from the timer interrupt: account one tick to every running
/// process. Interrupt context: no locking hazards (shell-side calls are
/// wrapped in `without_interrupts`).
pub fn scheduler_tick() {
    let mut table = TABLE.lock();
    for process in table.values_mut() {
        if process.state == State::Running {
            process.cpu_ticks += 1;
        }
    }
}

/// A snapshot of the process table, sorted by pid.
pub fn ps() -> Vec<(u32, String, State, u64)> {
    x86_interrupts::without_interrupts(|| {
        TABLE.lock()
            .iter()
            .map(|(pid, p)| (*pid, p.name.clone(), p.state, p.cpu_ticks))
            .collect()
    })
}

/// Kills a process by pid (marks it KILLED; it stays listed until reboot).
pub fn kill(pid: u32) -> Result<(), &'static str> {
    x86_interrupts::without_interrupts(|| {
        match TABLE.lock().get_mut(&pid) {
            Some(p) if p.state == State::Running => {
                p.state = State::Killed;
                Ok(())
            }
            Some(_) => Err("process is already killed"),
            None => Err("no such process"),
        }
    })
}

/// How many entries are in the table.
pub fn count() -> usize {
    TABLE.lock().len()
}

#[test_case]
fn test_process_lifecycle() {
    let pid = spawn("test-proc");
    let before = ps();
    assert!(before
        .iter()
        .any(|(p, name, state, _)| *p == pid && name == "test-proc" && *state == State::Running));
    assert!(kill(pid).is_ok());
    let after = ps();
    assert!(after
        .iter()
        .any(|(p, _, state, _)| *p == pid && *state == State::Killed));
    assert!(kill(pid).is_err(), "second kill must fail");
}
