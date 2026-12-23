//! Machine-mode handoff and trap setup for the RV32 flat boot path.

/// Installs the supplied machine trap vector.
///
/// # Safety
/// `address` must be an aligned, mapped M-mode trap vector retained for the
/// lifetime of the boot runtime.
pub unsafe fn install_boot_vector(address: usize) {
    // SAFETY: the caller establishes the vector mapping and boot lifetime.
    unsafe { core::arch::asm!("csrw mtvec, {}", in(reg) address, options(nostack)) };
}

/// Transfers to an entry on the reserved primary stack.
///
/// # Safety
/// The identity-mapped entry and aligned stack must remain valid. The caller
/// must have masked machine interrupts and leave no values requiring drop.
pub unsafe fn jump_to(_argument: usize, stack: usize, entry: usize) -> ! {
    // SAFETY: this is a terminal M-mode handoff with valid identity mappings.
    unsafe {
        core::arch::asm!(
            "mv sp, {stack}",
            "jr {entry}",
            stack = in(reg) stack,
            entry = in(reg) entry,
            options(noreturn),
        );
    }
}

/// Installs the runtime machine trap vector with IRQs masked.
pub fn init_trap() {
    assert!(!super::interrupt::irqs_enabled());
    assert!((super::trap::vector as *const () as usize).is_multiple_of(4));
    // SAFETY: the retained vector saves the current kernel's integer state.
    unsafe { install_boot_vector(super::trap::vector as *const () as usize) };
}
