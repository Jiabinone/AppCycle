# Universal 二进制纯 Rust Mach-O Fat 解析与瘦身前空间预估规格说明

## 1. 背景与痛点
1. `crates/appcycle-core/src/slimmer.rs` 当前在扫描 `.app/Contents/` 时，对每个 >= 32 KB 的文件都拉起一次 `/usr/bin/lipo -info` 子进程，面对 Electron、Xcode 或包含数百个动态库/Framework 的大型应用时进程开销极大。
2. 用户在应用详情页点击「瘦身」时，`src/views/reset_modal.rs` 直接弹出二次确认窗，但**未告知预计可释放多少空间**（也未提前提示 MAS/沙盒拦截），用户难以判断为了释放空间而重签 Ad-hoc 是否值得。

## 2. 目标与范围
- 升级 `crates/appcycle-core/src/slimmer.rs`（严格 `<= 780` 行，零新增依赖）：
  - 实现纯 Rust Mach-O Universal Fat32（`0xCAFEBABE` / `0xBEBAFECA`）与 Fat64（`0xCAFEBABF` / `0xBFBAFECA`）头解析函数 `inspect_universal_macho_slice_bytes(path: &Path) -> Option<(u64, u64)>`（仅读取文件头最多 4 KB，限制 `nfat_arch <= 64` 防恶意构造，同时识别 `CPU_TYPE_ARM64 = 0x0100_000C` 与 `CPU_TYPE_X86_64 = 0x0100_0007`），返回 `(file_size_bytes, estimated_reclaim_bytes)`；
  - 用该纯 Rust 解析替换 `is_macho_universal(path)` 中的 `/usr/bin/lipo -info` 子进程调用；
  - 新增 `#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)] pub struct SlimEstimate { pub binary_count: usize, pub total_universal_bytes: u64, pub estimated_reclaim_bytes: u64, pub blocked_reason: Option<String> }` 与 `pub fn estimate_universal_slim(app_path_str: &str) -> Result<SlimEstimate, String>`：
    - 复用路径安全校验（拒绝不存在、符号链接、受保护系统路径、非目录、缺少 `Contents`）；
    - 若命中 MAS 收据或 App Sandbox 权限，不在预估阶段报错中断，而是返回 `blocked_reason: Some(...)` 便于 UI 清晰提示；
    - 遍历 `Contents`（`follow_links(false)`，忽略符号链接与 `< 32 KB` 文件），累加命中 Universal 二进制数量、总大小与预计可释放的非 `arm64` 字节数。
- 升级 `src/views/reset_modal.rs`（严格 `<= 600` 行）：
  - 在 `run_universal_slim` 弹出确认模态框时，在 `detail` 末尾附加「正在估算可释放空间…」提示，并派发后台线程执行 `estimate_universal_slim(&slim_path)`；
  - 后台结果返回后，若当前 `self.confirm_modal` 仍为同一个 `app_id` 的 `ConfirmModalAction::UniversalSlim`，原地更新 `detail` 展示精准预估结果（如 `检测到 14 个 Universal 二进制，预计可释放 248.3 MB` / `Detected 14 Universal binaries, estimated savings: 248.3 MB`），或直接展示前置拦截原因（如 MAS / 沙盒不可瘦身）与空结果提示，全量支持中英双语。

## 3. 安全与技术约束
- 生产代码（`#[cfg(test)]` 之前）严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- Fat 头解析必须全部使用显式边界检查（`get(..)` / `checked_mul` / `checked_add` / `saturating_sub`），严禁整数溢出或越界切片。
- 严禁触碰 `crates/appcycle-core/src/lib.rs`、`src/app_view.rs`、`src/i18n/modals.rs` 等公共文件；新增文案在 `reset_modal.rs` 中通过 `crate::i18n::{Locale, pick_for}` 就地实现双语对齐。

## 4. 测试与验收标准
- `crates/appcycle-core/src/slimmer.rs` 内置单元测试覆盖：
  - 合成 Fat32（arm64 + x86_64）头字节解析与精确可释放字节计算；
  - 合成 Fat64（arm64 + x86_64）头字节解析；
  - 仅含单一架构（非 Universal）、非 Mach-O 文件、截断头、超大 `nfat_arch` 恶意头均安全返回 `None`；
  - 临时 `.app/Contents/MacOS/` 目录端到端 `estimate_universal_slim` 统计与 MAS 收据拦截测试。
- 通过 `./scripts/verify_guards.sh`、`./scripts/check.sh`，并完成 Zero-Hijack `--nav apps` 视觉验收。