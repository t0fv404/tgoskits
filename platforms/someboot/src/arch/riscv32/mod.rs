//! Initial machine-mode entry for a fixed-address RV32 image.
//!
//! The final image provides the shared `__someboot_main` entry. It runs on the
//! reserved primary stack with machine interrupts masked, after boot allocation
//! and before CPU-local initialization.

#[cfg(any(feature = "efi", feature = "hv"))]
compile_error!("the RV32 machine entry does not support EFI or virtualization");

#[cfg(feature = "esp32p4")]
mod clic;
#[cfg(not(feature = "esp32p4"))]
mod console;
#[cfg(feature = "esp32p4")]
mod esp32p4;
#[cfg(feature = "esp32p4")]
use esp32p4 as console;
mod entry;
pub(crate) mod trap;

use crate::{SystimerArch, boot_cell::BootCell};

const DEFAULT_TIMEBASE_FREQ: usize = 10_000_000;
static TIMEBASE_FREQ: BootCell<usize> = BootCell::new(DEFAULT_TIMEBASE_FREQ);

#[cfg(not(feature = "esp32p4"))]
fn initialize_timebase() {
    set_timebase_frequency(crate::fdt::timebase_frequency().unwrap_or(DEFAULT_TIMEBASE_FREQ));
}

#[cfg(feature = "esp32p4")]
fn initialize_timebase() {
    esp32p4::start_clint_counter();
    set_timebase_frequency(esp32p4::clint_frequency());
}

fn set_timebase_frequency(frequency: usize) {
    // SAFETY: the primary initializes the clock before publishing boot state.
    unsafe { TIMEBASE_FREQ.update(|saved| *saved = frequency) };
}

/// Frequency of the platform time counter in hertz.
pub fn timebase_frequency() -> usize {
    *TIMEBASE_FREQ
}

pub struct Arch;

impl Arch {
    pub(crate) fn jump_to(entry: usize, sp: usize) -> ! {
        // SAFETY: the boot caller supplies an identity-mapped entry and an
        // aligned, exclusive stack. IRQs stay masked across the terminal jump.
        unsafe {
            core::arch::asm!(
                "mv sp, {sp}",
                "jr {entry}",
                sp = in(reg) sp,
                entry = in(reg) entry,
                options(noreturn),
            );
        }
    }
}

const CLINT_MTIMECMP: usize = 0x4000;
const CLINT_MTIME: usize = 0xbff8;
static CLINT_BASE: BootCell<usize> = BootCell::new(0);
static CLINT_SIZE: BootCell<usize> = BootCell::new(0);

#[cfg(not(feature = "esp32p4"))]
fn clint_mapping() -> (usize, usize) {
    let fdt = crate::fdt::fdt_base().expect("RV32 boot requires an FDT");
    let node = fdt
        .all_nodes()
        .find(|node| {
            node.compatibles()
                .any(|id| matches!(id, "riscv,clint0" | "sifive,clint0"))
        })
        .expect("RV32 virt requires a CLINT");
    let reg = node
        .reg()
        .and_then(|mut regs| regs.next())
        .expect("CLINT has no register range");
    let base = usize::try_from(reg.address).expect("CLINT address exceeds RV32");
    let size = reg
        .size
        .and_then(|size| usize::try_from(size).ok())
        .expect("CLINT register size exceeds RV32");
    (base, size)
}

#[cfg(feature = "esp32p4")]
fn clint_mapping() -> (usize, usize) {
    assert_eq!(
        <Arch as crate::ArchTrait>::cpu_current_hartid(),
        0,
        "ESP32-P4 boot requires hart 0 for its self-CLINT mapping"
    );
    (esp32p4::CLINT_BASE, esp32p4::CLINT_SIZE)
}

fn initialize_clint() {
    let (base, size) = clint_mapping();
    assert!(size >= CLINT_MTIME + 8, "CLINT register range is too small");
    assert!(base.is_multiple_of(4));
    base.checked_add(size)
        .expect("CLINT register range overflows");
    // SAFETY: the boot hart initializes this immutable platform fact before IRQs.
    unsafe {
        CLINT_BASE.update(|saved| *saved = base);
        CLINT_SIZE.update(|saved| *saved = size);
    };
    Arch::systimer_enable();
    #[cfg(feature = "esp32p4")]
    acknowledge_ipi();
}

fn clint_word(offset: usize) -> *mut u32 {
    let base = *CLINT_BASE;
    assert_ne!(base, 0, "CLINT is not initialized");
    assert!(offset.is_multiple_of(4));
    assert!(
        offset.checked_add(4).is_some_and(|end| end <= *CLINT_SIZE),
        "CLINT register offset exceeds its mapping"
    );
    (base + offset) as *mut u32
}

/// Reads the complete platform time counter without a torn RV32 sample.
pub fn counter_ticks() -> u64 {
    loop {
        // SAFETY: the immutable CLINT mapping covers both aligned MTIME words.
        let (high, low, again) = unsafe {
            (
                clint_word(CLINT_MTIME + 4).read_volatile(),
                clint_word(CLINT_MTIME).read_volatile(),
                clint_word(CLINT_MTIME + 4).read_volatile(),
            )
        };
        if high == again {
            return (u64::from(high) << 32) | u64::from(low);
        }
    }
}

fn program_timer(deadline: u64) {
    let hart = <Arch as crate::ArchTrait>::cpu_current_hartid();
    let offset = hart
        .checked_mul(8)
        .and_then(|offset| CLINT_MTIMECMP.checked_add(offset))
        .filter(|offset| offset.checked_add(8).is_some_and(|end| end <= CLINT_MTIME))
        .expect("boot hart has no CLINT comparator");
    // SAFETY: the current hart exclusively owns its CLINT comparator. The
    // low=max, high, low sequence prevents a transient early interrupt on RV32.
    unsafe {
        clint_word(offset).write_volatile(u32::MAX);
        clint_word(offset + 4).write_volatile((deadline >> 32) as u32);
        clint_word(offset).write_volatile(deadline as u32);
        core::arch::asm!("fence iorw, iorw", options(nostack));
    }
}

/// Rings the machine software interrupt of a discovered hart.
pub fn send_ipi(hart: usize) -> Result<(), crate::power::CpuOnError> {
    if crate::smp::cpu_id_to_idx(hart).is_none() {
        return Err(crate::power::CpuOnError::InvalidParameters);
    }
    let offset = hart
        .checked_mul(4)
        .filter(|&offset| offset < CLINT_MTIMECMP)
        .ok_or(crate::power::CpuOnError::InvalidParameters)?;
    // SAFETY: the validated hart has one aligned CLINT MSIP register.
    unsafe {
        core::arch::asm!("fence rw, ow", options(nostack));
        clint_word(offset).write_volatile(1);
    }
    Ok(())
}

/// Acknowledges the current hart's machine software interrupt.
pub fn acknowledge_ipi() {
    let hart = <Arch as crate::ArchTrait>::cpu_current_hartid();
    // SAFETY: the boot configuration retains the current hart's CLINT window.
    unsafe { clint_word(hart * 4).write_volatile(0) };
}

impl crate::ArchTrait for Arch {
    type Console = console::Console;

    fn _va(paddr: usize) -> *mut u8 {
        paddr as *mut u8
    }
    fn ioremap_device(addr: usize, size: usize) -> Option<*mut u8> {
        addr.checked_add(size)
            .filter(|_| size != 0)
            .map(|_| addr as *mut u8)
    }
    fn cpu_current_hartid() -> usize {
        ax_cpu::registers::read_mhartid()
    }
    fn jump_to(entry: usize, sp: usize) -> ! {
        Self::jump_to(entry, sp)
    }
    fn per_cpu_trap_init(_is_primary: bool) {}
    fn trap_addr() -> usize {
        trap::__someboot_riscv32_early_trap as *const () as usize
    }
    fn virt_to_phys(vaddr: *const u8) -> usize {
        vaddr as usize
    }
    fn virtual_address_space()
    -> Result<crate::mem::VirtualAddressSpaceLayout, crate::mem::VirtualAddressSpaceError> {
        crate::mem::VirtualAddressSpaceLayout::try_new(0..0, 0..usize::MAX)
    }
    fn is_mmu_enabled() -> bool {
        false
    }
    fn kernel_page_table() -> crate::mem::PageTableInfo {
        crate::mem::PageTableInfo { addr: 0, asid: 0 }
    }
    fn set_kernel_page_table(val: crate::mem::PageTableInfo) {
        assert_eq!(val.addr, 0, "RV32 M-mode has no page table");
    }
    fn shutdown() -> ! {
        #[cfg(feature = "esp32p4")]
        {
            ax_cpu::interrupt::disable_irqs();
            trap::park()
        }
        #[cfg(not(feature = "esp32p4"))]
        finish(0x5555)
    }
    fn reset() -> ! {
        #[cfg(feature = "esp32p4")]
        esp32p4::reset();
        #[cfg(not(feature = "esp32p4"))]
        finish(0x7777)
    }
    fn secondary_entry_fn_address() -> *const () {
        core::ptr::null()
    }
    unsafe fn kick_secondary_cpu(
        _hart: usize,
        _entry: usize,
        _arg: usize,
        _clock: (),
    ) -> Result<(), crate::power::CpuOnError> {
        Err(crate::power::CpuOnError::NotSupported)
    }
    fn systimer_tick() -> usize {
        counter_ticks() as usize
    }
    fn systimer_counter() -> u64 {
        counter_ticks()
    }
    fn dcache_range(_op: crate::DCacheOp, _addr: usize, _size: usize) {
        // SAFETY: QEMU virt has coherent memory and requires only ordering.
        unsafe { core::arch::asm!("fence iorw, iorw", options(nostack)) };
    }
}

impl crate::SystimerArch for Arch {
    fn systimer_freq() -> usize {
        timebase_frequency()
    }
    fn systimer_stability() -> crate::timer::CounterStability {
        crate::timer::CounterStability::Stable
    }
    fn systimer_irq_id() -> crate::irq::IrqId {
        irq::systimer_irq()
    }
    fn systimer_enable() {
        Self::systimer_irq_disable();
        program_timer(u64::MAX);
    }
    fn systimer_irq_enable() {
        #[cfg(feature = "esp32p4")]
        clic::set_irq_enabled(Self::systimer_irq_id().raw(), true);
        #[cfg(not(feature = "esp32p4"))]
        // SAFETY: the platform installs the timer handler before unmasking MTIE.
        unsafe {
            core::arch::asm!("csrs mie, {}", in(reg) 1usize << 7, options(nostack))
        };
    }
    fn systimer_irq_disable() {
        #[cfg(feature = "esp32p4")]
        clic::set_irq_enabled(Self::systimer_irq_id().raw(), false);
        #[cfg(not(feature = "esp32p4"))]
        // SAFETY: this masks only the current hart's machine timer source.
        unsafe {
            core::arch::asm!("csrc mie, {}", in(reg) 1usize << 7, options(nostack))
        };
    }
    fn systimer_irq_is_enabled() -> bool {
        #[cfg(feature = "esp32p4")]
        {
            clic::irq_enabled(Self::systimer_irq_id().raw())
        }
        #[cfg(not(feature = "esp32p4"))]
        {
            let value: usize;
            // SAFETY: M-mode may read the current hart's interrupt enable register.
            unsafe { core::arch::asm!("csrr {}, mie", out(reg) value, options(nostack)) };
            value & (1 << 7) != 0
        }
    }
    fn systimer_set_deadline(deadline: u64) {
        program_timer(crate::timer::next_cpu_timer_deadline(
            counter_ticks(),
            deadline,
        ));
    }
    fn systimer_requires_irq_quiesce() -> bool {
        false
    }
    fn systimer_cancel_oneshot() {
        Self::systimer_irq_disable();
        program_timer(u64::MAX);
    }
    fn systimer_resume_oneshot(deadline_ticks: u64) {
        crate::timer::resume_masked_level_oneshot(
            || Self::systimer_set_deadline(deadline_ticks),
            Self::systimer_irq_enable,
        );
    }
    fn systimer_ack() {
        program_timer(u64::MAX);
    }
}

#[cfg(not(feature = "esp32p4"))]
fn finish(code: u32) -> ! {
    ax_cpu::interrupt::disable_irqs();
    // SAFETY: this backend is the QEMU virt machine, whose test finisher is
    // an aligned, writable 32-bit MMIO register at 0x100000.
    unsafe { (0x10_0000 as *mut u32).write_volatile(code) };
    trap::park()
}

pub mod irq {
    #[cfg(feature = "esp32p4")]
    pub use super::clic::{irq_enabled, set_irq_enabled};

    pub fn systimer_irq() -> crate::irq::IrqId {
        crate::irq::IrqId::new(7)
    }
}
