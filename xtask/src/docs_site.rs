//! `cargo xtask docs-site build|serve`: the docs site of `examples/docs-site`.
//!
//! The wasm module goes through the same steps as `web build`. The package's
//! `generate` binary then writes the pages next to it.

use anyhow::{bail, Context, Result};
use std::process::Command;

use crate::apps::App;
use crate::serve::{self, ServeOptions};
use crate::web_build::{self, BuildOptions, Profile};
use crate::workspace::Workspace;

const APP: App = App {
    name: "docs-site",
    package: "surface-docs-site",
    dir: "examples/docs-site",
};

#[derive(Debug, PartialEq, Eq)]
enum Task {
    Build { profile: Profile },
    Serve { host: String, port: u16 },
}

fn parse(args: &[String]) -> Result<Task> {
    let mut args = args.iter().map(String::as_str);
    match args.next() {
        Some("build") => {
            let profile = match args.next() {
                None | Some("--release") => Profile::Release,
                Some("--dev") => Profile::Dev,
                Some(other) => bail!("unknown flag `{other}`"),
            };
            if let Some(other) = args.next() {
                bail!("unexpected argument `{other}`");
            }
            Ok(Task::Build { profile })
        }
        Some("serve") => {
            let (mut host, mut port) = ("127.0.0.1".to_owned(), 8080);
            while let Some(flag) = args.next() {
                let value = args
                    .next()
                    .with_context(|| format!("{flag} needs a value"))?;
                match flag {
                    "--host" => host = value.to_owned(),
                    "--port" => {
                        port = value
                            .parse()
                            .with_context(|| format!("bad port `{value}`"))?;
                    }
                    other => bail!("unknown flag `{other}`"),
                }
            }
            Ok(Task::Serve { host, port })
        }
        _ => {
            bail!("usage: cargo xtask docs-site build [--dev] | serve [--host <addr>] [--port <n>]")
        }
    }
}

pub fn run(ws: &Workspace, args: Vec<String>) -> Result<()> {
    let out = ws.target.join("web").join(APP.name);
    match parse(&args)? {
        Task::Build { profile } => {
            let report = web_build::build(
                ws,
                &BuildOptions {
                    app: &APP,
                    profile,
                    features: Vec::new(),
                    no_default_features: false,
                    out: ws.web_dir(profile, &APP),
                    compress: false,
                },
            )?;
            if out.exists() {
                std::fs::remove_dir_all(&out)
                    .with_context(|| format!("removing {}", out.display()))?;
            }
            std::fs::create_dir_all(&out)?;
            let wasm = [&report.manifest.js, &report.manifest.wasm];
            for name in wasm {
                std::fs::copy(report.out.join(name), out.join(name))
                    .with_context(|| format!("copying {name}"))?;
            }
            let snippets = report.out.join("snippets");
            if snippets.is_dir() {
                web_build::copy_dir(&snippets, &out.join("snippets"))?;
            }
            let status = Command::new(ws.cargo())
                .current_dir(&ws.root)
                .args(["run", "--locked", "--quiet", "--package", APP.package])
                .args(["--bin", "generate", "--"])
                .arg(&out)
                .arg(&report.manifest.js)
                .status()
                .context("starting the page generator")?;
            if !status.success() {
                bail!("the page generator failed with {status}");
            }
            println!("built the docs site -> {}", out.display());
            Ok(())
        }
        Task::Serve { host, port } => {
            if !out.join("index.html").is_file() {
                bail!(
                    "{} has no index.html; run `cargo xtask docs-site build` first",
                    out.display()
                );
            }
            serve::serve(
                ServeOptions {
                    root: out,
                    host,
                    port,
                    isolate: false,
                },
                None,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(args: &[&str]) -> Result<Task> {
        parse(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn build_and_serve_parse_their_flags() {
        let release = Profile::Release;
        assert_eq!(task(&["build"]).unwrap(), Task::Build { profile: release });
        let dev = Profile::Dev;
        assert_eq!(
            task(&["build", "--dev"]).unwrap(),
            Task::Build { profile: dev }
        );
        assert_eq!(
            task(&["serve", "--port", "0"]).unwrap(),
            Task::Serve {
                host: "127.0.0.1".into(),
                port: 0
            }
        );
        for bad in [
            &[][..],
            &["publish"],
            &["build", "--fast"],
            &["build", "--dev", "x"],
            &["serve", "--port"],
            &["serve", "--port", "x"],
            &["serve", "--dir", "a"],
        ] {
            assert!(task(bad).is_err(), "{bad:?}");
        }
    }
}
