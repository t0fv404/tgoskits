use core::arch::global_asm;

unsafe extern "C" {
    pub(super) fn __someboot_riscv32_early_trap();
}

// 调试用
global_asm!(
    r#".pushsection .text.__someboot_riscv32_early_trap, "ax""#,
    ".balign 4",
    ".global __someboot_riscv32_early_trap",
    "__someboot_riscv32_early_trap:",
    "2: wfi",
    "j 2b",
    ".popsection",
);
