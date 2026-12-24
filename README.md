# AppCycle

纯 Rust + **GPUI 0.3.0** 构建的原生 macOS 软件生命周期管理工具，覆盖**「发现 → 安装 → 体检 → 管理 → 更新 → 清理/重置 → 卸载」**完整闭环。无 Electron / WebView 负担，Release 安装包体积 **`6.2M`**。

## 核心特性

### 1. 发现软件（4 源聚合）
- **Homebrew Cask**：基于本地 6 小时压缩缓存快速检索（实测 `7,974` 款），支持权重打分、弃用过滤与已安装标注；有本地 `brew` 时优先调用 `brew install --cask`，否则打开直链。
- **CLI Formula 工具**：基于本地 `formula.json` 压缩缓存（实测 `8,802` 款），直接扫描 `/opt/homebrew/Cellar` 与 `/usr/local/Cellar` 毫秒级标注「已安装」状态，支持一键 `brew install`。
- **GitHub Releases**：实时调用 GitHub Search API，展示 Star 数与语言；点击下载自动挑选最新 Release 中最适合本机的 macOS 安装包（优先 `arm64` `.dmg` / `.pkg` / `.zip`）。
- **自定义源（可视化管理）**：内置默认条目（含 **AppCycle** 与 **Ghostty** 示例），右上角「管理自定义源」弹窗支持**增删改表单（含原生中文 IME 输入法）、按名称去重合并导入 JSON、导出美化 JSON 备份**及 Finder 定位源文件。
- **动态热搜与缓存刷新**：
  - 热搜混排**本地搜索历史**（最多前 3 项，高亮显示）与 **Homebrew 近 30 天实时安装榜**（`analytics/cask-install/30d.json`）。
  - 所有 JSON 缓存均采用 `--compressed` 加速、临时文件 `.json.tmp` 原子替换与首尾完整性校验，防止下载中断污染缓存；支持右上角一键「刷新目录」。
  - 筛选胶囊实时显示各来源命中数量；在「CLI 工具」下结果较少时自动提示部分 CLI 工具（如 `codex`）打包在 Cask 中并提供一键切换。

### 2. 五源并发软件更新
- 并发检测 **Homebrew（CLI Formula / Cask）**、**Sparkle XML Appcast**、**Electron**、**Mac App Store（Apple iTunes Lookup API）** 与 **在线 Cask API**，按优先级自动去重。
- **Mac App Store 零依赖检测**：无需安装 `mas` 或登录，直接并发查询 `itunes.apple.com/lookup`（国区优先，美区兜底），按钮点击直达 `macappstore://` 对应应用页。
- **Sparkle 安全更新与 `.pkg` 兼容**：
  - 普通 `.app` 更新前校验新旧版本 **`TeamIdentifier`** 一致性，替换前原子备份为 `.app.appcycle_backup`，安装失败自动回滚。
  - 自动识别 DMG / ZIP 内嵌的 `.pkg` / `.mpkg` 安装器（如 `sparkle:installationType="package"`），复制到 `~/Downloads` 后拉起系统安装器。
  - 外部 `.pkg` 或 Mac App Store 唤起后自动轻量轮询对应应用 `Info.plist`（每 `3s`，最多 `3` 分钟），完成后自动剔除旧条目、持久化快照并记录更新历史。
- **原生通知提醒**：已接入 macOS `UNUserNotificationCenter`，后台定时检测发现新版本时弹出带 **AppCycle 应用图标** 的系统横幅通知，并联动托盘数字角标（支持忽略与跳过指定版本）。

### 3. 全部应用与套件管理
- **极速启动 + 并发扫描**：基于快照缓存秒开界面，后台并行扫描 `/Applications`、`~/Applications`、`/System/Applications`（可选）。
- **精准体积计算**：采用 `st_blocks * 512` 统计真实物理占用，避免 APFS 稀疏文件（如虚拟机镜像）虚高。
- **套件分组与智能筛选**：按厂商/套件自动折叠去重；支持 **`全部` / `运行中` / `需更新` / `仅 Intel` / `Universal` / `大体积` / `久未打开` / `网页应用`**（存在 Safari Web App 时自动出现）。
- **Safari 网页应用专项识别**：独立识别 `com.apple.Safari.WebApp.*`，归入独立 **`Safari 网页应用`** 组、标记 `Web 容器` 并读取 `Manifest.start_url` 一键打开。
- **拖入 `.app` 即定位**：将任意 `.app` 拖入窗口即可定位管理。
- **应用级高频工具**：深度专业模式、重置配置（保留 `.app` 本体）、Universal `lipo -thin arm64` 一键瘦身、签名/Gatekeeper 公证体检、优雅退出、Finder 定位与关联套件一并卸载。

### 4. 深度清理
- 覆盖 26+ 项开发/包管理缓存规则与动态 `~/Library/Caches` / `~/.cache`（`>= 10 MB`），递归扫描 `~/Downloads` / `~/Desktop` / `~/Documents` 下安装包（`.dmg/.pkg/.iso/.mpkg`）并自动跳过开发目录。
- 默认不勾选保护，区分 `仅选安全缓存` / `全选当前` / `清空`，执行前强制弹出防穿透二次确认弹窗。
- **SmartDelete 驻留监听**：手动将 App 移入废纸篓时自动推送原生通知并提供顶部一键清理残留入口。

### 5. 自启动与后台驻留项
- 真实读取 `~/Library/LaunchAgents` 与 `/Library/LaunchDaemons`，自动复用关联 `.app` 图标或分类色标徽标（`HB` / `JB` / `SY`）。
- 解析 `launchctl list` 实时显示 **`运行中 · PID xxx`**，置顶标记可执行文件缺失的 **`目标已失效`** 条目。
- 支持状态筛选、`应用` 跳转、`Finder` 定位与 `移除`（二次确认 + 管理员提权支持）。

### 6. 菜单栏常驻、外观与操作记录
- 原生 Retina Template 菜单栏图标，自动适配深浅系统菜单栏；按 `⌘W` 或点击红叉隐藏窗口并移出 Dock（保留托盘图标，规避 GPUI 关窗 TouchBar KVO 崩溃）。
- 操作记录页追踪清理、卸载、重置、瘦身、安装与更新历史；侧边栏空间卡片实时显示数据卷真实可用容量。
- 深浅色双主题，响应式三栏布局（最小窗口 `1080×640`）。

## 键盘快捷键与命令面板

- **原生中文 IME**：主搜索框、`发现软件` 搜索框、`⌘K` 命令面板以及「管理自定义源」表单全部基于 GPUI `EntityInputHandler` / `ElementInputHandler` 实现，完整支持拼音预编辑与选词上屏。
- 可在「设置 → 键盘快捷键」开启/关闭全局快捷键、录制改键（内置冲突检测）或一键恢复默认。

| 快捷键 | 功能 |
| :--- | :--- |
| `⌘K` | 打开 / 关闭 **命令面板**（模糊搜索动作或直达应用，支持中文） |
| `⌘/` | 呼出 / 关闭 **快捷键速查浮层** |
| `⌘W` | 关闭主窗口（常驻模式下隐藏至托盘，与点击红叉一致） |
| `⌘F`（可改） | 切换至「全部应用」并聚焦全选搜索框 |
| `⌘R`（可改） | 重新扫描本机应用与更新 |
| `⌘,`（可改） | 打开「设置」页面 |
| `⌘1` ~ `⌘5` | 快速切换 全部应用 / 软件更新 / 深度清理 / 自启动项 / 操作记录 |
| `↑` / `↓` | 列表上下切换选中项 |
| `Esc` | 关闭当前浮层/弹窗或清空搜索 |

## 项目结构

```text
AppCycle/
├── Cargo.toml                  # Workspace 根目录（Release 启用 opt-level="z" + fat LTO + strip）
├── crates/
│   └── appcycle-core/          # 与 UI 解耦的核心系统能力库
│       └── src/
│           ├── discover.rs     # 4 源聚合搜索、安装、Cellar 已安装检测与自定义源 CRUD/导入导出
│           ├── discover_hot.rs # 动态热搜（本地搜索历史 + Homebrew 30 天安装榜）
│           ├── brew_api.rs     # Cask/Formula 压缩缓存原子加载与在线 Cask 更新探测
│           ├── homebrew.rs     # brew 检测、Formula/Cask 过期检测与升级
│           ├── appstore.rs     # Mac App Store iTunes Lookup API 并发更新检测
│           ├── sparkle.rs      # Sparkle Appcast、DMG 内嵌 .pkg 识别、Team ID 校验与回滚
│           ├── electron.rs     # Electron 应用更新检测
│           ├── scanner.rs      # 并发应用扫描、Info.plist 与 Safari Web App URL 解析
│           ├── icon.rs         # .icns 提取与 PNG 图标缓存
│           ├── residuals.rs    # 关联残留与嵌套厂商残留扫描
│           ├── orphans.rs      # 孤儿残留保守扫描
│           ├── cleanup.rs      # 开发缓存与安装包递归扫描
│           ├── slimmer.rs      # Universal lipo 瘦身与签名/公证体检
│           ├── startup.rs      # LaunchAgents/Daemons 解析、白名单校验、PID 与启停/移除
│           ├── trash.rs        # /usr/bin/trash 废纸篓、受保护路径校验与永久删除
│           ├── watcher.rs      # SmartDelete 删除监听
│           ├── process.rs      # 应用优雅退出、codesign 验签与剪贴板
│           ├── fs_utils.rs     # 真实物理占用、容量统计与 AppleScript 安全转义
│           ├── cache.rs        # 启动快照缓存
│           ├── settings.rs     # 设置持久化（JSON 向后兼容）
│           ├── history.rs      # 操作记录持久化
│           └── models.rs       # 领域模型、套件分组与 Safari Web App 逻辑
├── src/                        # GPUI 原生桌面界面
│   ├── main.rs                 # 应用入口、常驻托盘与窗口生命周期
│   ├── app_view.rs             # 根视图状态、后台调度与 .app 拖入处理
│   ├── app_actions.rs          # 扫描、缓存清理、批量更新与 .pkg/商店更新完成监测
│   ├── search_input.rs         # 快捷键路由、录制模式与多输入框统一 IME Handler
│   ├── notify.rs               # macOS 原生 UNUserNotificationCenter 通知封装
│   ├── tray.rs                 # 原生 Template 菜单栏图标与 Dock/窗口显隐控制
│   ├── theme.rs                # 深浅色主题配色
│   ├── ui.rs                   # 复用基础组件
│   └── views/                  # 全部页面与弹窗（apps/discover/updates/cleanup/startup/history/settings/modals）
├── assets/                     # 应用图标 .icns 与单色 Template 托盘图标
└── scripts/
    ├── check.sh                # 质量门禁：fmt + clippy -D warnings + test
    ├── bundle.sh               # Release 构建、固定证书签名与体积阈值守护（<= 7.0M）
    └── install.sh              # 一键构建并覆盖安装至 /Applications/AppCycle.app
```

## 质量与安全基线

- **包体积**：`/Applications/AppCycle.app` **`6.2M`**（`bundle.sh` 守护阈值 `<= 7.0M`）。
- **代码规模**：**`54`** 个 `.rs` 源文件，共 **`19,303`** 行 Rust 代码，单文件最大 **`796`** 行（严守 `<= 800` 行）；生产代码 `.unwrap()` / `.expect()` / `panic!()` 为 **`0`**。
- **质量门禁**：`./scripts/check.sh` 覆盖 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`（0 warnings）与 **`76 passed; 0 failed`**（`appcycle` `4` + `appcycle-core` `72`）。
- **安全边界**：
  - 统一 `fs_utils::escape_applescript_string()` 过滤控制字符并转义引号与反斜杠。
  - `trash::is_protected_path()` 拦截 `..` 路径穿越、`/`、`/System/`、`/usr/`、`/bin/`、`/sbin/`、`/Library/Apple/`、`/private/var/db/` 与 `Safari.app`。
  - `startup::is_allowed_startup_plist()` 严格限定仅允许操作 `~/Library/LaunchAgents/` 与 `/Library/LaunchDaemons/` 下的 `.plist`。
  - `brew_api::is_valid_cask_token()` 严格校验 Cask / Formula 名称，防止命令注入；自定义源表单强制校验 `http(s)://` 与 Token 合法性。
  - 默认优先调用 `/usr/bin/trash` 移入废纸篓；关闭废纸篓保护需经高危二次确认弹窗。

## 安装与构建

### 方式一：通过 Homebrew Tap 安装（推荐）

```bash
brew tap jiabinone/tap
# Homebrew 7+ 首次安装第三方 Tap 需先信任：
brew trust jiabinone/tap
brew install --cask jiabinone/tap/appcycle
```

### 方式二：GitHub Releases 与应用内自更新

- 直接在 [GitHub Releases](https://github.com/Jiabinone/AppCycle/releases) 下载 `AppCycle-<ver>-arm64-macos.zip` 并对照 `.sha256` 校验。
- 已安装用户可在「设置 → 检查更新」或侧边栏新版提示中执行应用内一键更新（强制通过 **SHA-256 + Ed25519 离线公钥** 双重验签，原子替换并自动重启）。

### 方式三：从源码构建

> 需安装 Xcode Metal Toolchain（如提示缺少 `metal`，先执行 `xcodebuild -downloadComponent MetalToolchain`）。

```bash
# 启用仓库自带 Git Hooks（提交前校验格式/密钥/800行红线，推送 master/tag 前自动跑全检）
git config core.hooksPath .githooks

# 运行统一质量门禁（格式 / Lint / 单元测试）
./scripts/check.sh

# 开发模式运行
cargo run

# 构建 Release 并打包签名至 dist/AppCycle.app
./scripts/bundle.sh

# 一键构建并覆盖安装到 /Applications/AppCycle.app（自动重启）
./scripts/install.sh
```

## 隐私与签名提示

- 所有扫描、解析、设置与操作记录均在**本地完成**（配置位于 `~/Library/Application Support/com.appcycle.desktop/`），无任何遥测上报。
- 扫描 `~/Library/Containers` 等受保护目录可能需要开启 **系统设置 → 隐私与安全性 → 完全磁盘访问权限**。
- **避免重装重新授权**：在「钥匙串访问」创建一个名为 `AppCycle Local Dev` 的自签名代码签名证书后，`scripts/bundle.sh` 会自动优先使用该证书签名（也可通过 `APPCYCLE_CODESIGN_IDENTITY="证书名" ./scripts/install.sh` 指定），确保跨版本重装后 macOS TCC 权限持续有效。

## 社区与致谢

- 感谢 [LINUX DO](https://linux.do) 社区的支持、讨论与反馈。
- 本项目使用 [GPUI](https://github.com/zed-industries/gpui) 构建原生界面。
