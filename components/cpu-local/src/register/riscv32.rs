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
    // boot-context header at a fixed offset owns the current-context pointer.
    unsafe { registers::write_tp(area_base) };
}

pub(super) unsafe fn read_cpu_base() -> Result<usize, CpuLocalError> {
    let area_base = registers::read_tp();
    if area_base == 0 {
        return Ok(0);
    }
    Ok(area_base)
}

pub(super) unsafe fn read_current_context(area_base: usize) -> usize {
    unsafe { area_runtime_anchor(area_base) }.current_context_raw()
}

unsafe fn area_runtime_anchor(area_base: usize) -> &'static crate::CpuRuntimeAnchor {
    // SAFETY: shared callers pass the area selected by the installed tp.
    unsafe { &*((area_base + crate::CPU_AREA_RUNTIME_ANCHOR_OFFSET) as *const _) }
}
