use core::arch::naked_asm;

use super::{console, trap};
use crate::{
    entry::{self, PrimaryCpuInitInfo},
    fdt,
};

unsafe extern "C" {
    static __bss_start: u8;
    static __bss_stop: u8;
    static __cpu0_stack: u8;
    static __cpu0_stack_top: u8;
    static __kernel_code_end: u8;
}

/// Machine-mode entry for the selected RV32 boot platform.
///
/// # Safety
/// The boot hart must be in M-mode with the image at its linked address.
/// QEMU supplies the hart ID in `a0` and the physical FDT address in `a1`.
/// ESP-IDF enters on hart 0 with initialized UART0 and uses the embedded FDT.
/// Only one hart may enter this image.
#[unsafe(naked)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".head.text")]
unsafe extern "C" fn _head() -> ! {
    naked_asm!(
        "csrci mstatus, 8",
        ".if {trap_mode} == 0",
        "csrw mie, zero",
        ".endif",
        "csrw mscratch, zero", // No CPU area is bound at reset.
        ".option push",
        ".option norelax",
        "lla gp, __global_pointer$", // 建立 gp
        ".option pop",
        "lla t0, {early_trap}",
        "ori t0, t0, {trap_mode}",
        "csrw mtvec, t0",
        "lla sp, __cpu0_stack_top", // 建立预留栈
        "mv tp, zero", // 没有线程局部状态
        "tail {primary_entry}",
        early_trap = sym trap::__someboot_riscv32_early_trap,
        primary_entry = sym primary_entry,
        trap_mode = const ax_cpu::boot::MACHINE_TRAP_MODE,
    )
}

unsafe extern "C" fn primary_entry(_hart_id: usize, firmware_fdt: usize) -> ! {
    // SAFETY: _head establishes the exclusive boot context with a valid stack.
    unsafe { clear_bss() };
    #[cfg(feature = "esp32p4")]
    super::clic::init();
    // SAFETY: the boot hart owns the selected UART with IRQs masked.
    if let Err(reason) = unsafe { console::init() } {
        crate::console::report_initialization_failure(reason);
        trap::park();
    }
    println!("RV32: someboot primary entry");
    #[cfg(feature = "esp32p4")]
    let fdt_paddr = super::esp32p4::boot_fdt(firmware_fdt);
    #[cfg(not(feature = "esp32p4"))]
    let fdt_paddr = firmware_fdt;
    if !fdt::set_fdt_addr_phys_if_valid(fdt_paddr) {
        entry::abort_boot(format_args!("invalid RV32 boot DTB"));
    }
    let kernel_start = _head as *const () as usize;
    entry::primary_init_early(PrimaryCpuInitInfo {
        kernel_start: kernel_start.into(),
        kernel_end: (&raw const __kernel_code_end as usize).into(),
        kernel_start_link: crate::consts::VM_LOAD_ADDRESS.into(),
    });
    super::initialize_clint();
    super::initialize_timebase();
    crate::prime_entry()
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
