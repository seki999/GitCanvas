use gitcanvas_core::{Action, Git, ResetMode, Sequence, Side};
use std::{fs, path::Path, process::Command};
use tempfile::TempDir;

fn git(path: &Path, args: &[&str]) -> String {
    let result = Command::new(if cfg!(windows) { "git.exe" } else { "git" })
        .current_dir(path)
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap()
}

fn fixture() -> (TempDir, Git) {
    let dir = tempfile::Builder::new()
        .prefix("GitCanvas テスト 空格 ")
        .tempdir()
        .unwrap();
    let engine = Git::discover().unwrap();
    engine.init(dir.path()).unwrap();
    git(dir.path(), &["symbolic-ref", "HEAD", "refs/heads/main"]);
    for (key, value) in [
        ("user.email", "fixture@example.invalid"),
        ("user.name", "GitCanvas Fixture"),
        ("core.autocrlf", "false"),
        ("commit.gpgsign", "false"),
    ] {
        git(dir.path(), &["config", "--local", key, value]);
    }
    (dir, engine)
}

fn commit(engine: &Git, dir: &Path, message: &str) {
    engine
        .apply(
            dir,
            Action::Commit {
                message: message.into(),
                amend: false,
            },
        )
        .unwrap();
}

fn stage(engine: &Git, dir: &Path, path: &str) {
    engine
        .apply(dir, Action::Stage { path: path.into() })
        .unwrap();
}

#[test]
fn status_unborn_untracked_literal_paths_and_history() {
    let (temp, engine) = fixture();
    let dir = temp.path();
    let file = "-手順 [01] &.txt";
    assert_eq!(engine.branch(dir).unwrap(), "main");
    assert!(engine.history(dir, 0, 20, "").unwrap().is_empty());
    fs::write(dir.join(file), "hello\n").unwrap();
    assert_eq!(engine.status(dir).unwrap()[0].index, '?');
    assert!(engine
        .diff(dir, file, false, false)
        .unwrap()
        .contains("+hello"));
    stage(&engine, dir, file);
    assert_eq!(engine.status(dir).unwrap()[0].index, 'A');
    engine
        .apply(dir, Action::Unstage { path: file.into() })
        .unwrap();
    assert_eq!(engine.status(dir).unwrap()[0].index, '?');
    stage(&engine, dir, file);
    commit(&engine, dir, "你好 first");
    engine
        .apply(
            dir,
            Action::Commit {
                message: "AMENDED 一".into(),
                amend: true,
            },
        )
        .unwrap();
    let history = engine.history(dir, 0, 1, "amended").unwrap();
    assert_eq!(history.len(), 1);
    assert!(engine
        .show(dir, &history[0].id)
        .unwrap()
        .contains("AMENDED"));
    assert!(engine.history(dir, 1, 1, "").unwrap().is_empty());
    assert!(!engine.reflog(dir, 0).unwrap().is_empty());
}

#[test]
fn selected_lines_round_trip_and_stale_snapshot() {
    let (temp, engine) = fixture();
    let dir = temp.path();
    let path = "lines.txt";
    fs::write(dir.join(path), "old\nkeep\nend\n").unwrap();
    stage(&engine, dir, path);
    commit(&engine, dir, "base");
    fs::write(dir.join(path), "new\nkeep\nextra\nend\n").unwrap();
    let apply = |snapshot: String, staged, needle| {
        let index = snapshot.lines().position(|line| line == needle).unwrap();
        engine.apply(
            dir,
            Action::StageLines {
                path: path.into(),
                snapshot,
                staged,
                lines: vec![index],
            },
        )
    };
    let snapshot = engine.diff(dir, path, false, false).unwrap();
    apply(snapshot.clone(), false, "+extra").unwrap();
    assert_eq!(git(dir, &["show", ":lines.txt"]), "old\nkeep\nextra\nend\n");
    assert_eq!(apply(snapshot, false, "+extra").unwrap_err(), "stale_diff");
    let reverse = engine.diff(dir, path, true, true).unwrap();
    apply(reverse, true, "-extra").unwrap();
    assert_eq!(git(dir, &["show", ":lines.txt"]), "old\nkeep\nend\n");
    let deletion = engine.diff(dir, path, false, false).unwrap();
    apply(deletion, false, "-old").unwrap();
    assert_eq!(git(dir, &["show", ":lines.txt"]), "keep\nend\n");
    assert_eq!(
        fs::read_to_string(dir.join(path)).unwrap(),
        "new\nkeep\nextra\nend\n"
    );
}

#[test]
fn branch_merge_conflict_continue_tag_and_stash() {
    let (temp, engine) = fixture();
    let dir = temp.path();
    let path = "conflict.txt";
    fs::write(dir.join(path), "base\n").unwrap();
    stage(&engine, dir, path);
    commit(&engine, dir, "base");
    engine
        .apply(
            dir,
            Action::Branch {
                name: "feature".into(),
                target: None,
            },
        )
        .unwrap();
    let switch = |name: &str| {
        engine
            .apply(
                dir,
                Action::Checkout {
                    branch: name.into(),
                },
            )
            .unwrap()
    };
    switch("feature");
    fs::write(dir.join(path), "feature\n").unwrap();
    stage(&engine, dir, path);
    commit(&engine, dir, "feature");
    switch("main");
    fs::write(dir.join(path), "main\n").unwrap();
    stage(&engine, dir, path);
    commit(&engine, dir, "main");
    assert_eq!(
        engine
            .apply(
                dir,
                Action::Merge {
                    target: "feature".into()
                }
            )
            .unwrap_err(),
        "git_conflict"
    );
    assert!(engine.status(dir).unwrap()[0].conflict);
    engine
        .apply(
            dir,
            Action::Resolve {
                path: path.into(),
                side: Side::Theirs,
            },
        )
        .unwrap();
    engine
        .apply(
            dir,
            Action::Sequence {
                operation: Sequence::Merge,
                abort: false,
            },
        )
        .unwrap();
    assert_eq!(fs::read_to_string(dir.join(path)).unwrap(), "feature\n");
    assert_eq!(engine.history(dir, 0, 20, "").unwrap()[0].parents.len(), 2);
    engine
        .apply(
            dir,
            Action::Tag {
                name: "v1".into(),
                target: "HEAD".into(),
            },
        )
        .unwrap();
    assert!(engine.list_refs(dir).unwrap().contains(&"v1".into()));
    fs::write(dir.join("extra"), "stash me").unwrap();
    engine
        .apply(
            dir,
            Action::Stash {
                message: "save".into(),
            },
        )
        .unwrap();
    assert!(!dir.join("extra").exists());
    assert_eq!(engine.stash_list(dir).unwrap().trim(), "stash@{0}");
    engine
        .apply(
            dir,
            Action::StashPop {
                target: "stash@{0}".into(),
            },
        )
        .unwrap();
    assert!(dir.join("extra").exists());
}

#[test]
fn rebase_cherry_pick_revert_and_reset() {
    let (temp, engine) = fixture();
    let dir = temp.path();
    fs::write(dir.join("base"), "a\n").unwrap();
    stage(&engine, dir, "base");
    commit(&engine, dir, "base");
    engine
        .apply(
            dir,
            Action::Branch {
                name: "feature".into(),
                target: None,
            },
        )
        .unwrap();
    engine
        .apply(
            dir,
            Action::Checkout {
                branch: "feature".into(),
            },
        )
        .unwrap();
    fs::write(dir.join("feature"), "f\n").unwrap();
    stage(&engine, dir, "feature");
    commit(&engine, dir, "feature");
    let feature = git(dir, &["rev-parse", "HEAD"]);
    engine
        .apply(
            dir,
            Action::Checkout {
                branch: "main".into(),
            },
        )
        .unwrap();
    fs::write(dir.join("main"), "m\n").unwrap();
    stage(&engine, dir, "main");
    commit(&engine, dir, "main");
    engine
        .apply(
            dir,
            Action::Checkout {
                branch: "feature".into(),
            },
        )
        .unwrap();
    engine
        .apply(
            dir,
            Action::Rebase {
                target: "main".into(),
            },
        )
        .unwrap();
    assert!(dir.join("main").exists());
    engine
        .apply(
            dir,
            Action::Checkout {
                branch: "main".into(),
            },
        )
        .unwrap();
    engine
        .apply(
            dir,
            Action::CherryPick {
                target: feature.trim().into(),
            },
        )
        .unwrap();
    assert!(dir.join("feature").exists());
    engine
        .apply(
            dir,
            Action::Revert {
                target: "HEAD".into(),
            },
        )
        .unwrap();
    assert!(!dir.join("feature").exists());
    engine
        .apply(
            dir,
            Action::Reset {
                mode: ResetMode::Hard,
                target: "HEAD^".into(),
            },
        )
        .unwrap();
    assert!(dir.join("feature").exists());
}

#[test]
fn remote_fetch_pull_and_push_only_use_temporary_repositories() {
    let (temp, engine) = fixture();
    let dir = temp.path();
    fs::write(dir.join("base"), "base\n").unwrap();
    stage(&engine, dir, "base");
    commit(&engine, dir, "base");
    let remote = tempfile::tempdir().unwrap();
    git(remote.path(), &["init", "--bare"]);
    git(
        dir,
        &["remote", "add", "origin", remote.path().to_str().unwrap()],
    );
    git(dir, &["push", "-u", "origin", "main"]);
    git(remote.path(), &["symbolic-ref", "HEAD", "refs/heads/main"]);
    let other = tempfile::tempdir().unwrap();
    git(
        other.path(),
        &[
            "-c",
            "core.autocrlf=false",
            "clone",
            "--config",
            "core.autocrlf=false",
            remote.path().to_str().unwrap(),
            ".",
        ],
    );
    fs::write(dir.join("base"), "updated\n").unwrap();
    stage(&engine, dir, "base");
    commit(&engine, dir, "update");
    engine.apply(dir, Action::Push).unwrap();
    engine.apply(other.path(), Action::Fetch).unwrap();
    engine.apply(other.path(), Action::Pull).unwrap();
    assert_eq!(
        fs::read_to_string(other.path().join("base")).unwrap(),
        "updated\n"
    );
    assert_eq!(
        engine
            .clone_repo(other.path(), "ext::test", "unsafe")
            .unwrap_err(),
        "invalid_input"
    );
    assert_eq!(
        engine
            .clone_repo(
                other.path(),
                "https://user:secret@example.invalid/repo",
                "unsafe"
            )
            .unwrap_err(),
        "invalid_input"
    );
}

#[test]
fn partial_add_and_delete_of_unicode_named_files() {
    let (temp, engine) = fixture();
    let dir = temp.path();
    commit_empty(dir);
    let path = "追加 [a].txt";
    fs::write(dir.join(path), "one\ntwo\nthree\n").unwrap();
    let apply = |staged: bool, text: &str| {
        let snapshot = engine.diff(dir, path, staged, staged).unwrap();
        let line = snapshot.lines().position(|line| line == text).unwrap();
        engine
            .apply(
                dir,
                Action::StageLines {
                    path: path.into(),
                    snapshot,
                    staged,
                    lines: vec![line],
                },
            )
            .unwrap();
    };
    apply(false, "+two");
    assert_eq!(git(dir, &["show", ":追加 [a].txt"]), "two\n");
    stage(&engine, dir, path);
    apply(true, "-two");
    assert_eq!(git(dir, &["show", ":追加 [a].txt"]), "one\nthree\n");
    stage(&engine, dir, path);
    commit(&engine, dir, "add");
    fs::remove_file(dir.join(path)).unwrap();
    apply(false, "-three");
    assert_eq!(git(dir, &["show", ":追加 [a].txt"]), "one\ntwo\n");
}

fn commit_empty(dir: &Path) {
    git(dir, &["commit", "--allow-empty", "-m", "base"]);
}

#[test]
fn deletion_conflict_can_take_the_deleted_side() {
    let (temp, engine) = fixture();
    let dir = temp.path();
    let path = "delete [me].txt";
    fs::write(dir.join(path), "base\n").unwrap();
    stage(&engine, dir, path);
    commit(&engine, dir, "base");
    engine
        .apply(
            dir,
            Action::Branch {
                name: "remove".into(),
                target: Some("HEAD".into()),
            },
        )
        .unwrap();
    engine
        .apply(
            dir,
            Action::Checkout {
                branch: "remove".into(),
            },
        )
        .unwrap();
    fs::remove_file(dir.join(path)).unwrap();
    stage(&engine, dir, path);
    commit(&engine, dir, "remove");
    engine
        .apply(
            dir,
            Action::Checkout {
                branch: "main".into(),
            },
        )
        .unwrap();
    fs::write(dir.join(path), "modified\n").unwrap();
    stage(&engine, dir, path);
    commit(&engine, dir, "modify");
    assert_eq!(
        engine
            .apply(
                dir,
                Action::Merge {
                    target: "remove".into()
                }
            )
            .unwrap_err(),
        "git_conflict"
    );
    engine
        .apply(
            dir,
            Action::Resolve {
                path: path.into(),
                side: Side::Theirs,
            },
        )
        .unwrap();
    assert!(!dir.join(path).exists());
    assert!(!engine.status(dir).unwrap().iter().any(|file| file.conflict));
}

#[test]
fn clone_checks_out_a_real_commit_in_a_unicode_destination() {
    const PARENT: &str = "GITCANVAS_TEST_CLONE_PARENT";
    const URL: &str = "https://fixture.invalid/repo.git";
    if let Some(parent) = std::env::var_os(PARENT) {
        let git = Git::discover().unwrap();
        let root = git
            .clone_repo(Path::new(&parent), URL, "拷贝 クローン")
            .unwrap();
        assert_eq!(
            fs::read_to_string(root.join("fixture.txt")).unwrap(),
            "clone fixture\n"
        );
        assert_eq!(git.history(&root, 0, 20, "").unwrap().len(), 1);
        return;
    }
    let (source, engine) = fixture();
    fs::write(source.path().join("fixture.txt"), "clone fixture\n").unwrap();
    stage(&engine, source.path(), "fixture.txt");
    commit(&engine, source.path(), "clone fixture");
    let remote = tempfile::tempdir().unwrap();
    git(
        remote.path(),
        &[
            "clone",
            "--bare",
            source.path().to_str().unwrap(),
            "origin.git",
        ],
    );
    let destination = tempfile::tempdir().unwrap();
    let local_remote = remote.path().join("origin.git");
    let local_path = local_remote.to_str().unwrap().replace('\\', "/");
    let result = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "clone_checks_out_a_real_commit_in_a_unicode_destination",
            "--nocapture",
        ])
        .env(PARENT, destination.path())
        .env("GIT_ALLOW_PROTOCOL", "file")
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", format!("url.{local_path}.insteadOf"))
        .env("GIT_CONFIG_VALUE_0", URL)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            destination.path().join("test.gitconfig"),
        )
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}
