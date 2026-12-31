# AppCycle 安全与隐私审计报告导出与态势可视化规格说明

## 1. 背景与痛点
AppCycle 的「设置 → 安全审计」已支持全机应用的代码签名、Apple 公证、沙盒隔离、系统扩展、敏感隐私权限与重复安装副本扫描，但当前存在两个高频使用缺口：
1. 审计结果仅能在界面内逐条浏览，用户在做设备合规自查、换机前体检或排查异常签名应用时，无法**一键导出可留档/可分享的 Markdown 或 JSON 安全审计报告**；
2. 顶部汇总卡片缺少直观的**公证合规率与风险分布视觉进度条**，用户需要逐个心算已公证占比与高危比例。

## 2. 目标与范围
- 扩展 `crates/appcycle-core/src/security_audit.rs`（严格控制总行数 `<= 780` 行）：
  - 新增 `pub fn notarized_ratio_pct(report: &SecurityAuditReport) -> u8`（当 `audited_apps == 0` 返回 0，否则四舍五入百分比 `0..=100`）；
  - 新增 `pub fn format_security_audit_markdown(report: &SecurityAuditReport, loc: Locale) -> String`：生成结构化双语 Markdown 审计报告，涵盖审计总览表（总应用数、已公证率、高风险数、未公证数、系统扩展数、非沙盒数、敏感权限应用数、重复副本组数）、高风险与需关注应用清单（含名称、Bundle ID、路径、风险原因）、敏感权限统计以及重复副本与可回收空间清单；
  - 新增 `pub fn export_security_audit_json(report: &SecurityAuditReport) -> Result<PathBuf, String>`：通过 `write_file_atomic_nofollow(..., 0o600)` 安全导出至 `~/Downloads/AppCycle-Security-Audit-<YYYYMMDD-HHMMSS>.json`；
  - 补充单元测试验证 `notarized_ratio_pct`、双语 Markdown 渲染与 JSON 序列化往返。
- 扩展 `src/views/security_audit_view.rs`（严格控制总行数 `<= 780` 行）与 `src/i18n/security_audit.rs`：
  - 在安全审计汇总卡片头部按钮区，当 `report.is_some()` 时新增「复制报告 (MD)」与「导出 JSON」按钮（分别写入剪贴板或保存到 `~/Downloads/` 并弹双语 Toast）；
  - 在汇总卡片中新增一行紧凑的「公证合规率与风险分布」水平进度条（基于现有 `progress_bar` 或简洁多段横条：绿色已公证/正常、黄色需关注、红色高风险），并附带精确百分比文案。

## 3. 安全与技术约束
- 零新增外部依赖，严禁修改 `src/app_view.rs`、`crates/appcycle-core/src/lib.rs` 等公共入口文件。
- 生产代码（`#[cfg(test)]` 之前）严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`。
- 严格遵守 800 行文件上限：`security_audit.rs`（当前 663 行）与 `security_audit_view.rs`（当前 672 行）均须保持紧凑清晰，严禁超过 800 行。
- 导出文件必须使用 `write_file_atomic_nofollow(..., 0o600)`，严禁裸写或跟随符号链接。

## 4. 测试与验收标准
- `security_audit.rs` 单测全部通过，覆盖空报告、混合风险、重复副本、中英双语 Markdown 输出。
- `./scripts/verify_guards.sh`（重点核验行数 `<= 800`）与 `./scripts/check.sh` 全部通过。
- Zero-Hijack 后台视觉验收 `--nav settings` 确认界面排版克制、无溢出。
