---
sidebar_position: 2
sidebar_label: "构建"
---

# ArceOS 构建

`cargo xtask arceos build` 通过 `ArceOS::build()`、`prepare_arceos_request()` 和 `arceos/build/` 将 app 选择转换为可执行的 Cargo 配置。共享 Cargo 基础配置以 `to_bin = false` 创建 ELF，运行命令再按运行器配置准备启动产物。

## 1. Rust 应用构建

Rust app 的构建路径从请求解析开始，将 package、target 和 Build Config 固化为一次 Cargo 调用；每个阶段都有对应代码锚点，便于排查错误发生的位置。

```mermaid
flowchart TD
    A["arceos build"] --> B["prepare_arceos_request"]
    B --> C["解析 package / arch / target / config"]
    C --> D["展开静态预设并合并用户覆盖"]
    D --> E["应用本次环境、CLI 并校验"]
    E --> F["CommonConfig → std Cargo 配置"]
    F --> G["AppContext::build → ostool cargo_build"]
    G --> H["ELF"]
```

### 1.1 请求解析

`context/resolve.rs` 先读取 Snapshot，再读取存在的显式或可继承 Build Config 中的 `package`、`target` 选择器。package 的优先级是 CLI → 配置 → Snapshot；没有任何来源时给出明确错误。显式 arch/target 会抑制不匹配的 Snapshot 搭配，详情见 [参数与配置](../configuration)。

### 1.2 配置装载

仅显式 `defconfig` 导出的默认输出路径是：

```text
tmp/axbuild/config/<package>/build-<target>.toml
```

`--preset` 直接展开静态配方，`--config` 选择用户文件，二者可以组合为预设加稀疏覆盖。显式文件读取失败报错，普通构建不隐式生成文件。只有裸 `qemu` 入口可以默认使用 target 对应的 Hello 预设；显式 package 使用通用配置，不自动附加 Hello 策略。

普通 ArceOS Build Config 的最小示例：

```toml
features = ["net", "ax-driver/virtio-net"]
log = "Info"
max_cpu_num = 2

[env]
BACKTRACE = "y"
```

用户文件可以额外带 `package` 与 `target`，作为显式 `--config` 的请求选择器；也可以通过 `preset` 控制键继承内置配方。`defconfig` 从 Rust 预设导出最终对象，不复制板卡 TOML。

### 1.3 特性装配

`prepare_arceos_request()` 在一次输入解析后执行以下操作，Cargo 适配器只消费该对象，不重新读取文件：

1. 校验 Build Config 根字段和 feature；
2. 合并 `FEATURES` 环境变量；
3. 用 CLI `--smp` 覆盖 `max_cpu_num`；
4. 再次校验，确保环境变量同样不能绕过规则。

随后 axbuild 的共享 Cargo 适配函数把裸机 logical target 映射到 musl JSON target，设置 `build-std=std,panic_abort`，准备交叉 C 编译环境、占位库和 linker wrapper。PIE 目标位于 `scripts/targets/std/pie/`。`max_cpu_num > 1` 会加入 `smp`，应用 Cargo metadata 决定该 feature 传递给 app、`ax-std` 或两者。

### 1.4 产物生成

`AppContext::build()` 调用 `ostool_build::cargo_build()`，基础 Cargo 配置中的 `to_bin` 为 `false`。生成的 ELF 路径由 ostool 输出；QEMU、U-Boot 或 Board 命令才会根据各自运行配置决定是否准备 raw BIN。

`CommonConfig.runtime` 通过本次 Cargo 环境和 runtime/HAL 的共同构建 helper 生效。任务栈在有无 fs 时使用同一生成值，默认 ArceOS 线程栈也复用它；优先级和迁移示例见[运行参数](../configuration#34-运行参数)。

### 1.5 RV32 标准库

RV32 Rust 应用沿用 `riscv32imac-unknown-none-elf` 作为 logical target。`std_build_target_for()` 为 Rust `std` 选择 `riscv32imac-unknown-linux-musl.json`，使用 RV32IMAC、ILP32 软浮点 ABI 和 local-exec TLS。链接器同时读取 `someboot.x` 与 `runtime-sections.x`，生成在 M 模式以恒等地址运行的固定地址 ELF32。

构建环境需在 `PATH` 提供 `riscv32-linux-musl-cc` 和 `riscv32-linux-musl-ar`，编译器 sysroot 需包含 ILP32 软浮点 musl 头文件。可用下列命令在单 hart 的 QEMU `virt` 上运行 Hello World，以及复用现有的互斥锁、线程休眠和 TLS 用例。

```bash
cargo xtask arceos qemu --arch riscv32 --package arceos-helloworld \
  --qemu-config apps/arceos/helloworld/qemu-riscv32.toml
cargo xtask arceos test qemu --arch riscv32 --test-group rust --test-case general
```

### 1.6 ESP32-P4 启动验证

ESP32-P4-AP N16R32（实测芯片 rev 3.2）可以用同一应用镜像启动 ArceOS 并执行 Rust `std` 测试。原厂 ESP-IDF 二级引导程序把 `_head` 装入 `0x4ff20000`，并映射 Flash 中的代码和只读数据。`build_support/esp32p4.rs` 为该引导程序生成声明 `0x4ff20000..0x4ffab000` 的设备树。这个范围依赖引导程序预留的 L2 缓存和装载区。换板或更换引导程序时，先核对其 SRAM 布局与应用分区。

先确认下载口。`PORT` 对应 ESP32-P4-AP 板载 USB-UART 转接器的设备名。自动进入下载模式失败时，按住 BOOT，短按 EN，松开 EN 后再松开 BOOT。以下命令使用原厂分区表中位于 `0x10000`、大小为 1 MiB 的 `factory` 分区。已有应用需要保留时先备份该分区。

```bash
PORT=/dev/ttyUSB0
espflash board-info --port "$PORT"
cargo xtask arceos build --config test-suit/arceos/rust/build-esp32p4.toml
mkdir -p target/p4-flash
cp target/riscv32imac-unknown-linux-musl/release/arceos-test-suit \
  target/p4-flash/arceos-tests.elf
espflash save-image --chip esp32p4 --min-chip-rev 3.0 \
  --flash-mode dio --flash-freq 80mhz --flash-size 16mb \
  target/p4-flash/arceos-tests.elf target/p4-flash/arceos-tests.bin
test "$(stat -c %s target/p4-flash/arceos-tests.bin)" -le 1048576 && \
  espflash write-bin --chip esp32p4 --port "$PORT" --baud 460800 \
    0x10000 target/p4-flash/arceos-tests.bin
espflash monitor --port "$PORT" --monitor-baud 115200
```

`save-image` 默认生成独立应用镜像，写入地址是应用分区的起点。打开串口后短按 EN 可重新执行用例。复用的 Rust runner 依次验证 `task-mutex`（互斥锁竞争和唤醒）、`task-sleep`（定时休眠）和 `task-tls`（线程局部值隔离和退出析构）。三项均应输出 `ARCEOS_TEST_END ... status=pass`，最后输出 `ArceOS test suite run OK!`。运行时使用单 HP hart、M 模式、CLINT 和 CLIC，分配器使用片内 SRAM。 [板卡构建配置](../../../../test-suit/arceos/rust/build-esp32p4.toml) · [espflash 4.7.0](https://github.com/esp-rs/espflash/releases/tag/v4.7.0)

只验证启动交接、UART0 输出和内存布局时，可用 `apps/arceos/rv32boot/build-esp32p4.toml` 构建 `arceos-rv32boot`，按同样的应用镜像流程烧录。串口应输出 `RV32_ENTRY_OK`。完成后处理器在 `wfi` 等待，通过 EN 复位。

## 2. C 应用构建

`app-c` 是 ArceOS 专属配置字段：

```toml
app-c = "../../my-c-app"
features = ["fs"]
log = "Info"
```

- 用户文件显式设置的相对路径以该文件目录为基准，预设路径以工作区根为基准；resolver 将其绝对化，目录必须直接包含 C 源文件。
- `prepare_arceos_request()` 将 package 锁定为 `ax-libc`，冲突的 `--package` 会报错。
- `load_c_app_cargo_config()` 以 `build-std=core,alloc` 准备 ax-libc 的 Cargo 环境；`cbuild::build_c_app()` 再执行 CMake/musl 编译和链接。
- C app 的 `build` 打印 ELF 路径。QEMU 运行读取 `qemu.to_bin` 决定是否转换；U-Boot C app 总是请求 BIN。

## 3. 命令示例

这些示例分别验证默认 target、显式 target/SMP 与 board 文件作为完整选择器的行为。

```bash
# 默认 aarch64
cargo xtask arceos build --package arceos-helloworld

# 目标架构与多核
cargo xtask arceos build --package arceos-httpserver --arch riscv64 --smp 4

# 使用完整配置选择器
cargo xtask arceos build --preset qemu-aarch64
```

运行阶段的 QEMU/FAT32 行为见 [ArceOS 运行](./runtime)。
