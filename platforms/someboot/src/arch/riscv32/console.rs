use some_serial::ns16550::{MmioLayout, UartVariant};

use crate::console::{self, EarlyUartInitError, MmioUart, UartKind};

/// # Safety
/// The boot hart must exclusively own QEMU virt's fixed, identity-mapped UART.
pub(super) unsafe fn init() -> Result<(), EarlyUartInitError> {
    let uart = MmioUart {
        paddr: 0x1000_0000,
        clock: 3_686_400,
        kind: UartKind::Ns16550 {
            layout: MmioLayout::new(1, 1).expect("byte-spaced QEMU virt UART"),
            variant: UartVariant::Standard,
        },
    };
    // SAFETY: QEMU virt supplies this NS16550 window to the single boot hart.
    unsafe { console::activate_mmio(uart) }
}

pub struct Console;
impl crate::console::ArchConsoleOps for Console {}
