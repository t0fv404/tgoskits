#![no_std]
#![no_main]

use core::{arch::asm, panic::PanicInfo};

use fdt_raw::Fdt;
use someboot::riscv32::BootConsole;

// Read through a pointer so the check observes the bytes set by the entry.
#[used]
static mut BSS_PROBE: u32 = 0;

unsafe extern "C" {
    static __cpu0_stack: u8;
    static __cpu0_stack_top: u8;
}

// This fixture consumes the real entry handoff without linking ax-runtime.
#[unsafe(no_mangle)]
fn __someboot_riscv32_continue(hart_id: usize, fdt_paddr: usize, console: &mut BootConsole) -> ! {
    match check_entry(hart_id, fdt_paddr) {
        Ok(()) => console.write_bytes(b"RV32_ENTRY_OK\r\n"),
        Err(reason) => {
            console.write_bytes(b"RV32_ENTRY_FAILED: ");
            console.write_bytes(reason.as_bytes());
            console.write_bytes(b"\r\n");
        }
    }
    halt()
}

fn check_entry(hart_id: usize, fdt_paddr: usize) -> Result<(), &'static str> {
    let (observed_hart, status, mie, sp, gp, expected_gp): (
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
    );
    // SAFETY: this fixture is entered in M-mode with a live stack; reads do not
    // modify the CPU state. Disable relaxation for the independent GP check.
    unsafe {
        asm!(
            "csrr {hart}, mhartid",
            "csrr {status}, mstatus",
            "csrr {mie}, mie",
            "mv {sp}, sp",
            "mv {gp}, gp",
            ".option push",
            ".option norelax",
            "lla {expected_gp}, __global_pointer$",
            ".option pop",
            hart = out(reg) observed_hart,
            status = out(reg) status,
            mie = out(reg) mie,
            sp = out(reg) sp,
            gp = out(reg) gp,
            expected_gp = out(reg) expected_gp,
            options(nomem, nostack),
        );
    }
    let stack_start = &raw const __cpu0_stack as usize;
    let stack_top = &raw const __cpu0_stack_top as usize;
    if !(stack_start <= sp && sp <= stack_top && sp.is_multiple_of(16)) {
        return Err("invalid boot stack");
    }
    if gp != expected_gp {
        return Err("invalid global pointer");
    }
    if hart_id != observed_hart || status & (1 << 3) != 0 || mie != 0 {
        return Err("unexpected hart or machine IRQ state");
    }
    // SAFETY: only this hart accesses the aligned BSS probe after the entry.
    if unsafe { (&raw const BSS_PROBE).read_volatile() } != 0 {
        return Err("BSS was not cleared");
    }

    check_fdt(hart_id, fdt_paddr, stack_start..stack_top)
}

fn check_fdt(
    hart_id: usize,
    fdt_paddr: usize,
    stack: core::ops::Range<usize>,
) -> Result<(), &'static str> {
    if fdt_paddr == 0 {
        return Err("missing QEMU FDT");
    }
    // SAFETY: the QEMU virt reset stub supplies a readable, live FDT in a1.
    let fdt = unsafe { Fdt::from_ptr(fdt_paddr as *mut u8) }.map_err(|_| "invalid QEMU FDT")?;
    if !fdt.memory().any(|memory| {
        memory.regions().any(|ram| {
            ram.address <= stack.start as u64
                && ram
                    .address
                    .checked_add(ram.size)
                    .is_some_and(|end| stack.end as u64 <= end)
        })
    }) {
        return Err("boot stack is outside FDT RAM");
    }
    if !fdt.find_children_by_path("/cpus").any(|node| {
        node.name().starts_with("cpu@")
            && node
                .reg()
                .and_then(|mut regs| regs.next())
                .is_some_and(|id| id.address == hart_id as u64)
    }) {
        return Err("boot hart is absent from FDT");
    }
    Ok(())
}

#[panic_handler]
fn panic(_: &PanicInfo<'_>) -> ! {
    halt()
}

fn halt() -> ! {
    loop {
        // SAFETY: the fixture is finished and has no enabled interrupts.
        unsafe { asm!("wfi", options(nomem, nostack)) };
    }
}
