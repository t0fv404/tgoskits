#![no_std]
#![no_main]

use ax_runtime as _;

#[unsafe(no_mangle)]
extern "C" fn main() {
    #[cfg(feature = "runtime-smoke")]
    runtime_smoke();
    let message = b"ARCEOS_BARE_APP_OK\n";
    let written = ax_api::stdio::ax_console_write_bytes(message).expect("console write failed");
    assert_eq!(written, message.len());
}

#[cfg(feature = "runtime-smoke")]
fn runtime_smoke() {
    use core::{
        sync::atomic::{AtomicUsize, Ordering},
        time::Duration,
    };

    use ax_runtime::task::thread::current;

    #[cfg(target_arch = "riscv32")]
    check_machine_breakpoint();
    #[cfg(target_arch = "riscv32")]
    check_machine_software_interrupt();

    static PHASE: AtomicUsize = AtomicUsize::new(0);
    static PEER_RAN: AtomicUsize = AtomicUsize::new(0);
    static BUSY_STARTED: AtomicUsize = AtomicUsize::new(0);
    let busy = ax_runtime::thread::builder("preempt-busy".into())
        .spawn(|| {
            BUSY_STARTED.store(1, Ordering::Release);
            let deadline = ax_runtime::hal::time::monotonic_time_nanos() + 1_000_000_000;
            while PEER_RAN.load(Ordering::Acquire) == 0 {
                assert!(
                    ax_runtime::hal::time::monotonic_time_nanos() < deadline,
                    "timer preemption failed to schedule the peer"
                );
                core::hint::spin_loop();
            }
        })
        .expect("busy worker creation failed");
    let peer = ax_runtime::thread::builder("preempt-peer".into())
        .spawn(|| {
            while BUSY_STARTED.load(Ordering::Acquire) == 0 {
                current::yield_current_cpu().expect("peer startup yield failed");
            }
            PEER_RAN.store(1, Ordering::Release);
        })
        .expect("peer creation failed");
    assert_eq!(busy.join().expect("busy worker join failed"), 0);
    assert_eq!(peer.join().expect("peer join failed"), 0);
    let start = ax_runtime::hal::time::monotonic_time_nanos();
    let worker = ax_runtime::thread::builder("runtime-smoke".into())
        .spawn(|| {
            assert_eq!(PHASE.swap(1, Ordering::AcqRel), 0);
            current::yield_current_cpu().expect("worker yield failed");
            current::sleep(Duration::from_millis(20));
            assert_eq!(PHASE.swap(2, Ordering::AcqRel), 1);
        })
        .expect("worker creation failed");
    assert_eq!(worker.join().expect("worker join failed"), 0);
    assert_eq!(PHASE.load(Ordering::Acquire), 2);
    assert!(ax_runtime::hal::time::monotonic_time_nanos() - start >= 20_000_000);
    ax_api::stdio::ax_console_write_bytes(b"ARCEOS_RUNTIME_SMOKE_OK\n")
        .expect("console write failed");
}

#[cfg(all(feature = "runtime-smoke", target_arch = "riscv32"))]
fn check_machine_breakpoint() {
    use ax_runtime::hal::cpu::trap;

    fn breakpoint(frame: &mut trap::KernelTrapFrame<'_>) -> bool {
        let mut saved = frame.snapshot();
        assert_eq!((saved.mstatus >> 11) & 3, 3);
        assert_eq!(saved.regs.a0, 0x1234);
        assert_eq!(saved.regs.t0, 0x5678);
        saved.regs.a0 = 0xabcd;
        saved.regs.t0 = 0xef01;
        saved.mepc += 4;
        frame.apply_registers(&saved);
        true
    }

    let previous = trap::set_breakpoint_handler(breakpoint);
    let mut argument = 0x1234usize;
    let mut temporary = 0x5678usize;
    // SAFETY: the installed handler advances the four-byte breakpoint and
    // returns through the production machine trap entry with a complete frame.
    unsafe {
        core::arch::asm!(
            ".option push", ".option norvc", "ebreak", ".option pop",
            inout("a0") argument, inout("t0") temporary,
        );
    }
    trap::set_breakpoint_handler(previous);
    assert_eq!(argument, 0xabcd);
    assert_eq!(temporary, 0xef01);
}

#[cfg(all(feature = "runtime-smoke", target_arch = "riscv32"))]
fn check_machine_software_interrupt() {
    use core::sync::atomic::{AtomicUsize, Ordering};

    use ax_runtime::hal::{irq, time};

    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let source = ax_plat::irq::ipi_irq();
    let action = irq::request_percpu_irq(source, irq::CpuMask::first_n(1), |_| {
        CALLS.fetch_add(1, Ordering::Release);
        irq::IrqReturn::Handled
    })
    .expect("machine software IRQ registration failed");
    ax_plat::irq::send_ipi(source, ax_plat::irq::IpiTarget::Current)
        .expect("machine software IRQ delivery failed");
    let deadline = time::monotonic_time_nanos() + 1_000_000_000;
    while CALLS.load(Ordering::Acquire) == 0 {
        assert!(
            time::monotonic_time_nanos() < deadline,
            "machine software IRQ did not arrive"
        );
        core::hint::spin_loop();
    }
    irq::free_irq(action).expect("machine software IRQ retirement failed");
    assert_eq!(CALLS.load(Ordering::Acquire), 1);
}
