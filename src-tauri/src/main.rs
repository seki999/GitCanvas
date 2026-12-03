#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gitcanvas_core::{Action, Commit, FileStatus, Git, Result};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::PathBuf, sync::Mutex};
use tauri::{Manager, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

#[derive(Default)]
struct Workspace {
    repos: Mutex<HashSet<PathBuf>>,
    mutation: Mutex<()>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum OpenMode {
    Open,
    Init,
    Clone { url: String, name: String },
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Read {
    Status,
    History {
        skip: u32,
        limit: u32,
        query: String,
    },
    Refs,
    Diff {
        path: String,
        staged: bool,
        reverse: bool,
    },
    Commit {
        id: String,
    },
    Stashes,
    Reflog {
        skip: u32,
    },
}

#[derive(Serialize)]
#[serde(untagged)]
enum Data {
    Status {
        branch: String,
        files: Vec<FileStatus>,
    },
    History(Vec<Commit>),
    Refs(Vec<String>),
    Text(String),
}

async fn worker<T: Send + 'static>(job: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|_| "worker_failed")?
}

fn confirm(app: &tauri::AppHandle, language: &str, command: Option<&str>) -> bool {
    let message = match (language, command.is_none()) {
        ("zh", true) => "仅打开你信任的目录。Git 可以运行本地配置指定的钩子、过滤器和凭证工具。是否继续？",
        ("ja", true) => "信頼できるフォルダーのみ開いてください。Git はローカル設定のフック、フィルター、認証ヘルパーを実行できます。続行しますか？",
        (_, true) => "Open only folders you trust. Git can run locally configured hooks, filters and credential helpers. Continue?",
        ("zh", false) => "此 Git 操作会修改历史记录、工作区或远程仓库。请确认继续。",
        ("ja", false) => "この Git 操作は履歴、作業ツリー、またはリモートを変更します。続行しますか？",
        (_, false) => "This Git operation can change history, the working tree, or the remote repository. Continue?",
    };
    app.dialog()
        .message(message)
        .title(command.map_or_else(
            || "GitCanvas".to_owned(),
            |command| format!("GitCanvas · {command}"),
        ))
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancel)
        .blocking_show()
}

#[tauri::command]
async fn open_repo(
    app: tauri::AppHandle,
    path: String,
    mode: OpenMode,
    language: String,
) -> Result<String> {
    worker(move || {
        let git = Git::discover()?;
        let folder = PathBuf::from(path)
            .canonicalize()
            .map_err(|_| "invalid_folder")?;
        let state = app.state::<Workspace>();
        if matches!(mode, OpenMode::Open) {
            let root = git.root(&folder)?;
            if state
                .repos
                .lock()
                .map_err(|_| "worker_failed")?
                .contains(&root)
            {
                return root
                    .into_os_string()
                    .into_string()
                    .map_err(|_| "invalid_utf8".into());
            }
        }
        if !confirm(&app, &language, None) {
            return Err("cancelled".into());
        }
        let _lock = state.mutation.lock().map_err(|_| "worker_failed")?;
        let root = match mode {
            OpenMode::Open => git.root(&folder)?,
            OpenMode::Init => git.init(&folder)?,
            OpenMode::Clone { url, name } => git.clone_repo(&folder, &url, &name)?,
        };
        let label = root.to_str().ok_or("invalid_utf8")?.to_owned();
        state
            .repos
            .lock()
            .map_err(|_| "worker_failed")?
            .insert(root);
        Ok(label)
    })
    .await
}

fn approved(state: &State<'_, Workspace>, repo: String) -> Result<PathBuf> {
    let path = PathBuf::from(repo);
    if state
        .repos
        .lock()
        .map_err(|_| "worker_failed")?
        .contains(&path)
    {
        Ok(path)
    } else {
        Err("invalid_folder".into())
    }
}

#[tauri::command]
async fn read_repo(app: tauri::AppHandle, repo: String, request: Read) -> Result<Data> {
    worker(move || {
        let repo = approved(&app.state(), repo)?;
        let git = Git::discover()?;
        Ok(match request {
            Read::Status => Data::Status {
                branch: git.branch(&repo)?,
                files: git.status(&repo)?,
            },
            Read::History { skip, limit, query } => {
                Data::History(git.history(&repo, skip, limit, &query)?)
            }
            Read::Refs => Data::Refs(git.list_refs(&repo)?),
            Read::Diff {
                path,
                staged,
                reverse,
            } => Data::Text(git.diff(&repo, &path, staged, reverse)?),
            Read::Commit { id } => Data::Text(git.show(&repo, &id)?),
            Read::Stashes => Data::Text(git.stash_list(&repo)?),
            Read::Reflog { skip } => Data::Text(git.reflog(&repo, skip)?),
        })
    })
    .await
}

#[tauri::command]
async fn mutate_repo(
    app: tauri::AppHandle,
    repo: String,
    action: Action,
    language: String,
) -> Result<()> {
    worker(move || {
        let state = app.state::<Workspace>();
        let repo = approved(&state, repo)?;
        if let Some(command) = action.confirmation_command() {
            if !confirm(&app, &language, Some(command)) {
                return Err("cancelled".into());
            }
        }
        let _lock = state.mutation.lock().map_err(|_| "worker_failed")?;
        let git = Git::discover()?;
        if git.root(&repo)? != repo {
            return Err("invalid_folder".into());
        }
        git.apply(&repo, action)
    })
    .await
}

fn main() {
    tauri::Builder::default()
        .manage(Workspace::default())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![open_repo, read_repo, mutate_repo])
        .run(tauri::generate_context!())
        .expect("GitCanvas runtime failed");
}
