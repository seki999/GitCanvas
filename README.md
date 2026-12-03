# GitCanvas

GitCanvas 是面向 Windows 10/11 的本地 Git 桌面客户端。它使用 PATH 中用户已安装的 Git for Windows，以及 Git 配置中的凭证管理器和 SSH。应用无需 GitCanvas 账户。

## 安装

在 GitHub Actions 的 **Windows x64** 工作流中打开成功的运行，下载 **GitCanvas-Windows-x64**，解压后选择 MSI 或 NSIS EXE 安装。开发版安装包未签名。请先安装 Git for Windows，并在 PowerShell 确认 `git --version` 能运行。Tauri 使用 Microsoft Edge WebView2 Runtime。

[Windows x64 工作流](https://github.com/seki999/GitCanvas/actions/workflows/windows.yml)

## 开发

需要 Node.js 22、Rust stable、Git。Windows 安装 Visual Studio Build Tools 的 Desktop development with C++ 及 Windows SDK。Linux 开发还需 GTK 3、WebKitGTK 4.1 及 Tauri 的系统依赖。

```console
npm ci
npm run tauri -- dev
npm test
npm run build
cargo test --locked -p gitcanvas-core
cargo check --locked -p gitcanvas
npm run tauri -- build --target x86_64-pc-windows-msvc --bundles msi,nsis --ci -- --locked
```

## 使用与限制

- [简体中文](docs/USER_GUIDE.zh-CN.md) · [日本語](docs/USER_GUIDE.ja.md) · [English](docs/USER_GUIDE.en.md)
- [架构](ARCHITECTURE.md) · [测试报告](TEST_REPORT.md) · [Microsoft Store 发布](STORE_PUBLISH_GUIDE.md) · [隐私政策](PRIVACY_POLICY.md) · [第三方许可](THIRD_PARTY_LICENSES.md)
- Pull 使用快进模式。已有仓库的 Fetch、Pull 和 Push 采用 Git 配置。Clone 接受 HTTPS 和 SSH。
- 行级暂存适用于有完整换行的 UTF‑8 文本，支持新增、修改和删除，也可在已有暂存改动的基础上继续选择。二进制、非 UTF‑8 或缺少末尾换行时请使用文件级暂存。
- 冲突支持采用 ours 或 theirs 并暂存。手动编辑或删除冲突文件后可在工作区标记已解决。GitCanvas 不提供内置三方编辑器。
- 路径状态按文件展示，大仓库的提交列表按页读取。提交、工作区文件和 Diff 列表采用虚拟滚动。完整工作区状态和所选 Diff 仍由 Git 一次返回。
