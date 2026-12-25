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

- **磁盘 × 内存双维应用治理**：同屏透视应用本体与关联数据占用、实时物理内存（`ri_phys_footprint`）与进程数，支持套件折叠去重、全系列网页应用识别及 `CFBundleIdentifier` 双重校验的无损 Homebrew Cask 接管。
- **原生运行监控与零 `lsof` 端口雷达**：直连 macOS `libSystem` 与 XPC 责任链精准聚合应用家族，支持安全优雅退出、重启释放、带防假死安全网的 `SIGSTOP` 冻结、孤儿暗桩溯源，以及任意界面 `⌘K` 输入 `:3000` 秒释放端口（隐藏待机 0 轮询）。
- **发现、六源更新与 APFS 回滚**：4 源聚合发现 + Homebrew 深度控制台；6 源并发更新检测（含可选工具链），直链升级前自动通过 `/bin/cp -cR` 创建零额外占用 APFS CoW 快照并支持签名复核回滚。
- **深度清理、自启动与换机迁移**：覆盖 26+ 开发缓存、AI/Xcode/Docker 防误删专项、Project Purge、GPUI Space Lens 空间透视；统一治理 `launchd` / BTM / 浏览器与系统扩展（5 分钟临时特权会话，零常驻 root），支持 `Brewfile` / JSON 换机迁移与无头 `appcycle` CLI。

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
