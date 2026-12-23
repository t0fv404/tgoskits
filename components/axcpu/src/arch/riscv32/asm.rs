//! Identity-addressed machine-mode CPU operations.

/// Synchronizes instruction fetch with preceding coherent stores.
pub fn flush_icache_all() {
    // SAFETY: fence.i changes no memory ownership or privilege state.
    unsafe { core::arch::asm!("fence.i", options(nostack)) };
}

/// Returns the absent translation root of the flat machine-mode address space.
pub fn read_kernel_page_table() -> crate::PhysAddr {
    crate::PhysAddr::from_usize(0)
}
/// Returns the absent user translation root.
pub fn read_user_page_table() -> crate::PhysAddr {
    crate::PhysAddr::from_usize(0)
}
/// Installs the flat address-space marker.
///
/// # Safety
/// The caller must retain the identity-addressed kernel mapping.
pub unsafe fn write_kernel_page_table(root: crate::PhysAddr) {
    assert_eq!(root.as_usize(), 0);
}
/// Installs the absent user translation root.
///
/// # Safety
/// The caller must retain machine-mode execution with no user page table.
pub unsafe fn write_user_page_table(root: crate::PhysAddr) {
    assert_eq!(root.as_usize(), 0);
}
/// Returns zero because machine-mode identity addressing has no ASIDs.
pub fn address_space_tag_capacity() -> u32 {
    0
}
/// Completes a translation invalidation, which requires no action without an MMU.
pub fn flush_tlb(_address: Option<crate::VirtAddr>) {}
/// Completes publication of an identity mapping without page-table state.
pub fn update_mmu_cache(_address: crate::VirtAddr) {}
