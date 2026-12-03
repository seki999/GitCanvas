# Microsoft Store 发布指南

## 准备

1. 在 Microsoft Partner Center 创建开发者账户，保留 GitCanvas 商品名。记录后台显示的 Package/Identity/Name、Publisher 和发布者显示名称。
2. 准备实际 Windows 应用截图、[三语商品文案](docs/STORE_LISTING.md)、可公开访问的 [隐私政策](PRIVACY_POLICY.md) 和产品支持地址。
3. 使用 Windows runner 生成 MSI、NSIS EXE 和独立 x64 EXE。完成 [测试报告](TEST_REPORT.md) 中的 Windows 验收与第三方许可清单。

## MSIX 路径

在 GitHub Actions 手动运行 **Windows x64** 工作流，并填写三个 Partner Center 身份字段。下载 `GitCanvas-Windows-x64-MSIX-store` 并核对包身份。空着三个输入时生成仅供测试的 `GitCanvas-Windows-x64-MSIX-development`。CI 打包不会上传至 Partner Center。

也可以在装有 Windows SDK 的 x64 Windows 中运行。用 Partner Center 的实际信息替换示例值。Store 使用四段版本号，提交包的第四段为 0。

```powershell
pwsh -File scripts/build-msix.ps1 `
  -IdentityName '12345Publisher.GitCanvas' `
  -Publisher 'CN=REPLACE-WITH-PARTNER-CENTER-PUBLISHER' `
  -PublisherDisplayName 'Your publisher name' `
  -Version '0.1.0.0' `
  -Executable '.\gitcanvas.exe' `
  -Notices '.\THIRD_PARTY_NOTICES.txt' `
  -Output '.\GitCanvas-x64.msix'
```

该脚本用 MakeAppx 创建未签名 MSIX。Windows CI 也会用开发身份生成一个测试包。重新打包前，从独立 EXE 产物中取出 EXE 与许可文件。用于本机侧载验证时，用 Subject 匹配的代码签名证书签名，并在测试机配置信任。私钥和密码放在平台秘密存储中。采用 Store 时，按账户的 Partner Center 提交流程上传应用包并由 Store 签名。向认证人员说明 `runFullTrust` 用于启动用户安装的 Git，并说明 WebView2 Runtime 和 Git for Windows 前置条件。

在 Windows 10 和 Windows 11 上验证封装后的 PATH、Git 进程启动、外部 Git Credential Manager、SSH 交互、应用数据目录及卸载。用 Windows App Certification Kit 验证包。当前模板仅配置 x64，商店身份及签名需要实际发布者资料。

## MSI 或 EXE 路径

如果选择 Partner Center 的传统桌面应用提交路径，按照该路径当前的代码签名、静默安装和安装程序托管要求准备 MSI 或 EXE。CI 产出的开发安装器未签名。经签名、认证并提交后再对外发布。

[提交 Windows 应用](https://learn.microsoft.com/windows/apps/publish/) · [MakeAppx](https://learn.microsoft.com/windows/msix/package/create-app-package-with-makeappx-tool)
