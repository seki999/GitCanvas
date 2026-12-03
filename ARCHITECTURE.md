# GitCanvas architecture

`src/` is the Vue 3 desktop interface. Pinia stores active repository tabs, recent paths, language, theme and session activity. Each Git request uses Tauri IPC. The interface drops outdated responses when users switch tabs or change their search.

`src-tauri/` owns the repository allowlist and native confirmation dialogs. Registered repositories are session-scoped. Network and Git work runs on blocking workers outside the UI thread. A mutex serializes mutations, including repository creation and clone. Git manages its normal repository locks when external tools are also running.

`core/` wraps the Git executable resolved from absolute PATH entries. It dispatches typed actions as argument arrays and scopes processes to a registered working directory. Mutating commands use argument boundaries, literal pathspecs, or resolved object IDs. The only patch passed to Git is derived from a fresh backend Diff and selected line indices. Patch content goes through stdin to `git apply --cached`. Unstage reverses the index-to-HEAD diff before applying selected changes.

History uses `git log --all --topo-order` with explicit parent IDs and loaded pages of 240 commits. SVG edges continue between adjacent virtual rows. The graph is hidden for message search because a filtered page does not contain every intermediate commit. If refs change outside GitCanvas between pages, refresh to reload history from page one.

Git itself may run configured hooks, filters, signing commands and credential helpers. Only open repositories and folders you trust. The WebView has no shell plugin, HTML injection route, or external content. The bridge returns stable error codes and does not forward Git child-process diagnostics. Commit and diff content is displayed as text.

GitCanvas uses existing Git Credential Manager and SSH configuration. Network credential prompts depend on the installed helper and OS. Terminal prompting is disabled. Reflog displays abbreviated objects, selectors and dates. Activity logs contain operation type, time and result code only.
