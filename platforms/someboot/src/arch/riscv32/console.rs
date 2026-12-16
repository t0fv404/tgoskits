use core::ptr::NonNull;

use some_serial::ns16550::{Mmio, Ns16550};

const VIRT_UART_BASE: usize = 0x1000_0000;
const VIRT_UART_CLOCK_HZ: u32 = 3_686_400;

/// The polling UART owned by the boot hart on QEMU virt.
pub struct BootConsole(Ns16550<Mmio>);

impl BootConsole {
    /// # Safety
    /// The caller must exclusively own the fixed UART on QEMU virt.
    pub(super) unsafe fn init() -> Self {
        let base = NonNull::new(VIRT_UART_BASE as *mut u8).expect("virt UART address");
        let mut uart = Ns16550::new_mmio(base, VIRT_UART_CLOCK_HZ, 1);
        uart.open();
        Self(uart)
    }

    /// Writes boot diagnostics without enabling UART interrupts.
    pub fn write_bytes(&mut self, mut bytes: &[u8]) {
        while !bytes.is_empty() {
            bytes = &bytes[self.0.try_write(bytes)..];
        }
    }
}
