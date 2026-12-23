// Copyright 2025 The Axvisor Team
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Architecture register images.

pub use riscv::register::sstatus::{self, FS, Sstatus};

#[cfg(kernel_tls)]
pub use super::asm::{read_thread_pointer, write_thread_pointer};
#[cfg(target_arch = "riscv64")]
pub use super::context::FpState;
pub use super::local_state::{CpuEntryState, TaskEntryState};

#[path = "../riscv/registers.rs"]
mod general;
pub use general::{GeneralRegisters, GprIndex};

/// Reads the raw `tp` register; its software meaning belongs to the caller.
#[inline]
pub fn read_tp() -> usize {
    let value;
    // SAFETY: this only copies the current register; no pointer is followed.
    unsafe { core::arch::asm!("mv {}, tp", out(reg) value, options(nostack)) };
    value
}

/// Installs the raw `tp` register.
///
/// # Safety
/// The caller must own the final TLS or task-anchor transition. The selected
/// object must remain alive and compatible with every following instruction
/// and exception entry; no Rust code may observe an intermediate binding.
#[inline]
pub unsafe fn write_tp(value: usize) {
    // SAFETY: the caller owns the register transition and its referenced state.
    unsafe { core::arch::asm!("mv tp, {}", in(reg) value, options(nostack)) };
}

/// Reads supervisor scratch without interpreting its software-owned contents.
#[inline]
pub fn read_sscratch() -> usize {
    let value;
    // SAFETY: privileged code may read this CSR; no pointer is followed.
    unsafe { core::arch::asm!("csrr {}, sscratch", out(reg) value, options(nostack)) };
    value
}

/// Installs supervisor scratch.
///
/// # Safety
/// The caller must exclude supervisor trap entry until the new scratch value
/// agrees with the installed entry convention. Any referenced memory must
/// remain alive for the complete interval in which the register is installed.
#[inline]
pub unsafe fn write_sscratch(value: usize) {
    // SAFETY: the caller excludes entry and owns the new scratch binding.
    unsafe { core::arch::asm!("csrw sscratch, {}", in(reg) value, options(nostack)) };
}
