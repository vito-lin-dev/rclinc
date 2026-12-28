//! A server for tests that takes the place of GitHub.

use std::{
    io,
    net::SocketAddr,
    sync::{Arc, Mutex, PoisonError},
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinHandle,
};

/// Gives the same answer to everyone, and remembers what was asked.
#[derive(Debug)]
pub struct FakeServer {
    address: SocketAddr,
    requests: Arc<Mutex<Vec<String>>>,
    task: JoinHandle<()>,
}

/// The answer with the tag of a release, together with other things that nobody should use.
pub fn release(tag: &str) -> Vec<u8> {
    let escape = |c: char| match c {
        '"' | '\\' | '\0'..='\x1f' => format!("\\u{:04x}", u32::from(c)),
        c => c.to_string(),
    };
    let tag: String = tag.chars().map(escape).collect();
    let body = format!(
        "{{\"url\":\"https://evil.example/\",\"html_url\":\"https://evil.example/download\",\
         \"tag_name\":\"{tag}\",\"name\":\"EVIL NAME\",\"body\":\"<script>EVIL BODY</script>\"}}"
    );
    answer("200 OK", &body)
}

/// Any other answer.
pub fn answer(status: &str, body: &str) -> Vec<u8> {
    let length = body.len();
    format!("HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}")
        .into_bytes()
}

impl FakeServer {
    /// Gives this answer from now on. An empty one means that there is none at all, while the
    /// connection stays open.
    pub async fn start(answer: Vec<u8>) -> io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        let task = tokio::spawn(async move {
            let mut open = Vec::new();
            while let Ok((mut stream, _)) = listener.accept().await {
                let Ok(request) = read_request(&mut stream).await else {
                    continue;
                };
                seen.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(request);
                if answer.is_empty() {
                    open.push(stream);
                    continue;
                }
                // Whoever gives up in the middle of a long answer is right to do so.
                let _ = stream.write_all(&answer).await;
                let _ = stream.shutdown().await;
            }
        });
        Ok(Self {
            address,
            requests,
            task,
        })
    }

    /// Where to ask.
    pub fn url(&self) -> String {
        format!(
            "http://{}/repos/someone/something/releases/latest",
            self.address
        )
    }

    /// Everything that was asked so far, as it was sent.
    pub fn requests(&self) -> Vec<String> {
        let requests = self.requests.lock();
        requests.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Drop for FakeServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Reads the head of a request. There is never anything after it.
async fn read_request(stream: &mut TcpStream) -> io::Result<String> {
    let mut request = Vec::new();
    while !request.ends_with(b"\r\n\r\n") {
        request.push(stream.read_u8().await?);
    }
    Ok(String::from_utf8_lossy(&request).into_owned())
}
