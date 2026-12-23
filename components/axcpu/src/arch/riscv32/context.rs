//! Machine trap image and shared integer kernel task contexts.

pub use super::trap::TrapFrame;
#[cfg(feature = "context")]
#[path = "../riscv/task_context.rs"]
mod task_context;
#[cfg(feature = "context")]
pub use task_context::TaskContext;
