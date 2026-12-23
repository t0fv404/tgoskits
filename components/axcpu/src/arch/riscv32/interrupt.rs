//! Machine-mode local interrupt control for the RV32 flat boot path.

/// Returns whether global machine interrupts are enabled.
pub fn irqs_enabled() -> bool {
    let value: usize;
    // SAFETY: reading mstatus does not change processor state.
    unsafe { core::arch::asm!("csrr {}, mstatus", out(reg) value, options(nomem, nostack)) };
    value & (1 << 3) != 0
}

/// Disables global machine interrupt delivery.
pub fn disable_irqs() {
    // SAFETY: clearing MIE only masks local machine interrupts.
    unsafe { core::arch::asm!("csrci mstatus, 8", options(nomem, nostack)) };
}

/// Enables global machine interrupt delivery.
pub fn enable_irqs() {
    // SAFETY: the caller establishes the M-mode trap-vector contract first.
    unsafe { core::arch::asm!("csrsi mstatus, 8", options(nomem, nostack)) };
}

/// Waits for a machine interrupt while preserving the masked state.
pub fn halt() {
    disable_irqs();
    loop {
        // SAFETY: this is a terminal boot path with M-mode interrupts masked.
        unsafe { core::arch::asm!("wfi", options(nomem, nostack)) };
    }
}

/// Waits for the next local machine interrupt.
pub fn wait_for_irqs() {
    // SAFETY: wfi retains the active kernel context and interrupt state.
    unsafe { core::arch::asm!("wfi", options(nostack)) };
}

/// Waits with global IRQs masked, then enables delivery before returning.
pub fn wait_for_irqs_disabled() {
    assert!(!irqs_enabled());
    wait_for_irqs();
    enable_irqs();
}
