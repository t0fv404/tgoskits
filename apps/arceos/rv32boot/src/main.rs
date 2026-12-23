#![no_std]
#![no_main]

use core::{arch::asm, ops::Range, panic::PanicInfo};

use fdt_raw::{Fdt, Header};
use someboot::mem::{MemoryDescriptor, MemoryType, memory_map};

// Read through a pointer so the check observes the bytes set by the entry.
#[used]
static mut BSS_PROBE: u32 = 0;

unsafe extern "C" {
    static __kernel_code_end: u8;
    fn _head();
}

/// Exercises typed CPU-local construction before the full runtime is linked.
///
/// # Safety
/// Enter once on the final boot stack with machine interrupts masked.
#[unsafe(no_mangle)]
unsafe extern "C" fn __someboot_main() -> ! {
    use core::{num::NonZeroU32, ptr::NonNull};

    let reserved = someboot::smp::reserved_percpu_layout().expect("missing CPU-area reservation");
    let region = ax_percpu::PerCpuRegion::new(
        NonNull::new(reserved.runtime_base as *mut u8).expect("missing CPU-area address"),
        reserved.area_stride,
        NonZeroU32::new(reserved.area_count).expect("missing primary CPU"),
    );
    // SAFETY: the single boot hart exclusively owns the permanent reservation.
    let layout =
        unsafe { ax_percpu::initialize_layout(region) }.expect("CPU-area initialization failed");
    let index = ax_percpu::CpuIndex::try_from(0).expect("invalid primary CPU index");
    let area = layout.area(index).expect("missing primary CPU area");
    // SAFETY: typed initialization finished before this offline CPU binds it.
    unsafe {
        someboot::initialize_primary_runtime();
        cpu_local::install_cpu_area(area.cpu_area().expect("invalid CPU area"))
            .expect("CPU-area binding failed");
    }
    ax_plat::call_main(
        someboot::smp::early_current_cpu_idx(),
        someboot::fdt_addr_phys().unwrap_or(0),
    )
}

#[ax_plat::main]
fn app_main(cpu_idx: usize, fdt: usize) -> ! {
    match check_entry(cpu_idx, fdt, memory_map()).and_then(|()| check_cpu_local_binding(cpu_idx)) {
        Ok(()) => someboot::println!("RV32_ENTRY_OK"),
        Err(reason) => someboot::println!("RV32_ENTRY_FAILED: {reason}"),
    }
    halt()
}

fn check_entry(cpu_idx: usize, fdt: usize, map: &[MemoryDescriptor]) -> Result<(), &'static str> {
    let (observed_hart, status, sp, gp, expected_gp): (usize, usize, usize, usize, usize);
    // SAFETY: this fixture is entered in M-mode with a live stack; reads do not
    // modify the CPU state. Disable relaxation for the independent GP check.
    unsafe {
        asm!(
            "csrr {hart}, mhartid",
            "csrr {status}, mstatus",
            "mv {sp}, sp",
            "mv {gp}, gp",
            ".option push",
            ".option norelax",
            "lla {expected_gp}, __global_pointer$",
            ".option pop",
            hart = out(reg) observed_hart,
            status = out(reg) status,
            sp = out(reg) sp,
            gp = out(reg) gp,
            expected_gp = out(reg) expected_gp,
            options(nomem, nostack),
        );
    }
    if gp != expected_gp {
        return Err("invalid global pointer");
    }
    if cpu_idx != 0 || status & (1 << 3) != 0 || !local_irqs_masked() {
        return Err("unexpected logical CPU or machine IRQ state");
    }
    // SAFETY: only this hart accesses the aligned BSS probe after the entry.
    if unsafe { (&raw const BSS_PROBE).read_volatile() } != 0 {
        return Err("BSS was not cleared");
    }

    let layout = someboot::smp::reserved_percpu_layout().ok_or("missing per-CPU reservation")?;
    let area = layout.runtime_base..layout.runtime_base + layout.area_stride;
    if layout.area_count != 1 || !covers(map, area.clone(), MemoryType::PerCpuData) {
        return Err("expected one reserved per-CPU region");
    }
    if !area.contains(&sp) || !sp.is_multiple_of(16) {
        return Err("not running on the reserved primary stack");
    }
    check_saved_fdt(observed_hart, fdt, area, map)?;
    check_memory_map(map)
}

#[cfg(not(feature = "esp32p4"))]
fn local_irqs_masked() -> bool {
    let mie: usize;
    // SAFETY: this fixture runs in machine mode and only reads the CSR.
    unsafe { asm!("csrr {mie}, mie", mie = out(reg) mie, options(nomem, nostack)) };
    mie == 0
}

#[cfg(feature = "esp32p4")]
fn local_irqs_masked() -> bool {
    use someboot::riscv32::irq::{irq_enabled, systimer_irq};

    const MACHINE_SOFTWARE_IRQ: usize = 3;
    !irq_enabled(MACHINE_SOFTWARE_IRQ) && !irq_enabled(systimer_irq().raw())
}

fn check_saved_fdt(
    hart_id: usize,
    copied: usize,
    cpu_area: Range<usize>,
    map: &[MemoryDescriptor],
) -> Result<(), &'static str> {
    if copied == 0 {
        return Err("missing DTB copy");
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
    #[cfg(not(feature = "esp32p4"))]
    {
        let frequency = fdt
            .find_by_path("/cpus")
            .and_then(|cpus| cpus.find_property("timebase-frequency"))
            .and_then(|property| property.as_u32())
            .filter(|&frequency| frequency != 0)
            .ok_or("missing timebase frequency")?;
        if someboot::riscv32::timebase_frequency() != frequency as usize {
            return Err("timebase frequency differs from FDT");
        }
    }
    if let Some(args) = fdt.chosen().and_then(|chosen| chosen.bootargs())
        && !args.is_empty()
        && someboot::cmdline() != Some(args)
    {
        return Err("someboot did not capture DTB boot arguments");
    }
    if !fdt.memory().any(|memory| {
        memory.regions().any(|ram| {
            ram.address <= cpu_area.start as u64
                && ram
                    .address
                    .checked_add(ram.size)
                    .is_some_and(|end| cpu_area.end as u64 <= end)
        })
    }) {
        return Err("primary CPU area is outside FDT RAM");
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

fn check_cpu_local_binding(cpu_idx: usize) -> Result<(), &'static str> {
    let expected_index = ax_percpu::CpuIndex::try_from(cpu_idx).map_err(|_| "invalid CPU index")?;
    // SAFETY: this single-hart boot fixture cannot migrate or take local IRQs.
    unsafe {
        cpu_local::with_cpu_pin(|pin| {
            let area = pin.area();
            if area.cpu_index() != expected_index {
                return Err("CPU-local pin selected the wrong logical CPU");
            }
            let runtime_cpu = ax_percpu::current_cpu_index(pin);
            if runtime_cpu != expected_index {
                return Err("ax-percpu reports the wrong current CPU");
            }
            Ok(())
        })
    }
    .map_err(|_| "CPU-local area is not installed")?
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
fn panic(info: &PanicInfo<'_>) -> ! {
    someboot::println!("RV32_ENTRY_FAILED: {info}");
    halt()
}

fn halt() -> ! {
    loop {
        // SAFETY: the fixture is finished and has no enabled interrupts.
        unsafe { asm!("wfi", options(nomem, nostack)) };
    }
}

// The entry fixture runs before heap initialization and must not allocate.
struct BootAllocator;

// SAFETY: allocation always fails, so this allocator never creates aliases or
// transfers ownership of storage. No successful allocation can be deallocated.
unsafe impl core::alloc::GlobalAlloc for BootAllocator {
    unsafe fn alloc(&self, _layout: core::alloc::Layout) -> *mut u8 {
        core::ptr::null_mut()
    }

    unsafe fn dealloc(&self, _pointer: *mut u8, _layout: core::alloc::Layout) {
        unreachable!("the entry fixture cannot own a heap allocation");
    }
}

#[global_allocator]
static BOOT_ALLOCATOR: BootAllocator = BootAllocator;
