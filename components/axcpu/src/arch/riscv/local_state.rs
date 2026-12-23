//! RISC-V trap state embedded in the architecture-neutral CPU-local reserves.

#[cfg(target_arch = "riscv64")]
use core::mem::offset_of;

/// CPU-owned state used by user/kernel trap stack handoff.
#[repr(C)]
#[derive(Default)]
pub struct CpuEntryState {
    pub(crate) kernel_stack_pointer: usize,
    pub(crate) user_trap_frame: usize,
    pub(crate) entry_scratch0: usize,
    pub(crate) entry_scratch1: usize,
}

/// Task-owned scratch needed while recovering the CPU area from `tp`.
#[repr(C)]
#[derive(Default)]
pub struct TaskEntryState {
    pub(crate) scratch0: usize,
    pub(crate) scratch1: usize,
}

#[cfg(target_arch = "riscv64")]
pub(crate) const CPU_KERNEL_STACK_POINTER_OFFSET: usize =
    offset_of!(CpuEntryState, kernel_stack_pointer);
#[cfg(target_arch = "riscv64")]
pub(crate) const CPU_USER_TRAP_FRAME_OFFSET: usize = offset_of!(CpuEntryState, user_trap_frame);
#[cfg(all(target_arch = "riscv64", kernel_tls))]
pub(crate) const CPU_ENTRY_SCRATCH0_OFFSET: usize = offset_of!(CpuEntryState, entry_scratch0);
#[cfg(all(target_arch = "riscv64", kernel_tls))]
pub(crate) const CPU_ENTRY_SCRATCH1_OFFSET: usize = offset_of!(CpuEntryState, entry_scratch1);
#[cfg(all(target_arch = "riscv64", not(kernel_tls)))]
pub(crate) const THREAD_SCRATCH0_OFFSET: usize = offset_of!(TaskEntryState, scratch0);
#[cfg(all(target_arch = "riscv64", not(kernel_tls)))]
pub(crate) const THREAD_SCRATCH1_OFFSET: usize = offset_of!(TaskEntryState, scratch1);
