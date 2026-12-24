//! `cargo xtask web e2e`: build every input of the end-to-end tests, then
//! run `surface-e2e`.

use anyhow::{bail, Result};
use std::path::PathBuf;
use std::process::Command;

use crate::apps;
use crate::web_build::{self, BuildOptions, Profile};
use crate::workspace::Workspace;

/// The shard that also runs the suites other than `material`
/// (`e2e/src/shard.rs`).
const OTHER_SUITES: u8 = 1;

/// Something that the tests need built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Input {
    Showcase,
    Gallery,
    DevtoolsGallery,
    NativeGallery,
    JetBridge,
    DevtoolsClient,
}

/// What a run with these `surface-e2e` arguments builds.
fn inputs(args: &[String]) -> Vec<Input> {
    let shard = args
        .windows(2)
        .find(|pair| pair[0] == "--shard")
        .map(|pair| pair[1].as_str());
    if shard.is_some_and(|shard| shard != OTHER_SUITES.to_string()) {
        return vec![Input::Gallery];
    }
    vec![
        Input::Showcase,
        Input::Gallery,
        Input::DevtoolsGallery,
        Input::NativeGallery,
        Input::JetBridge,
        Input::DevtoolsClient,
    ]
}

pub fn run(ws: &Workspace, mut args: Vec<String>) -> Result<()> {
    let build = match args.iter().position(|a| a == "--no-build") {
        Some(index) => {
            args.remove(index);
            false
        }
        None => true,
    };
    let help = args.iter().any(|a| a == "--help" || a == "-h");
    if build && !help {
        for input in inputs(&args) {
            make(ws, input)?;
        }
    }
    let mut command = vec!["run", "-q", "-p", "surface-e2e", "--"];
    command.extend(args.iter().map(String::as_str));
    cargo(ws, &command)
}

fn make(ws: &Workspace, input: Input) -> Result<()> {
    match input {
        Input::Showcase => package(ws, "showcase", Vec::new(), None),
        Input::Gallery => package(ws, "material-gallery", Vec::new(), None),
        Input::DevtoolsGallery => package(
            ws,
            "material-gallery",
            vec!["devtools".to_string()],
            Some(ws.target.join("web/devtools/material-gallery")),
        ),
        Input::NativeGallery => cargo(
            ws,
            &[
                "build",
                "-p",
                "surface-material-gallery",
                "--features",
                "devtools",
                "--bins",
                "--examples",
            ],
        ),
        Input::JetBridge => cargo(ws, &["build", "-p", "jet-bridge", "--bin", "jet-bridge"]),
        Input::DevtoolsClient => cargo(
            ws,
            &[
                "build",
                "-p",
                "surface-devtools",
                "--bin",
                "surface-devtools",
            ],
        ),
    }
}

/// A release web package of an app, in `out` or in its usual directory.
fn package(ws: &Workspace, app: &str, features: Vec<String>, out: Option<PathBuf>) -> Result<()> {
    let app = apps::find(app)?;
    let options = BuildOptions {
        app,
        profile: Profile::Release,
        features,
        no_default_features: false,
        out: out.unwrap_or_else(|| ws.web_dir(Profile::Release, app)),
        compress: false,
        remap_paths: false,
        merge_functions: false,
    };
    web_build::build(ws, &options)?.print();
    Ok(())
}

fn cargo(ws: &Workspace, args: &[&str]) -> Result<()> {
    println!("+ cargo {}", args.join(" "));
    let status = Command::new(ws.cargo())
        .args(args)
        .current_dir(&ws.root)
        .status()?;
    if !status.success() {
        bail!("cargo {} failed with {status}", args.join(" "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The jobs of the workflow: each name and the text of its block.
    fn jobs(workflow: &str) -> Vec<(String, String)> {
        let mut jobs: Vec<(String, String)> = Vec::new();
        let body = workflow.split_once("\njobs:\n").expect("no `jobs:`").1;
        for line in body.lines() {
            match line.strip_prefix("  ").and_then(|l| l.strip_suffix(':')) {
                Some(name) if !name.starts_with([' ', '#']) => {
                    jobs.push((name.to_string(), String::new()))
                }
                _ => {
                    if let Some((_, block)) = jobs.last_mut() {
                        block.push_str(line);
                        block.push('\n');
                    }
                }
            }
        }
        jobs
    }

    /// The jobs that the gate must need. They are named here, so that a
    /// deleted job is seen.
    const CHECKED: [&str; 4] = [
        "build-and-behavior",
        "docs-site",
        "html-checks",
        "e2e-shard",
    ];

    fn workflow() -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/ci.yml");
        std::fs::read_to_string(path).unwrap()
    }

    /// What lets a failed, cancelled or skipped job pass the required check
    /// `browser-e2e`. A skipped required job counts as passed on GitHub.
    fn gate_problems(workflow: &str) -> Vec<String> {
        let mut problems = Vec::new();
        let code = |line: &str| !line.trim_start().starts_with('#');
        if workflow
            .lines()
            .any(|l| code(l) && l.contains("continue-on-error"))
        {
            problems.push("a `continue-on-error` hides a failure".to_string());
        }
        let jobs = jobs(workflow);
        let mut others: Vec<&str> = Vec::new();
        for (name, block) in &jobs {
            if name == "browser-e2e" {
                continue;
            }
            others.push(name);
            if block.lines().any(|l| l.starts_with("    if:")) {
                problems.push(format!("job `{name}` has an `if:`"));
            }
        }
        for name in CHECKED {
            if !others.contains(&name) {
                problems.push(format!("no job `{name}`"));
            }
        }
        let Some((_, gate)) = jobs.iter().find(|(name, _)| name == "browser-e2e") else {
            problems.push("no job `browser-e2e`".to_string());
            return problems;
        };
        let mut needs: Vec<&str> = gate
            .lines()
            .find_map(|l| l.strip_prefix("    needs: ["))
            .and_then(|l| l.strip_suffix(']'))
            .map(|l| l.split(", ").collect())
            .unwrap_or_default();
        needs.sort_unstable();
        others.sort_unstable();
        if needs != others {
            problems.push(format!("`needs` is {needs:?}, the jobs are {others:?}"));
        }
        if !gate.lines().any(|l| l == "    if: always()") {
            problems.push("the gate can be skipped".to_string());
        }
        if !gate.contains("NEEDS: ${{ toJSON(needs) }}")
            || !gate.contains(r#"all(.[]; .result == "success")"#)
        {
            problems.push("the gate does not check each result".to_string());
        }
        if gate.contains("matrix:") {
            problems.push("a matrix changes the check name".to_string());
        }
        problems
    }

    #[test]
    fn the_browser_e2e_job_is_the_gate_of_all_other_jobs() {
        assert_eq!(gate_problems(&workflow()), Vec::<String>::new());
    }

    /// Each assertion fails on a workflow with the fault that it looks for.
    #[test]
    fn the_gate_check_sees_each_fault() {
        let good = workflow();
        let shard_job = "  e2e-shard:\n";
        let gate_job = "  browser-e2e:\n";
        let html = &good[good.find("  html-checks:\n").unwrap()..good.find(shard_job).unwrap()];
        for (from, to, problem) in [
            (
                shard_job,
                "  e2e-shard:\n    continue-on-error: true\n",
                "continue-on-error",
            ),
            (
                "        run: node scripts",
                "        continue-on-error: true\n        run: node scripts",
                "continue-on-error",
            ),
            (
                shard_job,
                "  e2e-shard:\n    if: false\n",
                "job `e2e-shard` has an `if:`",
            ),
            (html, "", "no job `html-checks`"),
            (
                "  build-and-behavior:\n",
                "  build:\n",
                "no job `build-and-behavior`",
            ),
            (shard_job, "  e2e:\n", "no job `e2e-shard`"),
            ("html-checks, e2e-shard]", "html-checks]", "`needs` is"),
            (
                gate_job,
                "  extra:\n    runs-on: x\n  browser-e2e:\n",
                "`needs` is",
            ),
            (gate_job, "  gate:\n", "no job `browser-e2e`"),
            ("]\n    if: always()\n", "]\n", "can be skipped"),
            (
                ".result == \"success\"",
                ".result != \"failure\"",
                "each result",
            ),
            (
                gate_job,
                "  browser-e2e:\n    strategy:\n      matrix:\n        n: [1]\n",
                "matrix",
            ),
        ] {
            assert!(good.contains(from), "the workflow has no {from:?}");
            let problems = gate_problems(&good.replacen(from, to, 1));
            assert!(
                problems.iter().any(|p| p.contains(problem)),
                "{to:?}: expected {problem:?}, got {problems:?}"
            );
        }
    }

    /// Shard 1 also runs the other suites; each other shard runs a part of
    /// `material`, which needs the gallery only.
    #[test]
    fn each_shard_builds_what_its_suites_use() {
        let all = [
            Input::Showcase,
            Input::Gallery,
            Input::DevtoolsGallery,
            Input::NativeGallery,
            Input::JetBridge,
            Input::DevtoolsClient,
        ];
        let of = |args: &[&str]| inputs(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
        assert_eq!(of(&[]), all);
        assert_eq!(of(&["material"]), all);
        assert_eq!(of(&["--shard", "1"]), all);
        for shard in ["2", "3", "4", "5", "6"] {
            assert_eq!(of(&["--shard", shard]), [Input::Gallery], "shard {shard}");
        }
    }

    /// xtask and the runner name the same shard for the other suites.
    #[test]
    fn the_shard_of_the_other_suites_is_the_one_of_the_runner() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../e2e/src/shard.rs");
        let runner = std::fs::read_to_string(path).unwrap();
        let line = format!("const OTHER_SUITES: u8 = {OTHER_SUITES};");
        assert!(runner.contains(&line), "e2e/src/shard.rs has no `{line}`");
    }
}
