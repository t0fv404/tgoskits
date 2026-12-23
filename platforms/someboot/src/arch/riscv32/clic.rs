//! ESP32-P4 core-local interrupt controller for the current HP core.

const CLIC_BASE: usize = 0x2080_0000;
const INTERRUPT_REGS: usize = 0x1000;
const INTERRUPT_STRIDE: usize = 4;
const ENABLE: usize = 1;
const ATTR: usize = 2;
const CONTROL: usize = 3;

const SOFTWARE_IRQ: usize = 3;
const TIMER_IRQ: usize = 7;
const EXTERNAL_IRQS: core::ops::Range<usize> = 16..48;
const LOCAL_IRQS: [usize; 2] = [SOFTWARE_IRQ, TIMER_IRQ];

// Machine mode, positive level trigger and non-vectored entry through mtvec.
const LOCAL_ATTR: u8 = 0xc0;
const LOCAL_CONTROL: u8 = 0xe0;

fn irq_reg(irq: usize, register: usize) -> *mut u8 {
    (CLIC_BASE + INTERRUPT_REGS + irq * INTERRUPT_STRIDE + register) as *mut u8
}

pub(super) fn init() {
    // SAFETY: the primary HP core owns this CLIC window with delivery masked.
    // Clear any firmware enables before preparing the kernel's local sources.
    unsafe {
        for irq in EXTERNAL_IRQS.chain(LOCAL_IRQS) {
            irq_reg(irq, ENABLE).write_volatile(0);
        }
        for irq in LOCAL_IRQS {
            irq_reg(irq, ATTR).write_volatile(LOCAL_ATTR);
            irq_reg(irq, CONTROL).write_volatile(LOCAL_CONTROL);
        }
        // mintthresh is the machine interrupt threshold CSR.
        core::arch::asm!("csrw 0x347, zero", "fence iorw, iorw", options(nostack));
    }
}

/// Changes delivery of the current core's CLINT software or timer interrupt.
pub fn set_irq_enabled(irq: usize, enabled: bool) {
    assert!(LOCAL_IRQS.contains(&irq));
    // SAFETY: these local sources in the fixed CLIC window support byte access.
    unsafe {
        irq_reg(irq, ENABLE).write_volatile(u8::from(enabled));
        core::arch::asm!("fence iorw, iorw", options(nostack));
    }
}

/// Reads delivery state for the current core's CLINT software or timer interrupt.
pub fn irq_enabled(irq: usize) -> bool {
    assert!(LOCAL_IRQS.contains(&irq));
    // SAFETY: these local sources in the fixed CLIC window support byte access.
    unsafe { irq_reg(irq, ENABLE).read_volatile() & 1 != 0 }
}
