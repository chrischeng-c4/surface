//! Workspace paths.

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::apps::App;
use crate::web_build::Profile;

pub struct Workspace {
    pub root: PathBuf,
    pub target: PathBuf,
}

impl Workspace {
    pub fn locate() -> Result<Self> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .context("xtask has no parent directory")?
            .to_path_buf();
        let target = match std::env::var_os("CARGO_TARGET_DIR") {
            Some(dir) => root.join(dir),
            None => root.join("target"),
        };
        Ok(Self { root, target })
    }

    /// Default output directory: `target/web/<profile>/<app>`.
    pub fn web_dir(&self, profile: Profile, app: &App) -> PathBuf {
        self.target.join("web").join(profile.name()).join(app.name)
    }

    /// Where Cargo writes the output of build scripts: `target/`, or the
    /// folder that `build.build-dir` of the Cargo configuration names.
    pub fn build_directory(&self) -> Result<PathBuf> {
        let output = Command::new(self.cargo())
            .current_dir(&self.root)
            .args(["metadata", "--locked", "--no-deps", "--format-version", "1"])
            .output()
            .context("starting cargo metadata")?;
        if !output.status.success() {
            bail!(
                "cargo metadata failed with {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        crate::docs_site::build_directory(&String::from_utf8(output.stdout)?)
    }

    pub fn cargo(&self) -> String {
        std::env::var("CARGO").unwrap_or_else(|_| "cargo".into())
    }
}
