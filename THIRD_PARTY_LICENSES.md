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

Before public distribution, collect the exact runtime dependency notices and upstream license texts for the Windows installer and make them available with the packaged product. This inventory is an overview of direct dependencies.
