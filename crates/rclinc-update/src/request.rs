//! The question to GitHub.

use std::time::Duration;

use reqwest::{Client, Response, StatusCode, redirect};
use serde::Deserialize;

use crate::{OWN, Problem, Version};

/// Tells the newest release that is neither a draft nor a pre-release.
const ADDRESS: &str = "https://api.github.com/repos/vito-lin-dev/rclinc/releases/latest";

/// More than this is not read. An answer has some ten thousand bytes, most of it about the
/// files of the release.
pub const MAX_ANSWER_BYTES: usize = 1024 * 1024;

/// For all of it, from the connection to the last byte.
const PATIENCE: Duration = Duration::from_secs(15);

/// GitHub leads on to another path if the repository has got another name.
const MAX_REDIRECTS: usize = 3;

/// The only part of the answer that is looked at.
#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

/// Asks which version is the newest.
#[derive(Debug, Clone)]
pub struct Checker {
    address: String,
    patience: Duration,
}

impl Default for Checker {
    fn default() -> Self {
        Self {
            address: ADDRESS.to_owned(),
            patience: PATIENCE,
        }
    }
}

impl Checker {
    /// Asks a server for tests instead of GitHub. There is no option for this in any program.
    #[cfg(feature = "fake")]
    pub fn at(address: &str, patience: Duration) -> Self {
        Self {
            address: address.to_owned(),
            patience,
        }
    }

    /// Asks once. The answer is `None` if the newest release has no usual version number.
    ///
    /// The request says which version of rclinc is asking, because GitHub demands a name for
    /// every program, and nothing else (S25).
    pub async fn newest(&self) -> Result<Option<Version>, Problem> {
        let client = client(self.patience).map_err(|_| Problem::Strange)?;
        let answer = client.get(&self.address).send().await.map_err(problem)?;
        match answer.status() {
            StatusCode::OK => {}
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => return Err(Problem::TooMany),
            StatusCode::NOT_FOUND => return Err(Problem::NoRelease),
            _ => return Err(Problem::Strange),
        }
        let answer = read(answer).await?;
        let release: Release = serde_json::from_slice(&answer).map_err(|_| Problem::Strange)?;
        Ok(Version::from_tag(&release.tag_name))
    }
}

/// Without cookies, passwords and proxies.
fn client(patience: Duration) -> Result<Client, Box<dyn std::error::Error>> {
    #[allow(deprecated)] // it lacks post-quantum algorithms, but everything here is public
    let provider = rustls::crypto::ring::default_provider();
    // Fails if there is one already, which is as good.
    let _ = provider.install_default();
    let policy = redirect::Policy::custom(|attempt| {
        let is_same = |url: &reqwest::Url| {
            attempt.previous().first().is_some_and(|first| {
                (
                    first.scheme(),
                    first.host_str(),
                    first.port_or_known_default(),
                ) == (url.scheme(), url.host_str(), url.port_or_known_default())
            })
        };
        let is_fine = is_same(attempt.url()) && attempt.previous().len() <= MAX_REDIRECTS;
        match is_fine {
            true => attempt.follow(),
            // The answer is then this redirection itself, which has the wrong status.
            false => attempt.stop(),
        }
    });
    let client = Client::builder()
        .user_agent(format!("rclinc/{OWN}"))
        .referer(false)
        .no_proxy()
        .redirect(policy)
        .timeout(patience);
    Ok(client.build()?)
}

fn problem(error: reqwest::Error) -> Problem {
    if error.is_timeout() {
        Problem::TooSlow
    } else if error.is_connect() {
        Problem::Offline
    } else {
        Problem::Strange
    }
}

/// Reads the answer, but gives up as soon as it is too long.
async fn read(mut answer: Response) -> Result<Vec<u8>, Problem> {
    let mut all = Vec::new();
    while let Some(part) = answer.chunk().await.map_err(problem)? {
        if all.len() + part.len() > MAX_ANSWER_BYTES {
            return Err(Problem::Strange);
        }
        all.extend_from_slice(&part);
    }
    Ok(all)
}
