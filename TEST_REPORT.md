# GitCanvas 测试报告

本项目的集成测试只使用临时工作树和临时裸仓库。不会修改真实工作项目或连接第三方 Git 服务。Windows CI 对每个提交运行源代码检查、单元测试、临时仓库集成测试和安装包生成。

| 验证 | 命令 | 覆盖 |
| --- | --- | --- |
| 前端类型检查和生产构建 | `npm run build` | Vue、TypeScript、Vite |
| 提交图单元测试 | `npm test` | 主线、合并线、跨页延续 |
| Rust 单元及集成测试 | `cargo test --locked -p gitcanvas-core` | 策略、补丁、Unicode 路径、暂存和提交、冲突、储藏、标签、重置、Reflog，以及对临时裸仓库的 Fetch、Pull、Push |
| Windows Rust/Tauri 编译检查 | `cargo check --locked -p gitcanvas --target x86_64-pc-windows-msvc` | IPC 注册、原生确认和 Windows 进程启动 |
| Windows x64 安装包 | Windows x64 工作流 | MSI、NSIS EXE、开发身份的未签名 MSIX |

最新 CI 结果及产物以 GitHub Actions 对应提交的记录为准。[Windows x64 工作流](https://github.com/seki999/GitCanvas/actions/workflows/windows.yml)

## 本地执行结果

Linux Cloud 环境中，前端类型检查和生产构建通过，3 项提交图测试通过，3 项 Rust 单元测试和 8 项临时仓库集成测试通过。测试包括新增及删除 UTF‑8 文本的部分暂存和处理删除冲突。Clone 测试仅在子进程中将测试 HTTPS 地址映射到临时裸仓库，并禁用其他协议。真实 HTTPS、SSH 和系统凭证交互需要另外验收。

## 发布前验收

在 Windows 10 和 Windows 11 上分别测试 MSI 和 EXE 的安装、首次启动和卸载。配置真实 Git Credential Manager、SSH 密钥和 HTTPS 远程，用专门的测试远程验证凭证交互和克隆。验证高风险操作点取消后，Git 索引、工作树和远程保持原状。覆盖三种界面语言、浅色和深色主题、HiDPI、键盘操作及大型仓库。Store 签名、MSIX 验证及认证结果需在发布候选版中记录。
