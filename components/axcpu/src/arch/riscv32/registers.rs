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

/// Reads the current thread pointer register.
pub fn read_tp() -> usize {
    let value;
    // SAFETY: this copies the register value without dereferencing it.
    unsafe { core::arch::asm!("mv {}, tp", out(reg) value, options(nomem, nostack)) };
    value
}

/// Installs the permanent CPU-area pointer in `tp`.
///
/// # Safety
/// The pointer must name the selected area's initialized permanent boot
/// context, and the area must stay mapped until shutdown.
pub unsafe fn write_tp(value: usize) {
    // SAFETY: the caller owns the initial CPU-local register binding.
    unsafe { core::arch::asm!("mv tp, {}", in(reg) value, options(nomem, nostack)) };
}

#[path = "../riscv/registers.rs"]
mod general;
pub use general::{GeneralRegisters, GprIndex};
