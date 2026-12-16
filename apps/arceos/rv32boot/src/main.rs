#![no_std]
#![no_main]

use core::{arch::asm, ops::Range, panic::PanicInfo};

use fdt_raw::{Fdt, Header};
use someboot::mem::{MemoryDescriptor, MemoryType, memory_map};

// Read through a pointer so the check observes the bytes set by the entry.
#[used]
static mut BSS_PROBE: u32 = 0;

// A fixture-only template: no cpu-local runtime is linked at this checkpoint.
#[used]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".percpu.template.header")]
static __CPU_LOCAL_AREA_PREFIX: [u8; 64] = [0; 64];

#[used]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".percpu.template.end")]
static __CPU_LOCAL_TEMPLATE_END: u8 = 0;

unsafe extern "C" {
    static __cpu0_stack: u8;
    static __cpu0_stack_top: u8;
    static __kernel_code_end: u8;
    fn _head();
}

// This fixture consumes the real entry handoff without linking ax-runtime.
#[unsafe(no_mangle)]
fn __someboot_riscv32_continue(hart_id: usize, original_fdt_paddr: usize) -> ! {
    let memory_map = memory_map();
    match check_entry(hart_id, original_fdt_paddr, memory_map) {
        Ok(()) => {
            for region in memory_map {
                let range = physical_range(region);
                someboot::println!(
                    "  {} {:#x}..{:#x}",
                    region.memory_type,
                    range.start,
                    range.end
                );
            }
            someboot::println!("RV32_ENTRY_OK");
        }
        Err(reason) => someboot::println!("RV32_ENTRY_FAILED: {reason}"),
    }
    halt()
}

fn check_entry(
    hart_id: usize,
    original_fdt_paddr: usize,
    memory_map: &[MemoryDescriptor],
) -> Result<(), &'static str> {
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

    check_saved_fdt(
        hart_id,
        original_fdt_paddr,
        stack_start..stack_top,
        memory_map,
    )?;
    let layout = someboot::smp::reserved_percpu_layout().ok_or("missing per-CPU reservation")?;
    if layout.area_count != 1
        || !covers(
            memory_map,
            layout.runtime_base..layout.runtime_base + layout.area_stride,
            MemoryType::PerCpuData,
        )
    {
        return Err("expected one reserved per-CPU region");
    }
    check_memory_map(memory_map)
}

fn check_saved_fdt(
    hart_id: usize,
    original_fdt_paddr: usize,
    stack: Range<usize>,
    map: &[MemoryDescriptor],
) -> Result<(), &'static str> {
    let copied = someboot::fdt_addr_phys().ok_or("missing DTB copy")?;
    if copied == original_fdt_paddr {
        return Err("DTB address still points to the original");
    }
    let header_end = copied
        .checked_add(size_of::<Header>())
        .ok_or("DTB header range overflows")?;
    if !covers(map, copied..header_end, MemoryType::Reserved) {
        return Err("DTB copy header is not reserved");
    }
    let ptr = copied as *mut u8;
    // SAFETY: someboot publishes the copy in identity-mapped RAM, and the map
    // covers the complete header. No other hart or allocator can write to it.
    let header = unsafe { Header::from_ptr(ptr) }.map_err(|_| "invalid DTB copy header")?;
    let end = copied
        .checked_add(header.totalsize as usize)
        .filter(|&end| end >= header_end)
        .ok_or("invalid DTB copy size")?;
    if !covers(map, copied..end, MemoryType::Reserved) {
        return Err("DTB copy is not reserved");
    }
    // SAFETY: the validated header and the full blob are covered by the same
    // boot RAM reservation, and the copy stays immutable during this check.
    let fdt = unsafe { Fdt::from_ptr(ptr) }.map_err(|_| "invalid DTB copy")?;
    if let Some(args) = fdt.chosen().and_then(|chosen| chosen.bootargs())
        && !args.is_empty()
        && someboot::cmdline() != Some(args)
    {
        return Err("someboot did not capture DTB boot arguments");
    }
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

fn check_memory_map(map: &[MemoryDescriptor]) -> Result<(), &'static str> {
    let image = _head as *const () as usize..&raw const __kernel_code_end as usize;
    if !covers(map, image, MemoryType::KImage) {
        return Err("kernel image or boot stack is not reserved");
    }
    for (index, region) in map.iter().enumerate() {
        let range = physical_range(region);
        if map[index + 1..]
            .iter()
            .map(physical_range)
            .any(|other| range.start < other.end && other.start < range.end)
        {
            return Err("boot memory regions overlap");
        }
    }
    Ok(())
}

fn covers(map: &[MemoryDescriptor], required: Range<usize>, kind: MemoryType) -> bool {
    map.iter().any(|region| {
        let range = physical_range(region);
        region.memory_type == kind && range.start <= required.start && required.end <= range.end
    })
}

fn physical_range(region: &MemoryDescriptor) -> Range<usize> {
    region.physical_start..region.physical_start + region.size_in_bytes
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
