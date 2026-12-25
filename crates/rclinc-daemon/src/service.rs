//! `rclinc service`: carries out what [`rclinc_clipboard::service`] plans.

use std::{
    fmt::Write as _,
    fs, io,
    path::{Path, PathBuf, absolute},
    process,
    time::Duration,
};

use anyhow::{Context, bail};
use rclinc_clipboard::{
    platform,
    service::{Check, CommandLine, Service, Step, is_build_output, lasting_path},
};

use crate::{
    DataDir,
    control::{self, Request},
};

/// How long the daemon may take to start or to stop.
const PATIENCE: Duration = Duration::from_secs(20);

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
    if exists {
        remove(&service).await?;
    }
    if is_running(&service.data_dir).await {
        let removed = if exists {
            "the old service has been removed, but "
        } else {
            ""
        };
        bail!(
            "{removed}a daemon that was started in another way is running; stop it and try again"
        );
    }
    // Creates the directory, which has to exist for the log.
    if DataDir::open(&service.data_dir)?.is_err() {
        bail!("the data directory is in use; try again in a moment");
    }
    if let Err(error) = perform(&steps, &service.data_dir).await {
        // Half a service would be in the way of the next attempt.
        let _ = perform(&service.uninstall(), &service.data_dir).await;
        return Err(error.context("the service could not be set up and has been removed again"));
    }
    if !wait_until(async || is_running(&service.data_dir).await).await {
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

/// Stops the daemon and removes the service. Returns what to tell the user.
pub(crate) async fn uninstall(data_dir: &Path, dry_run: bool) -> anyhow::Result<String> {
    let service = describe(data_dir, own_program()?)?;
    if dry_run {
        return Ok(show(&service.uninstall()));
    }
    if !is_installed(&service)? {
        return Ok("There is no service.\n".to_owned());
    }
    remove(&service).await?;
    Ok(format!(
        "The service has been removed. Key, settings and log are still in {}.\n",
        service.data_dir.display()
    ))
}

/// Says whether there is a service and whether the daemon is running.
pub(crate) async fn status(data_dir: &Path, dry_run: bool) -> anyhow::Result<String> {
    let service = describe(data_dir, own_program()?)?;
    if dry_run {
        let check = match service.installed() {
            Check::File(path) => format!("look for {}", path.display()),
            Check::Succeeds(command) => format!("run {command}"),
        };
        return Ok(format!(
            "{check}\nask the daemon for {} whether it is running\n",
            service.data_dir.display()
        ));
    }
    let installed = match is_installed(&service)? {
        true => "installed",
        false => "not installed",
    };
    let running = match is_running(&service.data_dir).await {
        true => "running",
        false => "not running",
    };
    Ok(format!(
        "service    {installed}\ndaemon     {running}\n{}",
        places(&service)
    ))
}

/// Whether there is a service, for reports. Nothing if that cannot be found out.
pub(crate) fn exists(data_dir: &Path) -> Option<bool> {
    let service = describe(data_dir, own_program().ok()?).ok()?;
    is_installed(&service).ok()
}

fn places(service: &Service) -> String {
    format!(
        "settings   {}\ndata       {}\nlog        {}\n",
        service.location(),
        service.data_dir.display(),
        service.log().display()
    )
}

fn show(steps: &[Step]) -> String {
    steps.iter().map(Step::to_string).collect()
}

pub(crate) fn is_installed(service: &Service) -> anyhow::Result<bool> {
    match service.installed() {
        // Also a link that leads nowhere is in the way.
        Check::File(path) => Ok(path.symlink_metadata().is_ok()),
        Check::Succeeds(command) => succeeds(&command),
    }
}

async fn is_running(data_dir: &Path) -> bool {
    // Any answer will do, and a daemon that is just ending may fail to give one.
    let answer = control::request(data_dir, &Request::Id).await;
    matches!(answer, Ok(Some(_)))
}

async fn remove(service: &Service) -> anyhow::Result<()> {
    perform(&service.uninstall(), &service.data_dir).await?;
    if let Some(loaded) = service.loaded()
        && !wait_until(async || !succeeds(&loaded).unwrap_or(false)).await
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
            Step::StopDaemon => {
                // The connection may break before the answer arrives.
                let _ = control::request(data_dir, &Request::Stop).await;
                if !wait_until(async || !is_running(data_dir).await).await {
                    bail!("the daemon does not stop");
                }
            }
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

async fn wait_until(condition: impl AsyncFn() -> bool) -> bool {
    let wait = async {
        while !condition().await {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    tokio::time::timeout(PATIENCE, wait).await.is_ok()
}
