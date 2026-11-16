extern crate alloc;

use alloc::vec::Vec;
use spin::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum TaskState {
    Ready,
    Running,
    Blocked,
    Terminated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskId(pub u64);

pub struct Task {
    pub id: TaskId,
    pub name: &'static str,
    pub state: TaskState,
    pub priority: u8,
    pub runtime_ticks: u64,
    pub entry: fn(),
}

pub struct TaskScheduler {
    tasks: Vec<Task>,
    current_idx: Option<usize>,
    next_id: u64,
}

impl TaskScheduler {
    pub const fn new() -> Self {
        Self {
            tasks: Vec::new(),
            current_idx: None,
            next_id: 1,
        }
    }

    pub fn spawn(&mut self, name: &'static str, entry: fn(), priority: u8) -> TaskId {
        let id = TaskId(self.next_id);
        self.next_id += 1;

        self.tasks.push(Task {
            id,
            name,
            state: TaskState::Ready,
            priority,
            runtime_ticks: 0,
            entry,
        });

        id
    }

    pub fn schedule_next(&mut self) -> Option<TaskId> {
        if self.tasks.is_empty() {
            return None;
        }

        let num_tasks = self.tasks.len();
        let start = self.current_idx.map_or(0, |i| (i + 1) % num_tasks);

        for offset in 0..num_tasks {
            let idx = (start + offset) % num_tasks;
            if self.tasks[idx].state == TaskState::Ready || self.tasks[idx].state == TaskState::Running {
                self.current_idx = Some(idx);
                self.tasks[idx].state = TaskState::Running;
                self.tasks[idx].runtime_ticks += 1;
                return Some(self.tasks[idx].id);
            }
        }

        None
    }

    pub fn step_current(&mut self) {
        if let Some(idx) = self.current_idx {
            if self.tasks[idx].state == TaskState::Running {
                let entry = self.tasks[idx].entry;
                entry();
                self.tasks[idx].runtime_ticks = self.tasks[idx].runtime_ticks.wrapping_add(1);
            }
        }
    }

    pub fn on_timer_tick(&mut self) {
        if let Some(idx) = self.current_idx {
            self.tasks[idx].runtime_ticks = self.tasks[idx].runtime_ticks.wrapping_add(1);
            if self.tasks[idx].runtime_ticks % 100 == 0 {
                let _ = self.schedule_next();
            }
        } else {
            let _ = self.schedule_next();
        }
    }

    pub fn list_tasks(&self) -> Vec<(u64, &'static str, TaskState, u8, u64)> {
        let mut list = Vec::new();
        for t in &self.tasks {
            list.push((t.id.0, t.name, t.state, t.priority, t.runtime_ticks));
        }
        list
    }
}

pub static SCHEDULER: Mutex<TaskScheduler> = Mutex::new(TaskScheduler::new());

static mut IDLE_CYCLES: u64 = 0;
static mut TELEMETRY_CYCLES: u64 = 0;

fn idle_task_worker() {
    unsafe {
        IDLE_CYCLES = IDLE_CYCLES.wrapping_add(1);
    }
}

fn telemetry_task_worker() {
    unsafe {
        TELEMETRY_CYCLES = TELEMETRY_CYCLES.wrapping_add(1);
    }
}

pub fn init_scheduler() {
    let mut sched = SCHEDULER.lock();
    sched.spawn("idle_worker", idle_task_worker, 1);
    sched.spawn("telemetry_worker", telemetry_task_worker, 2);
}
