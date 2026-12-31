<div align="center">

<img src="assets/icon.svg" alt="AppCycle Logo" width="84" height="84" />

# AppCycle

**纯 Rust + GPUI 0.3.0（Metal 硬件加速）构建的原生 macOS 软件全生命周期与运行态治理工具**

无 Electron / WebView 内存负担 · 零行为遥测 · Release 整包约 `7.0M`

**简体中文** · [English](./README.en.md)

[访问官网](https://jiabinone.github.io/AppCycle/) · [下载最新版 (Releases)](https://github.com/Jiabinone/AppCycle/releases/latest) · [核心工作台](https://jiabinone.github.io/AppCycle/#features) · [安装与 FDA 权限指南](https://jiabinone.github.io/AppCycle/#install)

</div>

---

> **发现 → 安装 → Homebrew 无损接管 → 六源更新 / APFS 快照回滚 → 运行监控 / 孤儿暗桩 / 零 `lsof` 端口雷达 → 深度清理 / 空间透视 → 自启动 / BTM / 扩展插件 → 彻底卸载 → 换机迁移**

![AppCycle 全部应用：磁盘空间构成、实时物理内存与无损 Homebrew 接管](docs/screenshots/apps.jpg)

---

## 核心能力速览

- **磁盘 × 内存双维应用治理**：同屏透视应用本体与关联数据占用、实时物理内存（`ri_phys_footprint`）与进程数，支持套件折叠去重、应用包结构/协议与关联后台生态透视、精准分类重置与卸前配置备份、多选批量安全卸载，以及 `CFBundleIdentifier` 核验的无损 Homebrew Cask 接管。
- **原生运行监控与零 `lsof` 端口雷达**：直连 macOS `libSystem` 与 XPC 责任链聚合应用家族，内置实时内存/Swap/CPU 趋势迷你图、一键减负批量冻结、打开文件/卷宗锁定检视、休眠拦截雷达（`pmset`）、暴露面端口审计与批量释放，以及菜单栏托盘秒冻结与 `⌘K` 极客指令（隐藏待机 0 轮询）。
- **发现、六源更新与双保险箱回滚**：4 源聚合发现（含装机勾选清单、安装前预览与自定义 GitHub 源巡检）+ Homebrew 控制台（Brewfile、反向依赖、版本锁定、服务日志与 `brew doctor`）；6 源并发更新支持变更说明预览、跳过运行中与工具链盘点，升级/重置前自动留存 APFS CoW 快照与配置备份。
- **深度清理、健康体检与换机迁移**：覆盖 26+ 开发缓存、清理项内联透视、Universal 二进制纯 Rust 批量瘦身、Project Purge（含 SwiftPM/前端/Flutter/Zig）、AI 模型与重复大文件雷达、APFS 快照创建裁剪、GPUI Space Lens 与满盘趋势预测；内置全机健康体检（System Doctor）、`launchd`/BTM/扩展与默认应用治理、全栈换机档案及 22 条无头 `appcycle` CLI 子命令。

更多实机截图画廊（全部 11 张界面图）、完整 CLI 命令速查、快捷键表、10 年发布签名与 FDA 权限继承指南、红队安全基线，请访问 **[AppCycle 官网 →](https://jiabinone.github.io/AppCycle/)**。

---

## 快速安装

### 方式一：Homebrew Tap（推荐）

```bash
brew tap jiabinone/tap
# Homebrew 7+ 首次安装第三方 Tap 需先信任：
brew trust jiabinone/tap
brew install --cask jiabinone/tap/appcycle
```

### 方式二：GitHub Releases

前往 [GitHub Releases](https://github.com/Jiabinone/AppCycle/releases/latest) 下载 `AppCycle-<ver>-arm64-macos.zip`（附 `.sha256` 摘要与 Ed25519 `.sig` 离线签名，支持同卷原子验证自更新）。

### 方式三：从源码自编译

> 需先安装 Xcode Metal Toolchain（缺少 `metal` 时运行 `xcodebuild -downloadComponent MetalToolchain`）。

```bash
git config core.hooksPath .githooks
./scripts/verify_guards.sh && ./scripts/check_dependencies.sh && ./scripts/check.sh
./scripts/install.sh
```

> 首次安装提示、完全磁盘访问权限（FDA）自动继承说明及本机 10 年自签名指南，详见 [官网安装与签名指南](https://jiabinone.github.io/AppCycle/#install)。

---

## 社区与致谢

- 感谢 [LINUX DO](https://linux.do) 社区佬友们的支持、讨论与实战反馈。
- 界面基于 [GPUI](https://github.com/zed-industries/gpui) 构建。

---

## Star 趋势

<a href="https://www.star-history.com/#Jiabinone/AppCycle&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=Jiabinone/AppCycle&type=Date&theme=dark" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=Jiabinone/AppCycle&type=Date" />
    <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=Jiabinone/AppCycle&type=Date" />
  </picture>
</a>
