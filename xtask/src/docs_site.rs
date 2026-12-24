//! `cargo xtask docs-site build|serve`: the docs site of `examples/docs-site`.
//!
//! The wasm module goes through the same steps as `web build`. The package's
//! `generate` binary then writes the pages next to it.

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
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

/// How the site builds its wasm module.
fn build_options(ws: &Workspace, profile: Profile) -> BuildOptions {
    BuildOptions {
        app: &APP,
        profile,
        features: Vec::new(),
        no_default_features: false,
        out: ws.web_dir(profile, &APP),
        compress: false,
        remap_paths: true,
        merge_functions: true,
    }
}

pub fn run(ws: &Workspace, args: Vec<String>) -> Result<()> {
    let out = ws.target.join("web").join(APP.name);
    match parse(&args)? {
        Task::Build { profile } => {
            let report = web_build::build(ws, &build_options(ws, profile))?;
            // A dev build is not optimized, so its size says nothing.
            if profile == Profile::Release {
                let wasm = &report.manifest.wasm;
                let bytes = std::fs::metadata(report.out.join(wasm))
                    .with_context(|| format!("reading {wasm}"))?
                    .len();
                println!("{wasm}: {bytes} bytes");
                check_module_size(wasm, bytes)?;
            }
            // The site is written beside `out` and replaces it only when every
            // step, the path check included, has passed.
            let staging = web_build::sibling(&out, "staging")?;
            web_build::remove_dir_if_present(&staging)?;
            std::fs::create_dir_all(&staging)
                .with_context(|| format!("creating {}", staging.display()))?;
            let result = (|| {
                let wasm = [&report.manifest.js, &report.manifest.wasm];
                for name in wasm {
                    std::fs::copy(report.out.join(name), staging.join(name))
                        .with_context(|| format!("copying {name}"))?;
                }
                let snippets = report.out.join("snippets");
                if snippets.is_dir() {
                    web_build::copy_dir(&snippets, &staging.join("snippets"))?;
                }
                let status = Command::new(ws.cargo())
                    .current_dir(&ws.root)
                    .args(["run", "--locked", "--quiet", "--package", APP.package])
                    .args(["--bin", "generate", "--"])
                    .arg(&staging)
                    .arg(&report.manifest.js)
                    .status()
                    .context("starting the page generator")?;
                if !status.success() {
                    bail!("the page generator failed with {status}");
                }
                let found = find_build_paths(&staging, &forbidden_paths(ws)?)?;
                if !found.is_empty() {
                    let list: Vec<String> = found
                        .iter()
                        .map(|(file, path)| format!("  {file}: {path}"))
                        .collect();
                    bail!(
                        "the site holds paths of the build machine; keeping the previous site:\n{}",
                        list.join("\n")
                    );
                }
                Ok(())
            })();
            match result {
                Ok(()) => {
                    web_build::replace_dir(&staging, &out)?;
                    println!("built the docs site -> {}", out.display());
                    Ok(())
                }
                Err(error) => {
                    let _ = std::fs::remove_dir_all(&staging);
                    Err(error)
                }
            }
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

/// The wasm module of the site, with its fonts, must be smaller than this many
/// bytes (5.5 MB). Each reader of a page with a WebGPU preview downloads it.
/// The owner set it on 2026-12-24, in place of the 4 MB of issue 490.
pub const MODULE_LIMIT: u64 = 5_500_000;

/// Fails when the module `name` of `bytes` bytes is not below the limit.
pub fn check_module_size(name: &str, bytes: u64) -> Result<()> {
    if bytes >= MODULE_LIMIT {
        bail!(
            "{name} has {bytes} bytes; the limit is below {MODULE_LIMIT}. \
             Keeping the previous site. See docs/docs-site.md"
        );
    }
    Ok(())
}

/// Paths of the build machine that were found in `dir`, as `(file, path)`.
/// The files are read as bytes, so the wasm module is checked too.
pub fn find_build_paths(dir: &Path, forbidden: &[String]) -> Result<Vec<(String, String)>> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in
            std::fs::read_dir(&folder).with_context(|| format!("reading {}", folder.display()))?
        {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let bytes =
                std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
            let name = path.strip_prefix(dir)?.to_string_lossy().replace('\\', "/");
            for needle in forbidden.iter().filter(|needle| !needle.is_empty()) {
                if bytes
                    .windows(needle.len())
                    .any(|window| window == needle.as_bytes())
                {
                    found.push((name.clone(), needle.clone()));
                }
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Name of the output folder of the build scripts in the wasm module.
const BUILD_NAME: &str = "/build";

/// `--remap-path-prefix` flags that replace the workspace, the Cargo home, the
/// sysroot and the output folder of the build scripts with fixed names, so that
/// no path of the build machine is compiled in. The last name is short, because
/// each code sample that can panic holds the path of its file (issue 599).
pub fn remap_flags(
    workspace: &Path,
    cargo_home: &Path,
    sysroot: &Path,
    build_output: &Path,
) -> String {
    format!(
        "--remap-path-prefix={}=/surface --remap-path-prefix={}=/cargo --remap-path-prefix={}=/rustc-sysroot --remap-path-prefix={}={BUILD_NAME}",
        workspace.display(),
        cargo_home.display(),
        sysroot.display(),
        build_output.display()
    )
}

/// The sysroot of the active toolchain. The standard library's source paths
/// point there, so it is remapped too.
pub fn sysroot() -> Result<PathBuf> {
    let output = Command::new("rustc")
        .args(["--print", "sysroot"])
        .output()
        .context("starting rustc --print sysroot")?;
    if !output.status.success() {
        bail!("rustc --print sysroot failed with {}", output.status);
    }
    Ok(PathBuf::from(String::from_utf8(output.stdout)?.trim()))
}

/// The Cargo home: `CARGO_HOME`, or `~/.cargo`.
pub fn cargo_home() -> Result<PathBuf> {
    if let Some(home) = std::env::var_os("CARGO_HOME") {
        return Ok(PathBuf::from(home));
    }
    let home = std::env::var_os("HOME").context("neither CARGO_HOME nor HOME is set")?;
    Ok(PathBuf::from(home).join(".cargo"))
}

/// The build directory in the output of `cargo metadata`. Cargo writes the
/// output of build scripts there.
pub fn build_directory(metadata: &str) -> Result<PathBuf> {
    let metadata: serde_json::Value =
        serde_json::from_str(metadata).context("reading cargo metadata")?;
    // Cargo before 1.91 does not name a build directory.
    let dir = metadata["build_directory"]
        .as_str()
        .or_else(|| metadata["target_directory"].as_str())
        .context("cargo metadata has no target_directory")?;
    Ok(PathBuf::from(dir))
}

/// Strings that must not occur in any file of the site: the usual home
/// folders of the build machines, the workspace, the Cargo home and the build
/// directory.
fn forbidden_paths(ws: &Workspace) -> Result<Vec<String>> {
    let mut forbidden: Vec<String> = ["/Users/", "/home/", "/private/var/", "/var/folders/"]
        .map(str::to_owned)
        .into();
    forbidden.push(ws.root.display().to_string());
    forbidden.push(cargo_home()?.display().to_string());
    forbidden.extend(forbidden_build_directory(&ws.build_directory()?));
    Ok(forbidden)
}

/// The build directory as a string that must not occur in the site. `None` when
/// it has the fixed name that `remap_flags` writes into the module.
fn forbidden_build_directory(dir: &Path) -> Option<String> {
    (dir != Path::new(BUILD_NAME)).then(|| dir.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("surface-docs-site-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("nested")).unwrap();
        dir
    }

    #[test]
    fn a_build_path_is_found_in_text_and_in_binary_files() {
        let dir = scratch("found");
        std::fs::write(dir.join("page.html"), "<p>no path here</p>").unwrap();
        std::fs::write(
            dir.join("app_bg.wasm"),
            b"\0asm\x01\0\0\0panicked at /Users/ci/src/lib.rs\0",
        )
        .unwrap();
        std::fs::write(
            dir.join("nested/glue.js"),
            "const cargo = '/home/runner/.cargo';",
        )
        .unwrap();
        let forbidden = ["/Users/".to_owned(), "/home/runner".to_owned()];
        let mut found = find_build_paths(&dir, &forbidden).unwrap();
        found.sort();
        assert_eq!(
            found,
            vec![
                ("app_bg.wasm".to_owned(), "/Users/".to_owned()),
                ("nested/glue.js".to_owned(), "/home/runner".to_owned()),
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_clean_site_has_no_build_path() {
        let dir = scratch("clean");
        std::fs::write(dir.join("page.html"), "<p>ok</p>").unwrap();
        std::fs::write(
            dir.join("nested/app_bg.wasm"),
            b"\0asm\x01\0\0\0/surface/x.rs",
        )
        .unwrap();
        let forbidden = ["/Users/".to_owned()];
        assert!(find_build_paths(&dir, &forbidden).unwrap().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_module_of_5_5_mb_or_more_is_refused_with_its_size() {
        assert_eq!(MODULE_LIMIT, 5_500_000);
        check_module_size("app_bg.wasm", MODULE_LIMIT - 1).unwrap();
        for bytes in [MODULE_LIMIT, 14_100_000] {
            let error = check_module_size("app_bg.wasm", bytes)
                .expect_err("too large")
                .to_string();
            for part in ["app_bg.wasm", &bytes.to_string(), "5500000"] {
                assert!(error.contains(part), "{part}: {error}");
            }
        }
    }

    #[test]
    fn remap_flags_name_the_workspace_and_the_cargo_home() {
        let flags = remap_flags(
            Path::new("/work/surface"),
            Path::new("/home/me/.cargo"),
            Path::new("/home/me/.rustup/toolchains/stable"),
            Path::new("/work/surface/target/wasm32-unknown-unknown/wasm-release/build"),
        );
        assert!(
            flags.contains("--remap-path-prefix=/work/surface=/surface"),
            "{flags}"
        );
        assert!(
            flags.contains("--remap-path-prefix=/home/me/.cargo=/cargo"),
            "{flags}"
        );
        assert!(
            flags.contains("--remap-path-prefix=/home/me/.rustup/toolchains/stable=/rustc-sysroot"),
            "{flags}"
        );
        // rustc takes the last prefix that matches, so the folder inside the
        // workspace comes after the workspace (issue 599).
        assert!(
            flags.ends_with(
                " --remap-path-prefix=/work/surface/target/wasm32-unknown-unknown/wasm-release/build=/build"
            ),
            "{flags}"
        );
    }

    /// `build.build-dir` of Cargo can be outside the repository.
    #[test]
    fn the_build_directory_comes_from_cargo_metadata() {
        let old = r#"{"target_directory":"/work/surface/target"}"#;
        assert_eq!(
            build_directory(old).unwrap(),
            Path::new("/work/surface/target")
        );
        let new = r#"{"target_directory":"/work/surface/target","build_directory":"/tmp/b/5e"}"#;
        assert_eq!(build_directory(new).unwrap(), Path::new("/tmp/b/5e"));
        assert!(build_directory("{}").is_err());
    }

    /// The site itself holds the fixed name `/build`.
    #[test]
    fn a_build_directory_with_the_fixed_name_is_not_forbidden() {
        assert_eq!(forbidden_build_directory(Path::new("/build")), None);
        assert_eq!(
            forbidden_build_directory(Path::new("/tmp/b/5e")).as_deref(),
            Some("/tmp/b/5e")
        );
    }

    #[test]
    fn the_site_build_merges_functions_and_names_no_build_directory() {
        let ws = Workspace::locate().unwrap();
        let options = build_options(&ws, Profile::Release);
        assert!(options.remap_paths);
        assert!(options.merge_functions);
        let dir = ws.build_directory().unwrap().display().to_string();
        assert!(forbidden_paths(&ws).unwrap().contains(&dir), "{dir}");
    }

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
