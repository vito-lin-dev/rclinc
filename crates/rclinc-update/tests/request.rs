//! What is asked, and what becomes of the answers. Nothing here contacts GitHub.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::time::Duration;

use rclinc_update::{
    Checker, MAX_ANSWER_BYTES, OWN, Problem, Version,
    fake::{FakeServer, answer, release},
};
use tokio::net::TcpListener;

const PATIENCE: Duration = Duration::from_secs(20);

async fn ask(server: &FakeServer) -> Result<Option<Version>, Problem> {
    Checker::at(&server.url(), PATIENCE).newest().await
}

async fn told(answer: Vec<u8>) -> Result<Option<Version>, Problem> {
    ask(&FakeServer::start(answer).await.unwrap()).await
}

#[tokio::test]
async fn the_tag_of_the_release_is_found() {
    let newest = told(release("v1.2.3")).await.unwrap().unwrap();
    assert_eq!(newest.to_string(), "1.2.3");
    assert_eq!(told(release("v1.2.3-rc.1")).await, Ok(None));
}

#[tokio::test]
async fn each_failure_has_its_reason() {
    for (status, problem) in [
        ("403 Forbidden", Problem::TooMany),
        ("429 Too Many Requests", Problem::TooMany),
        ("404 Not Found", Problem::NoRelease),
        ("500 Internal Server Error", Problem::Strange),
        ("304 Not Modified", Problem::Strange),
    ] {
        let body = "{\"tag_name\":\"v9.9.9\"}";
        assert_eq!(told(answer(status, body)).await, Err(problem), "{status}");
    }
    // Nobody listens there any more.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    drop(listener);
    let offline = Checker::at(&url, PATIENCE).newest().await;
    assert_eq!(offline, Err(Problem::Offline));
}

#[tokio::test]
async fn whoever_does_not_answer_is_not_waited_for() {
    let silent = FakeServer::start(Vec::new()).await.unwrap();
    let checker = Checker::at(&silent.url(), Duration::from_millis(200));
    assert_eq!(checker.newest().await, Err(Problem::TooSlow));
    assert_eq!(silent.requests().len(), 1);
}

#[tokio::test]
async fn invariant_s24_an_answer_that_is_not_as_expected_is_dropped() {
    for body in [
        "",
        "null",
        "[]",
        "{}",
        "<!DOCTYPE html><a href=\"https://evil.example\">v9.9.9</a>",
        "{\"tag_name\":9}",
        "{\"tag_name\":\"v9.9.9\"",
        "{\"tag_name\":\"v9.9.9\"} v9.9.9",
    ] {
        assert_eq!(
            told(answer("200 OK", body)).await,
            Err(Problem::Strange),
            "{body}"
        );
    }
    for tag in ["\\u001b[31mv9.9.9", "v9.9.9\\u0000", "https://evil.example"] {
        let body = format!("{{\"tag_name\":\"{tag}\"}}");
        assert_eq!(told(answer("200 OK", &body)).await, Ok(None), "{tag}");
    }
}

/// The length is not announced, so only reading shows it.
#[tokio::test]
async fn invariant_s24_a_huge_answer_is_not_read_to_the_end() {
    let huge = |length: usize| {
        let mut answer = b"HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n".to_vec();
        let body = b"{\"tag_name\":\"v9.9.9\"}";
        answer.extend_from_slice(body);
        answer.extend(std::iter::repeat_n(b' ', length - body.len()));
        answer
    };
    assert!(told(huge(MAX_ANSWER_BYTES)).await.is_ok());
    assert_eq!(
        told(huge(MAX_ANSWER_BYTES + 1)).await,
        Err(Problem::Strange)
    );
    assert_eq!(
        told(huge(64 * MAX_ANSWER_BYTES)).await,
        Err(Problem::Strange)
    );
}

#[tokio::test]
async fn invariant_s24_only_the_same_server_may_lead_on() {
    let lead = |to: &str| {
        let head = format!("302 Found\r\nlocation: {to}");
        answer(&head, "")
    };
    let other = FakeServer::start(release("v9.9.9")).await.unwrap();
    assert_eq!(told(lead(&other.url())).await, Err(Problem::Strange));
    assert_eq!(other.requests(), [""; 0]);
    // Again and again to itself.
    let circle = FakeServer::start(lead("/other")).await.unwrap();
    assert_eq!(ask(&circle).await, Err(Problem::Strange));
    let paths = circle.requests();
    assert!(paths[1].starts_with("GET /other "), "{paths:?}");
    assert_eq!(paths.len(), 4);
}

/// Everything that is sent, so nothing can be added without changing this.
#[tokio::test]
async fn invariant_s25_the_request_only_names_the_version() {
    let server = FakeServer::start(release("v0.0.1")).await.unwrap();
    ask(&server).await.unwrap();
    let requests = server.requests();
    let [request] = &requests[..] else {
        panic!("{requests:?}");
    };
    let mut lines: Vec<_> = request.trim_end().split("\r\n").collect();
    assert_eq!(
        lines.remove(0),
        "GET /repos/someone/something/releases/latest HTTP/1.1"
    );
    lines.sort_unstable();
    let host = server.url();
    let host = host.split('/').nth(2).unwrap();
    let agent = format!("user-agent: rclinc/{OWN}");
    assert_eq!(lines, ["accept: */*", &format!("host: {host}"), &agent]);
}
