use std::{fs, path::Path};

use fdt_edit::{Fdt, Node, Property};

// The ESP32-P4-AP factory bootloader has at most 128 KiB assigned to L2
// cache and loads application RAM segments from this address.
pub(super) const RAM_START: u32 = 0x4ff2_0000;
const RAM_END: u32 = 0x4ffa_b000;

pub(super) fn check_ram_limit(script: String) -> String {
    format!(
        "{script}\nASSERT(__bss_stop <= {RAM_END:#x}, \"ESP32-P4 RAM image exceeds boot SRAM\")\n"
    )
}

pub(super) fn write_fdt(out_dir: &Path) {
    let mut tree = Fdt::new();
    let root = tree.root_id();
    let root_node = tree.node_mut(root).expect("device tree has a root");
    root_node.set_property(string("compatible", "espressif,esp32p4"));
    root_node.set_property(cells("#address-cells", &[1]));
    root_node.set_property(cells("#size-cells", &[1]));

    let mut memory = Node::new(&format!("memory@{RAM_START:x}"));
    memory.set_property(string("device_type", "memory"));
    memory.set_property(cells("reg", &[RAM_START, RAM_END - RAM_START]));
    tree.add_node(root, memory);

    let mut cpus = Node::new("cpus");
    cpus.set_property(cells("#address-cells", &[1]));
    cpus.set_property(cells("#size-cells", &[0]));
    let cpus = tree.add_node(root, cpus);
    let mut cpu = Node::new("cpu@0");
    cpu.set_property(string("device_type", "cpu"));
    cpu.set_property(string("compatible", "riscv"));
    cpu.set_property(cells("reg", &[0]));
    tree.add_node(cpus, cpu);

    fs::write(out_dir.join("esp32p4.dtb"), tree.encode()).expect("write ESP32-P4 boot device tree");
}

fn cells(name: &str, values: &[u32]) -> Property {
    let mut property = Property::new(name, Vec::new());
    property.set_u32_ls(values);
    property
}

fn string(name: &str, value: &str) -> Property {
    let mut property = Property::new(name, Vec::new());
    property.set_string(value);
    property
}
