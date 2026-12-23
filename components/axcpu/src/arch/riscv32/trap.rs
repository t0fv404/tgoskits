//! Machine-mode trap entry and runtime IRQ dispatch.

use super::registers::GeneralRegisters;

/// Complete integer machine trap image.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct TrapFrame {
    /// Saved architectural integer registers.
    pub regs: GeneralRegisters,
    /// Machine exception program counter.
    pub mepc: usize,
    /// Machine return status, owned by trap return.
    pub mstatus: usize,
    mcause: usize,
    padding: usize,
}

const _: () = {
    assert!(core::mem::size_of::<GeneralRegisters>() == 32 * 4);
    assert!(core::mem::offset_of!(TrapFrame, mepc) == 128);
    assert!(core::mem::offset_of!(TrapFrame, mstatus) == 132);
    assert!(core::mem::offset_of!(TrapFrame, mcause) == 136);
    assert!(core::mem::size_of::<TrapFrame>() == 144);
};

/// CPU-pinned view of a kernel machine trap.
pub struct KernelTrapFrame<'a> {
    raw: &'a mut TrapFrame,
    _not_send: core::marker::PhantomData<*mut ()>,
}
impl KernelTrapFrame<'_> {
    /// Returns the interrupted privilege domain.
    pub const fn origin(&self) -> crate::TrapOrigin {
        crate::TrapOrigin::Kernel
    }
    /// Copies the saved integer frame.
    pub const fn snapshot(&self) -> TrapFrame {
        *self.raw
    }
    /// Returns the saved instruction pointer.
    pub const fn ip(&self) -> usize {
        self.raw.mepc
    }
    /// Updates the saved instruction pointer.
    pub const fn set_ip(&mut self, pc: usize) {
        self.raw.mepc = pc;
    }
    /// Applies integer-register edits while retaining machine return state.
    pub fn apply_registers(&mut self, updated: &TrapFrame) {
        let gp = self.raw.regs.gp;
        let tp = self.raw.regs.tp;
        self.raw.regs = updated.regs;
        self.raw.regs.gp = gp;
        self.raw.regs.tp = tp;
        self.raw.mepc = updated.mepc;
    }
}

unsafe extern "C" {
    pub(super) fn __axcpu_riscv32_trap_vector();
}

core::arch::global_asm!(
    r#".pushsection .text.__axcpu_riscv32_trap_vector, "ax""#,
    ".balign {alignment}",
    ".globl __axcpu_riscv32_trap_vector",
    ".type __axcpu_riscv32_trap_vector, @function",
    "__axcpu_riscv32_trap_vector:",
    "addi sp, sp, -144",
    "sw t0, 20(sp)",
    "addi t0, sp, 144",
    "sw t0, 8(sp)",
    "sw zero, 0(sp)",
    "sw ra, 4(sp)",
    "sw gp, 12(sp)",
    "sw tp, 16(sp)",
    "sw t1, 24(sp)",
    "sw t2, 28(sp)",
    "sw s0, 32(sp)",
    "sw s1, 36(sp)",
    "sw a0, 40(sp)",
    "sw a1, 44(sp)",
    "sw a2, 48(sp)",
    "sw a3, 52(sp)",
    "sw a4, 56(sp)",
    "sw a5, 60(sp)",
    "sw a6, 64(sp)",
    "sw a7, 68(sp)",
    "sw s2, 72(sp)",
    "sw s3, 76(sp)",
    "sw s4, 80(sp)",
    "sw s5, 84(sp)",
    "sw s6, 88(sp)",
    "sw s7, 92(sp)",
    "sw s8, 96(sp)",
    "sw s9, 100(sp)",
    "sw s10, 104(sp)",
    "sw s11, 108(sp)",
    "sw t3, 112(sp)",
    "sw t4, 116(sp)",
    "sw t5, 120(sp)",
    "sw t6, 124(sp)",
    "csrr t0, mepc",
    "sw t0, 128(sp)",
    "csrr t0, mstatus",
    "sw t0, 132(sp)",
    "csrr t0, mcause",
    "sw t0, 136(sp)",
    "sw zero, 140(sp)",
    "mv a0, sp",
    "call {dispatch}",
    "lw t0, 128(sp)",
    "csrw mepc, t0",
    // CLIC mret restores the previous interrupt level from mcause.MPIL.
    ".if {clic}",
    "lw t0, 136(sp)",
    "csrw mcause, t0",
    ".endif",
    "lw t0, 132(sp)",
    "csrw mstatus, t0",
    "lw ra, 4(sp)",
    "lw gp, 12(sp)",
    "lw tp, 16(sp)",
    "lw t0, 20(sp)",
    "lw t1, 24(sp)",
    "lw t2, 28(sp)",
    "lw s0, 32(sp)",
    "lw s1, 36(sp)",
    "lw a0, 40(sp)",
    "lw a1, 44(sp)",
    "lw a2, 48(sp)",
    "lw a3, 52(sp)",
    "lw a4, 56(sp)",
    "lw a5, 60(sp)",
    "lw a6, 64(sp)",
    "lw a7, 68(sp)",
    "lw s2, 72(sp)",
    "lw s3, 76(sp)",
    "lw s4, 80(sp)",
    "lw s5, 84(sp)",
    "lw s6, 88(sp)",
    "lw s7, 92(sp)",
    "lw s8, 96(sp)",
    "lw s9, 100(sp)",
    "lw s10, 104(sp)",
    "lw s11, 108(sp)",
    "lw t3, 112(sp)",
    "lw t4, 116(sp)",
    "lw t5, 120(sp)",
    "lw t6, 124(sp)",
    "lw sp, 8(sp)",
    "mret",
    ".size __axcpu_riscv32_trap_vector, . - __axcpu_riscv32_trap_vector",
    ".popsection",
    alignment = const super::boot::MACHINE_TRAP_ALIGNMENT,
    clic = const cfg!(feature = "riscv32-clic") as usize,
    dispatch = sym dispatch,
);

extern "C" fn dispatch(frame: &mut TrapFrame) {
    const INTERRUPT_BIT: usize = 1 << (usize::BITS - 1);
    // CLIC inserts return state between the interrupt flag and exception code.
    #[cfg(feature = "riscv32-clic")]
    let cause = frame.mcause & (INTERRUPT_BIT | 0xfff);
    #[cfg(not(feature = "riscv32-clic"))]
    let cause = frame.mcause;
    if cause & INTERRUPT_BIT != 0 {
        crate::trap::dispatch_irq(
            cause,
            crate::TrapOrigin::Kernel,
            Some(crate::trap::InterruptedContext {
                pc: frame.mepc,
                sp: frame.regs.sp,
                fp: frame.regs.s0,
                privilege: crate::trap::InterruptedPrivilege::Kernel,
            }),
        );
    } else if cause == 3 {
        let mut view = KernelTrapFrame {
            raw: frame,
            _not_send: core::marker::PhantomData,
        };
        if !crate::trap::breakpoint_handler(&mut view) {
            panic!("unhandled RV32 breakpoint at {:#x}", view.ip());
        }
    } else {
        let value: usize;
        // SAFETY: mtval describes the active synchronous machine exception.
        unsafe { core::arch::asm!("csrr {}, mtval", out(reg) value, options(nostack)) };
        let registers =
            crate::trap::BacktraceRegisters::new(frame.regs.s0, frame.mepc, frame.regs.ra);
        panic!(
            "RV32 machine exception cause={cause:#x}, value={value:#x}, frame={frame:#x?}\n{}",
            crate::trap::diagnostics::BacktraceDisplay(registers)
        );
    }
}
