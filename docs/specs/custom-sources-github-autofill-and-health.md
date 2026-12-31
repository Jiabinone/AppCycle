# Spec: Discover 自定义软件源 GitHub Release 一键识别与全量链接存活巡检

## 1. 背景与痛点
macOS 极客与开发者常通过「Discover → 管理自定义源」维护未入库 Homebrew Cask 或 Cask 滞后的开源工具。但目前存在两大高频摩擦：
1. **手工录入繁琐易错**：新增自定义源时必须手动查 GitHub Release 页面并逐一复制名称、简介、版本号与对应 Apple Silicon / Intel 架构的 `.dmg`/`.zip`/`.pkg` 直链；
2. **死链静默失效**：已保存的自定义源下载链接随着上游发版或仓库迁移可能 404/失效，用户直到真正安装时才踩坑。

## 2. 目标与范围
复用 macOS 系统原生 `/usr/bin/curl`（严格零新增外部 crate），构建端到端闭环：
1. **Core 层（`crates/appcycle-core/src/discover/custom_health.rs`）**：
   - 仅在 `crates/appcycle-core/src/discover.rs`（796 行）顶部新增 1 行 `pub mod custom_health;`（确保 ≤ 797 行）。
   - **GitHub 仓库输入解析**：`parse_github_repo_input(input: &str) -> Option<(String, String)>`
     - 支持 `owner/repo`、`github.com/owner/repo`、`https://github.com/owner/repo`、`https://github.com/owner/repo/releases/...`（自动去除 `.git` 后缀与末尾 `/`）；
     - 严格校验 `owner` 与 `repo` 仅含 `[A-Za-z0-9._-]` 且不含 `..`，杜绝路径穿越与 SSRF。
   - **macOS 资产智能优选**：`select_best_macos_asset<'a>(assets: &'a [GitHubReleaseAsset], host_is_arm64: bool) -> Option<&'a GitHubReleaseAsset>`
     - 仅保留 macOS 可安装扩展名（`.dmg` / `.pkg` / `.zip` / `.tar.gz` / `.tgz`），自动排除校验/签名文件（`.sha256` / `.sig` / `.asc` / `.blockmap`）及非 macOS 平台标识（`linux` / `windows` / `win32` / `win64` / `.exe` / `.msi` / `.appimage` / `.deb` / `.rpm`）；
     - 优先级打分：匹配本机架构（`arm64`/`aarch64` 或 `universal`）> 通用 macOS/darwin > 架构无关包；同架构下 `.dmg` > `.pkg` > `.zip` > `.tar.gz`。
   - **GitHub Release 自动拉取**：`fetch_github_release_prefill(repo_input: &str) -> Result<GitHubReleasePrefill, String>`
     - 通过 `/usr/bin/curl -fsSL --max-time 8` 请求 `https://api.github.com/repos/{owner}/{repo}/releases/latest`（带 `Accept: application/vnd.github+json` 与 `User-Agent: AppCycle`）；
     - 返回 `GitHubReleasePrefill { name, desc, version, download_url, asset_name, total_assets }`（版本号自动去除前导 `v`/`V`，若未匹配到安装包则回退仓库 Release 页面 URL 并在提示中说明）。
   - **链接存活轻量探活**：`probe_custom_source_url(url: &str) -> CustomSourceHealth` 与 `audit_custom_sources_health(entries: &[CustomSourceEntry]) -> Vec<CustomSourceHealthResult>`
     - 仅允许 `https://` URL（拒绝非 https / 空链接，返回 `InvalidUrl` 或 `CaskOnly`）；
     - 通过 `/usr/bin/curl -sS -o /dev/null -w "%{http_code}" --max-time 6 -L -I -- <url>` 获取 HTTP 状态码；若返回 `405` 或 `403` 自动回退一次 `Range: bytes=0-0` 轻量 `GET`；
     - 映射为清晰枚举：`Healthy { status: u16 }`（200..=299）、`Broken { status: Option<u16>, reason: String }`、`CaskOnly`、`InvalidUrl`。
2. **UI 层（`src/views/custom_source_modal/health.rs` + 极薄接线 `custom_source_modal.rs` / `custom_source_form.rs`）**：
   - **表单一键识别（`custom_source_form.rs`）**：
     - 在表单 URL 字段旁或顶部增加「识别 GitHub Release / Auto-fill GitHub」快捷按钮（当 URL 输入框为 `owner/repo` 或 `https://github.com/...` 时激活，支持异步拉取中禁用防重入）；
     - 拉取成功后自动填充 `name`、`desc`、`version`、`url`（已有非空字段可安全覆盖或仅填补空缺，统一填充最新版本与直链并弹出双语 Toast 展示命中资产名）。
   - **列表全量存活巡检（`custom_source_modal.rs`）**：
     - 在自定义源列表头部新增「检测链接 / Check Links」按钮，后台异步执行 `audit_custom_sources_health` 并缓存在模块内 `thread_local!` 状态（含加载态与每条结果）；
     - 在每条自定义源行内展示轻量状态徽章（`OK 200` 绿、`失效 404` 红、`仅 Cask` 灰、`非 HTTPS` 琥珀）与一键「复制直链 / Copy URL」按钮；
     - 关闭弹窗或修改/删除条目后自动清理过期缓存。

## 3. 安全与约束
- **零新增依赖**：仅使用标准库 `std::process::Command::new("/usr/bin/curl")` 与已有 `serde_json`。
- **行数红线**：`crates/appcycle-core/src/discover.rs` 当前 796 行，**严格只允许增加 1 行 `pub mod custom_health;`**（总计 797 行 ≤ 800）；新增逻辑全部放在 `discover/custom_health.rs` 与 `custom_source_modal/health.rs`。
- **生产代码安全**：零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`；所有传递给 `curl` 的 URL 前必须加 `--` 参数分隔符并严格校验 `https://` 协议，禁止命令或参数注入。
- **离线/单测友好**：所有解析、优选评分、状态分类逻辑抽为纯函数，单元测试不依赖公网连接。

## 4. 验收标准
- `custom_health` 单测覆盖：`parse_github_repo_input` 多种合法/非法/注入输入、`select_best_macos_asset`（ARM64/Intel/Universal 优先级与排除非 macOS/sha256）、`classify_http_status` 与 `validate_https_probe_url`、`parse_github_release_json`。
- `./scripts/verify_guards.sh` 与 `./scripts/check.sh` 全部通过。
- `--nav discover`（打开管理自定义源弹窗，zh-Hans / en、dark / light）排版紧凑清晰、无按钮折行溢出。
