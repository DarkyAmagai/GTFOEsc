//! Tests the whole program without going online: the data comes from a file or from a server that
//! lives inside the test.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpListener;
use std::path::Path;
use std::process::Output;
use std::thread;
use std::time::{Duration, SystemTime};

use assert_cmd::Command;
use tempfile::TempDir;

const EXCERPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/api-excerpt.json");

fn gtfoesc(cache: &Path) -> Command {
    let mut c = Command::cargo_bin("gtfoesc").unwrap();
    c.env("XDG_CACHE_HOME", cache)
        .env("HOME", cache)
        .env("NO_COLOR", "1")
        .env_remove("CLICOLOR_FORCE");
    c
}

/// Runs a query on `data` and returns its exit code, stdout and stderr.
fn with_data(data: &str, args: &[&str]) -> (i32, String, String) {
    let cache = TempDir::new().unwrap();
    parts(
        gtfoesc(cache.path())
            .args(["--data", data])
            .args(args)
            .output()
            .unwrap(),
    )
}

fn excerpt(args: &[&str]) -> (i32, String, String) {
    with_data(EXCERPT, args)
}

fn parts(o: Output) -> (i32, String, String) {
    (
        o.status.code().unwrap(),
        String::from_utf8(o.stdout).unwrap(),
        String::from_utf8(o.stderr).unwrap(),
    )
}

fn json(args: &[&str]) -> serde_json::Value {
    let (code, stdout, stderr) = excerpt(args);
    assert_eq!(code, 0, "{stderr}");
    serde_json::from_str(&stdout).unwrap()
}

/// A server that sends these responses, one per connection, and then stops answering.
fn server(responses: Vec<(&'static str, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for (status, body) in responses {
            let (mut connection, _) = listener.accept().unwrap();
            let mut lines = BufReader::new(&connection).lines();
            let request = lines.next().unwrap().unwrap();
            assert!(request.ends_with("/api.json HTTP/1.1"), "{request}");
            while lines.next().unwrap().unwrap() != "" {}
            let length = body.len();
            // If the client hangs up early, the test checks that from the other side.
            let _ = write!(
                connection,
                "HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n"
            )
            .and_then(|()| connection.write_all(&body));
        }
    });
    url
}

fn good_data() -> Vec<u8> {
    std::fs::read(EXCERPT).unwrap()
}

#[test]
fn follows_the_alias_chain() {
    let report = json(&["show", "rview", "--json"]);
    assert_eq!(report["alias_of"], "vim");
    assert_eq!(
        report["functions"],
        json(&["show", "vim", "--json"])["functions"]
    );
}

#[test]
fn gives_each_context_its_own_command() {
    let command = |context| {
        let report = json(&["show", "env", "-c", context, "--json"]);
        let usages = &report["functions"][0]["examples"][0]["usages"];
        assert_eq!(usages.as_array().unwrap().len(), 1);
        usages[0]["command"].as_str().unwrap().to_string()
    };
    assert_eq!(command("suid"), "env /bin/sh -p");
    assert_eq!(command("sudo"), "env /bin/sh");
}

#[test]
fn writes_a_repeated_command_once() {
    let (_, stdout, _) = excerpt(&["show", "base64", "-f", "file-read", "-i", "/etc/hosts"]);
    assert_eq!(
        stdout,
        "base64\n\
         \n\
         File read (file-read)\n  \
           [unprivileged, sudo, suid]\n    \
             base64 /etc/hosts | base64 --decode\n\
         \n\
         More details: https://gtfobins.org/gtfobins/base64/\n"
    );
}

#[test]
fn shows_capabilities_and_notes() {
    let (_, stdout, _) = excerpt(&["show", "python", "-f", "shell"]);
    assert!(
        stdout.contains("[capabilities] with CAP_SETUID"),
        "{stdout}"
    );
    assert!(stdout.contains("omit the `-p` argument"), "{stdout}");
}

#[test]
fn lists_with_filters() {
    let list = |f: &[&str]| excerpt(&[&["list"], f].concat()).1;
    assert_eq!(list(&["-c", "capabilities"]), "python\n");
    assert_eq!(
        list(&["-f", "inherit"]),
        "apt\napt-get\nless\nrview\nview\nvim\n"
    );
    assert_eq!(list(&[]).lines().count(), 12);
}

#[test]
fn tells_no_results_from_a_mistyped_filter() {
    let (code, stdout, stderr) = excerpt(&["show", "pyton"]);
    assert_eq!((code, stdout.as_str()), (1, ""));
    assert!(stderr.contains("similar names: python"), "{stderr}");

    let (code, _, stderr) = excerpt(&["show", "7z", "-f", "shell"]);
    assert_eq!(code, 1);
    assert!(stderr.contains("nothing for that filter"), "{stderr}");

    let (code, _, stderr) = excerpt(&["show", "7z", "-c", "root"]);
    assert_eq!(code, 2);
    assert!(
        stderr.contains("capabilities, sudo, suid, unprivileged"),
        "{stderr}"
    );
}

#[test]
fn odd_data() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("api.json");
    let path = path.to_str().unwrap();
    let write = |executables: &str| {
        let json = format!(
            r#"{{"functions":{{}},"contexts":{{"sudo":{{"label":"Sudo"}}}},"executables":{executables}}}"#
        );
        std::fs::write(path, json).unwrap();
    };

    write(r#"{"a":{"alias":"b"},"b":{"alias":"a"}}"#);
    let (code, _, stderr) = with_data(path, &["show", "a"]);
    assert_eq!(code, 2);
    assert!(stderr.contains("leads to no executable"), "{stderr}");

    write(r#"{"a":{"functions":{"new":[{"code":"x\u001b[2J\u202e","contexts":{"sudo":null}}]}}}"#);
    let (code, stdout, _) = with_data(path, &["show", "a"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("    x\u{fffd}[2J\u{fffd}\n"), "{stdout:?}");

    let (_, stdout, _) = with_data(path, &["show", "a", "--json"]);
    assert!(stdout.contains(r#""x\u001b[2J\u202e""#), "{stdout:?}");

    write(r#"{"a\nb":{"functions":{"new":[{"code":"x","contexts":{}}],"empty":[]}}}"#);
    assert_eq!(with_data(path, &["list"]).1, "a b\n");

    write(r#"{"a":{"functions":{"new":[{"contexts":{"sudo":null}}]}}}"#);
    assert!(
        with_data(path, &["show", "a"])
            .1
            .contains("has no command for this")
    );

    write("{}");
    assert_eq!(with_data(path, &["list"]).0, 2);
}

#[test]
fn downloads_once_and_then_uses_the_copy() {
    let cache = TempDir::new().unwrap();
    let url = server(vec![("200 OK", good_data())]) + "/a-b";
    for _ in 0..2 {
        gtfoesc(cache.path())
            .args(["--url", &url, "show", "vim"])
            .assert()
            .success()
            .stderr("");
    }
    gtfoesc(cache.path())
        .args(["--url", &url, "--offline", "show", "vim"])
        .assert()
        .success();
    // One site's copy is not used for another, even if the addresses look alike.
    for other in ["https://gtfobins.org", &url.replace("a-b", "a.b")] {
        gtfoesc(cache.path())
            .args(["--url", other, "--offline", "show", "vim"])
            .assert()
            .code(2);
    }
}

#[test]
fn falls_back_to_the_old_copy_with_a_warning() {
    let cache = TempDir::new().unwrap();
    let url = server(vec![
        ("200 OK", good_data()),
        ("500 Internal Server Error", vec![]),
        ("200 OK", b"<html>maintenance</html>".to_vec()),
    ]);
    let show = || {
        parts(
            gtfoesc(cache.path())
                .args(["--url", &url, "show", "vim"])
                .output()
                .unwrap(),
        )
    };
    let (_, first, _) = show();

    let copy = std::fs::read_dir(cache.path().join("gtfoesc"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let ten_days_ago = SystemTime::now() - Duration::from_secs(10 * 24 * 60 * 60);
    std::fs::File::options()
        .write(true)
        .open(&copy)
        .unwrap()
        .set_modified(ten_days_ago)
        .unwrap();

    for reason in ["500", "does not look like GTFOBins"] {
        let (code, stdout, stderr) = show();
        assert_eq!((code, &stdout), (0, &first));
        assert!(stderr.contains(reason), "{stderr}");
        assert!(stderr.contains("(age in days: 10)"), "{stderr}");
    }
    assert_eq!(std::fs::read(copy).unwrap(), good_data());
}

#[test]
fn network_errors_without_a_copy() {
    let cache = TempDir::new().unwrap();
    let error = |url: &str| {
        let (code, stdout, stderr) = parts(
            gtfoesc(cache.path())
                .args(["--url", url, "update"])
                .output()
                .unwrap(),
        );
        assert_eq!((code, stdout.as_str()), (2, ""), "{stderr}");
        stderr
    };
    let huge = vec![b' '; 16 * 1024 * 1024 + 1];
    assert!(error(&server(vec![("200 OK", huge)])).contains("more than 16777216 bytes"));
    assert!(error(&server(vec![("404 Not Found", vec![])])).contains("404"));
    assert!(error("http://example.com").contains("does not use https"));
    assert!(error("https://me:secret@example.com").contains("username or password"));
    // A redirect does not take out of this machine what started without TLS.
    assert!(
        error(&server(vec![(
            "302 Found\r\nlocation: http://127.0.0.2/",
            vec![]
        )]))
        .contains("302")
    );
    assert!(!cache.path().join("gtfoesc").exists());
}
