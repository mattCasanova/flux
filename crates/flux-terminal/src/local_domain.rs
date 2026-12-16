//! The local machine as a [`Domain`] — spawns the user's shell in a
//! PTY via `PtyManager`, with the environment the shell-integration
//! bootstrap needs (ZDOTDIR redirection etc.) applied to every pane.

use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::domain::{Domain, DomainId, Pty, SpawnSpec};
use crate::pty::{Launch, PtyManager, WakeCallback};

/// The local machine: each pane is a PTY here, running the user's
/// shell unless its spec names a command.
#[derive(Debug)]
pub struct LocalDomain {
    id: DomainId,
    shell: PathBuf,
    /// Extra environment for every spawned pane (e.g. the ZDOTDIR
    /// bootstrap that loads shell integration invisibly).
    extra_env: Vec<(String, String)>,
    /// The shell has no integration: it marks no prompt.
    plain_shell: bool,
    /// The shell is started as a login shell.
    login_shell: bool,
}

impl LocalDomain {
    /// A local domain. `shell` is the path of the shell to run in a
    /// pane whose spec names no command; `extra_env` is added to
    /// every pane's environment.
    #[must_use]
    pub const fn new(id: DomainId, shell: PathBuf, extra_env: Vec<(String, String)>) -> Self {
        Self {
            id,
            shell,
            extra_env,
            plain_shell: false,
            login_shell: false,
        }
    }

    /// The same domain, for a shell Flux has no integration for
    /// (`plain`): its panes are plain terminals.
    #[must_use]
    pub const fn with_plain_shell(mut self, plain: bool) -> Self {
        self.plain_shell = plain;
        self
    }

    /// The same domain, with its shell started as a login shell
    /// (`login`) or not. A login shell reads its login files:
    /// `.zprofile` and `.zlogin` for zsh, `.bash_profile` for bash.
    /// A command a pane's spec names in place of the shell is never
    /// one.
    #[must_use]
    pub const fn with_login_shell(mut self, login: bool) -> Self {
        self.login_shell = login;
        self
    }
}

impl Domain for LocalDomain {
    fn spawn_pane(
        &self,
        spec: &SpawnSpec,
        cols: u16,
        rows: u16,
        wake: WakeCallback,
    ) -> Result<Box<dyn Pty + Send>> {
        let (program, args, login): (&std::ffi::OsStr, &[String], bool) = match &spec.command {
            None => (self.shell.as_os_str(), &[], self.login_shell),
            Some(command) => {
                let (program, args) = command
                    .split_first()
                    .context("asked to run an empty command")?;
                (program.as_ref(), args, false)
            }
        };
        // The domain's environment first, then the pane's own on top.
        let env: Vec<(String, String)> = self.extra_env.iter().chain(&spec.env).cloned().collect();
        let launch = Launch {
            program,
            args,
            cwd: spec.cwd.as_deref(),
            env: &env,
            login,
        };
        let pty = PtyManager::spawn(&launch, cols, rows, wake)?;
        Ok(Box::new(pty))
    }

    fn id(&self) -> DomainId {
        self.id
    }

    fn name(&self) -> &'static str {
        "local"
    }

    fn shell_marks_prompts(&self) -> bool {
        !self.plain_shell
    }
}

#[cfg(test)]
#[cfg(unix)]
pub(crate) mod tests {
    use super::*;
    use crate::pty::PtyEvent;
    use std::time::{Duration, Instant};

    /// The domain runs a shell that marks its prompts unless it is
    /// told the shell is a plain one.
    #[test]
    fn a_domain_told_its_shell_is_plain_says_it_marks_no_prompt() {
        assert!(domain(&[]).shell_marks_prompts());
        assert!(domain(&[]).with_plain_shell(false).shell_marks_prompts());
        assert!(!domain(&[]).with_plain_shell(true).shell_marks_prompts());
    }

    fn domain(env: &[(&str, &str)]) -> LocalDomain {
        let env = env
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        LocalDomain::new(0, PathBuf::from("/bin/sh"), env)
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "the result goes straight into `SpawnSpec::command`, which is an `Option`"
    )]
    fn sh(script: &str) -> Option<Vec<String>> {
        Some(vec!["/bin/sh".into(), "-c".into(), script.into()])
    }

    /// False (after saying so) where no PTY can be opened at all, as
    /// in a sandbox. Asked before spawning, so that a spawn that fails
    /// for any other reason fails the test instead of skipping it.
    pub(crate) fn pty_available() -> bool {
        let size = portable_pty::PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        };
        match portable_pty::native_pty_system().openpty(size) {
            Ok(_) => true,
            Err(e) => {
                eprintln!("SKIPPED: no PTY available here ({e:#})");
                false
            }
        }
    }

    /// Run `spec` to its end and return what it printed. `None` where
    /// no PTY can be opened.
    fn output_of(domain: &LocalDomain, spec: &SpawnSpec) -> Option<String> {
        if !pty_available() {
            return None;
        }
        let pty = domain
            .spawn_pane(spec, 80, 24, Box::new(|| {}))
            .expect("a PTY is available, so the spawn must work");
        let start = Instant::now();
        let mut seen = String::new();
        loop {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "the command never ended; saw {seen:?}"
            );
            for event in pty.read_events() {
                match event {
                    PtyEvent::Output(bytes) => seen.push_str(&String::from_utf8_lossy(&bytes)),
                    PtyEvent::Exited => return Some(seen),
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_pane_starts_in_the_folder_it_was_given() {
        let dir = std::env::temp_dir().join(format!("flux-spawn-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // The temp folder is a symlink on macOS; `pwd -P` prints the real one.
        let dir = dir.canonicalize().unwrap();
        let spec = SpawnSpec {
            command: sh("pwd -P"),
            cwd: Some(dir.clone()),
            ..SpawnSpec::default()
        };
        let Some(seen) = output_of(&domain(&[]), &spec) else {
            return;
        };
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(seen.trim(), dir.to_str().unwrap());
    }

    /// The path every pane takes today: no command, so the domain's
    /// own shell, which stays until told to go.
    #[test]
    fn the_default_spec_runs_the_domains_shell() {
        if !pty_available() {
            return;
        }
        let mut pty = domain(&[])
            .spawn_pane(&SpawnSpec::default(), 80, 24, Box::new(|| {}))
            .expect("a PTY is available, so the spawn must work");
        pty.write(b"echo SHELL''HERE; exit\n").unwrap();
        let start = Instant::now();
        let mut seen = String::new();
        'run: loop {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "the shell never left; saw {seen:?}"
            );
            for event in pty.read_events() {
                match event {
                    PtyEvent::Output(bytes) => seen.push_str(&String::from_utf8_lossy(&bytes)),
                    PtyEvent::Exited => break 'run,
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(seen.contains("SHELLHERE"), "{seen:?}");
    }

    /// A missing folder is refused. (Left alone, the PTY library
    /// starts the shell in the home folder and says nothing.)
    #[test]
    fn a_folder_that_is_not_there_is_an_error() {
        let missing = PathBuf::from("/no/such/flux/folder");
        let spec = SpawnSpec {
            cwd: Some(missing),
            ..SpawnSpec::default()
        };
        let Err(e) = domain(&[]).spawn_pane(&spec, 80, 24, Box::new(|| {})) else {
            panic!("spawned in a folder that does not exist");
        };
        assert!(format!("{e:#}").contains("/no/such/flux/folder"), "{e:#}");
    }

    #[test]
    fn an_empty_command_is_an_error() {
        let spec = SpawnSpec {
            command: Some(Vec::new()),
            ..SpawnSpec::default()
        };
        let Err(e) = domain(&[]).spawn_pane(&spec, 80, 24, Box::new(|| {})) else {
            panic!("ran an empty command");
        };
        assert!(format!("{e:#}").contains("empty command"), "{e:#}");
    }

    /// The command runs in place of the shell, with its arguments
    /// kept apart (a space inside one stays inside it).
    #[test]
    fn a_command_runs_in_place_of_the_shell() {
        let spec = SpawnSpec {
            command: Some(vec![
                "/bin/sh".into(),
                "-c".into(),
                "echo \"$#:$1\"".into(),
                "sh".into(),
                "two words".into(),
            ]),
            ..SpawnSpec::default()
        };
        let Some(seen) = output_of(&domain(&[]), &spec) else {
            return;
        };
        assert_eq!(seen.trim(), "1:two words");
    }

    /// Only the domain's own shell is ever a login shell: a command
    /// run in its place is started under its own path, in a domain
    /// of login shells too.
    #[test]
    fn a_command_in_place_of_the_shell_is_never_a_login_shell() {
        let spec = SpawnSpec {
            command: sh("echo \"<$0>\""),
            ..SpawnSpec::default()
        };
        let Some(seen) = output_of(&domain(&[]).with_login_shell(true), &spec) else {
            return;
        };
        assert_eq!(seen.trim(), "</bin/sh>");
    }

    #[test]
    fn the_panes_environment_is_set_over_the_domains() {
        let spec = SpawnSpec {
            command: sh("echo $FLUX_A-$FLUX_B-$FLUX_C"),
            env: vec![
                ("FLUX_B".into(), "pane".into()),
                ("FLUX_C".into(), "pane".into()),
            ],
            ..SpawnSpec::default()
        };
        let both = domain(&[("FLUX_A", "domain"), ("FLUX_B", "domain")]);
        let Some(seen) = output_of(&both, &spec) else {
            return;
        };
        assert_eq!(seen.trim(), "domain-pane-pane");
    }
}
