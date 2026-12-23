STACK_SIZE = 0x8000;
${ld_defaults}
VM_LOAD_ADDRESS = ${kernel_load_vaddr};

/* ROM entry points from ESP-IDF v5.5.2 esp32p4.rom.eco5.ld. */
PROVIDE(esp32p4_rom_delay_us = 0x4fc0003c);
PROVIDE(esp32p4_rom_uart_tx_one_char = 0x4fc00058);
PROVIDE(esp32p4_rom_software_reset = 0x4fc00094);

OUTPUT_ARCH(riscv)
ENTRY(_head)

SECTIONS {
    /* The IDF loader expects two XIP segments. The first starts with its
       app descriptor, 0x20 bytes into the app partition. */
    .flash.appdesc 0x40000020 : { KEEP(*(.flash.appdesc)) }
    . = VM_LOAD_ADDRESS;
    .head.text : { KEEP(*(.head.text)) }
    . = ALIGN(PAGE_SIZE);
    /* Anchor the common runtime registration sections in SRAM. */
    .rodata : {
        __someboot_resources_start = .;
        KEEP(*(.someboot.resources))
        __someboot_resources_end = .;
    }
${ld_data}
    PROVIDE(__global_pointer$ = ADDR(.data) + 0x800);
${ld_bss}
    /* Keep the executable and constants in one contiguous XIP segment. */
    . = 0x40002000;
    _stext = .;
    .text : {
        *(.text .text.* .init.text .fixup .gnu.warning)
        _etext = .;
        . = ALIGN(8);
        _srodata = .;
        *(.rodata .rodata.* .srodata .srodata.* .data.rel.ro*)
        _erodata = .;
        *(.eh_frame .eh_frame_hdr .gcc_except_table .gcc_except_table.*)
    }
${ld_discard_dynamic}
}

ASSERT(_head == VM_LOAD_ADDRESS, "ESP32-P4 entry must start in boot SRAM")
