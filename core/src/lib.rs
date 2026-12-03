use serde::{Deserialize, Serialize};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub type Result<T> = std::result::Result<T, String>;

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Commit {
    pub id: String,
    pub parents: Vec<String>,
    pub refs: String,
    pub author: String,
    pub date: String,
    pub subject: String,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FileStatus {
    pub path: String,
    pub original: Option<String>,
    pub index: char,
    pub worktree: char,
    pub conflict: bool,
}

#[derive(Deserialize, Debug)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    Stage {
        path: String,
    },
    Unstage {
        path: String,
    },
    Commit {
        message: String,
        amend: bool,
    },
    Fetch,
    Pull,
    Push,
    Checkout {
        branch: String,
    },
    Branch {
        name: String,
        target: Option<String>,
    },
    Merge {
        target: String,
    },
    Rebase {
        target: String,
    },
    CherryPick {
        target: String,
    },
    Revert {
        target: String,
    },
    Reset {
        mode: ResetMode,
        target: String,
    },
    Stash {
        message: String,
    },
    StashPop {
        target: String,
    },
    Tag {
        name: String,
        target: String,
    },
    Resolve {
        path: String,
        side: Side,
    },
    Sequence {
        operation: Sequence,
        abort: bool,
    },
    StageLines {
        path: String,
        staged: bool,
        snapshot: String,
        lines: Vec<usize>,
    },
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum ResetMode {
    Soft,
    Mixed,
    Hard,
}
#[derive(Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Ours,
    Theirs,
}
#[derive(Deserialize, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Sequence {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

impl Action {
    pub fn confirmation_command(&self) -> Option<&'static str> {
        match self {
            Self::Commit { amend: true, .. } => Some("git commit --amend"),
            Self::Pull => Some("git pull --ff-only"),
            Self::Push => Some("git push"),
            Self::Checkout { .. } => Some("git switch"),
            Self::Merge { .. } => Some("git merge"),
            Self::Rebase { .. } => Some("git rebase"),
            Self::CherryPick { .. } => Some("git cherry-pick"),
            Self::Revert { .. } => Some("git revert"),
            Self::Reset { mode, .. } => Some(match mode {
                ResetMode::Hard => "git reset --hard",
                ResetMode::Mixed => "git reset --mixed",
                ResetMode::Soft => "git reset --soft",
            }),
            Self::Stash { .. } => Some("git stash push"),
            Self::StashPop { .. } => Some("git stash pop"),
            Self::Resolve { .. } => Some("git checkout / git add / git rm"),
            Self::Sequence { operation, abort } => Some(match (operation, abort) {
                (Sequence::Merge, true) => "git merge --abort",
                (Sequence::Merge, false) => "git merge --continue",
                (Sequence::Rebase, true) => "git rebase --abort",
                (Sequence::Rebase, false) => "git rebase --continue",
                (Sequence::CherryPick, true) => "git cherry-pick --abort",
                (Sequence::CherryPick, false) => "git cherry-pick --continue",
                (Sequence::Revert, true) => "git revert --abort",
                (Sequence::Revert, false) => "git revert --continue",
            }),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub struct Git {
    exe: PathBuf,
}

impl Git {
    pub fn discover() -> Result<Self> {
        let filename = if cfg!(windows) { "git.exe" } else { "git" };
        let exe = std::env::var_os("PATH")
            .into_iter()
            .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
            .filter(|p| p.is_absolute())
            .map(|p| p.join(filename))
            .find(|p| p.is_file())
            .ok_or("git_missing")?;
        Ok(Self { exe })
    }

    fn run(&self, repo: &Path, args: &[&str], input: Option<&str>) -> Result<Vec<u8>> {
        let mut cmd = Command::new(&self.exe);
        cmd.current_dir(repo).args([
            "--no-pager",
            "-c",
            "color.ui=false",
            "-c",
            "protocol.ext.allow=never",
            "-c",
            "protocol.file.allow=user",
        ]);
        let path_command = matches!(
            args.first(),
            Some(&"add" | &"rm" | &"checkout" | &"ls-files")
        ) || args.starts_with(&["reset", "HEAD"])
            || (args.starts_with(&["diff"]) && !args.starts_with(&["diff", "--no-index"]));
        if path_command {
            cmd.arg("--literal-pathspecs");
        }
        cmd.args(args)
            .env_remove("GIT_LITERAL_PATHSPECS")
            .env_remove("GIT_GLOB_PATHSPECS")
            .env_remove("GIT_NOGLOB_PATHSPECS")
            .env_remove("GIT_ICASE_PATHSPECS")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_COMMON_DIR")
            .env_remove("GIT_OBJECT_DIRECTORY")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_EDITOR", "true")
            .env("GIT_SEQUENCE_EDITOR", "true")
            .env("LC_ALL", "C")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            });
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd.spawn().map_err(|_| "git_launch_failed")?;
        let writer = input.map(|value| {
            let mut pipe = child.stdin.take().expect("piped stdin");
            let data = value.as_bytes().to_vec();
            std::thread::spawn(move || pipe.write_all(&data))
        });
        let output = child.wait_with_output().map_err(|_| "git_launch_failed")?;
        if let Some(writer) = writer {
            if output.status.success() {
                writer
                    .join()
                    .map_err(|_| "git_launch_failed")?
                    .map_err(|_| "git_launch_failed")?;
            } else {
                let _ = writer.join();
            }
        }
        if output.status.success()
            || (args.starts_with(&["diff", "--no-index"]) && output.status.code() == Some(1))
        {
            Ok(output.stdout)
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
            let stdout = String::from_utf8_lossy(&output.stdout);
            let code = if stdout.lines().any(|line| line.starts_with("CONFLICT ("))
                || stderr.contains("conflict")
                || stderr.contains("unmerged")
                || stderr.contains("could not apply")
            {
                "git_conflict"
            } else if stderr.contains("authentication")
                || stderr.contains("permission denied")
                || stderr.contains("could not read username")
            {
                "git_auth"
            } else if stderr.contains("identity unknown")
                || stderr.contains("please tell me who you are")
            {
                "git_identity"
            } else if stderr.contains("would be overwritten") || stderr.contains("local changes") {
                "git_dirty"
            } else if stderr.contains("non-fast-forward") {
                "git_non_fast_forward"
            } else {
                "git_failed"
            };
            Err(code.into())
        }
    }

    fn text(&self, repo: &Path, args: &[&str]) -> Result<String> {
        String::from_utf8(self.run(repo, args, None)?).map_err(|_| "invalid_utf8".into())
    }

    pub fn root(&self, path: &Path) -> Result<PathBuf> {
        let output = self.text(path, &["rev-parse", "--show-toplevel"])?;
        Ok(PathBuf::from(
            output
                .strip_suffix('\n')
                .unwrap_or(&output)
                .trim_end_matches('\r'),
        ))
    }

    pub fn init(&self, path: &Path) -> Result<PathBuf> {
        self.run(path, &["init"], None)?;
        self.root(path)
    }

    pub fn clone_repo(&self, parent: &Path, url: &str, name: &str) -> Result<PathBuf> {
        let valid_name = !name.is_empty()
            && name != "."
            && name != ".."
            && !name.ends_with([' ', '.'])
            && !name
                .chars()
                .any(|c| c.is_control() || "\\/:*?\"<>|".contains(c));
        let supported = ["https://", "ssh://"].iter().any(|p| url.starts_with(p))
            || url.split_once(':').is_some_and(|(host, path)| {
                host.contains('@') && !host.contains('/') && !path.is_empty()
            });
        let authority = url
            .split_once("://")
            .map(|(_, tail)| tail.split('/').next().unwrap_or_default());
        let embedded = authority
            .and_then(|a| a.rsplit_once('@'))
            .is_some_and(|(user, _)| url.starts_with("https://") || user.contains(':'));
        if !valid_name
            || !supported
            || embedded
            || url.contains(['?', '#'])
            || url.starts_with('-')
            || url.chars().any(char::is_control)
        {
            return Err("invalid_input".into());
        }
        let destination = parent.join(name);
        if destination.exists() {
            return Err("destination_exists".into());
        }
        self.run(parent, &["clone", "--", url, name], None)?;
        self.root(&destination)
    }

    pub fn branch(&self, repo: &Path) -> Result<String> {
        Ok(self
            .text(repo, &["rev-parse", "--abbrev-ref", "HEAD"])
            .map(|v| v.trim_end().to_owned())
            .or_else(|_| {
                self.text(repo, &["symbolic-ref", "--short", "HEAD"])
                    .map(|v| v.trim_end().to_owned())
            })?)
    }

    pub fn status(&self, repo: &Path) -> Result<Vec<FileStatus>> {
        let text = self.text(
            repo,
            &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
        )?;
        let mut records = text.split_terminator('\0');
        let mut files = Vec::new();
        while let Some(entry) = records.next() {
            let bytes = entry.as_bytes();
            let Some(path) = entry.get(3..) else {
                return Err("invalid_status".into());
            };
            let (index, worktree) = (bytes[0] as char, bytes[1] as char);
            let original = if matches!(index, 'R' | 'C') || matches!(worktree, 'R' | 'C') {
                Some(records.next().ok_or("invalid_status")?.to_owned())
            } else {
                None
            };
            let conflict = matches!(
                (index, worktree),
                ('D', 'D')
                    | ('A', 'U')
                    | ('U', 'D')
                    | ('U', 'A')
                    | ('D', 'U')
                    | ('A', 'A')
                    | ('U', 'U')
            );
            files.push(FileStatus {
                path: path.into(),
                original,
                index,
                worktree,
                conflict,
            });
        }
        Ok(files)
    }

    pub fn history(&self, repo: &Path, skip: u32, limit: u32, query: &str) -> Result<Vec<Commit>> {
        let skip_arg = format!("--skip={skip}");
        let limit_arg = format!("--max-count={}", limit.clamp(1, 501));
        let grep = format!("--grep={query}");
        let mut args = vec![
            "log",
            "--all",
            "--topo-order",
            "--encoding=UTF-8",
            "--format=%H%x00%P%x00%D%x00%an%x00%aI%x00%s",
            &skip_arg,
            &limit_arg,
        ];
        if self.text(repo, &["rev-parse", "--verify", "HEAD"]).is_ok() {
            args.push("HEAD");
        }
        if !query.is_empty() {
            args.extend(["--fixed-strings", "--regexp-ignore-case", &grep]);
        }
        args.push("--");
        let data = self.text(repo, &args)?;
        data.lines()
            .map(|line| {
                let parts: Vec<_> = line.splitn(6, '\0').collect();
                if parts.len() != 6 {
                    return Err("invalid_history".into());
                }
                Ok(Commit {
                    id: parts[0].into(),
                    parents: parts[1].split_whitespace().map(str::to_owned).collect(),
                    refs: parts[2].into(),
                    author: parts[3].into(),
                    date: parts[4].into(),
                    subject: parts[5].into(),
                })
            })
            .collect()
    }

    pub fn list_refs(&self, repo: &Path) -> Result<Vec<String>> {
        Ok(self
            .text(
                repo,
                &[
                    "for-each-ref",
                    "--format=%(refname:short)",
                    "refs/heads",
                    "refs/remotes",
                    "refs/tags",
                ],
            )?
            .lines()
            .map(str::to_owned)
            .collect())
    }

    pub fn stash_list(&self, repo: &Path) -> Result<String> {
        self.text(repo, &["stash", "list", "--format=%gd"])
    }

    pub fn reflog(&self, repo: &Path, skip: u32) -> Result<String> {
        self.text(
            repo,
            &[
                "reflog",
                "show",
                "--format=%h %gd %ci",
                "-n",
                "100",
                &format!("--skip={skip}"),
            ],
        )
    }

    pub fn show(&self, repo: &Path, id: &str) -> Result<String> {
        if !matches!(id.len(), 40 | 64) || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("invalid_input".into());
        }
        self.text(
            repo,
            &[
                "show",
                "--no-ext-diff",
                "--no-textconv",
                "--format=fuller",
                "--stat",
                "--patch",
                id,
                "--",
            ],
        )
    }

    pub fn diff(&self, repo: &Path, path: &str, staged: bool, reverse: bool) -> Result<String> {
        let mut args = vec![
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--no-renames",
        ];
        if staged {
            args.push("--cached");
        }
        if reverse {
            args.push("-R");
        }
        args.extend(["--", path]);
        let diff = self.text(repo, &args)?;
        if !staged
            && !reverse
            && diff.is_empty()
            && self
                .status(repo)?
                .iter()
                .any(|entry| entry.path == path && entry.index == '?')
        {
            return self.text(
                repo,
                &[
                    "diff",
                    "--no-index",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--",
                    "/dev/null",
                    path,
                ],
            );
        }
        Ok(diff)
    }

    fn revision(&self, repo: &Path, target: &str) -> Result<String> {
        let revision = format!("{target}^{{commit}}");
        Ok(self
            .text(
                repo,
                &["rev-parse", "--verify", "--end-of-options", &revision],
            )?
            .trim()
            .into())
    }

    pub fn apply(&self, repo: &Path, action: Action) -> Result<()> {
        let run = |args: &[&str]| self.run(repo, args, None).map(|_| ());
        match action {
            Action::Stage { path } => {
                let original = self
                    .status(repo)?
                    .into_iter()
                    .find(|file| file.path == path && file.worktree == 'R')
                    .and_then(|file| file.original);
                let mut args = vec!["add", "--", &path];
                if let Some(original) = &original {
                    args.push(original);
                }
                run(&args)
            }
            Action::Unstage { path } => {
                if self.revision(repo, "HEAD").is_ok() {
                    let original = self
                        .status(repo)?
                        .into_iter()
                        .find(|file| file.path == path && file.index == 'R')
                        .and_then(|file| file.original);
                    let mut args = vec!["reset", "HEAD", "--", &path];
                    if let Some(original) = &original {
                        args.push(original);
                    }
                    run(&args)
                } else {
                    run(&["rm", "--cached", "-f", "--", &path])
                }
            }
            Action::Commit { message, amend } => {
                if message.trim().is_empty() {
                    return Err("invalid_input".into());
                }
                let mut args = vec!["commit", "-m", &message];
                if amend {
                    args.push("--amend");
                }
                run(&args)
            }
            Action::Fetch => run(&["fetch", "--all"]),
            Action::Pull => run(&["pull", "--ff-only"]),
            Action::Push => run(&["push"]),
            Action::Checkout { branch } => {
                if branch.starts_with('-') || branch == "HEAD" {
                    return Err("invalid_input".into());
                }
                run(&["switch", "--no-guess", "--", &branch])
            }
            Action::Branch { name, target } => match target.filter(|value| !value.is_empty()) {
                Some(target) => run(&["branch", "--", &name, &self.revision(repo, &target)?]),
                None => run(&["branch", "--", &name]),
            },
            Action::Merge { target } => {
                run(&["merge", "--no-edit", "--", &self.revision(repo, &target)?])
            }
            Action::Rebase { target } => run(&["rebase", "--", &self.revision(repo, &target)?]),
            Action::CherryPick { target } => {
                run(&["cherry-pick", "--", &self.revision(repo, &target)?])
            }
            Action::Revert { target } => {
                run(&["revert", "--no-edit", "--", &self.revision(repo, &target)?])
            }
            Action::Reset { mode, target } => {
                let flag = match mode {
                    ResetMode::Soft => "--soft",
                    ResetMode::Mixed => "--mixed",
                    ResetMode::Hard => "--hard",
                };
                run(&["reset", flag, &self.revision(repo, &target)?, "--"])
            }
            Action::Stash { message } => {
                run(&["stash", "push", "--include-untracked", "-m", &message])
            }
            Action::StashPop { target } => {
                let valid = target
                    .strip_prefix("stash@{")
                    .and_then(|s| s.strip_suffix('}'))
                    .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));
                if !valid {
                    return Err("invalid_input".into());
                }
                run(&["stash", "pop", "--", &target])
            }
            Action::Tag { name, target } => {
                run(&["tag", "--", &name, &self.revision(repo, &target)?])
            }
            Action::Resolve { path, side } => {
                if !self
                    .status(repo)?
                    .iter()
                    .any(|f| f.path == path && f.conflict)
                {
                    return Err("invalid_input".into());
                }
                let (flag, stage) = match side {
                    Side::Ours => ("--ours", "2"),
                    Side::Theirs => ("--theirs", "3"),
                };
                let entries = self.text(repo, &["ls-files", "-u", "-z", "--", &path])?;
                let has_blob = entries.split_terminator('\0').any(|item| {
                    item.split_once('\t').is_some_and(|(metadata, _)| {
                        metadata.split_whitespace().last() == Some(stage)
                    })
                });
                if !has_blob {
                    return run(&["rm", "-f", "--", &path]);
                }
                run(&["checkout", flag, "--", &path])?;
                run(&["add", "--", &path])
            }
            Action::Sequence { operation, abort } => {
                let command = match operation {
                    Sequence::Merge => "merge",
                    Sequence::Rebase => "rebase",
                    Sequence::CherryPick => "cherry-pick",
                    Sequence::Revert => "revert",
                };
                run(&[command, if abort { "--abort" } else { "--continue" }])
            }
            Action::StageLines {
                path,
                staged,
                snapshot,
                lines,
            } => {
                let current = self.diff(repo, &path, staged, staged)?;
                if current != snapshot {
                    return Err("stale_diff".into());
                }
                let patch = partial_patch(&current, &lines)?;
                self.run(
                    repo,
                    &["apply", "--cached", "--recount", "--unidiff-zero", "-"],
                    Some(&patch),
                )
                .map(|_| ())
            }
        }
    }
}

fn partial_patch(diff: &str, selected: &[usize]) -> Result<String> {
    let lines: Vec<_> = diff.split_inclusive('\n').collect();
    let first = lines
        .iter()
        .position(|line| line.starts_with("@@ "))
        .ok_or("unsupported_patch")?;
    if lines[..first].iter().any(|line| {
        ![
            "diff --git ",
            "index ",
            "--- ",
            "+++ ",
            "new file mode ",
            "deleted file mode ",
            "old mode ",
            "new mode ",
        ]
        .iter()
        .any(|p| line.starts_with(p))
    }) || lines.iter().any(|line| line.starts_with("\\"))
    {
        return Err("unsupported_patch".into());
    }
    if selected.is_empty()
        || selected.iter().any(|i| {
            *i <= first
                || !lines
                    .get(*i)
                    .is_some_and(|line| line.starts_with(['+', '-']))
        })
    {
        return Err("invalid_input".into());
    }
    let selected: std::collections::HashSet<_> = selected.iter().copied().collect();
    let header = &lines[..first];
    let deleting = header
        .iter()
        .any(|line| line.starts_with("deleted file mode "));
    let partial_delete = deleting
        && lines[first..]
            .iter()
            .enumerate()
            .any(|(index, line)| line.starts_with('-') && !selected.contains(&(first + index)));
    let mut patch = String::new();
    for line in header {
        if line.starts_with("old mode ") || line.starts_with("new mode ") {
            continue;
        }
        if partial_delete && line.starts_with("+++ ") {
            let old_path = header
                .iter()
                .find_map(|line| line.strip_prefix("--- "))
                .ok_or("unsupported_patch")?;
            patch.push_str("+++ ");
            patch.push_str(old_path);
        } else if !(partial_delete
            && (line.starts_with("deleted file mode ") || line.starts_with("index ")))
        {
            patch.push_str(line);
        }
    }
    let mut delta = 0i64;
    let mut index = first;
    while index < lines.len() {
        let header = lines[index];
        let next = (index + 1..lines.len())
            .find(|i| lines[*i].starts_with("@@ "))
            .unwrap_or(lines.len());
        if (index + 1..next).any(|i| selected.contains(&i)) {
            let old = header
                .split_whitespace()
                .nth(1)
                .ok_or("unsupported_patch")?;
            let (start, count) = old
                .strip_prefix('-')
                .ok_or("unsupported_patch")?
                .split_once(',')
                .unwrap_or((&old[1..], "1"));
            let start: i64 = start.parse().map_err(|_| "unsupported_patch")?;
            let mut old_count = 0;
            let mut new_count = 0;
            let mut body = String::new();
            for (i, line) in lines.iter().enumerate().take(next).skip(index + 1) {
                match (line.as_bytes()[0], selected.contains(&i)) {
                    (b'+', true) => {
                        new_count += 1;
                        body.push_str(line);
                    }
                    (b'-', true) => {
                        old_count += 1;
                        body.push_str(line);
                    }
                    (b'-' | b' ', _) => {
                        old_count += 1;
                        new_count += 1;
                        body.push(' ');
                        body.push_str(&line[1..]);
                    }
                    (b'+', false) => {}
                    _ => return Err("unsupported_patch".into()),
                }
            }
            let old_pos = if count == "0" { start + 1 } else { start };
            let new_pos = old_pos + delta - i64::from(new_count == 0);
            patch.push_str(&format!(
                "@@ -{start},{old_count} +{new_pos},{new_count} @@\n{body}"
            ));
            delta += new_count - old_count;
        }
        index = next;
    }
    Ok(patch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_incomplete_and_binary_line_diffs() {
        assert!(partial_patch("Binary files differ\n", &[0]).is_err());
        let diff = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b\n\\ No newline at end of file\n";
        assert!(partial_patch(diff, &[5]).is_err());
    }

    #[test]
    fn adjusts_new_hunk_coordinates_after_partial_edits() {
        let diff = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1,2 @@\n a\n+b\n@@ -10,2 +11 @@\n c\n-d\n";
        let patch = partial_patch(diff, &[5, 8]).unwrap();
        assert!(patch.contains("@@ -1,1 +1,2 @@"));
        assert!(patch.contains("@@ -10,2 +11,1 @@"));
    }

    #[test]
    fn risk_policy_marks_history_rewrites_and_remote_writes() {
        assert_eq!(Action::Push.confirmation_command(), Some("git push"));
        assert!(Action::Reset {
            mode: ResetMode::Hard,
            target: "HEAD".into()
        }
        .confirmation_command()
        .is_some());
        assert!(!Action::Stage {
            path: "file".into()
        }
        .confirmation_command()
        .is_some());
    }
}
