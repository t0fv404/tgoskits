use ax_cpu::registers;

use super::*;

pub(super) const CURRENT_MODEL: ArchitectureCurrentModel = ArchitectureCurrentModel {
    linux_current: CurrentContextSource::RuntimeAnchor,
    unikernel_tls: CurrentContextSource::RuntimeAnchor,
};

pub(super) struct Backend;

impl ArchitectureRegisterBackend for Backend {}

pub(super) fn validate_environment() -> Result<(), CpuLocalError> {
    Ok(())
}

pub(super) unsafe fn install_cpu_base(area_base: usize, _boot_context: usize) {
    // SAFETY: the caller binds one offline CPU with traps disabled. The
    // machine scratch register owns the permanent area while tp can hold task
    // TLS. The non-TLS image retains its existing tp-owned area convention.
    unsafe {
        #[cfg(kernel_tls)]
        registers::write_mscratch(area_base);
        #[cfg(not(kernel_tls))]
        registers::write_tp(area_base);
    };
}

pub(super) unsafe fn read_cpu_base() -> Result<usize, CpuLocalError> {
    #[cfg(kernel_tls)]
    let area_base = registers::read_mscratch();
    #[cfg(not(kernel_tls))]
    let area_base = registers::read_tp();
    Ok(area_base)
}

pub(super) unsafe fn read_current_context(area_base: usize) -> usize {
    unsafe { area_runtime_anchor(area_base) }.current_context_raw()
}

unsafe fn area_runtime_anchor(area_base: usize) -> &'static crate::CpuRuntimeAnchor {
    // SAFETY: shared callers pass the area selected by the installed CPU base.
    unsafe { &*((area_base + crate::CPU_AREA_RUNTIME_ANCHOR_OFFSET) as *const _) }
}

#[cfg(kernel_tls)]
pub(super) unsafe fn read_kernel_tls() -> usize {
    registers::read_tp()
}

#[cfg(kernel_tls)]
pub(super) unsafe fn write_kernel_tls(value: usize) {
    // SAFETY: the caller pins the owning task and keeps its TLS allocation live.
    unsafe { registers::write_tp(value) };
}
