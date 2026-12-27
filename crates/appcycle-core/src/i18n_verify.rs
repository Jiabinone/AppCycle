//! 核心校验、授权、发现、工具链与 Sparkle 紧凑错误/提示字典。

use crate::i18n::pick;
use crate::i18n_err::{err_cn_colon, err_colon};

pub(crate) fn s(zh: &'static str, en: &'static str) -> String {
    pick(zh, en).to_string()
}

pub(crate) fn tc_err(code: &str, val: &str) -> String {
    match code {
        "spec" => err_cn_colon("无效的工具链包标识", "Invalid toolchain package spec", val),
        "rustup" => err_cn_colon(
            "非法的 rustup 工具链名",
            "Invalid rustup toolchain name",
            val,
        ),
        "npm" => err_cn_colon(
            "非法的 npm 注册表包名",
            "Invalid npm registry package name",
            val,
        ),
        "nvm_spec" => err_cn_colon("无效的 NVM 包标识", "Invalid NVM package spec", val),
        "nvm" => err_cn_colon(
            "非法的 NVM 版本或包名",
            "Invalid NVM version or package name",
            val,
        ),
        "pnpm" => err_cn_colon(
            "非法的 pnpm 注册表包名",
            "Invalid pnpm registry package name",
            val,
        ),
        "bun" => err_cn_colon(
            "非法的 bun 注册表包名",
            "Invalid bun registry package name",
            val,
        ),
        "cargo" => err_cn_colon("非法的 Cargo crate 名称", "Invalid Cargo crate name", val),
        "pypi" => err_cn_colon("非法的 PyPI 包名", "Invalid PyPI package name", val),
        "go" => err_cn_colon("非法的 Go 包路径", "Invalid Go package path", val),
        "gh" => err_cn_colon("非法的 gh 扩展名", "Invalid gh extension name", val),
        _ => err_cn_colon("不支持的工具链管理器", "Unsupported toolchain manager", val),
    }
}

pub(crate) fn askpass_no_channel() -> String {
    s(
        "无法初始化本地管理员授权通道",
        "Failed to initialize local admin authorization channel",
    )
}

pub(crate) fn askpass_sudo_err(e: impl std::fmt::Display) -> String {
    err_cn_colon(
        "无法调用 /usr/bin/sudo",
        "Unable to invoke /usr/bin/sudo",
        e,
    )
}

pub(crate) fn uv_err(code: &str) -> String {
    match code {
        "scheme" => s("无效的 App Store 链接协议", "Invalid App Store URL scheme"),
        "extract_zip" => s(
            "解压 .zip 更新包失败",
            "Failed to extract .zip update archive",
        ),
        "uniq_dir" => s(
            "无法创建唯一安装包目录",
            "Unable to create unique installer directory",
        ),
        "copy_mpkg" => s("复制 .mpkg 安装器失败", "Failed to copy .mpkg installer"),
        "uniq_file" => s(
            "无法创建唯一安装包文件",
            "Unable to create unique installer file",
        ),
        "sha512_empty" => s(
            "预期 SHA-512 校验值为空",
            "Expected SHA-512 checksum is empty",
        ),
        "sha512_fail" => s(
            "计算更新包 SHA-512 失败",
            "Failed to compute package SHA-512",
        ),
        "shasum_parse" => s("无法解析 shasum 输出", "Unable to parse shasum output"),
        "sha512_hex" => s("SHA-512 十六进制格式异常", "Invalid SHA-512 hex format"),
        "sha256_fail" => s(
            "计算更新包 SHA-256 失败",
            "Failed to compute package SHA-256",
        ),
        "sha256_exp" => s("预期 SHA-256 格式无效", "Invalid expected SHA-256 format"),
        "pk_b64" => s(
            "应用 SUPublicEDKey Base64 格式无效",
            "Invalid Base64 format for app SUPublicEDKey",
        ),
        "pk_len" => s(
            "应用 SUPublicEDKey 长度必须为 32 字节",
            "App SUPublicEDKey must be 32 bytes",
        ),
        "pk_ed" => s(
            "应用 SUPublicEDKey 不是有效的 Ed25519 公钥",
            "App SUPublicEDKey is not a valid Ed25519 public key",
        ),
        "sig_b64" => s(
            "Sparkle edSignature Base64 格式无效",
            "Invalid Base64 format for Sparkle edSignature",
        ),
        "sig_len" => s(
            "Sparkle edSignature 长度必须为 64 字节",
            "Sparkle edSignature must be 64 bytes",
        ),
        "not_reg" => s(
            "待验签更新包不是常规文件，已中止安装",
            "Package to verify is not a regular file; installation aborted",
        ),
        _ => s(
            "无法生成唯一的临时回滚路径",
            "Unable to generate a unique temporary rollback path",
        ),
    }
}

pub(crate) fn uv_io(code: &str, e: impl std::fmt::Display) -> String {
    match code {
        "codesign" => err_colon(
            "签名校验执行失败",
            "Failed to run signature verification",
            e,
        ),
        "spctl" => err_colon("公证校验执行失败", "Failed to run notarization check", e),
        "pkgutil" => err_colon(
            "无法调用 pkgutil 校验安装包签名",
            "Unable to run pkgutil to verify package signature",
            e,
        ),
        "pkg_spctl" => err_colon(
            "安装包公证校验执行失败",
            "Failed to run package notarization check",
            e,
        ),
        "zip_wait" => err_colon(
            "等待解压进程失败",
            "Failed waiting for extraction process",
            e,
        ),
        "zipinfo" => err_colon(
            "无法调用 zipinfo 预检压缩包",
            "Unable to run zipinfo to inspect archive",
            e,
        ),
        "mk_pkg_dir" => err_colon(
            "创建安装包目标目录失败",
            "Failed to create installer destination directory",
            e,
        ),
        "ditto" => err_colon("复制安装器失败", "Failed to copy installer", e),
        "read_pkg" => err_colon("读取安装包失败", "Failed to read installer package", e),
        "mk_pkg_file" => err_colon(
            "创建安装包目标文件失败",
            "Failed to create installer destination file",
            e,
        ),
        "save_pkg" => err_colon("保存安装包失败", "Failed to save installer package", e),
        "shasum512" => err_colon(
            "无法调用 shasum 计算 SHA-512",
            "Unable to invoke shasum for SHA-512",
            e,
        ),
        "meta256" => err_colon(
            "无法读取文件元数据以计算 SHA-256",
            "Unable to read file metadata for SHA-256",
            e,
        ),
        "shasum256" => err_colon(
            "无法调用 shasum 计算 SHA-256",
            "Unable to invoke shasum for SHA-256",
            e,
        ),
        "verify_meta" => err_colon(
            "无法读取待验签更新包句柄元数据",
            "Unable to read package handle metadata",
            e,
        ),
        "verify_read" => err_colon(
            "读取待验签更新包失败",
            "Failed to read package for verification",
            e,
        ),
        _ => err_colon("无法打开 App Store", "Unable to open App Store", e),
    }
}

pub(crate) fn uv_step(code: &str) -> &'static str {
    match code {
        "eddsa" => pick(
            "校验 Sparkle EdDSA 签名…",
            "Verifying Sparkle EdDSA signature…",
        ),
        "sha512" => pick(
            "校验更新包 SHA-512 摘要…",
            "Verifying package SHA-512 checksum…",
        ),
        _ => pick(
            "校验更新包 SHA-256 摘要…",
            "Verifying package SHA-256 checksum…",
        ),
    }
}

pub(crate) fn disc_err(code: &str) -> String {
    match code {
        "no_home" => s("无法定位用户主目录", "Unable to locate user home directory"),
        "empty_name" => s("名称不能为空", "Name cannot be empty"),
        "https" => s(
            "出于安全考虑，链接必须以 https:// 开头",
            "For security, URLs must start with https://",
        ),
        "url_or_cask" => s(
            "请至少填写 URL 链接或 Homebrew Cask 名称",
            "Enter at least a URL or Homebrew Cask name",
        ),
        "oob" => s("条目索引越界", "Entry index out of bounds"),
        "empty_import" => s(
            "文件中未找到有效的自定义源条目",
            "No valid custom source entries found in file",
        ),
        "no_gh_rel" => s(
            "未找到公开的 GitHub Release",
            "No public GitHub Release found",
        ),
        "no_mac_asset" => s(
            "最新 Release 未包含 macOS 安装包（.dmg / .zip / .pkg）",
            "Latest release has no macOS installer (.dmg / .zip / .pkg)",
        ),
        "no_brew" => s(
            "未检测到 Homebrew，无法安装 CLI 工具",
            "Homebrew not detected; cannot install CLI tool",
        ),
        "no_dl" => s("未找到可用安装包或主页", "No installer or homepage found"),
        "custom_empty" => s(
            "该自定义源条目缺少有效 url 或 cask",
            "Custom source entry is missing a valid url or cask",
        ),
        _ => s("无效的来源类型", "Invalid source type"),
    }
}

pub(crate) fn disc_io(code: &str, e: impl std::fmt::Display) -> String {
    match code {
        "mkdir" => err_colon("创建目录失败", "Failed to create directory", e),
        "ser_tpl" => err_colon("序列化模板失败", "Failed to serialize template", e),
        "write_tpl" => err_colon(
            "写入自定义源模板失败",
            "Failed to write custom source template",
            e,
        ),
        "ser" => err_colon(
            "序列化自定义源失败",
            "Failed to serialize custom sources",
            e,
        ),
        "tmp" => err_colon("写入临时文件失败", "Failed to write temporary file", e),
        "save" => err_colon("保存自定义源失败", "Failed to save custom sources", e),
        "json" => err_colon("JSON 格式无效", "Invalid JSON format", e),
        "read_imp" => err_colon("读取导入文件失败", "Failed to read import file", e),
        "ser_exp" => err_colon("序列化导出数据失败", "Failed to serialize export data", e),
        "write_exp" => err_colon("写入导出文件失败", "Failed to write export file", e),
        "gh" => err_colon(
            "请求 GitHub Release 失败",
            "Failed to fetch GitHub Release",
            e,
        ),
        _ => err_colon("无法调用 brew install", "Unable to invoke brew install", e),
    }
}

pub(crate) fn spk_step(code: &str) -> &'static str {
    match code {
        "zip" => pick(
            "正在校验并解压 .zip 更新包…",
            "Verifying and extracting .zip update archive…",
        ),
        "dmg" => pick("正在挂载 .dmg 更新包…", "Mounting .dmg update image…"),
        "sig" => pick(
            "校验 Bundle ID 与代码签名…",
            "Verifying Bundle ID and code signature…",
        ),
        "pkg_sig" => pick(
            "校验内置安装器签名与开发者身份…",
            "Verifying bundled installer signature and developer identity…",
        ),
        _ => pick(
            "正在创建更新前 APFS 快照备份…",
            "Creating pre-update APFS snapshot backup…",
        ),
    }
}

pub(crate) fn spk_err(code: &str) -> String {
    match code {
        "mount" => s("挂载 .dmg 更新包失败", "Failed to mount .dmg update image"),
        _ => s(
            "DMG 更新包在挂载期间发生并发变更，已安全中止安装",
            "DMG update image changed concurrently while mounting; installation aborted safely",
        ),
    }
}

pub(crate) fn adm_str(code: &str) -> &'static str {
    match code {
        "non_utf8" => pick(
            "临时会话目录路径包含非 UTF-8 字符",
            "Temporary session directory path contains non-UTF-8 characters",
        ),
        "unlock" => pick(
            "解锁 5 分钟临时管理员会话",
            "unlock a 5-minute temporary administrator session",
        ),
        "start_fail" => pick(
            "启动临时管理员会话失败",
            "Failed to start temporary administrator session",
        ),
        "timeout" => pick(
            "临时管理员会话启动超时，请重试",
            "Temporary administrator session timed out; please try again",
        ),
        "lock_err" => pick("管理员会话锁异常", "Administrator session lock error"),
        "reset_btm" => pick(
            "重置系统 BTM 后台许可数据库",
            "reset the system BTM background permissions database",
        ),
        "reset_btm_fail" => pick(
            "执行 sfltool resetbtm 失败",
            "Failed to run sfltool resetbtm",
        ),
        _ => pick("已取消重置 BTM 数据库", "Canceled BTM database reset"),
    }
}
