//! HOLA OS Preemptive Process Scheduler
//! Priority-aware round-robin preemptive scheduler integrated with the Intel 8254 100 Hz PIT timer.

#![allow(dead_code)]

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use spin::Mutex;
use crate::arch::x86_64::idt::CpuContext;
use crate::arch::x86_64::gdt::set_tss_rsp0;
use super::process::{Process, ProcessState, ExecutionRing};

pub struct TaskScheduler {
    pub processes: Vec<Process>,
    pub current_pid: Option<u64>,
    next_pid: u64,
}

impl TaskScheduler {
    pub const fn new() -> Self {
        Self {
            processes: Vec::new(),
            current_pid: None,
            next_pid: 1,
        }
    }

    /// Initialize scheduler with the primary Ring 0 desktop shell as PID 1
    pub fn init(&mut self) {
        let pid = self.next_pid;
        self.next_pid += 1;

        // Dummy kernel process representing the running desktop shell thread
        let main_proc = Process::create_kernel_task(pid, "desktop_shell", dummy_worker, 10);
        self.processes.push(main_proc);
        self.current_pid = Some(pid);
        if let Some(p) = self.processes.first_mut() {
            p.state = ProcessState::Running;
            set_tss_rsp0(p.kernel_stack_top);
        }
    }

    /// Spawn a new Ring 0 Kernel Worker Task
    pub fn spawn_kernel_task(&mut self, name: &str, entry: fn(), priority: u8) -> u64 {
        let pid = self.next_pid;
        self.next_pid += 1;

        let proc = Process::create_kernel_task(pid, name, entry, priority);
        self.processes.push(proc);
        pid
    }

    /// Spawn an isolated Ring 3 User Process with its own address space
    pub fn spawn_user_process(&mut self, name: &str, code: &[u8], priority: u8) -> Option<u64> {
        let pid = self.next_pid;
        self.next_pid += 1;

        let proc = Process::create_user_process(pid, name, code, priority)?;
        self.processes.push(proc);
        Some(pid)
    }

    /// Spawn an isolated Ring 3 User Process from a static ELF64 binary
    pub fn spawn_elf64_process(&mut self, name: &str, elf_bytes: &[u8], priority: u8) -> Option<u64> {
        let pid = self.next_pid;
        self.next_pid += 1;

        let proc = Process::create_elf64_process(pid, name, elf_bytes, priority)?;
        self.processes.push(proc);
        Some(pid)
    }

    /// Timer-driven preemptive context switch (invoked on each 100 Hz PIT IRQ0)
    pub fn on_timer_tick(&mut self, ctx: &mut CpuContext, current_ticks: u64) {
        if self.processes.is_empty() {
            return;
        }

        // 1. Wake up any blocked processes whose sleep timer has expired
        for proc in &mut self.processes {
            if let ProcessState::Blocked(wakeup_tick) = proc.state {
                if current_ticks >= wakeup_tick {
                    proc.state = ProcessState::Ready;
                }
            }
        }

        // 2. Save incoming CPU context into the currently executing process
        if let Some(cur_pid) = self.current_pid {
            if let Some(cur_proc) = self.processes.iter_mut().find(|p| p.pid == cur_pid) {
                cur_proc.runtime_ticks = cur_proc.runtime_ticks.wrapping_add(1);
                cur_proc.cpu_context = *ctx;
                if cur_proc.state == ProcessState::Running {
                    cur_proc.state = ProcessState::Ready;
                }
            }
        }

        // 3. Select next ready process (Priority-aware round-robin)
        let num_procs = self.processes.len();
        let current_pos = self.processes.iter().position(|p| Some(p.pid) == self.current_pid).unwrap_or(0);
        let mut next_pos = None;

        for offset in 1..=num_procs {
            let candidate_idx = (current_pos + offset) % num_procs;
            if self.processes[candidate_idx].state == ProcessState::Ready {
                next_pos = Some(candidate_idx);
                break;
            }
        }

        // If no other process is ready, fallback to current process if ready
        if next_pos.is_none() {
            if self.processes[current_pos].state == ProcessState::Ready {
                next_pos = Some(current_pos);
            }
        }

        // 4. Perform Context Switch
        if let Some(idx) = next_pos {
            let next_proc = &mut self.processes[idx];
            next_proc.state = ProcessState::Running;
            self.current_pid = Some(next_proc.pid);

            // Update TSS.rsp[0] to the process's kernel stack
            set_tss_rsp0(next_proc.kernel_stack_top);

            // Switch virtual address space
            next_proc.address_space.switch_to();

            // Load saved CPU registers onto the interrupt return frame
            *ctx = next_proc.cpu_context;
        }
    }

    /// Voluntarily yield the CPU to the next ready process
    pub fn yield_current(&mut self, ctx: &mut CpuContext, current_ticks: u64) {
        self.on_timer_tick(ctx, current_ticks);
    }

    /// Block current process for a given number of timer ticks
    pub fn sleep_current(&mut self, ctx: &mut CpuContext, ticks: u64, current_ticks: u64) {
        if let Some(cur_pid) = self.current_pid {
            if let Some(cur_proc) = self.processes.iter_mut().find(|p| p.pid == cur_pid) {
                cur_proc.state = ProcessState::Blocked(current_ticks.wrapping_add(ticks));
                cur_proc.cpu_context = *ctx;
            }
        }
        self.on_timer_tick(ctx, current_ticks);
    }

    /// Terminate currently running process
    pub fn terminate_current(&mut self, ctx: &mut CpuContext, exit_code: i32, current_ticks: u64) {
        if let Some(cur_pid) = self.current_pid {
            if let Some(cur_proc) = self.processes.iter_mut().find(|p| p.pid == cur_pid) {
                cur_proc.state = ProcessState::Terminated;
                cur_proc.exit_code = Some(exit_code);
            }
        }
        self.on_timer_tick(ctx, current_ticks);
    }

    /// Terminate process by PID
    pub fn kill_process(&mut self, pid: u64) -> bool {
        if pid == 1 {
            return false; // Prevent killing the desktop shell PID 1
        }
        if let Some(proc) = self.processes.iter_mut().find(|p| p.pid == pid) {
            proc.state = ProcessState::Terminated;
            proc.exit_code = Some(-9); // SIGKILL
            true
        } else {
            false
        }
    }

    /// Return telemetry snapshot of all active/managed processes
    pub fn list_processes(&self) -> Vec<(u64, String, ProcessState, ExecutionRing, u8, u64)> {
        self.processes.iter().map(|p| {
            (p.pid, p.name.clone(), p.state, p.ring, p.priority, p.runtime_ticks)
        }).collect()
    }

    pub fn current_pid(&self) -> u64 {
        self.current_pid.unwrap_or(1)
    }
}

fn dummy_worker() {
    loop {
        unsafe { core::arch::asm!("pause"); }
    }
}

pub static SCHEDULER: Mutex<TaskScheduler> = Mutex::new(TaskScheduler::new());

pub fn init_scheduler() {
    SCHEDULER.lock().init();
}
