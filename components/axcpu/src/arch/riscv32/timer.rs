//! Architectural RV32 counter observations.

/// Reads the complete fixed cycle counter without a torn sample.
pub fn read_cycle_counter() -> u64 {
    riscv::register::mcycle::read64()
}
/// Reads the complete retired-instruction counter without a torn sample.
pub fn read_instruction_counter() -> u64 {
    riscv::register::minstret::read64()
}
