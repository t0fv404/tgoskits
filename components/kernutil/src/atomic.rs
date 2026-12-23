//! Wide atomics for task and interrupt context.
//!
//! RV32 kernels must supply a critical section implementation that excludes
//! task switches and interrupts before entering portable-atomic's fallback.

#[cfg(not(target_arch = "riscv32"))]
pub use portable_atomic::{AtomicI64, AtomicU64};
#[cfg(target_arch = "riscv32")]
pub use rv32::{AtomicI64, AtomicU64};

#[cfg(target_arch = "riscv32")]
mod rv32 {
    use core::{fmt, sync::atomic::Ordering};

    macro_rules! wide_atomic {
        ($atomic:ident, $value:ty) => {
            /// A wide atomic usable from task and machine interrupt context.
            #[repr(transparent)]
            pub struct $atomic(portable_atomic::$atomic);

            impl $atomic {
                /// Creates an atomic value.
                pub const fn new(value: $value) -> Self {
                    Self(portable_atomic::$atomic::new(value))
                }

                /// Borrows the value with exclusive access to the atomic.
                pub fn get_mut(&mut self) -> &mut $value {
                    self.0.get_mut()
                }

                /// Loads the value with the specified ordering.
                pub fn load(&self, order: Ordering) -> $value {
                    critical_section::with(|_| self.0.load(order))
                }

                /// Stores the value with the specified ordering.
                pub fn store(&self, value: $value, order: Ordering) {
                    critical_section::with(|_| self.0.store(value, order));
                }

                /// Stores a new value and returns the previous value.
                pub fn swap(&self, value: $value, order: Ordering) -> $value {
                    critical_section::with(|_| self.0.swap(value, order))
                }

                /// Adds to the value and returns the previous value.
                pub fn fetch_add(&self, value: $value, order: Ordering) -> $value {
                    critical_section::with(|_| self.0.fetch_add(value, order))
                }

                /// Subtracts from the value and returns the previous value.
                pub fn fetch_sub(&self, value: $value, order: Ordering) -> $value {
                    critical_section::with(|_| self.0.fetch_sub(value, order))
                }

                /// Stores the maximum and returns the previous value.
                pub fn fetch_max(&self, value: $value, order: Ordering) -> $value {
                    critical_section::with(|_| self.0.fetch_max(value, order))
                }

                /// Stores `new` if the previous value equals `current`.
                pub fn compare_exchange(
                    &self,
                    current: $value,
                    new: $value,
                    success: Ordering,
                    failure: Ordering,
                ) -> Result<$value, $value> {
                    critical_section::with(|_| {
                        self.0.compare_exchange(current, new, success, failure)
                    })
                }

                /// Stores `new` if the previous value equals `current`, allowing spurious failure.
                pub fn compare_exchange_weak(
                    &self,
                    current: $value,
                    new: $value,
                    success: Ordering,
                    failure: Ordering,
                ) -> Result<$value, $value> {
                    self.compare_exchange(current, new, success, failure)
                }

                /// Applies an update conditionally and returns the previous value.
                pub fn fetch_update(
                    &self,
                    success: Ordering,
                    failure: Ordering,
                    mut update: impl FnMut($value) -> Option<$value>,
                ) -> Result<$value, $value> {
                    let mut current = self.load(failure);
                    while let Some(next) = update(current) {
                        // The callback runs outside the interrupt-masked window.
                        match self.compare_exchange(current, next, success, failure) {
                            Ok(old) => return Ok(old),
                            Err(observed) => current = observed,
                        }
                    }
                    Err(current)
                }
            }

            impl Default for $atomic {
                fn default() -> Self {
                    Self::new(0)
                }
            }

            impl fmt::Debug for $atomic {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    fmt::Debug::fmt(&self.load(Ordering::Relaxed), f)
                }
            }
        };
    }

    wide_atomic!(AtomicI64, i64);
    wide_atomic!(AtomicU64, u64);
}
