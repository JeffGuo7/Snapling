//! Own the child on the caller's thread. Only pipe I/O may block on helper threads.
use std::{
    io::{self, BufRead, BufReader, ErrorKind, Read, Write},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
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

/// Pi handles one request per child and cancels it on stdin EOF. Keep the
/// input pipe open until the newline-delimited reply is complete. The caller
/// retains ownership of the child so cancellation can interrupt either pipe.
pub(crate) fn run_pi(
    command: &mut Command,
    mut header: Vec<u8>,
    body: Vec<u8>,
    deadline: Instant,
    stale: &impl Fn() -> bool,
) -> io::Result<String> {
    remaining(deadline, stale)?;
    let (_process, mut input, output) = Process::spawn(command)?;
    remaining(deadline, stale)?;
    let (sent, reply) = mpsc::channel();
    header.push(b'\n');
    thread::Builder::new().spawn(move || {
        let written = input
            .write_all(&header)
            .and_then(|_| input.write_all(&body));
        drop((header, body));
        let result = written.and_then(|_| read_line(&mut BufReader::new(output)));
        let _ = sent.send(result);
    })?;
    receive(&reply, deadline, stale)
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
