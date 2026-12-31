//! Notices new request files. A thread only looks at the folder and asks Archicad's JSON
//! interface to run a command of this add-on, which Archicad does on its main thread. The
//! thread never touches the API.
//!
//! The add-on has to stay in memory while the thread runs: [`stop`] ends it before an unload.

use std::cell::RefCell;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use archicad::commands::Command;
use archicad::{Error, Result};

use crate::harness::folder;
use crate::requests;

static STOP: AtomicBool = AtomicBool::new(false);

thread_local! {
    static THREAD: RefCell<Option<JoinHandle<()>>> = const { RefCell::new(None) };
}

/// Registers the command `RustSelfTest.RunRequests`, which runs `handle`, and watches for
/// requests. Call it while the add-on loads.
pub fn start(handle: fn() -> Result<()>) -> Result<()> {
    Command::new("RustSelfTest", "RunRequests").register(move |_| {
        handle()?;
        Ok(String::new())
    })?;
    std::fs::create_dir_all(requests::requests()).map_err(|e| Error::Other(e.to_string()))?;
    STOP.store(false, Ordering::SeqCst);
    let thread = thread::Builder::new()
        .name("selftest-watcher".into())
        .spawn(watch)
        .map_err(|e| Error::Other(e.to_string()))?;
    THREAD.set(Some(thread));
    Ok(())
}

pub fn stop() {
    STOP.store(true, Ordering::SeqCst);
    if let Some(thread) = THREAD.take() {
        let _ = thread.join();
    }
}

fn stopping() -> bool {
    STOP.load(Ordering::SeqCst)
}

fn watch() {
    let mut last = String::new();
    note("watching", &mut last);
    while !stopping() {
        if !requests::pending("req").is_empty()
            && let Err(error) = ask()
        {
            note(&error.to_string(), &mut last);
        }
        for _ in 0..10 {
            if stopping() {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Says in `watcher.log` what goes on, without repeating itself.
fn note(what: &str, last: &mut String) {
    if what != last {
        let _ = std::fs::write(folder().join("watcher.log"), format!("{what}\n"));
        *last = what.to_string();
    }
}

/// Posts the command and waits for the reply, which comes when the requests are done.
fn ask() -> std::io::Result<()> {
    // 19723 is the first Archicad running; the file `port` names another.
    let port = std::fs::read_to_string(folder().join("port"))
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .unwrap_or(19723);
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(1))?;
    stream.write_all(request().as_bytes())?;
    stream.set_read_timeout(Some(Duration::from_millis(200)))?;
    let mut buffer = [0u8; 4096];
    // Checked often, so that stopping does not wait for a long test run.
    while !stopping() {
        match stream.read(&mut buffer) {
            Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
            Ok(n) => {
                let reply = String::from_utf8_lossy(&buffer[..n]);
                if reply.contains("\"succeeded\":false") || reply.contains("\"error\"") {
                    return Err(std::io::Error::other(reply.into_owned()));
                }
                return Ok(());
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn request() -> String {
    let body = concat!(
        r#"{"command":"API.ExecuteAddOnCommand","parameters":{"addOnCommandId":"#,
        r#"{"commandNamespace":"RustSelfTest","commandName":"RunRequests"},"#,
        r#""addOnCommandParameters":{}}}"#
    );
    format!(
        "POST / HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}
