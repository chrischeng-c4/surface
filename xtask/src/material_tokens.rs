//! `cargo xtask material-tokens`: compares `surface-material-tokens` with the
//! component tokens that Google generates for Compose (issue 512).
//! See "Comparison with Google's component tokens" in `docs/verification.md`.

mod compare;
mod map;
mod parse;
#[cfg(test)]
mod tests;

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::workspace::Workspace;
use compare::Entry;
use map::Row;
use parse::Tokens;

const REPOSITORY: &str = "https://github.com/androidx/androidx.git";
const FOLDER: &str =
    "compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens";

/// `docs/material-token-differences.json`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    commit: String,
    /// The date of the commit.
    date: String,
    differences: Vec<Entry>,
}

#[derive(Debug, Default)]
struct Options {
    all: bool,
    commit: Option<String>,
    dir: Option<PathBuf>,
}

impl Options {
    fn parse(args: Vec<String>) -> Result<Self> {
        let mut options = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let mut value = || args.next().with_context(|| format!("{arg} needs a value"));
            match arg.as_str() {
                "--all" => options.all = true,
                "--commit" => options.commit = Some(value()?),
                "--dir" => options.dir = Some(value()?.into()),
                other => bail!("unknown flag `{other}` for `material-tokens`"),
            }
        }
        if options.commit.as_deref().is_some_and(|sha| !is_sha(sha)) {
            bail!("--commit needs the 40 digits of a commit; a branch can move");
        }
        if options.commit.is_some() && options.dir.is_some() {
            bail!("--commit and --dir cannot be used together");
        }
        Ok(options)
    }
}

pub fn run(ws: &Workspace, args: Vec<String>) -> Result<()> {
    let options = Options::parse(args)?;
    let path = ws.root.join("docs/material-token-differences.json");
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let list = parse_list(&text)?;
    let rows = map::rows();
    check_list(&ws.root, &list, &rows)?;
    let dir = match options.dir {
        Some(dir) => {
            println!("Google's tokens in {}", dir.display());
            dir
        }
        None => {
            let commit = options.commit.unwrap_or_else(|| list.commit.clone());
            let when = if commit == list.commit {
                format!("pinned, {}", list.date)
            } else {
                "not the pinned one".to_owned()
            };
            println!("Google's tokens at androidx {commit} ({when})");
            fetch(ws, &commit)?
        }
    };
    let report = compare::compare(&Tokens::from_dir(&dir)?, &rows, &list.differences)?;
    print!("{}", report.text(options.all));
    if report.failed() {
        bail!("the token crate and docs/material-token-differences.json do not explain each difference");
    }
    Ok(())
}

fn is_sha(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

fn parse_list(text: &str) -> Result<List> {
    let list: List =
        serde_json::from_str(text).context("reading docs/material-token-differences.json")?;
    if !is_sha(&list.commit) {
        bail!("`commit` of the list is not the 40 digits of a commit");
    }
    Ok(list)
}

/// Each entry belongs to a row, and has a reason and a place that exists.
fn check_list(root: &Path, list: &List, rows: &[Row]) -> Result<()> {
    for entry in &list.differences {
        let name = format!("{} / {}", entry.constant, entry.token);
        if !rows
            .iter()
            .any(|row| row.ours == entry.constant && row.token == entry.token)
        {
            bail!("the map has no row for {name}");
        }
        if entry.reason.trim().is_empty() {
            bail!("{name} has no reason");
        }
        let is_issue = entry
            .place
            .strip_prefix('#')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        let file = entry.place.split('#').next().unwrap_or_default();
        if !is_issue && (file.is_empty() || !root.join(file).is_file()) {
            bail!("{name}: the place `{}` does not exist", entry.place);
        }
    }
    Ok(())
}

/// The variables that point git at another repository, its work tree, its
/// objects or a configuration for it: `git rev-parse --local-env-vars`. Git
/// hooks, `git rebase --exec` and linked worktrees set some of them.
const GIT_REPOSITORY_VARIABLES: [&str; 15] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_CONFIG",
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_PARAMETERS",
    "GIT_DIR",
    "GIT_GRAFT_FILE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_REPLACE_REF_BASE",
    "GIT_SHALLOW_FILE",
    "GIT_WORK_TREE",
];

/// Git in the repository of `dir`, whatever the environment names.
fn git(dir: &Path) -> Command {
    let mut command = Command::new("git");
    command.arg("-C").arg(dir);
    for variable in GIT_REPOSITORY_VARIABLES {
        command.env_remove(variable);
    }
    command
}

/// Fetches only the token folder of one commit, once.
fn fetch(ws: &Workspace, commit: &str) -> Result<PathBuf> {
    let checkout = ws.root.join("target/material-tokens").join(commit);
    fetch_into(&checkout, REPOSITORY, commit)
}

fn fetch_into(checkout: &Path, repository: &str, commit: &str) -> Result<PathBuf> {
    let folder = checkout.join(FOLDER);
    // Written last, so a fetch that was stopped starts again.
    let done = checkout.join("complete");
    if done.is_file() {
        return Ok(folder);
    }
    // A fetch that was killed can leave a lock of git, which stops the next one.
    if checkout.exists() {
        std::fs::remove_dir_all(checkout)
            .with_context(|| format!("removing {}", checkout.display()))?;
    }
    std::fs::create_dir_all(checkout)
        .with_context(|| format!("creating {}", checkout.display()))?;
    let pattern = format!("/{FOLDER}/");
    for args in [
        &["init", "--quiet"][..],
        &["sparse-checkout", "set", "--no-cone", &pattern],
        &[
            "fetch",
            "--quiet",
            "--depth",
            "1",
            "--filter=blob:none",
            repository,
            commit,
        ],
        // The blobs come from the address of the remote.
        &["config", "remote.origin.url", repository],
        &["config", "remote.origin.promisor", "true"],
        &["config", "remote.origin.partialclonefilter", "blob:none"],
        &["checkout", "--quiet", "--force", commit],
    ] {
        let status = git(checkout).args(args).status().context("running git")?;
        if !status.success() {
            bail!("`git {}` failed in {}", args.join(" "), checkout.display());
        }
    }
    std::fs::write(&done, commit).with_context(|| format!("writing {}", done.display()))?;
    Ok(folder)
}
