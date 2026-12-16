use core::arch::naked_asm;

use super::{console, trap};
use crate::{
    entry::{self, PrimaryCpuInitInfo},
    fdt,
};

unsafe extern "Rust" {
    fn __someboot_riscv32_continue(hart_id: usize, fdt_paddr: usize) -> !;
}

unsafe extern "C" {
    static __bss_start: u8;
    static __bss_stop: u8;
    static __cpu0_stack: u8;
    static __cpu0_stack_top: u8;
    static __kernel_code_end: u8;
}

/// QEMU virt reset target with `-bios none`.
///
/// # Safety
/// The boot hart must be in M-mode with the image at its linked address.
/// `a0` must be its hart ID and `a1` the physical address of the QEMU FDT.
/// Only one hart may enter this image.
#[unsafe(naked)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".head.text")]
unsafe extern "C" fn _head() -> ! {
    naked_asm!(
        "csrci mstatus, 8",
        "csrw mie, zero", // 关掉终端始能
        ".option push",
        ".option norelax",
        "lla gp, __global_pointer$", // 建立 gp
        ".option pop",
        "lla t0, {early_trap}",
        "csrw mtvec, t0", // 安装异常入口
        "lla sp, __cpu0_stack_top", // 建立预留栈
        "mv tp, zero", // 没有线程局部状态
        "tail {primary_entry}",
        early_trap = sym trap::__someboot_riscv32_early_trap,
        primary_entry = sym primary_entry,
    )
}

unsafe extern "C" fn primary_entry(hart_id: usize, fdt_paddr: usize) -> ! {
    // SAFETY: _head establishes the exclusive boot context with a valid stack.
    unsafe { clear_bss() };
    // SAFETY: the single QEMU boot hart owns the fixed UART with IRQs masked.
    if let Err(reason) = unsafe { console::init() } {
        crate::console::report_initialization_failure(reason);
        trap::park();
    }
    println!("RV32: someboot primary entry");
    if !fdt::set_fdt_addr_phys_if_valid(fdt_paddr) {
        entry::abort_boot(format_args!("invalid QEMU DTB"));
    }
    let kernel_start = _head as *const () as usize;
    entry::primary_init_early(PrimaryCpuInitInfo {
        kernel_start: kernel_start.into(),
        kernel_end: (&raw const __kernel_code_end as usize).into(),
        kernel_start_link: crate::consts::VM_LOAD_ADDRESS.into(),
    });
    // SAFETY: early init published the boot map and DTB copy. The original
    // address is passed only for comparison and must not be dereferenced.
    unsafe { __someboot_riscv32_continue(hart_id, fdt_paddr) }
}

/// # Safety
/// The boot hart must exclusively own the linker-defined BSS and boot stack.
unsafe fn clear_bss() {
    let start = &raw const __bss_start as usize;
    let end = &raw const __bss_stop as usize;
    let stack_start = &raw const __cpu0_stack as usize;
    let stack_end = &raw const __cpu0_stack_top as usize;

    // SAFETY: both ranges are within the writable BSS and skip the active stack.
    unsafe {
        clear_bss_range(start, stack_start.min(end));
        clear_bss_range(stack_end.max(start), end);
    }
}

/// # Safety
/// A nonempty range must be exclusively writable and outside the active stack.
unsafe fn clear_bss_range(start: usize, end: usize) {
    if start < end {
        // SAFETY: the caller grants exclusive access to this nonempty range.
        unsafe { (start as *mut u8).write_bytes(0, end - start) };
    }
}
