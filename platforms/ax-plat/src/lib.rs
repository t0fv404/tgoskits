#![cfg_attr(not(test), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![doc = include_str!("../README.md")]

//! Disabling the default `platform` feature leaves the boot entry ABI available
//! without the runtime platform interfaces.

#[cfg(feature = "platform")]
extern crate alloc;

#[cfg(feature = "platform")]
#[macro_use]
extern crate ax_plat_macros;

#[cfg(feature = "platform")]
pub mod console;
#[cfg(feature = "platform")]
pub mod cpu;
#[cfg(feature = "platform")]
pub mod init;
#[cfg(feature = "platform")]
pub mod irq;
#[cfg(feature = "platform")]
pub mod mem;
#[cfg(feature = "platform")]
pub mod percpu;
#[cfg(feature = "platform")]
pub mod platform;
#[cfg(feature = "platform")]
pub mod power;
#[cfg(feature = "platform")]
mod scheduler_clock;
#[cfg(feature = "platform")]
pub mod time;

pub use ax_crate_interface::impl_interface as impl_plat_interface;
pub use ax_plat_macros::main;
#[cfg(feature = "smp")]
pub use ax_plat_macros::secondary_main;

#[doc(hidden)]
pub mod __priv {
    pub use ax_crate_interface::{call_interface, def_interface};
    pub use const_str::equal as const_str_eq;
}

/// Checks that two strings are equal. If they are not equal, it will cause a compile-time
/// error. And the message will be printed if it is provided.
///
/// # Example
///
/// ```rust
/// extern crate ax_plat;
/// const A: &str = "hello";
/// const B: &str = "hello";
/// ax_plat::assert_str_eq!(A, B);
/// ```
///
/// ```compile_fail
/// extern crate ax_plat;
/// const A: &str = "hello";
/// const B: &str = "world";
/// ax_plat::assert_str_eq!(A, B, "A and B are not equal!");
/// ```
#[macro_export]
macro_rules! assert_str_eq {
    ($expect:expr, $actual:expr, $mes:literal) => {
        const _: () = assert!($crate::__priv::const_str_eq!($expect, $actual), $mes);
    };
    ($expect:expr, $actual:expr $(,)?) => {
        const _: () = assert!(
            $crate::__priv::const_str_eq!($expect, $actual),
            "assertion failed: expected != actual.",
        );
    };
}

/// Call the function decorated by [`ax_plat::main`][main] for the primary core.
///
/// This function should only be called by the platform implementer, not the kernel.
pub fn call_main(cpu_id: usize, arg: usize) -> ! {
    unsafe { __axplat_main(cpu_id, arg) }
}

/// Call the function decorated by [`ax_plat::secondary_main`][secondary_main] for secondary cores.
///
/// This function should only be called by the platform implementer, not the kernel.
#[cfg(feature = "smp")]
pub fn call_secondary_main(cpu_id: usize) -> ! {
    unsafe { __axplat_secondary_main(cpu_id) }
}

unsafe extern "Rust" {
    fn __axplat_main(cpu_id: usize, arg: usize) -> !;
    fn __axplat_secondary_main(cpu_id: usize) -> !;
}
