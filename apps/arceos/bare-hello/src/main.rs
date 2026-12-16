#![no_std]
#![no_main]

use ax_runtime as _;

#[unsafe(no_mangle)]
extern "C" fn main() {
    let message = b"ARCEOS_BARE_APP_OK\n";
    let written = ax_api::stdio::ax_console_write_bytes(message).expect("console write failed");
    assert_eq!(written, message.len());
}
