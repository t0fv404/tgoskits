//! RV32 RISC-V registers used by boot-time CPU-local binding.

pub use riscv::register::sstatus::Sstatus;

pub use super::local_state::{CpuEntryState, TaskEntryState};

/// Reads the hardware thread identifier from `mhartid`.
pub fn read_mhartid() -> usize {
    let value;
    // SAFETY: reading mhartid does not change processor state.
    unsafe { core::arch::asm!("csrr {}, mhartid", out(reg) value, options(nomem, nostack)) };
    value
}

/// Reads the CPU-owned machine scratch register.
#[cfg(kernel_tls)]
pub fn read_mscratch() -> usize {
    riscv::register::mscratch::read()
}

/// Installs the permanent CPU-area pointer in the machine scratch register.
///
/// # Safety
/// The pointer must name the initialized permanent CPU area and remain mapped
/// while M-mode traps can execute.
#[cfg(kernel_tls)]
pub unsafe fn write_mscratch(value: usize) {
    // SAFETY: the caller owns offline CPU initialization with machine IRQs masked.
    unsafe { riscv::register::mscratch::write(value) };
}

#[path = "../riscv/registers.rs"]
mod general;
pub use general::{GeneralRegisters, GprIndex, read_tp, write_tp};
#[cfg(kernel_tls)]
pub use general::{read_thread_pointer, write_thread_pointer};
