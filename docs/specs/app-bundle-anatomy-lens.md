# 应用包深度透视：.app 内部体积解剖、运行框架/Electron 版本识别与包结构报告

## 1. 背景与目标
在 macOS 上，现代桌面应用（如 Electron、Chromium 套壳、IDE、音视频工具）单个 `.app` 本体动辄 500 MB – 2 GB，用户经常疑惑“为什么这个 App 本体这么大、里面装了什么框架、是不是 Electron、带了多少多语言包”。当前应用详情页仅展示二进制总大小、数据大小与缓存大小，缺乏对 `.app/Contents/` 内部组成的透明透视。

本需求以纯 Rust 零外部进程实现「应用包深度透视（Bundle Anatomy）」，并在应用详情页提供按需展开的紧凑解剖卡片，帮助用户一眼看清技术栈、内部各分区占用、最大内部组件与可观的语言包体积，并支持一键复制包结构 Markdown 报告或在 Finder 中直达 `Contents`。

## 2. 核心领域设计（`crates/appcycle-core/src/scanner/bundle_anatomy.rs`）
在 `crates/appcycle-core/src/scanner.rs`（544 行）顶部仅新增 1 行 `pub mod bundle_anatomy;`，所有逻辑封装在独立子模块 `bundle_anatomy.rs`：

1. **技术栈/运行框架探测（`BundleFramework`）**：
   - `Electron { version: Option<String> }`：检测 `Contents/Frameworks/Electron Framework.framework`（优先从其 `Resources/Info.plist` 或 `Versions/A/Resources/Info.plist` 读取 `CFBundleVersion` / `CFBundleShortVersionString`）或 `Contents/Resources/app.asar`；
   - `Tauri`：检测 `Contents/Info.plist` / 二进制或资源特征（如 `tauri` 标识且无 Electron Framework）；
   - `MacCatalyst`：检测 `Contents/MacOS/` 伴随 `WrappedBundle` 或 `Info.plist` 中 `DTPlatformName == "maccatalyst"` / `UIDeviceFamily`；
   - `Qt`：检测 `Contents/Frameworks/QtCore.framework` 或 `libQt*`；
   - `Jvm`：检测 `Contents/PlugIns/*.jdk` / `Contents/runtime` / `Contents/Java`；
   - `Python`：检测 `Contents/Frameworks/Python.framework`；
   - `Native`：默认 macOS 原生应用（Swift/Objective-C/Rust/C++）。
2. **包内体积解剖（`inspect_app_bundle_anatomy(app_path: &Path) -> Result<BundleAnatomyReport, String>`）**：
   - 严格路径安全校验：仅允许存在的目录（且规范校验不跟随软链逃逸，遍历时用 `symlink_metadata` 跳过软链，并设置单目录最大遍历深度与最大文件节点数上限防极端目录卡死）；
   - **分区占比（`sections: Vec<BundleSectionSize>`）**：统计 `Contents/` 下一级目录（`Frameworks`、`Resources`、`MacOS`、`PlugIns`、`Helpers`、`Library`、`XPCServices`、`Other`）的物理占用字节数、文件数与占比 `ratio`，按字节降序排列；
   - **Top 最大内部组件（`top_entries: Vec<BundleHeavyItem>`）**：从 `Frameworks/*`、`Resources/*`、`MacOS/*`、`PlugIns/*`、`Helpers/*` 提取 Top 6 最大子项（显示相对 `Contents/` 路径与字节数）；
   - **多语言包统计（`lproj_summary: LprojSummary`）**：统计 `Contents/Resources/*.lproj`（及一级常见框架资源内）语言包数量与总字节数，以及非中文/英文（排除 `Base.lproj`、`en.lproj`、`en_US.lproj`、`zh-Hans.lproj`、`zh_CN.lproj`、`zh-Hant.lproj`）的语言包数量与字节数（仅只读洞察，不破坏应用代码签名！）；
   - 标记 `truncated: bool`（若触发遍历上限则诚实告知）。
3. **Markdown 报告生成**：
   - `format_bundle_anatomy_markdown(app_name: &str, bundle_id: &str, report: &BundleAnatomyReport, loc: Locale) -> String`：输出包含技术栈、总包体积、分区占比表、Top 内部组件表与多语言包统计的双语 Markdown，供复制到剪贴板。

## 3. UI 交互与零冲突接线设计
为严格遵守 `src/app_view.rs`（795/800 行）红线且不与 `src/views/roadmap_state.rs`、`src/views/mod.rs` 发生冲突：
- 在 `src/views/app_detail_extra.rs`（671 行）顶部声明 `mod bundle_anatomy;`，在 `render_app_detail_extra` 底部仅追加 `.child(self.render_bundle_anatomy_card(app, cx))`（总行数保持 < 680 行）；
- 在新建子模块 `src/views/app_detail_extra/bundle_anatomy.rs` 内部使用 `OnceLock<Mutex<BundleAnatomyUiState>>` 维护进程内轻量 UI 缓存（`expanded_paths: HashSet<String>`、`loading_paths: HashSet<String>`、`reports: HashMap<String, Result<BundleAnatomyReport, String>>`）；
- **卡片交互（`--nav apps` 右侧应用详情区）**：
  - 默认折叠为紧凑单行标题条：「应用包深度透视 / Bundle Anatomy」+ 简短副文案 + 右侧「透视分析 / Inspect」按钮（若已缓存则直接显示技术栈徽章与「展开 / Expand」）；
  - 点击后展开：若未缓存则在 `cx.background_executor().spawn` 后台执行 `inspect_app_bundle_anatomy`，完成后写入缓存并 `cx.notify()`；
  - 展开态清晰呈现：
    1. 顶部徽章行：运行框架徽章（如 `Electron 33.2.0` / `Native` / `Qt` / `Mac Catalyst`）、总物理体积、`lproj` 语言包统计徽章（如 `38 个语言包 · 24.5 MB`）；
    2. 横向堆叠/分条占比区：展示 `Frameworks`、`Resources`、`MacOS`、`PlugIns` 等分区体积与百分比；
    3. Top 5 最大内部组件列表（单行截断防溢出 + 右对齐字节数）；
    4. 底部紧凑操作行：「复制结构报告 / Copy Anatomy」、「在 Finder 显示 Contents / Reveal Contents」、「重新扫描 / Rescan」（全部 `whitespace_nowrap()`）。

## 4. 安全与工程红线
- 只读解剖，**严禁修改 `.app` 包内任何文件或删除 `.lproj`**（避免破坏 macOS 代码签名与公证）；
- 生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`；
- 遍历必须使用 `symlink_metadata` 跳过软链并设条目/深度上限，防止软链循环或超大型 `.app` 阻塞；
- 所有涉及文件严格 ≤ 800 行，零新增外部 crate。

## 5. 测试验收标准
- `crates/appcycle-core/src/scanner/bundle_anatomy.rs` 单元测试覆盖：
  - 使用临时目录构造模拟 Electron `.app`（含 `Electron Framework.framework/Resources/Info.plist`、`app.asar`、多个 `.lproj`）验证框架识别、精确 Electron 版本读取、分区体积汇总、Top 组件排序与 `.lproj` 非中英文统计；
  - 验证软链跳过（构造指向外部或循环软链不死循环、不计入外部体积）；
  - 验证非目录/缺失 `Contents` 的优雅错误处理；
  - 验证中英文 `format_bundle_anatomy_markdown` 输出内容完整且英文版无中文字符。
- `bash scripts/verify_guards.sh`、`cargo clippy`、`cargo test` 全绿；`--nav apps` 视觉检查深浅色与中英文无截断重叠。
