//! Initial machine-mode entry for a fixed-address image on QEMU virt.
//!
//! The final image provides the shared `__someboot_main` entry. It runs on the
//! reserved primary stack with machine interrupts masked, after boot allocation
//! and before CPU-local initialization.

#[cfg(any(feature = "efi", feature = "hv", feature = "tls"))]
compile_error!("the RV32 machine entry does not support EFI, virtualization or kernel TLS");

mod console;
mod entry;
pub(crate) mod trap;

pub(crate) struct Arch;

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
