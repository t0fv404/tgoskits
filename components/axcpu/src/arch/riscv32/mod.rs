//! Integer RISC-V machine-mode runtime for RV32.

#[cfg(feature = "context")]
#[macro_use]
#[path = "../riscv64/macros.rs"]
mod macros;

pub(crate) mod boot;
pub(crate) mod interrupt;
pub(crate) mod registers;

#[path = "../riscv/local_state.rs"]
pub(crate) mod local_state;

pub(crate) const TLB_RANGE_PAGE_LIMIT: usize = 64;

pub(crate) mod asm;
#[path = "../riscv64/barrier.rs"]
pub(crate) mod barrier;
#[path = "../riscv64/cache.rs"]
pub(crate) mod cache;
pub(crate) mod context;
pub(crate) mod timer;
pub(crate) mod trap;

#[cfg(any(
    feature = "tls",
    feature = "uspace",
    feature = "fp-simd",
    feature = "virtualization"
))]
compile_error!("RV32 M-mode currently supports integer kernel contexts only");
