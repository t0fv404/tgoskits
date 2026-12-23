use core::ffi::c_int;

use crate::console::{ArchConsoleOps, EarlyUartInitError};

unsafe extern "C" {
    fn esp32p4_rom_uart_tx_one_char(byte: u8) -> c_int;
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
