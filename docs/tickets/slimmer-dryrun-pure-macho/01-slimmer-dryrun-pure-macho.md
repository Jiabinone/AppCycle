# Ticket: slimmer-dryrun-pure-macho-01

## 目标
将 `crates/appcycle-core/src/slimmer.rs` 的 Universal 二进制探测升级为纯 Rust Mach-O Fat32/Fat64 头解析（零子进程），并新增 `estimate_universal_slim` 预估接口，在 `src/views/reset_modal.rs` 的瘦身确认弹窗中实时展示预计可释放空间与前置安全检查结果。

## 范围与拥有文件 (`owned_paths`)
- `crates/appcycle-core/src/slimmer.rs`
- `src/views/reset_modal.rs`
- `docs/specs/slimmer-dryrun-pure-macho.md`
- `docs/tickets/slimmer-dryrun-pure-macho/01-slimmer-dryrun-pure-macho.md`

## 实施步骤
1. 在 `crates/appcycle-core/src/slimmer.rs` 中实现纯 Rust Fat32 / Fat64 Mach-O 头解析函数 `parse_fat_macho_reclaim_bytes(header: &[u8], file_size: u64) -> Option<u64>` 与文件封装 `inspect_universal_macho_slice_bytes(path: &Path) -> Option<(u64, u64)>`：
   - 处理大端/小端 `FAT_MAGIC`（`0xCAFEBABE` / `0xBEBAFECA`，每条 `fat_arch` 20 字节）与 `FAT_MAGIC_64`（`0xCAFEBABF` / `0xBFBAFECA`，每条 `fat_arch_64` 32 字节）；
   - 限制 `nfat_arch` 在 `2..=64`，检测同时存在 `CPU_TYPE_ARM64` (`0x0100_000C`) 与 `CPU_TYPE_X86_64` (`0x0100_0007`)；
   - 计算 `estimated_reclaim_bytes = file_size.saturating_sub(arm64_slice_size)`（同时以非 arm64 分片之和做合理夹紧，防止异常头虚高）。
2. 将 `is_macho_universal(path: &Path)` 改为基于 `inspect_universal_macho_slice_bytes(path).is_some()`，彻底移除 `/usr/bin/lipo -info` 子进程轮询。
3. 新增 `SlimEstimate` 结构体与 `pub fn estimate_universal_slim(app_path_str: &str) -> Result<SlimEstimate, String>`，安全遍历 `.app/Contents`，返回二进制个数、总大小、预计可释放字节数及前置拦截原因（如 MAS 收据 / App Sandbox）。
4. 在 `src/views/reset_modal.rs` 的 `run_universal_slim` 中：
   - 立即弹出确认弹窗并在 `detail` 中附带双语「正在估算可释放空间…」提示；
   - 通过 `cx.spawn` + `background_executor()` 异步调用 `estimate_universal_slim`；
   - 回调时校验当前 `self.confirm_modal` 仍对应同一 `app_id` 的 `UniversalSlim` 弹窗，原地刷新 `detail` 显示预估二进制数与精确可释放大小（或拦截/无 Universal 提示）。
5. 在 `crates/appcycle-core/src/slimmer.rs` 末尾 `#[cfg(test)] mod tests` 补齐单元测试（Fat32、Fat64、单架构、截断/畸形头、临时 `.app` 估算与 MAS 拦截）。

## 验收检查
- 生产代码无 `.unwrap()`、`.expect()`、`panic!()`、`xattr`，两个文件均 `<= 800` 行。
- `./scripts/verify_guards.sh` 与 `./scripts/check.sh` 全部通过。
- Zero-Hijack 启动 `--nav apps`（中英文深浅色）确认页面渲染正常。