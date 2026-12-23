STACK_SIZE = 0x4000;
${ld_defaults}
VM_LOAD_ADDRESS = ${kernel_load_vaddr};

/* ROM entry point from ESP-IDF v5.5.2 esp32p4.rom.eco5.ld. */
PROVIDE(esp32p4_rom_uart_tx_one_char = 0x4fc00058);

OUTPUT_ARCH(riscv)
ENTRY(_head)

SECTIONS {
    /* The IDF loader expects two XIP segments. The first starts with its
       app descriptor, 0x20 bytes into the app partition. */
    .flash.appdesc 0x40000020 : { KEEP(*(.flash.appdesc)) }
    . = VM_LOAD_ADDRESS;
    .head.text : { KEEP(*(.head.text)) }
    . = ALIGN(PAGE_SIZE);
${ld_rodata}
${ld_data}
    PROVIDE(__global_pointer$ = ADDR(.data) + 0x800);
${ld_bss}
    . = 0x40010000;
${ld_text}
${ld_discard_dynamic}
}

ASSERT(_head == VM_LOAD_ADDRESS, "ESP32-P4 entry must start in boot SRAM")
