//! `cargo xtask web e2e`: build every input of the end-to-end tests, then
//! run `surface-e2e`.

use anyhow::{bail, Result};
use std::process::Command;

use crate::apps;
use crate::web_build::{self, BuildOptions, Profile};
use crate::workspace::Workspace;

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
        let gallery = apps::find("material-gallery")?;
        let packages = [
            (apps::find("showcase")?, Vec::new(), None),
            (gallery, Vec::new(), None),
            (
                gallery,
                vec!["devtools".to_string()],
                Some(ws.target.join("web/devtools/material-gallery")),
            ),
        ];
        for (app, features, out) in packages {
            let options = BuildOptions {
                app,
                profile: Profile::Release,
                features,
                no_default_features: false,
                out: out.unwrap_or_else(|| ws.web_dir(Profile::Release, app)),
                compress: false,
                remap_paths: false,
            };
            web_build::build(ws, &options)?.print();
        }
        cargo(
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
        )?;
        cargo(ws, &["build", "-p", "jet-bridge", "--bin", "jet-bridge"])?;
        cargo(
            ws,
            &[
                "build",
                "-p",
                "surface-devtools",
                "--bin",
                "surface-devtools",
            ],
        )?;
    }
    let mut command = vec!["run", "-q", "-p", "surface-e2e", "--"];
    command.extend(args.iter().map(String::as_str));
    cargo(ws, &command)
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

    /// `browser-e2e` is a required check of `main`. It must fail when any
    /// other job did not succeed, and a skipped required job counts as passed.
    #[test]
    fn the_browser_e2e_job_is_the_gate_of_all_other_jobs() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/ci.yml");
        let jobs = jobs(&std::fs::read_to_string(path).unwrap());
        let (_, gate) = jobs
            .iter()
            .find(|(name, _)| name == "browser-e2e")
            .expect("no job `browser-e2e`");
        let needs: Vec<&str> = gate
            .lines()
            .find_map(|l| l.trim().strip_prefix("needs: ["))
            .and_then(|l| l.strip_suffix(']'))
            .expect("`browser-e2e` has no `needs: [..]`")
            .split(", ")
            .collect();
        for (name, _) in &jobs {
            assert!(
                name == "browser-e2e" || needs.contains(&name.as_str()),
                "`browser-e2e` does not need `{name}`"
            );
        }
        assert!(gate.contains("    if: always()\n"), "it can be skipped");
        assert!(gate.contains("NEEDS: ${{ toJSON(needs) }}"));
        assert!(gate.contains(r#"all(.[]; .result == "success")"#));
        assert!(!gate.contains("matrix:"), "a matrix changes the check name");
        assert!(!gate.contains("continue-on-error"));
    }
}
