//! `rclinc service`: carries out what [`rclinc_clipboard::service`] plans.

use std::{
    fmt::Write as _,
    fs, io,
    path::{Path, PathBuf, absolute},
    process,
    time::Duration,
};

use anyhow::{Context, bail};
use rclinc_client::{Client, ClientError, ConnectionError};
use rclinc_clipboard::{
    platform,
    service::{Check, CommandLine, Service, Step, is_build_output, lasting_path},
};

use crate::DataDir;
use crate::rotation::EXPLANATION;

/// How long the daemon may take to start or to stop.
pub(crate) const PATIENCE: Duration = Duration::from_secs(20);

/// How `service install` should work.
#[derive(Debug, Clone, Default)]
pub(crate) struct Install {
    /// The program to start, instead of the running one.
    pub(crate) binary: Option<PathBuf>,
    /// Whether to replace a service that exists already.
    pub(crate) replace: bool,
    /// Whether to only show what would be done.
    pub(crate) dry_run: bool,
}

/// The service for `data_dir` on this computer.
pub(crate) fn describe(data_dir: &Path, program: PathBuf) -> anyhow::Result<Service> {
    let directories = directories::BaseDirs::new().context("cannot find your home directory")?;
    Ok(Service {
        manager: platform::service_manager().context("cannot find out who you are")?,
        program,
        data_dir: absolute(data_dir).context("cannot find the data directory")?,
        home: directories.home_dir().to_owned(),
        config_dir: directories.config_dir().to_owned(),
    })
}

/// Where the running program will be after an update, too.
pub(crate) fn own_program() -> anyhow::Result<PathBuf> {
    let program = std::env::current_exe().context("cannot find this program")?;
    let lasting = lasting_path(&program);
    Ok(if lasting.exists() { lasting } else { program })
}

/// Sets the service up and starts it. Returns what to tell the user.
pub(crate) async fn install(data_dir: &Path, options: Install) -> anyhow::Result<String> {
    let program = match options.binary {
        Some(path) => absolute(path)?,
        None => own_program()?,
    };
    let service = describe(data_dir, program)?;
    let steps = service.install()?;
    let exists = is_installed(&service)?;
    refuse_other_data_dir(&service)?;
    let mut warnings = String::new();
    // A link may lead to the build directory.
    let real = service.program.canonicalize();
    if real.is_ok_and(|program| is_build_output(&program)) {
        writeln!(
            warnings,
            "warning: {} is in a build directory. The service breaks when you build again or \
             clean up. Install the program first, or name another one with --binary.",
            service.program.display()
        )?;
    }
    if let Some(check) = service.session()
        && !succeeds(&check)?
    {
        writeln!(
            warnings,
            "warning: `{check}` fails, so your desktop will not start the daemon at login."
        )?;
    }
    if options.dry_run {
        let mut text = warnings;
        if exists {
            let location = service.location();
            writeln!(
                text,
                "A service exists already: {location}\nWithout --replace, nothing is done."
            )?;
            if options.replace {
                text.push_str(&show(&service.uninstall()));
            }
        }
        if !exists || options.replace {
            text.push_str(&show(&steps));
        }
        return Ok(text);
    }

    for program in [Some(service.program.clone()), service.companion()] {
        if let Some(program) = program.filter(|program| !program.is_file()) {
            bail!("there is no program {}", program.display());
        }
    }
    if exists && !options.replace {
        bail!(
            "a service exists already: {}. Nothing has been changed; use --replace to replace it",
            service.location()
        );
    }
    // Whatever can be found out before has to be, because the old one cannot come back.
    DataDir::check(&service.data_dir)?;
    if exists {
        remove(&service).await?;
    }
    if let Err(error) = set_up(&service, &steps).await {
        return Err(match exists {
            true => error.context("the old service has been removed, but there is no new one"),
            false => error,
        });
    }
    if !wait_until(PATIENCE, async || is_running(&service.data_dir).await).await {
        bail!(
            "the service is set up, but the daemon has not started. Its log is {}",
            service.log().display()
        );
    }
    Ok(format!(
        "{warnings}The daemon is running and will start whenever you log in.\n{}",
        places(&service)
    ))
}

async fn set_up(service: &Service, steps: &[Step]) -> anyhow::Result<()> {
    if is_running(&service.data_dir).await {
        bail!("a daemon that was started in another way is running; stop it and try again");
    }
    // Creates the directory, which has to exist for the log.
    if DataDir::open_patiently(&service.data_dir).await?.is_err() {
        bail!("the data directory is in use; try again in a moment");
    }
    if let Err(error) = perform(steps, &service.data_dir).await {
        // Half a service would be in the way of the next attempt.
        let undone = perform(&service.uninstall(), &service.data_dir).await;
        return Err(match undone {
            Ok(()) => error.context("the service could not be set up; nothing is left of it"),
            Err(_) => error.context(format!(
                "the service could not be set up; remove what is left of it: {}",
                service.location()
            )),
        });
    }
    Ok(())
}

/// Stops the daemon and removes the service. Returns what to tell the user.
pub(crate) async fn uninstall(data_dir: &Path, dry_run: bool) -> anyhow::Result<String> {
    let service = describe(data_dir, own_program()?)?;
    refuse_other_data_dir(&service)?;
    if dry_run {
        return Ok(show(&service.uninstall()));
    }
    if !is_installed(&service)? {
        return Ok("There is no service.\n".to_owned());
    }
    remove(&service).await?;
    let mut text = format!(
        "The service has been removed. Key, settings and log are still in {}.\n",
        service.data_dir.display()
    );
    if is_running(&service.data_dir).await {
        text.push_str("A daemon that was started in another way is still running.\n");
    }
    Ok(text)
}

/// Says whether there is a service and whether the daemon is running.
pub(crate) async fn status(data_dir: &Path, dry_run: bool) -> anyhow::Result<String> {
    let service = describe(data_dir, own_program()?)?;
    if dry_run {
        let check = match service.installed() {
            Check::File(path) => format!("look for {}", path.display()),
            Check::Value(key, name) => format!("look for {name} in {key}"),
        };
        return Ok(format!(
            "{check}\nask the daemon for {} whether it is running\n",
            service.data_dir.display()
        ));
    }
    let definition = definition(&service)?;
    let installed = match &definition {
        Some(text) if service.is_ours(text) == Some(false) => {
            "installed, but for another data directory"
        }
        Some(_) => "installed",
        None => "not installed",
    };
    let running = match is_running(&service.data_dir).await {
        true => "running",
        false => "not running",
    };
    let program = definition.and_then(|text| service.program_in(&text));
    let program = program.map(|program| format!("program    {}\n", program.display()));
    Ok(format!(
        "service    {installed}\ndaemon     {running}\n{}{}",
        program.unwrap_or_default(),
        places(&service)
    ))
}

/// What starts the daemon for a data directory at login.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AtLogin {
    Nothing,
    /// This program.
    This(PathBuf),
    /// Another copy of it.
    Other(PathBuf),
    /// The settings do not tell which program, as for some that were written by hand.
    Unclear,
}

/// Finds that out, without changing anything.
pub(crate) fn at_login(data_dir: &Path) -> anyhow::Result<AtLogin> {
    let service = describe(data_dir, own_program()?)?;
    let definition = definition(&service)?;
    let Some(text) = definition.filter(|text| service.is_ours(text) != Some(false)) else {
        return Ok(AtLogin::Nothing);
    };
    Ok(match service.program_in(&text) {
        Some(program) if is_same_file(&program, &service.program) => AtLogin::This(program),
        Some(program) => AtLogin::Other(program),
        None => AtLogin::Unclear,
    })
}

/// Whether both lead to the same file. One that does not exist is only the same as itself.
fn is_same_file(one: &Path, other: &Path) -> bool {
    one == other
        || matches!((one.canonicalize(), other.canonicalize()), (Ok(one), Ok(other)) if one == other)
}

/// Stops the daemon, however it was started. A service stays set up. Returns what to tell
/// the user.
pub(crate) async fn stop(
    data_dir: &Path,
    is_default: bool,
    dry_run: bool,
) -> anyhow::Result<String> {
    let service = running(data_dir, is_default).await?;
    if dry_run {
        let steps = service.map(|service| show(&service.stop_steps()));
        return Ok(steps.unwrap_or_default() + "ask the daemon to end\n");
    }
    if let Some(service) = service {
        service.stop().await?;
    }
    stop_daemon(data_dir, PATIENCE).await?;
    Ok("The daemon is not running.\n".to_owned())
}

/// Stops the daemon and starts it again. Returns what to tell the user.
pub(crate) async fn restart(
    data_dir: &Path,
    is_default: bool,
    dry_run: bool,
) -> anyhow::Result<String> {
    let Some(service) = running(data_dir, is_default).await? else {
        bail!("there is no service for this data directory; set it up with `service install`");
    };
    // Before anything is done, because it is needed at the end.
    let start = service.start_steps()?;
    if dry_run {
        return Ok(show(&service.stop_steps()) + &show(&start));
    }
    service.stop().await?;
    stop_daemon(data_dir, PATIENCE).await?;
    service
        .start()
        .await
        .context("the daemon has been stopped, but does not start again")?;
    Ok("The daemon has been restarted.\n".to_owned())
}

/// Whether there is a service for `data_dir`. Nothing if that cannot be found out.
pub(crate) fn exists(data_dir: &Path) -> Option<bool> {
    Some(at_login(data_dir).ok()? != AtLogin::Nothing)
}

/// The service that runs the daemon for a data directory.
pub(crate) struct Running {
    service: Service,
    /// How it starts the daemon.
    definition: String,
}

/// Finds it, if there is one. For
/// `is_default`, see [`Service::is_probably_ours`].
pub(crate) async fn running(data_dir: &Path, is_default: bool) -> anyhow::Result<Option<Running>> {
    let service = describe(data_dir, own_program()?)?;
    let definition = definition(&service)?;
    let is_running = is_running(data_dir).await;
    let definition =
        definition.filter(|text| service.is_probably_ours(text, is_default, is_running));
    Ok(definition.map(|definition| Running {
        service,
        definition,
    }))
}

impl Running {
    pub(crate) fn stop_steps(&self) -> Vec<Step> {
        self.service.stop()
    }

    pub(crate) fn start_steps(&self) -> anyhow::Result<Vec<Step>> {
        Ok(self.service.start(&self.definition)?)
    }

    /// Stops it. It stays set up.
    pub(crate) async fn stop(&self) -> anyhow::Result<()> {
        perform(&self.stop_steps(), &self.service.data_dir).await?;
        wait_until_unloaded(&self.service).await
    }

    /// Starts it again and waits for the daemon.
    pub(crate) async fn start(&self) -> anyhow::Result<()> {
        let data_dir = &self.service.data_dir;
        perform(&self.start_steps()?, data_dir).await?;
        if !wait_until(PATIENCE, async || is_running(data_dir).await).await {
            bail!("its log is {}", self.service.log().display());
        }
        Ok(())
    }
}

/// Asks the daemon to end and waits for that. Fine if there is none.
pub(crate) async fn stop_daemon(data_dir: &Path, patience: Duration) -> anyhow::Result<()> {
    let client = Client::new(data_dir);
    // The connection may break before the answer arrives.
    if let Err(ClientError::Version(ConnectionError::Version { other })) = client.stop().await {
        let _ = client.stop_older(other).await;
    }
    if !wait_until(patience, async || !is_running(data_dir).await).await {
        bail!("the daemon does not stop");
    }
    Ok(())
}

fn places(service: &Service) -> String {
    format!(
        "settings   {}\ndata       {}\nlog        {} ({EXPLANATION})\n",
        service.location(),
        service.data_dir.display(),
        service.log().display()
    )
}

pub(crate) fn show(steps: &[Step]) -> String {
    steps.iter().map(Step::to_string).collect()
}

fn is_installed(service: &Service) -> anyhow::Result<bool> {
    Ok(definition(service)?.is_some())
}

/// How the service that is installed starts the daemon, as far as that can be read.
fn definition(service: &Service) -> anyhow::Result<Option<String>> {
    let bytes = match service.installed() {
        // Also a link that leads nowhere is in the way.
        Check::File(path) if path.symlink_metadata().is_err() => return Ok(None),
        Check::File(path) => fs::read(path).unwrap_or_default(),
        Check::Value(key, name) => return Ok(platform::registry_value(key, name)?),
    };
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

/// There is only one service for each user. Changing that of another data directory by
/// mistake would stop a daemon nobody asked about, or leave it running.
fn refuse_other_data_dir(service: &Service) -> anyhow::Result<()> {
    let definition = definition(service)?;
    if definition.is_some_and(|text| service.is_ours(&text) == Some(false)) {
        bail!(
            "the service that exists is for another data directory: {}. Nothing has been \
             changed; remove it with `service uninstall` and the --data-dir it was set up with",
            service.location()
        );
    }
    Ok(())
}

pub(crate) async fn is_running(data_dir: &Path) -> bool {
    // Any answer will do, even that it speaks another version. One from before there were
    // versions says nothing and hangs up.
    let answer = Client::new(data_dir).id().await;
    matches!(answer, Ok(_) | Err(ClientError::Version(_)))
}

async fn remove(service: &Service) -> anyhow::Result<()> {
    perform(&service.uninstall(), &service.data_dir).await?;
    wait_until_unloaded(service).await
}

async fn wait_until_unloaded(service: &Service) -> anyhow::Result<()> {
    if let Some(loaded) = service.loaded()
        && !wait_until(PATIENCE, async || !succeeds(&loaded).unwrap_or(false)).await
    {
        bail!("the old service does not end");
    }
    Ok(())
}

async fn perform(steps: &[Step], data_dir: &Path) -> anyhow::Result<()> {
    for step in steps {
        match step {
            Step::Write { path, content } => {
                let directory = path.parent().context("a file without a directory")?;
                fs::create_dir_all(directory)
                    .and_then(|()| fs::write(path, content))
                    .with_context(|| format!("cannot write {}", path.display()))?;
            }
            Step::Remove(path) => match fs::remove_file(path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    let context = format!("cannot remove {}", path.display());
                    return Err(error).context(context);
                }
                _ => {}
            },
            Step::Run(command) => {
                let output = output(command)?;
                if !output.status.success() {
                    let errors = String::from_utf8_lossy(&output.stderr);
                    bail!("`{command}` failed: {}", errors.trim());
                }
            }
            Step::Try(command) => {
                output(command)?;
            }
            Step::Start(command) => {
                platform::start_in_background(command.program.as_ref(), &command.arguments)
                    .with_context(|| format!("cannot start {command}"))?;
            }
            Step::StopDaemon => stop_daemon(data_dir, PATIENCE).await?,
        }
    }
    Ok(())
}

fn output(command: &CommandLine) -> anyhow::Result<process::Output> {
    process::Command::new(&command.program)
        .args(&command.arguments)
        .stdin(process::Stdio::null())
        .output()
        .with_context(|| format!("cannot run `{command}`"))
}

fn succeeds(command: &CommandLine) -> anyhow::Result<bool> {
    Ok(output(command)?.status.success())
}

async fn wait_until(patience: Duration, condition: impl AsyncFn() -> bool) -> bool {
    let wait = async {
        while !condition().await {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    tokio::time::timeout(patience, wait).await.is_ok()
}

#[cfg(test)]
mod tests {
    use rclinc_clipboard::platform::ControlListener;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    /// Like a daemon from before the control channel had versions: takes the first four bytes
    /// for the length of a request, and hangs up if that is too large. Ends when it is asked.
    async fn run_old_daemon(listener: ControlListener) {
        loop {
            let mut stream = listener.accept().await.unwrap();
            let length = stream.read_u32().await.unwrap();
            if length > 2 * 1024 * 1024 {
                continue;
            }
            let mut request = vec![0; length.try_into().unwrap()];
            stream.read_exact(&mut request).await.unwrap();
            // The number of `Stop` in all of them.
            assert_eq!(request, [11]);
            stream.write_all(&[0, 0, 0, 1, 11]).await.unwrap();
            stream.flush().await.unwrap();
            return;
        }
    }

    #[tokio::test]
    async fn a_daemon_from_before_there_were_versions_is_noticed_and_can_be_stopped() {
        let directory = tempfile::tempdir().unwrap();
        let listener = ControlListener::bind(directory.path()).await.unwrap();
        let old = tokio::spawn(run_old_daemon(listener));
        assert!(is_running(directory.path()).await);
        stop_daemon(directory.path(), PATIENCE).await.unwrap();
        old.await.unwrap();
        assert!(!is_running(directory.path()).await);
        // Nothing is left to stop.
        stop_daemon(directory.path(), PATIENCE).await.unwrap();
    }

    /// Like the daemon of 0.1.0: only talks to those with the same version, and knows `Stop`
    /// by another number.
    async fn run_first_release(listener: ControlListener) {
        loop {
            let mut stream = listener.accept().await.unwrap();
            let mut hello = [0; 8];
            stream.read_exact(&mut hello).await.unwrap();
            stream.write_all(b"rclinc\0\x01").await.unwrap();
            stream.flush().await.unwrap();
            if hello != *b"rclinc\0\x01" {
                continue;
            }
            let mut request = [0; 5];
            // Whoever only looks whether it is there says nothing more.
            if stream.read_exact(&mut request).await.is_err() {
                continue;
            }
            assert_eq!(request, [0, 0, 0, 1, 12]);
            return;
        }
    }

    #[tokio::test]
    async fn the_daemon_of_the_first_release_can_be_stopped() {
        let directory = tempfile::tempdir().unwrap();
        let listener = ControlListener::bind(directory.path()).await.unwrap();
        let old = tokio::spawn(run_first_release(listener));
        assert!(is_running(directory.path()).await);
        stop_daemon(directory.path(), PATIENCE).await.unwrap();
        old.await.unwrap();
        assert!(!is_running(directory.path()).await);
    }
}
