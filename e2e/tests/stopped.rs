//! What `surface-e2e` leaves behind when a signal stops it (issue 603): no
//! browser and no folder. A shell script stands in for Chrome and this test
//! answers for its protocol, so no browser is needed.
#![cfg(unix)]

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tungstenite::Message;

/// For the start and for the end of a run, on a busy machine.
const LIMIT: Duration = Duration::from_secs(60);

/// Writes its pid and arguments to the log, then runs until a signal ends it.
/// Not for ever: a test that is ended by force cannot stop it.
const CHROME: &str = r#"#!/bin/sh
echo "browser $$ $*" >> "$STAND_IN_LOG"
i=0; while [ $i -lt 300 ]; do sleep 1; i=$((i+1)); done
"#;

/// `CHROME` that ignores SIGTERM, SIGHUP and SIGINT.
const STUBBORN_CHROME: &str = r#"#!/bin/sh
trap '' TERM HUP INT
echo "browser $$ $*" >> "$STAND_IN_LOG"
i=0; while [ $i -lt 300 ]; do sleep 1; i=$((i+1)); done
"#;

/// Starts the browser as `jet-bridge bb launch` does: in a temporary profile,
/// and it goes on without its parent. Each other command never ends.
const JET_BRIDGE: &str = r#"#!/bin/sh
case "$*" in
  *"bb launch"*)
    profile=$(mktemp -d "$TMPDIR/.tmpXXXXXX")
    "$CHROME_PATH" --user-data-dir="$profile" --remote-debugging-port=0 >/dev/null 2>&1 &
    echo "{\"pid\": $!}" ;;
  *) echo "asked" >> "$STAND_IN_LOG"; exec sleep 60 ;;
esac
"#;

/// `JET_BRIDGE` whose launch does not end.
const SLOW_JET_BRIDGE: &str = r#"#!/bin/sh
profile=$(mktemp -d "$TMPDIR/.tmpXXXXXX")
"$CHROME_PATH" --user-data-dir="$profile" --remote-debugging-port=0 >/dev/null 2>&1 &
exec sleep 60
"#;

/// A run of `surface-e2e` in a folder of its own.
struct Run {
    home: PathBuf,
    child: Child,
}

impl Run {
    fn start(name: &str, chrome: &str, jet_bridge: &str, suite: &str) -> Self {
        let program = Command::new(env!("CARGO_BIN_EXE_surface-e2e"));
        Self::start_with(program, name, chrome, jet_bridge, suite)
    }

    /// In a terminal that closes when the standard input of the child ends. The
    /// child ends with 0 and writes how the run ended.
    fn start_in_terminal(name: &str, chrome: &str, jet_bridge: &str, suite: &str) -> Self {
        let mut program = Command::new("python3");
        program
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../scripts/lib/hangup.py"
            ))
            .arg(env!("CARGO_BIN_EXE_surface-e2e"))
            .stdin(Stdio::piped());
        Self::start_with(program, name, chrome, jet_bridge, suite)
    }

    fn start_with(
        mut program: Command,
        name: &str,
        chrome: &str,
        jet_bridge: &str,
        suite: &str,
    ) -> Self {
        let home =
            std::env::temp_dir().join(format!("surface-stopped-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        for folder in ["tmp", "web/showcase", "bridge"] {
            std::fs::create_dir_all(home.join(folder)).unwrap();
        }
        std::fs::write(home.join("web/showcase/index.html"), "").unwrap();
        std::fs::write(home.join("bridge/index.html"), "").unwrap();
        std::fs::write(home.join("log"), "").unwrap();
        for (name, text) in [("chrome", chrome), ("jet-bridge", jet_bridge)] {
            let path = home.join(name);
            std::fs::write(&path, text).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let flag =
            |name: &str, path: &str| [name.to_string(), home.join(path).display().to_string()];
        let child = program
            .args(flag("--chrome", "chrome"))
            .args(flag("--jet-bridge", "jet-bridge"))
            .args(flag("--web-root", "web"))
            .args(flag("--bridge-web", "bridge"))
            .args(flag("--artifacts", "artifacts"))
            .arg(suite)
            .env("TMPDIR", home.join("tmp"))
            .env("STAND_IN_LOG", home.join("log"))
            .env_remove("SURFACE_CHROME_ARGS")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        Self { home, child }
    }

    fn log(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.home.join("log")).unwrap_or_default();
        text.lines().map(String::from).collect()
    }

    /// Wait for a line of the log that starts with `word`.
    fn wait_for(&self, word: &str) -> String {
        let deadline = Instant::now() + LIMIT;
        loop {
            if let Some(line) = self.log().into_iter().find(|l| l.starts_with(word)) {
                return line;
            }
            assert!(Instant::now() < deadline, "no {word:?} in the log");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The pids that the browsers wrote themselves.
    fn browsers(&self) -> Vec<u32> {
        self.log()
            .iter()
            .filter_map(|line| line.strip_prefix("browser "))
            .map(|line| line.split(' ').next().unwrap().parse().unwrap())
            .collect()
    }

    /// Send the signal, then check the end.
    fn stop(mut self, signal: &str, code: i32) {
        kill(signal, self.child.id());
        self.check_end(code);
    }

    /// Send the signal to the process group of the run, then again and again
    /// until the run ends, then check the end. The run must have started with
    /// `process_group(0)`.
    fn stop_group_again_and_again(mut self, signal: &str, code: i32) {
        let group = format!("-{}", self.child.id());
        let send = || {
            Command::new("kill")
                .args([&format!("-{signal}"), "--", &group])
                .stderr(Stdio::null())
                .status()
                .unwrap()
        };
        assert!(send().success(), "kill -{signal} -- {group}");
        let deadline = Instant::now() + LIMIT;
        while self.child.try_wait().unwrap().is_none() {
            assert!(Instant::now() < deadline, "the run did not end");
            std::thread::sleep(Duration::from_millis(20));
            // It can fail: then the run has just ended.
            send();
        }
        self.check_end(code);
    }

    /// Wait for the end of the run, and check its code and what it left.
    fn check_end(&mut self, code: i32) {
        let deadline = Instant::now() + LIMIT;
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < deadline, "the run did not end");
            std::thread::sleep(Duration::from_millis(20));
        };
        let browsers = self.browsers();
        assert!(!browsers.is_empty(), "no browser started");
        let alive: Vec<u32> = browsers.into_iter().filter(|pid| alive(*pid)).collect();
        assert_eq!(alive, Vec::<u32>::new(), "a browser is left");
        let left: Vec<_> = std::fs::read_dir(self.home.join("tmp"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert!(left.is_empty(), "a folder is left: {left:?}");
        assert_eq!(status.code(), Some(code), "{status}");
    }
}

impl Drop for Run {
    /// End what a failed test left, by the pids that its own stand-ins wrote.
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        for pid in self.browsers() {
            if alive(pid) {
                kill("KILL", pid);
            }
        }
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

fn kill(signal: &str, pid: u32) {
    let status = Command::new("kill")
        .args([format!("-{signal}"), pid.to_string()])
        .status();
    assert!(status.unwrap().success(), "kill -{signal} {pid}");
}

/// Whether the process runs. One that has ended but has no parent to take its
/// status yet does not count.
fn alive(pid: u32) -> bool {
    let output = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let state = String::from_utf8_lossy(&output.stdout);
    !state.trim().is_empty() && !state.trim().starts_with('Z')
}

/// Answer for a browser on the port of `line`, a line of the log. Returns when
/// a call comes that is not in `answers`: it stays open, so the run waits. Also
/// returns when the run closes the connection.
fn serve(
    line: &str,
    answers: &[(&str, Value)],
) -> (TcpListener, Option<tungstenite::WebSocket<TcpStream>>) {
    let port: u16 = line
        .split("--remote-debugging-port=")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .and_then(|port| port.parse().ok())
        .expect("no port in the arguments");
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
    loop {
        let mut stream = accept(&listener);
        let mut start = [0; 14];
        loop {
            let count = stream.peek(&mut start).unwrap();
            assert!(count > 0, "the run closed the connection");
            if count == start.len() {
                break;
            }
        }
        if &start == b"GET /json/vers" {
            let mut request = [0; 4096];
            let _ = stream.read(&mut request).unwrap();
            let body = json!({"webSocketDebuggerUrl": format!("ws://127.0.0.1:{port}/browser")});
            let body = body.to_string();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            continue;
        }
        if answers.is_empty() {
            // The connection stays without an answer.
            std::mem::forget(stream);
            return (listener, None);
        }
        let mut socket = tungstenite::accept(stream).unwrap();
        loop {
            let text = match socket.read() {
                Ok(Message::Text(text)) => text,
                Ok(_) => continue,
                Err(_) => return (listener, None),
            };
            let call: Value = serde_json::from_str(&text).unwrap();
            let Some((_, result)) = answers.iter().find(|(method, _)| call["method"] == *method)
            else {
                return (listener, Some(socket));
            };
            let answer = json!({"id": call["id"], "result": result}).to_string();
            socket.send(Message::text(answer)).unwrap();
        }
    }
}

/// The next connection. It fails when none comes, or when a read takes too long.
fn accept(listener: &TcpListener) -> TcpStream {
    listener.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + LIMIT;
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                // On macOS the stream takes this over from the listener.
                stream.set_nonblocking(false).unwrap();
                stream.set_read_timeout(Some(LIMIT)).unwrap();
                return stream;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline, "the run did not connect");
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error) => panic!("{error}"),
        }
    }
}

/// The browser has started, and the run waits for its first page.
fn stopped_while_it_runs(name: &str, chrome: &str, signal: &str, code: i32) {
    let run = Run::start(name, chrome, JET_BRIDGE, "smoke");
    let _open = serve(
        &run.wait_for("browser "),
        &[
            (
                "Target.createBrowserContext",
                json!({"browserContextId": "context"}),
            ),
            ("Browser.getVersion", json!({"product": "Stand-in"})),
        ],
    );
    run.stop(signal, code);
}

/// As with Ctrl-C pressed twice: each further signal reaches the whole process
/// group, so also the programs that the run starts to close its browser.
fn stopped_again_while_it_stops(name: &str, signal: &str, code: i32) {
    let mut program = Command::new(env!("CARGO_BIN_EXE_surface-e2e"));
    program.process_group(0);
    let run = Run::start_with(program, name, STUBBORN_CHROME, JET_BRIDGE, "smoke");
    run.wait_for("browser ");
    run.stop_group_again_and_again(signal, code);
}

#[test]
fn a_second_sigint_to_the_group() {
    stopped_again_while_it_stops("again-int", "INT", 130);
}

#[test]
fn a_second_sighup_to_the_group() {
    stopped_again_while_it_stops("again-hup", "HUP", 129);
}

#[test]
fn a_second_sigterm_to_the_group() {
    stopped_again_while_it_stops("again-term", "TERM", 143);
}

/// Programs that stand in for those the run starts to close its browser. They
/// come first in its `PATH`. Removed when the test ends.
struct Programs(PathBuf);

impl Programs {
    fn new(name: &str, programs: &[(&str, &str)]) -> Self {
        let folder =
            std::env::temp_dir().join(format!("surface-programs-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for (name, text) in programs {
            let path = folder.join(name);
            std::fs::write(&path, text).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        Self(folder)
    }

    /// `surface-e2e` with these programs.
    fn run_program(&self) -> Command {
        let mut program = Command::new(env!("CARGO_BIN_EXE_surface-e2e"));
        let path = std::env::var("PATH").unwrap();
        program.env("PATH", format!("{}:{path}", self.0.display()));
        program
    }
}

impl Drop for Programs {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A signal ends the program the first time, then it works. `$1` is part of
/// the name of the mark, so `kill -TERM` and `kill -KILL` are each ended once.
const PS_ENDED_ONCE: &str = r#"#!/bin/sh
mark="$STAND_IN_LOG.ps"
[ -e "$mark" ] || { : > "$mark"; kill -INT $$; }
exec /bin/ps "$@"
"#;

const KILL_ENDED_ONCE: &str = r#"#!/bin/sh
mark="$STAND_IN_LOG.kill$1"
[ -e "$mark" ] || { : > "$mark"; kill -INT $$; }
exec /bin/kill "$@"
"#;

/// A further signal can reach `ps` or `kill` while they start, before they are
/// out of the process group of the run. Then they run again.
#[test]
fn a_signal_that_ends_ps_or_kill_does_not_keep_the_browser() {
    let programs = Programs::new("ended", &[("ps", PS_ENDED_ONCE), ("kill", KILL_ENDED_ONCE)]);
    let run = Run::start_with(
        programs.run_program(),
        "ended",
        STUBBORN_CHROME,
        JET_BRIDGE,
        "smoke",
    );
    run.wait_for("browser ");
    let marks = ["log.ps", "log.kill-TERM", "log.kill-KILL"].map(|mark| run.home.join(mark));
    let mut run = run;
    kill("TERM", run.child.id());
    let deadline = Instant::now() + LIMIT;
    while run.child.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "the run did not end");
        std::thread::sleep(Duration::from_millis(20));
    }
    for mark in marks {
        assert!(mark.exists(), "{} was not ended", mark.display());
    }
    run.check_end(143);
}

/// Without the list of processes, the run cannot say that no browser is left.
#[test]
fn a_ps_that_fails_is_reported() {
    let programs = Programs::new("no-ps", &[("ps", "#!/bin/sh\nexit 1\n")]);
    let mut run = Run::start_with(programs.run_program(), "no-ps", CHROME, JET_BRIDGE, "smoke");
    run.wait_for("browser ");
    kill("TERM", run.child.id());
    // Wait for the end first, with a limit. The browser is left and holds stderr
    // open, so read only once: what the run wrote is there, and it is short.
    let deadline = Instant::now() + LIMIT;
    while run.child.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "the run did not end");
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut buffer = [0; 4096];
    let count = run.child.stderr.take().unwrap().read(&mut buffer).unwrap();
    let errors = String::from_utf8_lossy(&buffer[..count]);
    assert!(errors.contains(" is left: ps failed"), "{errors}");
    assert!(our_folder(&run.home.join("tmp")).is_dir());
}

/// `jet_bridge` has not given the browser to the run yet.
fn stopped_while_it_starts(name: &str, signal: &str, code: i32) {
    let run = Run::start(name, CHROME, JET_BRIDGE, "smoke");
    run.wait_for("browser ");
    run.stop(signal, code);
}

/// The browser belongs to the `jet-bridge` program.
fn stopped_with_jet_bridge(name: &str, signal: &str, code: i32) {
    let run = Run::start(name, CHROME, JET_BRIDGE, "bridge-web");
    run.wait_for("browser ");
    run.wait_for("asked");
    run.stop(signal, code);
}

#[test]
fn sigterm_while_the_browser_runs() {
    stopped_while_it_runs("run-term", CHROME, "TERM", 143);
}

#[test]
fn sigint_while_the_browser_runs() {
    stopped_while_it_runs("run-int", CHROME, "INT", 130);
}

#[test]
fn a_browser_that_ignores_sigterm_ends_too() {
    stopped_while_it_runs("stubborn", STUBBORN_CHROME, "TERM", 143);
}

/// As with `2>&1 | tee log`, where Ctrl-C ends `tee` too.
#[test]
fn a_closed_stderr_does_not_change_the_code() {
    let mut run = Run::start("stderr", CHROME, JET_BRIDGE, "smoke");
    run.wait_for("browser ");
    drop(run.child.stderr.take());
    run.stop("TERM", 143);
}

#[test]
fn sighup_while_the_browser_runs() {
    stopped_while_it_runs("run-hup", CHROME, "HUP", 129);
}

#[test]
fn sighup_while_the_browser_starts() {
    stopped_while_it_starts("start-hup", "HUP", 129);
}

#[test]
fn sighup_with_the_browser_of_jet_bridge() {
    stopped_with_jet_bridge("bridge-hup", "HUP", 129);
}

/// The browser ignores the signal that it gets from the terminal itself.
#[test]
fn a_terminal_that_closes() {
    let mut run = Run::start_in_terminal("terminal", STUBBORN_CHROME, JET_BRIDGE, "smoke");
    run.wait_for("browser ");
    drop(run.child.stdin.take());
    run.check_end(0);
    let mut output = String::new();
    let mut stdout = run.child.stdout.take().unwrap();
    stdout.read_to_string(&mut output).unwrap();
    assert!(output.ends_with("\nended with 129\n"), "{output}");
}

#[test]
fn sigterm_while_the_browser_starts() {
    stopped_while_it_starts("start-term", "TERM", 143);
}

#[test]
fn sigint_while_the_browser_starts() {
    stopped_while_it_starts("start-int", "INT", 130);
}

#[test]
fn sigterm_after_the_browser_answered_once() {
    let run = Run::start("connect-term", CHROME, JET_BRIDGE, "smoke");
    let _open = serve(&run.wait_for("browser "), &[]);
    run.stop("TERM", 143);
}

#[test]
fn sigterm_with_the_browser_of_jet_bridge() {
    stopped_with_jet_bridge("bridge-term", "TERM", 143);
}

#[test]
fn sigint_with_the_browser_of_jet_bridge() {
    stopped_with_jet_bridge("bridge-int", "INT", 130);
}

#[test]
fn sigterm_while_jet_bridge_starts_the_browser() {
    let run = Run::start("bridge-start", CHROME, SLOW_JET_BRIDGE, "bridge-web");
    run.wait_for("browser ");
    run.stop("TERM", 143);
}

/// The answers of a browser that opens no page, so the suite fails.
fn no_page() -> [(&'static str, Value); 4] {
    [
        (
            "Target.createBrowserContext",
            json!({"browserContextId": "context"}),
        ),
        ("Browser.getVersion", json!({"product": "Stand-in"})),
        ("Target.createTarget", json!({})),
        ("Browser.close", json!({})),
    ]
}

/// A run that ends by itself leaves nothing either, and has the usual code.
#[test]
fn a_run_that_fails_leaves_no_folder() {
    let mut run = Run::start("fails", CHROME, JET_BRIDGE, "smoke");
    let _open = serve(&run.wait_for("browser "), &no_page());
    run.check_end(1);
}

/// A write to a closed output fails, as after a hangup. The run writes its
/// result there, and that must not change the end of the run.
#[test]
fn a_closed_output_does_not_change_the_end() {
    let mut run = Run::start("output", CHROME, JET_BRIDGE, "smoke");
    let browser = run.wait_for("browser ");
    drop(run.child.stdout.take());
    drop(run.child.stderr.take());
    let _open = serve(&browser, &no_page());
    run.check_end(1);
}

/// Another browser of the same program, with another profile folder whose name
/// starts with that of the run's folder for temporary files.
#[test]
fn a_browser_that_the_run_did_not_start_stays() {
    let run = Run::start("other", CHROME, JET_BRIDGE, "bridge-web");
    run.wait_for("browser ");
    run.wait_for("asked");
    let folder = our_folder(&run.home.join("tmp"));
    let mut other = Other(
        Command::new("/bin/sh")
            .args(["-c", CHROME, "chrome"])
            .arg(format!("--user-data-dir={}-other", folder.display()))
            .env("STAND_IN_LOG", "/dev/null")
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    run.stop("TERM", 143);
    assert_eq!(
        other.0.try_wait().unwrap(),
        None,
        "the other browser was closed"
    );
}

/// A browser of this test. It ends with the test, also when that fails.
struct Other(Child);

impl Drop for Other {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The one folder that the run made.
fn our_folder(tmp: &Path) -> PathBuf {
    let mut folders = std::fs::read_dir(tmp).unwrap();
    folders.next().expect("no folder").unwrap().path()
}
