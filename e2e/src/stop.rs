//! What a run leaves behind: nothing, also when a signal stops it (issue 603).
//!
//! `main` waits for the run and for a signal. A signal drops the run, so each
//! [`Folder`] and each child process with `kill_on_drop` goes away as it does
//! at the normal end. See `docs/verification.md`.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// How long a browser may take to end before it is ended by force.
const LIMIT: Duration = Duration::from_secs(1);
const POLL: Duration = Duration::from_millis(50);

/// From now on, SIGHUP, SIGINT and SIGTERM do not end the program at once. The future
/// waits for one of them and gives the usual exit code for it. Call this before
/// the run starts: a signal that comes earlier ends the program without a drop.
#[cfg(unix)]
pub fn signals() -> Result<impl std::future::Future<Output = i32>> {
    use tokio::signal::unix::{signal, SignalKind};
    let mut hangup = signal(SignalKind::hangup())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    Ok(async move {
        let kind = tokio::select! {
            _ = hangup.recv() => SignalKind::hangup(),
            _ = interrupt.recv() => SignalKind::interrupt(),
            _ = terminate.recv() => SignalKind::terminate(),
        };
        128 + kind.as_raw_value()
    })
}

#[cfg(not(unix))]
pub fn signals() -> Result<impl std::future::Future<Output = i32>> {
    Ok(std::future::pending())
}

/// A temporary folder of this run. When it is dropped, the browsers that have
/// their profile in it are closed and the folder is removed.
///
/// The profile folder identifies a browser, because `jet_bridge` gives no pid
/// before the browser answers, and the `jet-bridge` program starts its own.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new(name: &str) -> Result<Self> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "surface-{name}-{}-{nanos}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).with_context(|| format!("creating {}", path.display()))?;
        Ok(Self(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let result = close_browsers(&self.0)
            .and_then(|()| std::fs::remove_dir_all(&self.0).context("removing the folder"));
        if let Err(error) = result {
            eprintln!("error: {} is left: {error:#}", self.0.display());
        }
    }
}

/// Run a program that helps to close the browsers, `ps` or `kill`.
///
/// A further signal to the run, as when Ctrl-C is pressed twice, must not end
/// it: the run catches the signal, but a program that it starts does not. So it
/// runs in a process group of its own. A signal can still reach it while it
/// starts (on macOS `posix_spawn` sets the group only once the program is
/// loaded), and then it runs again.
fn helper(program: &str, args: &[&str]) -> Result<Output> {
    let deadline = Instant::now() + LIMIT;
    loop {
        let mut command = Command::new(program);
        command.args(args).stderr(Stdio::null());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let output = command
            .output()
            .with_context(|| format!("running {program}"))?;
        // Without an exit code, a signal ended it.
        if output.status.code().is_some() || Instant::now() > deadline {
            return Ok(output);
        }
    }
}

/// Close each browser with its profile in `folder`, and wait for its end.
fn close_browsers(folder: &Path) -> Result<()> {
    let mut pids = browsers(folder)?;
    for signal in ["-TERM", "-KILL"] {
        if pids.is_empty() {
            break;
        }
        // One of them may have ended since: then `kill` fails, which is fine.
        let list: Vec<String> = pids.iter().map(u32::to_string).collect();
        let args: Vec<&str> = std::iter::once(signal)
            .chain(list.iter().map(String::as_str))
            .collect();
        let _ = helper("kill", &args);
        let deadline = Instant::now() + LIMIT;
        loop {
            pids = browsers(folder)?;
            if pids.is_empty() || Instant::now() > deadline {
                break;
            }
            std::thread::sleep(POLL);
        }
    }
    anyhow::ensure!(pids.is_empty(), "these processes did not end: {pids:?}");
    Ok(())
}

/// The processes of the browsers with their profile in `folder`.
fn browsers(folder: &Path) -> Result<Vec<u32>> {
    let output = helper("ps", &["-axww", "-o", "pid=,args="])?;
    // Without the list, "no browser is left" would be a guess.
    anyhow::ensure!(output.status.success(), "ps failed: {}", output.status);
    Ok(with_profile_in(
        &String::from_utf8_lossy(&output.stdout),
        folder,
    ))
}

/// The pids in the output of `ps` whose arguments name `folder`, or a folder
/// in it, as the profile. A longer name that only starts the same is another.
fn with_profile_in(processes: &str, folder: &Path) -> Vec<u32> {
    let flag = format!("--user-data-dir={}", folder.display());
    processes
        .lines()
        .filter_map(|line| line.trim_start().split_once(' '))
        .filter(|(_, args)| {
            args.match_indices(&flag).any(|(at, _)| {
                let rest = &args[at + flag.len()..];
                rest.is_empty() || rest.starts_with([' ', '/'])
            })
        })
        .filter_map(|(pid, _)| pid.parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_is_known_by_its_profile_folder() {
        let processes = "\
    7 /opt/My Chrome/chrome --headless=new --user-data-dir=/tmp/my run/a --no-first-run
   18 /opt/My Chrome/chrome --user-data-dir=/tmp/my run/a
  199 chrome --user-data-dir=/tmp/my run/a/.tmpX1 about:blank
  200 chrome --user-data-dir=/tmp/my run/a-other
  201 chrome --user-data-dir=/tmp/my run
  202 chrome
  203 tail -f /tmp/my run/a/log
";
        assert_eq!(
            with_profile_in(processes, Path::new("/tmp/my run/a")),
            [7, 18, 199]
        );
    }

    #[test]
    fn a_folder_is_removed_with_its_content() {
        let folder = Folder::new("e2e-folder-test").unwrap();
        let path = folder.path().to_path_buf();
        std::fs::write(path.join("file"), "x").unwrap();
        drop(folder);
        assert!(!path.exists());
    }
}
