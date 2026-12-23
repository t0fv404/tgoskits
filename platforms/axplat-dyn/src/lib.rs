#![no_std]

//! Runtime-discovered platform interfaces.

#[cfg(all(
    target_arch = "riscv32",
    any(
        feature = "smp",
        feature = "rtc",
        feature = "efi",
        feature = "efi-handoff",
        feature = "fp-simd",
        feature = "paging",
        feature = "tls",
        feature = "uspace",
        feature = "hv",
        feature = "thead-mae",
    )
))]
compile_error!("RV32 currently supports a single-hart integer runtime without paging or TLS");

mod boot;

extern crate alloc;
extern crate ax_driver as _;
extern crate somehal;

#[macro_use]
extern crate ax_plat;
#[allow(unused_imports)]
#[macro_use]
extern crate log;

mod console;
mod cpu;
pub mod drivers;
mod generic_timer;
mod init;
mod irq;
mod mem;
mod platform;
mod power;

pub use boot::{
    Initramfs, InitramfsRange, InitramfsReclaim, boot_entropy, boot_stack_bounds, bootargs,
    initramfs_range, take_initramfs_range,
};
pub use generic_timer::try_init_epoch_offset;
#[doc(hidden)]
pub use somehal::console::deferred_boot_console_failure;
pub use somehal::{ExecutionSnapshot, HandoffError, PhysicalRange, boot_resources};
pub fn ipi_irq() -> ax_plat::irq::IrqId {
    somehal::irq::ipi_irq()
}

/// Reports host archive pages transferred to the general allocator.
pub use somehal::reclaimed_initramfs;
