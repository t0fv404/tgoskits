//! Initial machine-mode entry for a fixed-address image on QEMU virt.
//!
//! The final image provides `__someboot_riscv32_continue`. It receives the
//! hart ID, FDT physical address and a borrow of the polling boot console.
//! It runs on the initial stack with machine interrupts masked, without a
//! prepared memory map or a final CPU area.

#[cfg(any(feature = "efi", feature = "hv", feature = "mmu", feature = "tls"))]
compile_error!("the RV32 machine entry does not support EFI, virtualization, paging or kernel TLS");

mod console;
mod entry;
mod trap;

pub use console::BootConsole;
