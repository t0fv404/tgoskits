use core::ffi::c_int;

use crate::console::{ArchConsoleOps, EarlyUartInitError};

unsafe extern "C" {
    fn esp32p4_rom_delay_us(us: u32);
    fn esp32p4_rom_software_reset();
    fn esp32p4_rom_uart_tx_one_char(byte: u8) -> c_int;
}

// ESP32-P4 TRM sections 2.8 and 2.9 describe the hart-local CLINT alias.
pub(super) const CLINT_BASE: usize = 0x2000_0000;
pub(super) const CLINT_SIZE: usize = 0x1_0000;
const CLINT_MTIMECTL: *mut u32 = (CLINT_BASE + 0x4010) as *mut u32;

const RTC_WDT_CONFIG: *mut u32 = 0x5011_6000 as *mut u32;
const RTC_WDT_WPROTECT: *mut u32 = 0x5011_6018 as *mut u32;
const RTC_WDT_WRITE_KEY: u32 = 0x50d8_3aa1;
const RTC_WDT_ENABLE: u32 = 1 << 31;
const RTC_WDT_FLASHBOOT_ENABLE: u32 = 1 << 12;

pub(super) fn start_clint_counter() {
    // SAFETY: hart 0 owns its CLINT. Set MTIME_EN and leave MTIME_SAM clear so
    // the shared RV32 high-low-high logic reads live counter values.
    unsafe {
        CLINT_MTIMECTL.write_volatile(1);
        core::arch::asm!("fence iorw, iorw", options(nostack));
    }
}

pub(super) fn clint_frequency() -> usize {
    const SAMPLE_US: u32 = 10_000;
    const US_PER_SECOND: u64 = 1_000_000;

    let start = super::counter_ticks();
    // SAFETY: ESP-IDF sets the ROM CPU delay calibration before application
    // handoff. The CPU clock remains unchanged while ArceOS owns the board.
    unsafe { esp32p4_rom_delay_us(SAMPLE_US) };
    let elapsed = super::counter_ticks().wrapping_sub(start);
    elapsed
        .checked_mul(US_PER_SECOND / u64::from(SAMPLE_US))
        .and_then(|hz| usize::try_from(hz).ok())
        .filter(|&hz| hz != 0)
        .expect("ESP32-P4 CLINT counter did not yield a valid frequency")
}

pub(super) fn reset() -> ! {
    ax_cpu::interrupt::disable_irqs();
    // SAFETY: this is a terminal machine-mode path on the primary hart.
    unsafe { esp32p4_rom_software_reset() };
    super::trap::park()
}

// ESP-IDF reads esp_app_desc_t at the start of the first app-image segment.
// espflash recognizes the section name and places it before the RAM segments.
#[repr(C)]
struct AppDescriptor {
    magic: u32,
    secure_version: u32,
    reserved_header: [u32; 2],
    build_strings: [u8; 128],
    elf_digest: [u8; 32],
    min_efuse_block_rev: u16,
    max_efuse_block_rev: u16,
    mmu_page_size_log2: u8,
    reserved_tail: [u8; 75],
}

const _: () = assert!(core::mem::size_of::<AppDescriptor>() == 256);

#[used]
#[unsafe(link_section = ".flash.appdesc")]
static APP_DESCRIPTOR: AppDescriptor = AppDescriptor {
    magic: 0xabcd_5432,
    secure_version: 0,
    reserved_header: [0; 2],
    build_strings: [0; 128],
    elf_digest: [0; 32],
    min_efuse_block_rev: 0,
    max_efuse_block_rev: u16::MAX,
    mmu_page_size_log2: 16,
    reserved_tail: [0; 75],
};

pub(super) fn boot_fdt(_firmware_fdt: usize) -> usize {
    // The IDF entry ABI supplies no FDT. Its copy is handled by shared boot code.
    #[repr(align(8))]
    struct Aligned<const N: usize>([u8; N]);
    const DTB: &[u8; include_bytes!(concat!(env!("OUT_DIR"), "/esp32p4.dtb")).len()] =
        include_bytes!(concat!(env!("OUT_DIR"), "/esp32p4.dtb"));
    static FDT: Aligned<{ DTB.len() }> = Aligned(*DTB);
    FDT.0.as_ptr() as usize
}

pub(super) unsafe fn init() -> Result<(), EarlyUartInitError> {
    // SAFETY: the boot hart owns the RTC WDT configuration after ESP-IDF
    // handoff. Retire the firmware boot timeout and restore write protection.
    unsafe {
        RTC_WDT_WPROTECT.write_volatile(RTC_WDT_WRITE_KEY);
        let config = RTC_WDT_CONFIG.read_volatile();
        RTC_WDT_CONFIG.write_volatile(config & !(RTC_WDT_ENABLE | RTC_WDT_FLASHBOOT_ENABLE));
        RTC_WDT_WPROTECT.write_volatile(0);
    }
    crate::console::set_firmware_output();
    Ok(())
}

pub struct Console;

impl ArchConsoleOps for Console {
    fn write_bytes(bytes: &[u8]) -> usize {
        for (count, &byte) in bytes.iter().enumerate() {
            // SAFETY: ESP-IDF initialized UART0 before handing off to hart 0.
            // The console owner serializes access to the polling ROM routine.
            if unsafe { esp32p4_rom_uart_tx_one_char(byte) } != 0 {
                return count;
            }
        }
        bytes.len()
    }
}
