//! Own the child on the caller's thread. Only pipe I/O may block on helper threads.
use std::{
    io::{self, BufRead, BufReader, ErrorKind, Read, Write},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

const MAX_OUTPUT: u64 = 1024 * 1024;
const POLL: Duration = Duration::from_millis(20);

fn remaining(deadline: Instant, stale: &impl Fn() -> bool) -> io::Result<Duration> {
    if stale() {
        return Err(ErrorKind::Interrupted.into());
    }
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(ErrorKind::TimedOut.into());
    }
    Ok(left.min(POLL))
}

fn receive<T>(
    rx: &Receiver<io::Result<T>>,
    deadline: Instant,
    stale: &impl Fn() -> bool,
) -> io::Result<T> {
    loop {
        match rx.recv_timeout(remaining(deadline, stale)?) {
            Ok(result) => {
                remaining(deadline, stale)?;
                return result;
            }
            Err(RecvTimeoutError::Disconnected) => return Err(ErrorKind::BrokenPipe.into()),
            Err(RecvTimeoutError::Timeout) => (),
        }
    }
}

struct Process(Option<Child>);
impl Process {
    fn spawn(command: &mut Command) -> io::Result<(Self, ChildStdin, ChildStdout)> {
        let mut child = crate::quiet(command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let input = child.stdin.take().unwrap();
        let output = child.stdout.take().unwrap();
        Ok((Self(Some(child)), input, output))
    }

    fn stop(&mut self) {
        let Some(mut child) = self.0.take() else {
            return;
        };
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        let _ = child.kill();
        // Keep the worker available even if termination is delayed by the OS.
        if !matches!(child.try_wait(), Ok(Some(_))) {
            let _ = thread::Builder::new().spawn(move || child.wait());
        }
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Both Pi and the persistent local model use newline-delimited JSON.
/// Pi needs stdin to stay open even while waiting for its reply.
pub(crate) struct JsonProcess {
    child: Process,
    requests: Sender<(Vec<u8>, Vec<u8>)>,
    replies: Receiver<io::Result<String>>,
}
impl JsonProcess {
    pub(crate) fn start(command: &mut Command) -> io::Result<Self> {
        let (child, mut input, output) = Process::spawn(command)?;
        let (requests, incoming) = mpsc::channel::<(Vec<u8>, Vec<u8>)>();
        let (outgoing, replies) = mpsc::channel();
        thread::Builder::new().spawn(move || {
            let mut reader = BufReader::new(output);
            while let Ok((header, body)) = incoming.recv() {
                let sent = input
                    .write_all(&header)
                    .and_then(|_| input.write_all(&body));
                // Release the credentials and large PNG before waiting for inference.
                drop((header, body));
                let result = sent.and_then(|_| read_line(&mut reader));
                let done = result.is_err();
                if outgoing.send(result).is_err() || done {
                    break;
                }
            }
        })?;
        Ok(Self {
            child,
            requests,
            replies,
        })
    }

    pub(crate) fn exchange(
        &mut self,
        mut header: Vec<u8>,
        body: Vec<u8>,
        deadline: Instant,
        stale: &impl Fn() -> bool,
    ) -> io::Result<String> {
        header.push(b'\n');
        let reply = remaining(deadline, stale)
            .and_then(|_| {
                self.requests
                    .send((header, body))
                    .map_err(|_| io::Error::from(ErrorKind::BrokenPipe))
            })
            .and_then(|_| receive(&self.replies, deadline, stale));
        if reply.is_err() {
            // A late reply must never be mistaken for the next request.
            self.child.stop();
        }
        reply
    }
}

fn read_line(reader: &mut impl BufRead) -> io::Result<String> {
    let mut line = String::new();
    reader.take(MAX_OUTPUT + 1).read_line(&mut line)?;
    if line.len() as u64 > MAX_OUTPUT || !line.ends_with('\n') {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(line)
}

/// Tesseract instead expects EOF, and its output can fill the pipe while
/// it is still reading. Run both halves concurrently under one deadline.
pub(crate) fn run_to_end(
    command: &mut Command,
    data: Vec<u8>,
    deadline: Instant,
    stale: &impl Fn() -> bool,
) -> io::Result<String> {
    remaining(deadline, stale)?;
    let (mut process, mut input, output) = Process::spawn(command)?;
    remaining(deadline, stale)?;
    let (sent, writer) = mpsc::channel();
    thread::Builder::new().spawn(move || {
        let _ = sent.send(input.write_all(&data));
    })?;
    let (received, reader) = mpsc::channel();
    thread::Builder::new().spawn(move || {
        let mut text = String::new();
        let result = output.take(MAX_OUTPUT + 1).read_to_string(&mut text);
        let _ = received.send(result.map(|_| text));
    })?;
    receive(&writer, deadline, stale)?;
    let text = receive(&reader, deadline, stale)?;
    if text.len() as u64 > MAX_OUTPUT {
        return Err(ErrorKind::InvalidData.into());
    }
    let child = process.0.as_mut().ok_or(ErrorKind::BrokenPipe)?;
    loop {
        let pause = remaining(deadline, stale)?;
        match child.try_wait()? {
            Some(status) if status.success() => return Ok(text),
            Some(_) => return Err(io::Error::other("OCR process failed")),
            None => thread::sleep(pause),
        }
    }
}

#[cfg(test)]
mod tests;
