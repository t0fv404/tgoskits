/// # Safety
/// Enter once on the primary CPU, on its final stack with local IRQs masked.
#[somehal::entry(Kernel)]
unsafe fn main() -> ! {
    let args = someboot::fdt_addr_phys().unwrap_or(0);
    let cpu_idx = someboot::smp::early_current_cpu_idx();

    bind_current_cpu(cpu_index(cpu_idx))
        .unwrap_or_else(|error| panic!("failed to bind the primary CPU-local area: {error}"));
    // SAFETY: the primary's CPU-local state is installed. IRQs are still
    // masked, and no secondary or boot resource consumer can run yet.
    unsafe { somehal::initialize_boot_resources() };
    // SAFETY: someboot installed the final stack, exception vectors and
    // page tables, and this function bound the CPU-local area above. No
    // platform memory cache or runtime allocator is initialized yet.
    unsafe { somehal::mem::complete_boot_takeover() };

    ax_plat::call_main(cpu_idx, args)
}

use ax_memory_addr::VirtAddr;
use somehal::{
    KernelOp,
    setup::{CpuBindError, CpuIndex, MapError, MmioAddr, MmioOp, MmioRaw},
};

#[somehal::secondary_entry]
fn secondary_main() {
    #[cfg(feature = "smp")]
    {
        ax_plat::call_secondary_main(meta.cpu_idx);
    }
}

fn cpu_index(cpu_idx: usize) -> CpuIndex {
    somehal::setup::cpu_index(cpu_idx)
        .expect("platform must allocate CPU-local storage for every boot CPU")
}

fn bind_current_cpu(cpu_index: CpuIndex) -> Result<(), CpuBindError> {
    let area = ax_percpu::area(cpu_index).map_err(map_percpu_bind_error)?;
    let cpu_area = area.cpu_area().map_err(map_percpu_bind_error)?;
    // SAFETY: platform entry runs before the CPU is online, with local IRQs
    // masked and no scheduler capable of migrating this execution.
    unsafe { cpu_local::install_cpu_area(cpu_area) }.map_err(CpuBindError::from)
}

fn map_percpu_bind_error(error: ax_percpu::PerCpuError) -> CpuBindError {
    match error {
        ax_percpu::PerCpuError::LayoutNotInstalled => CpuBindError::LayoutNotInstalled,
        ax_percpu::PerCpuError::CpuOutOfRange {
            cpu_index,
            area_count,
        } => CpuBindError::CpuOutOfRange {
            cpu_index,
            area_count,
        },
        ax_percpu::PerCpuError::AddressOverflow => CpuBindError::AddressOverflow,
        ax_percpu::PerCpuError::CpuLocal(error) => CpuBindError::CpuLocal(error),
        _ => CpuBindError::LayoutMismatch,
    }
}

pub fn boot_stack_bounds(cpu_idx: usize) -> (VirtAddr, usize) {
    let meta = somehal::smp::cpu_meta(cpu_idx)
        .unwrap_or_else(|| panic!("missing somehal PerCpuMeta for cpu_idx {cpu_idx}"));
    let stack_size = somehal::mem::stack_size();
    (VirtAddr::from(meta.stack_top_virt - stack_size), stack_size)
}

pub fn bootargs() -> Option<&'static str> {
    somehal::bootargs()
}

pub use somehal::{Initramfs, InitramfsRange, InitramfsReclaim};

pub fn initramfs_range() -> Option<InitramfsRange> {
    somehal::initramfs_range()
}

/// Claims the host archive exactly once, after allocator reservations are installed.
pub fn take_initramfs_range() -> Option<Initramfs> {
    somehal::take_initramfs_range()
}

pub fn boot_entropy() -> Option<[u8; 32]> {
    somehal::boot_entropy()
}

pub struct Kernel;

impl KernelOp for Kernel {
    fn bind_current_cpu(&self, cpu_index: CpuIndex) -> Result<(), CpuBindError> {
        bind_current_cpu(cpu_index)
    }

    fn current_cpu_idx(&self) -> Option<usize> {
        Some(ax_plat::percpu::this_cpu_id())
    }
}

impl MmioOp for Kernel {
    fn ioremap(&self, addr: MmioAddr, size: usize) -> Result<MmioRaw, MapError> {
        #[cfg(target_arch = "riscv32")]
        {
            let base = addr.as_usize();
            base.checked_add(size)
                .filter(|_| size != 0)
                .ok_or(MapError::Invalid)?;
            let pointer = core::ptr::NonNull::new(base as *mut u8).ok_or(MapError::Invalid)?;
            // SAFETY: RV32 M-mode retains an identity mapping of platform MMIO.
            return Ok(unsafe { MmioRaw::new(addr, pointer, size) });
        }
        #[cfg(not(target_arch = "riscv32"))]
        axklib::mmio::op().ioremap(addr, size)
    }

    fn iounmap(&self, mmio: &MmioRaw) {
        #[cfg(not(target_arch = "riscv32"))]
        axklib::mmio::op().iounmap(mmio);
        #[cfg(target_arch = "riscv32")]
        let _ = mmio;
    }
}
