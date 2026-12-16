${ld_defaults}
VM_LOAD_ADDRESS = ${kernel_load_vaddr};

OUTPUT_ARCH(riscv)
ENTRY(_head)

SECTIONS {
    . = VM_LOAD_ADDRESS;
    .head.text : { KEEP(*(.head.text)) }
${ld_text}
${ld_rodata}
    .data : ALIGN(16) {
        PROVIDE(__global_pointer$ = . + 0x800);
        *(.data .data.* .init.data .sdata.*)
    }
${ld_bss}
${ld_discard_dynamic}
}

ASSERT(_head == VM_LOAD_ADDRESS, "RV32 entry must match the QEMU reset jump")
