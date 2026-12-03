# Third-party components

GitCanvas uses the following direct runtime components. Exact transitive versions and the source registry are recorded in `package-lock.json` and `Cargo.lock`. The upstream license files govern distribution.

| Component | License | Source |
| --- | --- | --- |
| Tauri, Tauri Build, Tauri API | Apache-2.0 OR MIT | [Tauri](https://github.com/tauri-apps/tauri) |
| Tauri Dialog plugin | Apache-2.0 OR MIT | [Plugins workspace](https://github.com/tauri-apps/plugins-workspace) |
| Vue 3 | MIT | [Vue](https://github.com/vuejs/core) |
| Pinia | MIT | [Pinia](https://github.com/vuejs/pinia) |
| Serde, serde_json | Apache-2.0 OR MIT | [Serde](https://github.com/serde-rs/serde), [serde_json](https://github.com/serde-rs/json) |
| Microsoft Edge WebView2 Runtime | Microsoft terms | [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) |

Development tools include Vite and Vitest (MIT), TypeScript (Apache-2.0), and Rust tempfile (MIT OR Apache-2.0). Git for Windows, Git Credential Manager and OpenSSH are independently installed. The application icon is original.

The Windows CI workflow generates `THIRD_PARTY_NOTICES.txt` from the locked runtime dependency graph and the license files shipped by those packages. The installers and development MSIX include this file. Review it for dependencies with licensing terms or notices referenced outside their source distributions before public distribution.
