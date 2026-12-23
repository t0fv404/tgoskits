//! Machine-mode handoff and trap setup for the RV32 flat boot path.

/// Required alignment of the machine trap vector in the selected interrupt mode.
pub const MACHINE_TRAP_ALIGNMENT: usize = if cfg!(feature = "riscv32-clic") {
    64
} else {
    4
};

/// Machine trap-vector mode bits to place in `mtvec`.
pub const MACHINE_TRAP_MODE: usize = if cfg!(feature = "riscv32-clic") { 3 } else { 0 };

/// Installs the supplied machine trap vector.
///
/// # Safety
/// `address` must meet [`MACHINE_TRAP_ALIGNMENT`] and point to a mapped M-mode
/// trap vector retained for the lifetime of the boot runtime.
pub unsafe fn install_boot_vector(address: usize) {
    // SAFETY: the caller establishes the vector mapping and boot lifetime.
    unsafe {
        core::arch::asm!("csrw mtvec, {}", in(reg) address | MACHINE_TRAP_MODE, options(nostack))
    };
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
    let vector = super::trap::__axcpu_riscv32_trap_vector as *const () as usize;
    assert!(vector.is_multiple_of(MACHINE_TRAP_ALIGNMENT));
    // SAFETY: the retained vector saves the current kernel's integer state.
    unsafe { install_boot_vector(vector) };
}
