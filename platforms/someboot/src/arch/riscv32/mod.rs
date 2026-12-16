//! Initial machine-mode entry for a fixed-address image on QEMU virt.
//!
//! The final image provides `__someboot_riscv32_continue`. It receives the
//! hart ID and original FDT physical address. It runs on the
//! initial stack with machine interrupts masked, after boot allocation and
//! before CPU-local initialization.

#[cfg(any(feature = "efi", feature = "hv", feature = "tls"))]
compile_error!("the RV32 machine entry does not support EFI, virtualization or kernel TLS");

mod console;
mod entry;
pub(crate) mod trap;
