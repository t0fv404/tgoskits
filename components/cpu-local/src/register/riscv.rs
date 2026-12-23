use ax_cpu::registers;
#[cfg(all(kernel_tls, target_arch = "riscv64"))]
use ax_cpu::registers::read_sscratch as read_scratch;
#[cfg(target_arch = "riscv64")]
use ax_cpu::registers::write_sscratch as write_scratch;
#[cfg(all(kernel_tls, target_arch = "riscv32"))]
use ax_cpu::registers::{read_mscratch as read_scratch, write_mscratch as write_scratch};

use super::*;

pub(super) const CURRENT_MODEL: ArchitectureCurrentModel = ArchitectureCurrentModel {
    #[cfg(target_arch = "riscv64")]
    linux_current: CurrentContextSource::ArchitectureRegister,
    #[cfg(target_arch = "riscv32")]
    linux_current: CurrentContextSource::RuntimeAnchor,
    unikernel_tls: CurrentContextSource::RuntimeAnchor,
};

pub(super) struct Backend;

impl ArchitectureRegisterBackend for Backend {}

pub(super) fn validate_environment() -> Result<(), CpuLocalError> {
    Ok(())
}

pub(super) unsafe fn install_cpu_base(_area_base: usize, _boot_context: usize) {
    // SAFETY: offline initialization excludes traps and both addresses are
    // within the initialized CPU area that stays mapped until shutdown.
    unsafe {
        core::cfg_select! {
            kernel_tls => write_scratch(_area_base),
            target_arch = "riscv32" => registers::write_tp(_area_base),
            target_arch = "riscv64" => {
                registers::write_tp(_boot_context);
                write_scratch(0);
            }
        }
    }
}

pub(super) unsafe fn read_cpu_base() -> Result<usize, CpuLocalError> {
    core::cfg_select! {
        kernel_tls => Ok(read_scratch()),
        target_arch = "riscv32" => Ok(registers::read_tp()),
        target_arch = "riscv64" => {
            let current = registers::read_tp();
            if current == 0 {
                return Ok(0);
            }
            // SAFETY: LinuxCurrent tp only names a pinned, live current header.
            unsafe { &*(current as *const ExecutionContextHeader) }
                .cpu_area_base()
                .ok_or(CpuLocalError::CurrentContextMismatch)
        }
    }
}

pub(super) unsafe fn read_current_context(area_base: usize) -> usize {
    if cfg!(all(target_arch = "riscv64", not(kernel_tls))) {
        registers::read_tp()
    } else {
        // SAFETY: shared callers pass the base of a live installed CPU area.
        let area = unsafe { CpuAreaRef::from_installed_base(area_base) };
        area.runtime_anchor().current_context_raw()
    }
}

#[cfg(target_arch = "riscv64")]
pub(super) unsafe fn write_current_context(value: usize) {
    if !cfg!(kernel_tls) {
        // SAFETY: the caller owns current publication and retains the header.
        unsafe { registers::write_tp(value) };
    }
}

#[cfg(kernel_tls)]
pub(super) unsafe fn read_kernel_tls() -> usize {
    registers::read_thread_pointer().as_usize()
}

#[cfg(kernel_tls)]
pub(super) unsafe fn write_kernel_tls(value: usize) {
    // SAFETY: the caller owns the TLS transition and keeps its allocation live.
    unsafe { registers::write_thread_pointer(ax_cpu::context::KernelTlsBase::new(value)) };
}
