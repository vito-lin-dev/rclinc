//! Starting the daemon at login: what has to be written and run for that.
//!
//! Everything here only describes the steps, for every system on every system, so
//! that all of it can be tested anywhere. Nothing needs administrator rights, and the
//! daemon always runs in the session of the user, because the clipboard belongs to it.

use std::{
    fmt,
    path::{Path, PathBuf},
};

use thiserror::Error;

/// Name of the agent for launchd.
const LABEL: &str = "local.rclinc.daemon";

/// Name of the unit for systemd.
const UNIT: &str = "rclinc.service";

/// Where Windows keeps the programs it starts when the current user logs on.
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

/// Name of our value there.
const RUN_VALUE: &str = "rclinc";

/// Windows ignores longer entries.
const MAX_RUN_COMMAND: usize = 260;

/// The program next to `rclinc.exe` that starts the daemon without a window.
const LAUNCHER: &str = "rclinc-background.exe";

/// The log of a daemon that was started as a service, in the data directory.
pub const LOG_FILE: &str = "daemon.log";

/// What starts programs at login.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Manager {
    /// macOS.
    Launchd {
        /// The number of the user, as `id -u` prints it.
        user: String,
    },
    /// Linux.
    Systemd,
    /// Windows: the key `Run` in the registry.
    RunKey,
}

/// Everything the steps depend on. All paths are absolute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    /// What starts the daemon.
    pub manager: Manager,
    /// The program `rclinc`.
    pub program: PathBuf,
    /// The data directory of the daemon.
    pub data_dir: PathBuf,
    /// Home directory of the user.
    pub home: PathBuf,
    /// Directory for the settings of programs, `~/.config` on Linux.
    pub config_dir: PathBuf,
}

/// A program with its arguments. No shell is involved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandLine {
    /// Name or path of the program.
    pub program: String,
    /// Its arguments.
    pub arguments: Vec<String>,
}

/// One thing to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Create this file, and the directory for it if necessary.
    Write {
        /// Where.
        path: PathBuf,
        /// The content.
        content: String,
    },
    /// Remove this file.
    Remove(PathBuf),
    /// Run this and wait for it. It must succeed.
    Run(CommandLine),
    /// The same, but it does not matter whether it succeeds.
    Try(CommandLine),
    /// Start this and leave it running.
    Start(CommandLine),
    /// Ask the daemon to end.
    StopDaemon,
}

/// How to find out whether the service exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    /// This file exists.
    File(PathBuf),
    /// The registry of Windows has a value with this name below this key.
    Value(&'static str, &'static str),
}

/// Why there is no way to do it.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ServiceError {
    /// A path cannot be written into the settings.
    #[error("{0:?} contains characters that cannot be used here")]
    Unusable(PathBuf),
    /// The command line would be ignored.
    #[error(
        "the command would be longer than the {MAX_RUN_COMMAND} characters Windows accepts; \
         use shorter directories for the program and the data"
    )]
    TooLong,
}

impl Service {
    /// What to do to start the daemon now and at every login.
    pub fn install(&self) -> Result<Vec<Step>, ServiceError> {
        let content = self.definition()?;
        Ok(match &self.manager {
            Manager::Launchd { user } => {
                let path = self.agent();
                let arguments = ["bootstrap", &format!("gui/{user}"), text(&path)?];
                let load = command("launchctl", &arguments);
                vec![Step::Write { path, content }, Step::Run(load)]
            }
            Manager::Systemd => vec![
                Step::Write {
                    path: self.unit(),
                    content,
                },
                Step::Run(command("systemctl", &["--user", "daemon-reload"])),
                Step::Run(command("systemctl", &["--user", "enable", "--now", UNIT])),
            ],
            Manager::RunKey => {
                let value = ["/v", RUN_VALUE, "/t", "REG_SZ", "/d", &content, "/f"];
                let start = CommandLine {
                    program: text(&self.launcher())?.to_owned(),
                    arguments: vec![text(&self.data_dir)?.to_owned()],
                };
                vec![
                    Step::Run(command("reg", &[&["add", RUN_KEY][..], &value].concat())),
                    Step::Start(start),
                ]
            }
        })
    }

    /// What to do to stop the daemon and not start it any more.
    pub fn uninstall(&self) -> Vec<Step> {
        match &self.manager {
            Manager::Launchd { user } => {
                let service = format!("gui/{user}/{LABEL}");
                vec![
                    // Fails if it is not loaded, for example after it was stopped by hand.
                    Step::Try(command("launchctl", &["bootout", &service])),
                    Step::Remove(self.agent()),
                ]
            }
            // Without a session, for example after `su`, systemctl fails, but then there is
            // nothing to stop either. The files have to go in any case.
            Manager::Systemd => vec![
                Step::Try(command("systemctl", &["--user", "disable", "--now", UNIT])),
                Step::Remove(self.unit()),
                Step::Remove(self.link()),
                Step::Try(command("systemctl", &["--user", "daemon-reload"])),
            ],
            Manager::RunKey => vec![
                Step::Run(command("reg", &["delete", RUN_KEY, "/v", RUN_VALUE, "/f"])),
                Step::StopDaemon,
            ],
        }
    }

    /// What to do to stop the daemon of a service that stays set up. Afterwards, a daemon
    /// may still have to be asked to end.
    pub fn stop(&self) -> Vec<Step> {
        match &self.manager {
            Manager::Launchd { user } => {
                let service = format!("gui/{user}/{LABEL}");
                vec![Step::Try(command("launchctl", &["bootout", &service]))]
            }
            Manager::Systemd => vec![Step::Try(command("systemctl", &["--user", "stop", UNIT]))],
            // The launcher ends together with a daemon that ends regularly.
            Manager::RunKey => vec![Step::StopDaemon],
        }
    }

    /// What to do to start it again in the way it was set up, which may differ from what
    /// [`Self::install`] would do. `definition` is the same as for [`Self::is_ours`].
    pub fn start(&self, definition: &str) -> Result<Vec<Step>, ServiceError> {
        Ok(match &self.manager {
            Manager::Launchd { user } => {
                let path = self.agent();
                let arguments = ["bootstrap", &format!("gui/{user}"), text(&path)?];
                vec![Step::Run(command("launchctl", &arguments))]
            }
            Manager::Systemd => vec![Step::Run(command("systemctl", &["--user", "start", UNIT]))],
            Manager::RunKey => {
                let mut quoted = definition.split('"').skip(1);
                let program = match quoted.next() {
                    Some(program) if is_exact(definition) => program.to_owned(),
                    _ => text(&self.launcher())?.to_owned(),
                };
                vec![Step::Start(CommandLine {
                    program,
                    arguments: vec![text(&self.data_dir)?.to_owned()],
                })]
            }
        })
    }

    /// How to find out whether it is installed. This also finds what somebody set up by
    /// hand with the templates in `packaging/`, which have the same names.
    pub fn installed(&self) -> Check {
        match &self.manager {
            Manager::Launchd { .. } => Check::File(self.agent()),
            Manager::Systemd => Check::File(self.unit()),
            Manager::RunKey => Check::Value(RUN_KEY, RUN_VALUE),
        }
    }

    /// Whether the definition that is installed starts the daemon for our data directory.
    /// `definition` is the content of the file, or the value in the registry. Nothing if
    /// that cannot be told, as for many that were written by hand.
    pub fn is_ours(&self, definition: &str) -> Option<bool> {
        let named = |ours: Result<String, ServiceError>| {
            Some(ours.is_ok_and(|ours| definition.contains(&ours)))
        };
        let data_dir = &self.data_dir;
        match self.manager {
            Manager::Launchd { .. } if definition.contains("<string>--data-dir</string>") => {
                named(in_xml(data_dir).map(|path| format!("<string>{path}</string>")))
            }
            // Those by hand may use abbreviations such as `%h`.
            Manager::Systemd if definition.contains("--data-dir \"/") => {
                named(in_unit_quotes(data_dir).map(|path| format!("--data-dir \"{path}\"")))
            }
            Manager::RunKey if is_exact(definition) && definition.matches('"').count() == 4 => {
                let path = data_dir.to_str()?.trim_end_matches('\\');
                let ours = format!("\" \"{path}\"").to_lowercase();
                Some(definition.to_lowercase().contains(&ours))
            }
            _ => None,
        }
    }

    /// Which `rclinc` the definition starts. Nothing if that cannot be told, as for some that
    /// were written by hand. `definition` is the same as for [`Self::is_ours`].
    pub fn program_in(&self, definition: &str) -> Option<PathBuf> {
        if !is_exact(definition) {
            return None;
        }
        match self.manager {
            Manager::Launchd { .. } => {
                let (_, arguments) = definition.split_once("<key>ProgramArguments</key>")?;
                let (_, program) = arguments.split_once("<string>")?;
                let (program, _) = program.split_once("</string>")?;
                let program = program.replace("&lt;", "<").replace("&gt;", ">");
                Some(program.replace("&amp;", "&").into())
            }
            Manager::Systemd => {
                let mut lines = definition.lines();
                let line = lines.find_map(|line| line.trim_start().strip_prefix("ExecStart="))?;
                from_unit(line.trim_start(), &self.home)
            }
            Manager::RunKey => {
                // The launcher, with the program next to it.
                let launcher = definition.split('"').nth(1)?;
                let directory = launcher.len().checked_sub(LAUNCHER.len())?;
                let name = launcher.get(directory..)?;
                name.eq_ignore_ascii_case(LAUNCHER)
                    .then(|| format!("{}rclinc.exe", &launcher[..directory]).into())
            }
        }
    }

    /// Whether to stop and start the service for work on our data directory, also if
    /// [`Self::is_ours`] cannot tell. `is_default` says whether a daemon uses this directory
    /// unless it is told otherwise, `is_running` whether one runs there now.
    ///
    /// Stopping the service of another directory would be worse than overlooking ours, whose
    /// daemon ends when it is asked. On Windows, only the daemon of our directory is stopped
    /// and started anyway.
    pub fn is_probably_ours(&self, definition: &str, is_default: bool, is_running: bool) -> bool {
        let is_harmless = match self.manager {
            Manager::RunKey => is_running,
            _ => is_default && !definition.contains("--data-dir"),
        };
        self.is_ours(definition).unwrap_or(is_harmless)
    }

    /// Succeeds as long as the manager knows the service. Only launchd needs time to
    /// forget it, and refuses to load it again before that.
    pub fn loaded(&self) -> Option<CommandLine> {
        let Manager::Launchd { user } = &self.manager else {
            return None;
        };
        let service = format!("gui/{user}/{LABEL}");
        Some(command("launchctl", &["print", &service]))
    }

    /// Succeeds if the desktop tells the manager when the user logs in, which not every
    /// desktop on Linux does.
    pub fn session(&self) -> Option<CommandLine> {
        let arguments = ["--user", "is-active", "graphical-session.target"];
        (self.manager == Manager::Systemd).then(|| command("systemctl", &arguments))
    }

    /// Where the settings are, for people.
    pub fn location(&self) -> String {
        match &self.manager {
            Manager::Launchd { .. } => self.agent().display().to_string(),
            Manager::Systemd => self.unit().display().to_string(),
            Manager::RunKey => format!("{RUN_KEY}, value {RUN_VALUE}"),
        }
    }

    /// Where the log of the daemon is.
    pub fn log(&self) -> PathBuf {
        self.below(&self.data_dir, &[LOG_FILE])
    }

    /// Another program that has to exist next to `rclinc`.
    pub fn companion(&self) -> Option<PathBuf> {
        (self.manager == Manager::RunKey).then(|| self.launcher())
    }

    /// A path on the system of the manager, which in tests is not the present one.
    fn below(&self, directory: &Path, names: &[&str]) -> PathBuf {
        let mut path = directory.as_os_str().to_owned();
        for name in names {
            path.push(match self.manager {
                Manager::RunKey => r"\",
                _ => "/",
            });
            path.push(name);
        }
        path.into()
    }

    fn agent(&self) -> PathBuf {
        let file = format!("{LABEL}.plist");
        self.below(&self.home, &["Library", "LaunchAgents", &file])
    }

    fn unit(&self) -> PathBuf {
        self.below(&self.config_dir, &["systemd", "user", UNIT])
    }

    /// What `systemctl enable` creates.
    fn link(&self) -> PathBuf {
        let wants = "graphical-session.target.wants";
        self.below(&self.config_dir, &["systemd", "user", wants, UNIT])
    }

    fn launcher(&self) -> PathBuf {
        self.program.with_file_name(LAUNCHER)
    }

    /// The content of the file or registry value.
    fn definition(&self) -> Result<String, ServiceError> {
        let (program, data_dir, log) = (&self.program, &self.data_dir, self.log());
        match self.manager {
            Manager::Launchd { .. } => Ok(include_str!("service/agent.plist")
                .replace("{program}", &in_xml(program)?)
                .replace("{data_dir}", &in_xml(data_dir)?)
                .replace("{log}", &in_xml(&log)?)),
            Manager::Systemd => Ok(include_str!("service/unit.service")
                .replace("{program}", &in_unit_quotes(program)?)
                .replace("{data_dir}", &in_unit_quotes(data_dir)?)
                .replace("{log}", &text(&log)?.replace('%', "%%"))),
            Manager::RunKey => {
                let (launcher, data_dir) = (self.launcher(), text(data_dir)?);
                // Neither can contain quotes. A backslash at the end would escape ours.
                let data_dir = data_dir.trim_end_matches('\\');
                let line = format!("\"{}\" \"{data_dir}\"", text(&launcher)?);
                if line.contains('\0') || line.matches('"').count() != 4 {
                    return Err(ServiceError::Unusable(self.data_dir.clone()));
                }
                if line.encode_utf16().count() > MAX_RUN_COMMAND {
                    return Err(ServiceError::TooLong);
                }
                Ok(line)
            }
        }
    }
}

fn command(program: &str, arguments: &[&str]) -> CommandLine {
    CommandLine {
        program: program.to_owned(),
        arguments: arguments.iter().map(|&text| text.to_owned()).collect(),
    }
}

/// The path as text, if it can be part of a line.
fn text(path: &Path) -> Result<&str, ServiceError> {
    path.to_str()
        .filter(|text| !text.chars().any(char::is_control))
        .ok_or_else(|| ServiceError::Unusable(path.to_owned()))
}

fn in_xml(path: &Path) -> Result<String, ServiceError> {
    let text = text(path)?.replace('&', "&amp;");
    Ok(text.replace('<', "&lt;").replace('>', "&gt;"))
}

/// Between double quotes in a command line of systemd, where `%` and `$` are special.
fn in_unit_quotes(path: &Path) -> Result<String, ServiceError> {
    let text = text(path)?.replace('\\', r"\\").replace('"', "\\\"");
    Ok(text.replace('%', "%%").replace('$', "$$"))
}

/// The first word of a command line of systemd, the opposite of [`in_unit_quotes`]. Nothing
/// if it contains something that only systemd understands.
fn from_unit(line: &str, home: &Path) -> Option<PathBuf> {
    let (is_quoted, line) = match line.strip_prefix('"') {
        Some(rest) => (true, rest),
        None => (false, line),
    };
    let mut program = String::new();
    let mut letters = line.chars();
    loop {
        match letters.next() {
            Some('"') if is_quoted => break,
            None if is_quoted => return None,
            None => break,
            Some(letter) if !is_quoted && letter.is_whitespace() => break,
            Some('\\') => match letters.next()? {
                letter @ ('\\' | '"') => program.push(letter),
                _ => return None,
            },
            Some('%') => match letters.next()? {
                '%' => program.push('%'),
                'h' => program.push_str(home.to_str()?),
                _ => return None,
            },
            Some('$') if letters.next()? == '$' => program.push('$'),
            Some('$') => return None,
            Some(letter) => program.push(letter),
        }
    }
    // Others have a special sign in front, or are looked for in the usual directories.
    program.starts_with('/').then(|| program.into())
}

impl fmt::Display for CommandLine {
    /// For people. The quotes only show where an argument begins and ends.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words = std::iter::once(&self.program).chain(&self.arguments);
        for (index, word) in words.enumerate() {
            if index > 0 {
                f.write_str(" ")?;
            }
            if word.is_empty() || word.contains(|c: char| c.is_whitespace() || c == '"') {
                write!(f, "'{word}'")?;
            } else {
                f.write_str(word)?;
            }
        }
        Ok(())
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Write { path, content } => {
                writeln!(f, "write {}:", path.display())?;
                for line in content.lines() {
                    writeln!(f, "    {line}")?;
                }
                Ok(())
            }
            Self::Remove(path) => writeln!(f, "remove {}", path.display()),
            Self::Run(command) | Self::Try(command) => writeln!(f, "run {command}"),
            Self::Start(command) => writeln!(f, "start {command}"),
            Self::StopDaemon => writeln!(f, "ask the daemon to stop"),
        }
    }
}

/// The path under which `program` will still be there after an update.
///
/// Homebrew installs every version into a directory of its own, `Cellar/<name>/<version>`,
/// and `opt/<name>` leads to the current one.
pub fn lasting_path(program: &Path) -> PathBuf {
    let parts: Vec<_> = program.components().collect();
    let cellar = parts.iter().rposition(|part| part.as_os_str() == "Cellar");
    match cellar {
        Some(at) if parts.len() > at + 3 => {
            let (prefix, name, rest) = (&parts[..at], &parts[at + 1], &parts[at + 3..]);
            let prefix: PathBuf = prefix.iter().collect();
            let rest: PathBuf = rest.iter().collect();
            prefix.join("opt").join(name).join(rest)
        }
        _ => program.to_owned(),
    }
}

/// Whether `program` lies where cargo puts what it builds, and where the next build or
/// `cargo clean` replaces or removes it.
pub fn is_build_output(program: &Path) -> bool {
    let mut parents = program.ancestors().skip(1);
    let is = |path: Option<&Path>, names: &[&str]| {
        let name = path.and_then(Path::file_name);
        name.is_some_and(|name| names.iter().any(|expected| name == *expected))
    };
    let profile = parents.next();
    // `target/release`, or `target/<system>/release`.
    is(profile, &["debug", "release"])
        && (is(parents.next(), &["target"]) || is(parents.next(), &["target"]))
}

/// Whether nothing of a definition was lost when it was read.
fn is_exact(definition: &str) -> bool {
    !definition.contains(char::REPLACEMENT_CHARACTER)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(manager: Manager, program: &str, data_dir: &str) -> Service {
        Service {
            manager,
            program: program.into(),
            data_dir: data_dir.into(),
            home: "/home/someone".into(),
            config_dir: "/home/someone/.config".into(),
        }
    }

    fn launchd() -> Manager {
        Manager::Launchd {
            user: "501".to_owned(),
        }
    }

    fn run(line: &str) -> Step {
        let words: Vec<_> = line.split(' ').collect();
        Step::Run(command(words[0], &words[1..]))
    }

    fn written(service: &Service) -> String {
        match &service.install().unwrap()[0] {
            Step::Write { content, .. } => content.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn macos_gets_an_agent() {
        let service = service(launchd(), "/usr/local/bin/rclinc", "/data");
        let path = PathBuf::from("/home/someone/Library/LaunchAgents/local.rclinc.daemon.plist");
        let content = written(&service);
        for part in [
            "<string>/usr/local/bin/rclinc</string>",
            "<string>/data</string>",
            "<string>local.rclinc.daemon</string>",
            "<string>Aqua</string>",
        ] {
            assert!(content.contains(part), "{part}: {content}");
        }
        let load = format!("launchctl bootstrap gui/501 {}", path.display());
        let expected = [
            Step::Write {
                path: path.clone(),
                content,
            },
            run(&load),
        ];
        assert_eq!(service.install().unwrap(), expected);
        let unload = command("launchctl", &["bootout", "gui/501/local.rclinc.daemon"]);
        let expected = [Step::Try(unload), Step::Remove(path.clone())];
        assert_eq!(service.uninstall(), expected);
        assert_eq!(service.installed(), Check::File(path));
    }

    #[test]
    fn linux_gets_a_unit() {
        let service = service(Manager::Systemd, "/usr/bin/rclinc", "/data");
        let path = PathBuf::from("/home/someone/.config/systemd/user/rclinc.service");
        let content = written(&service);
        let start = "\nExecStart=\"/usr/bin/rclinc\" --data-dir \"/data\" daemon\n";
        assert!(content.contains(start), "{content}");
        let log = service.log();
        assert!(content.contains(&format!("\nStandardError=append:{}\n", log.display())));
        let expected = [
            Step::Write {
                path: path.clone(),
                content,
            },
            run("systemctl --user daemon-reload"),
            run("systemctl --user enable --now rclinc.service"),
        ];
        assert_eq!(service.install().unwrap(), expected);
        // Nothing before the last step may keep the files from being removed.
        let link = path.with_file_name("graphical-session.target.wants");
        let attempt = |arguments: &[&str]| Step::Try(command("systemctl", arguments));
        let expected = [
            attempt(&["--user", "disable", "--now", "rclinc.service"]),
            Step::Remove(path.clone()),
            Step::Remove(PathBuf::from(format!("{}/rclinc.service", link.display()))),
            attempt(&["--user", "daemon-reload"]),
        ];
        assert_eq!(service.uninstall(), expected);
        let content = written(&service);
        assert!(content.contains("\nWantedBy=graphical-session.target\n"));
        assert_eq!(service.installed(), Check::File(path));
    }

    #[test]
    fn windows_gets_an_entry_in_the_registry() {
        let service = service(Manager::RunKey, "/programs/rclinc.exe", "/data");
        let launcher = service.program.with_file_name("rclinc-background.exe");
        let launcher = launcher.to_str().unwrap();
        let value = format!("\"{launcher}\" \"/data\"");
        let add = ["add", RUN_KEY, "/v", "rclinc", "/t", "REG_SZ", "/d"];
        let add = [&add[..], &[&value, "/f"]].concat();
        let expected = [
            Step::Run(command("reg", &add)),
            Step::Start(command(launcher, &["/data"])),
        ];
        assert_eq!(service.install().unwrap(), expected);
        let delete = ["delete", RUN_KEY, "/v", "rclinc", "/f"];
        let expected = [Step::Run(command("reg", &delete)), Step::StopDaemon];
        assert_eq!(service.uninstall(), expected);
        assert!(service.companion().is_some());
    }

    #[test]
    fn a_service_with_letters_of_any_language_is_recognised() {
        let windows = service(
            Manager::RunKey,
            "C:/rclinc.exe",
            r"C:\Users\王小明 Ü\rclinc",
        );
        let value =
            "\"C:\\Users\\王小明 Ü\\rclinc-background.exe\" \"c:\\users\\王小明 ü\\rclinc\"";
        assert_eq!(windows.is_ours(value), Some(true));
        assert_eq!(windows.is_ours(&value.replace('小', "大")), Some(false));
        let program = "C:\\Users\\王小明 Ü\\rclinc-background.exe";
        let start = command(program, &[r"C:\Users\王小明 Ü\rclinc"]);
        assert_eq!(windows.start(value).unwrap(), [Step::Start(start)]);
    }

    #[test]
    fn a_service_for_another_data_directory_is_recognised() {
        for manager in [launchd(), Manager::Systemd, Manager::RunKey] {
            let service = |data_dir| service(manager.clone(), "/bin/rclinc", data_dir);
            let (ours, other) = (service("/data/a & b"), service("/data"));
            for (service, installed, expected) in [
                (&ours, &ours, true),
                (&other, &other, true),
                (&ours, &other, false),
                (&other, &ours, false),
            ] {
                let definition = installed.definition().unwrap();
                assert_eq!(service.is_ours(&definition), Some(expected), "{definition}");
            }
            assert_eq!(ours.is_ours("made by hand"), None);
        }
        let windows = service(Manager::RunKey, "C:/rclinc.exe", r"D:\Clip");
        let printed = "\r\nHKEY_CURRENT_USER\\Software\r\n    rclinc    REG_SZ    \
                       \"C:\\rclinc-background.exe\" \"d:\\clip\"\r\n\r\n";
        assert_eq!(windows.is_ours(printed), Some(true));
        let by_hand = service(Manager::Systemd, "/bin/rclinc", "/home/someone/clip");
        assert_eq!(
            by_hand.is_ours("ExecStart=rclinc --data-dir \"%h/clip\""),
            None
        );
    }

    #[test]
    fn the_program_of_a_service_is_recognised() {
        for path in ["/usr/bin/rclinc", r#"/a&b<c>"d"/50%/$HOME/\n &lt;/rclinc"#] {
            for manager in [launchd(), Manager::Systemd] {
                let service = service(manager, path, "/data");
                let definition = service.definition().unwrap();
                assert_eq!(service.program_in(&definition), Some(path.into()));
            }
        }
        let windows = service(Manager::RunKey, "/程式/rclinc.exe", "/data");
        let definition = windows.definition().unwrap();
        let expected = Some(PathBuf::from("/程式/rclinc.exe"));
        assert_eq!(windows.program_in(&definition), expected);
        let printed = "    rclinc    REG_SZ    \"C:\\Old\\RClinc-Background.exe\" \"C:\\d\"\r\n";
        let expected = Some(PathBuf::from(r"C:\Old\rclinc.exe"));
        assert_eq!(windows.program_in(printed), expected);

        let linux = service(Manager::Systemd, "/bin/rclinc", "/data");
        let expected = Some(PathBuf::from("/home/someone/.cargo/bin/rclinc"));
        let by_hand = "[Service]\nExecStart=%h/.cargo/bin/rclinc daemon\n";
        assert_eq!(linux.program_in(by_hand), expected);
        let macos = service(launchd(), "/bin/rclinc", "/data");
        for (service, unclear) in [
            (&linux, "ExecStart=rclinc daemon"),
            (&linux, "ExecStart=-/bin/rclinc daemon"),
            (&linux, "ExecStart=%t/rclinc daemon"),
            (&linux, "ExecStart=\"/bin/rclinc"),
            (&linux, "ExecStart=/$X/rclinc"),
            (&linux, "ExecStart=/\u{fffd}/rclinc"),
            (&macos, "<string>/bin/rclinc</string>"),
            (&windows, "\"C:\\other.exe\" \"C:\\d\""),
            (&windows, "\"資料\" \"C:\\d\""),
        ] {
            assert_eq!(service.program_in(unclear), None, "{unclear}");
        }
        for service in [&linux, &macos, &windows] {
            assert_eq!(service.program_in(""), None);
            assert_eq!(service.program_in("made by hand"), None);
        }
    }

    #[test]
    fn a_service_can_stop_for_a_while_without_being_removed() {
        let of = |manager| service(manager, "/bin/rclinc", "/data");
        let agent = "/home/someone/Library/LaunchAgents/local.rclinc.daemon.plist";
        let unload = command("launchctl", &["bootout", "gui/501/local.rclinc.daemon"]);
        assert_eq!(of(launchd()).stop(), [Step::Try(unload)]);
        let load = run(&format!("launchctl bootstrap gui/501 {agent}"));
        assert_eq!(of(launchd()).start("").unwrap(), [load]);

        let stop = command("systemctl", &["--user", "stop", "rclinc.service"]);
        assert_eq!(of(Manager::Systemd).stop(), [Step::Try(stop)]);
        let start = run("systemctl --user start rclinc.service");
        assert_eq!(of(Manager::Systemd).start("").unwrap(), [start]);

        // The program that was set up, not the one that is running now.
        let windows = of(Manager::RunKey);
        assert_eq!(windows.stop(), [Step::StopDaemon]);
        let printed = "    rclinc    REG_SZ    \"C:\\old\\rclinc-background.exe\" \"/data\"\r\n";
        let old = command("C:\\old\\rclinc-background.exe", &["/data"]);
        assert_eq!(windows.start(printed).unwrap(), [Step::Start(old)]);
        let own = windows.launcher().to_str().unwrap().to_owned();
        for unclear in ["\"C:\\\u{fffd}\\x.exe\" \"/data\"", ""] {
            let steps = windows.start(unclear).unwrap();
            assert_eq!(steps, [Step::Start(command(&own, &["/data"]))]);
        }
    }

    #[test]
    fn an_unclear_service_is_only_stopped_if_that_does_no_harm() {
        let unclear = "\"C:\\rclinc-background.exe\" \"C:\\\u{fffd}\u{fffd}\"";
        for (manager, of_another) in [
            (
                launchd(),
                "<string>--data-dir</string><string>/other</string>",
            ),
            (Manager::Systemd, "--data-dir \"/other\""),
            (Manager::RunKey, "\"C:\\rclinc-background.exe\" \"/other\""),
        ] {
            let on_windows = manager == Manager::RunKey;
            let service = service(manager, "/bin/rclinc", "/資料");
            for is_running in [true, false] {
                assert!(!service.is_probably_ours(of_another, true, is_running));
                assert!(!service.is_probably_ours(of_another, false, is_running));
                // On Windows, starting a daemon that did not run would be wrong, too.
                let harmless = !on_windows || is_running;
                assert_eq!(
                    service.is_probably_ours(unclear, true, is_running),
                    harmless
                );
                let harmless = on_windows && is_running;
                assert_eq!(
                    service.is_probably_ours(unclear, false, is_running),
                    harmless
                );
            }
        }
        // By hand, in ways that name a directory without telling us which one.
        for (manager, by_hand) in [
            (launchd(), "<string>--data-dir=/other</string>"),
            (
                Manager::Systemd,
                "ExecStart=rclinc --data-dir /other daemon",
            ),
            (
                Manager::Systemd,
                "ExecStart=rclinc --data-dir \"%h/x\" daemon",
            ),
        ] {
            let service = service(manager, "/bin/rclinc", "/data");
            assert!(!service.is_probably_ours(by_hand, true, true), "{by_hand}");
        }
    }

    #[test]
    fn no_step_asks_for_administrator_rights() {
        for manager in [launchd(), Manager::Systemd, Manager::RunKey] {
            let service = service(manager, "/bin/rclinc", "/data");
            let steps = [
                service.install().unwrap(),
                service.uninstall(),
                service.stop(),
                service.start("").unwrap(),
            ];
            let steps = steps.concat();
            for step in steps {
                let text = step.to_string();
                for word in ["sudo", "HKLM", "system/", "runas", "LaunchDaemons"] {
                    assert!(!text.contains(word), "{text}");
                }
                if text.starts_with("run systemctl") {
                    assert!(text.contains("--user"), "{text}");
                }
            }
        }
    }

    #[test]
    fn spaces_and_other_letters_survive() {
        let (program, data_dir) = ("/my programs/ünï 程式/rclinc", "/own data/資料");
        let service = |manager| service(manager, program, data_dir);
        let agent = written(&service(launchd()));
        for path in [program, data_dir] {
            assert!(
                agent.contains(&format!("<string>{path}</string>")),
                "{agent}"
            );
        }
        let unit = written(&service(Manager::Systemd));
        let start = format!("ExecStart=\"{program}\" --data-dir \"{data_dir}\" daemon\n");
        assert!(unit.contains(&start), "{unit}");
        let entry = service(Manager::RunKey).definition().unwrap();
        assert!(entry.starts_with("\"/my programs/ünï 程式"), "{entry}");
        assert!(entry.ends_with(&format!("rclinc-background.exe\" \"{data_dir}\"")));
    }

    #[test]
    fn special_characters_keep_their_meaning_to_themselves() {
        let path = r#"/a&b<c>"d"/50%/$HOME/\n"#;
        let service = |manager| service(manager, "/bin/rclinc", path);
        let agent = written(&service(launchd()));
        let expected = r#"<string>/a&amp;b&lt;c&gt;"d"/50%/$HOME/\n</string>"#;
        assert!(agent.contains(expected), "{agent}");
        let unit = written(&service(Manager::Systemd));
        let expected = r#"--data-dir "/a&b<c>\"d\"/50%%/$$HOME/\\n" daemon"#;
        assert!(unit.contains(expected), "{unit}");
        assert!(
            unit.contains(r#"append:/a&b<c>"d"/50%%/$HOME/\n"#),
            "{unit}"
        );
        assert!(service(Manager::RunKey).install().is_err(), "quotes");
    }

    #[test]
    fn paths_that_cannot_be_written_down_are_refused() {
        for manager in [launchd(), Manager::Systemd, Manager::RunKey] {
            let broken = "/data\nExecStart=/bin/other";
            let service = service(manager, "/bin/rclinc", broken);
            let expected = ServiceError::Unusable(broken.into());
            let error = service.install().unwrap_err();
            assert!(error == expected || error == ServiceError::Unusable(service.log()));
        }
        let long = format!("/{}", "x".repeat(MAX_RUN_COMMAND));
        let service = service(Manager::RunKey, "/bin/rclinc.exe", &long);
        assert_eq!(service.install(), Err(ServiceError::TooLong));
    }

    #[test]
    fn a_backslash_at_the_end_does_not_swallow_the_quote() {
        let service = service(Manager::RunKey, "/bin/rclinc.exe", "D:\\");
        assert!(service.definition().unwrap().ends_with("\"D:\""));
    }

    #[test]
    fn homebrew_programs_are_found_after_an_update() {
        for (program, lasting) in [
            (
                "/opt/homebrew/Cellar/rclinc/0.1.0/bin/rclinc",
                "/opt/homebrew/opt/rclinc/bin/rclinc",
            ),
            ("/opt/homebrew/bin/rclinc", "/opt/homebrew/bin/rclinc"),
            ("/home/me/.cargo/bin/rclinc", "/home/me/.cargo/bin/rclinc"),
            ("/Cellar/rclinc", "/Cellar/rclinc"),
        ] {
            assert_eq!(lasting_path(Path::new(program)), Path::new(lasting));
        }
    }

    #[test]
    fn programs_in_a_build_directory_are_noticed() {
        for (program, expected) in [
            ("/code/rclinc/target/release/rclinc", true),
            ("/code/target/x86_64-unknown-linux-gnu/debug/rclinc", true),
            ("/home/me/.cargo/bin/rclinc", false),
            ("/target/rclinc", false),
            ("/release/rclinc", false),
        ] {
            assert_eq!(is_build_output(Path::new(program)), expected, "{program}");
        }
    }

    /// The files in `packaging/` are for those who prefer to do it by hand. After a
    /// change, let this test write them: `RCLINC_WRITE_TEMPLATES=1 cargo test templates`.
    #[test]
    fn the_templates_are_what_the_program_writes() {
        let packaging = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging");
        for (manager, file) in [
            (launchd(), "macos/local.rclinc.daemon.plist"),
            (Manager::Systemd, "linux/rclinc.service"),
        ] {
            let service = service(manager, "__PROGRAM__", "__DATA_DIR__");
            let expected = written(&service);
            let path = packaging.join(file);
            if std::env::var_os("RCLINC_WRITE_TEMPLATES").is_some() {
                std::fs::write(&path, &expected).unwrap();
            }
            let template = std::fs::read_to_string(&path).unwrap();
            assert_eq!(template, expected, "{file}");
        }
    }
}
