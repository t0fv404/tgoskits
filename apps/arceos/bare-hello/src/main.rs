#![no_std]
#![no_main]
#![cfg_attr(feature = "tls-smoke", feature(thread_local))]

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

    use ax_std::{thread, time::Instant};

    #[cfg(target_arch = "riscv32")]
    check_machine_breakpoint();
    #[cfg(target_arch = "riscv32")]
    check_machine_software_interrupt();

    static PHASE: AtomicUsize = AtomicUsize::new(0);
    static PEER_RAN: AtomicUsize = AtomicUsize::new(0);
    static BUSY_STARTED: AtomicUsize = AtomicUsize::new(0);
    #[cfg(feature = "tls-smoke")]
    tls::initialize(11);
    extern "C" fn wait_for_preemption() {
        #[cfg(feature = "tls-smoke")]
        tls::initialize(17);
        BUSY_STARTED.store(1, Ordering::Release);
        let start = Instant::now();
        while PEER_RAN.load(Ordering::Acquire) == 0 {
            assert!(
                start.elapsed() < Duration::from_secs(1),
                "timer preemption failed to schedule the peer"
            );
            core::hint::spin_loop();
        }
        #[cfg(feature = "tls-smoke")]
        tls::check(17);
    }
    let busy = thread::Builder::new()
        .name("preempt-busy".into())
        .spawn(|| {
            #[cfg(target_arch = "riscv32")]
            assert!(context_preserved(wait_for_preemption));
            #[cfg(not(target_arch = "riscv32"))]
            wait_for_preemption();
        })
        .expect("busy worker creation failed");
    let peer = thread::Builder::new()
        .name("preempt-peer".into())
        .spawn(|| {
            #[cfg(feature = "tls-smoke")]
            tls::initialize(23);
            while BUSY_STARTED.load(Ordering::Acquire) == 0 {
                thread::yield_now();
            }
            PEER_RAN.store(1, Ordering::Release);
            #[cfg(feature = "tls-smoke")]
            tls::check(23);
        })
        .expect("peer creation failed");
    busy.join().expect("busy worker join failed");
    peer.join().expect("peer join failed");
    let worker = thread::Builder::new()
        .name("runtime-smoke".into())
        .spawn(|| {
            #[cfg(feature = "tls-smoke")]
            tls::initialize(31);
            assert_eq!(PHASE.swap(1, Ordering::AcqRel), 0);
            #[cfg(target_arch = "riscv32")]
            assert!(context_preserved(yield_worker));
            #[cfg(not(target_arch = "riscv32"))]
            thread::yield_now();
            let sleep_time = Duration::from_millis(20);
            let start = Instant::now();
            thread::sleep(sleep_time);
            assert!(start.elapsed() >= sleep_time);
            #[cfg(feature = "tls-smoke")]
            tls::check(31);
            assert_eq!(PHASE.swap(2, Ordering::AcqRel), 1);
            ax_std::vec![17, 23, 42]
        })
        .expect("worker creation failed");
    assert_eq!(worker.join().expect("worker join failed"), [17, 23, 42]);
    assert_eq!(PHASE.load(Ordering::Acquire), 2);
    #[cfg(feature = "tls-smoke")]
    tls::check(11);
    use ax_std::io::Write;
    let message = b"ARCEOS_RUNTIME_SMOKE_OK\n";
    let written = ax_std::io::stdout()
        .write(message)
        .expect("std console write failed");
    assert_eq!(written, message.len());
}

#[cfg(feature = "tls-smoke")]
mod tls {
    use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    #[thread_local]
    static INITIALIZED: AtomicUsize = AtomicUsize::new(5);
    #[thread_local]
    static ZEROED: AtomicUsize = AtomicUsize::new(0);

    pub(super) fn initialize(value: usize) {
        assert_eq!(INITIALIZED.swap(value, Relaxed), 5);
        assert_eq!(ZEROED.swap(value + 1, Relaxed), 0);
    }

    pub(super) fn check(value: usize) {
        assert_eq!(INITIALIZED.load(Relaxed), value);
        assert_eq!(ZEROED.load(Relaxed), value + 1);
    }
}

#[cfg(all(feature = "runtime-smoke", target_arch = "riscv32"))]
extern "C" fn yield_worker() {
    ax_std::thread::yield_now();
}

#[cfg(all(feature = "runtime-smoke", target_arch = "riscv32"))]
#[unsafe(naked)]
extern "C" fn context_preserved(_run: extern "C" fn()) -> bool {
    // The probe owns its aligned stack frame for the entire C ABI call. It
    // saves the caller's s1 and ra before installing the register/stack values.
    core::arch::naked_asm!(
        "addi sp, sp, -16",
        "sw ra, 12(sp)",
        "sw s1, 8(sp)",
        "li s1, 0x13579bdf",
        "li t0, 0x2468ace0",
        "sw t0, 4(sp)",
        "jalr a0",
        "li t0, 0x13579bdf",
        "xor t0, t0, s1",
        "li t1, 0x2468ace0",
        "lw t2, 4(sp)",
        "xor t1, t1, t2",
        "or t0, t0, t1",
        "seqz a0, t0",
        "lw s1, 8(sp)",
        "lw ra, 12(sp)",
        "addi sp, sp, 16",
        "ret",
    );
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
