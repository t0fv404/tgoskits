use core::arch::{asm, global_asm};

unsafe extern "C" {
    pub(super) fn __someboot_riscv32_early_trap();
}

pub(crate) fn park() -> ! {
    loop {
        // SAFETY: this is a terminal M-mode path with interrupts masked.
        unsafe { asm!("wfi", options(nomem, nostack)) };
    }
}

global_asm!(
    r#".pushsection .text.__someboot_riscv32_early_trap, "ax""#,
    ".balign {alignment}",
    ".global __someboot_riscv32_early_trap",
    "__someboot_riscv32_early_trap:",
    "2: wfi",
    "j 2b",
    ".popsection",
    alignment = const ax_cpu::boot::MACHINE_TRAP_ALIGNMENT,
);
