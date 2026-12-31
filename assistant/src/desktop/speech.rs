//! Microphone is opened only for a single explicit gesture. This thread owns
//! the stream; no audio callbacks, model or worker stay resident after a turn.
#[path = "../../speech/src/protocol.rs"]
pub(crate) mod protocol;
use cpal::{
    Device, ErrorKind, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use protocol::Pack;
use serde_json::{Value, json};
use snapling_assistant::Result;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError, sync_channel};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU8, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
pub const RECORDING: u8 = 0;
pub const FINISH: u8 = 1;
pub const CANCEL: u8 = 2;
pub type Control = Arc<AtomicU8>;
const MIC: &str = "microphone";
const TIME_LIMIT: u64 = 30;

const LISTEN_HASH: Option<&str> = option_env!("SNAPLING_LISTEN_SHA256");

fn program() -> Option<PathBuf> {
    if !cfg!(debug_assertions) && LISTEN_HASH.is_none() {
        return None;
    }
    let sibling = std::env::current_exe()
        .ok()?
        .with_file_name(format!("snapling-listen{}", std::env::consts::EXE_SUFFIX));
    if sibling.is_file() {
        return Some(sibling);
    }
    let path = std::env::current_exe()
        .ok()?
        .with_file_name("speech")
        .join(format!("snapling-listen{}", std::env::consts::EXE_SUFFIX));
    if path.is_file() {
        return Some(path);
    }
    #[cfg(debug_assertions)]
    {
        let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("speech/target/release")
            .join(format!("snapling-listen{}", std::env::consts::EXE_SUFFIX));
        if dev.is_file() {
            return Some(dev);
        }
    }
    None
}
pub fn installed() -> Vec<&'static str> {
    let Some(exe) = program() else {
        return vec![];
    };
    ["light", "multi"]
        .into_iter()
        .filter(|id| {
            let Some(pack) = Pack::parse(id) else {
                return false;
            };
            let Some(root) = protocol::model_dir(pack, &exe) else {
                return false;
            };
            pack.assets(&root).into_iter().all(|(file, size, _)| {
                root.join(file)
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file() && m.len() == size)
            })
        })
        .collect()
}

struct Frame {
    audio: Vec<u8>,
    last: bool,
}

fn exchange(stdin: &mut impl Write, stdout: &mut impl BufRead, frame: Frame) -> Result<Value> {
    if frame.audio.len() > protocol::MAX_BYTES as usize {
        return Err("speechInput");
    }
    let len = frame.audio.len() as u32 | if frame.last { protocol::LAST } else { 0 };
    stdin
        .write_all(&len.to_le_bytes())
        .and_then(|_| stdin.write_all(&frame.audio))
        .and_then(|_| stdin.flush())
        .map_err(|_| "speechModel")?;
    let mut bytes = Vec::new();
    stdout
        .take(16385)
        .read_until(b'\n', &mut bytes)
        .map_err(|_| "speechModel")?;
    if bytes.last() != Some(&b'\n') || bytes.len() > 16384 {
        return Err("speechModel");
    }
    let v = serde_json::from_slice::<Value>(&bytes).map_err(|_| "speechModel")?;
    if let Some(code) = v["error"].as_str() {
        return Err(match code {
            "silence" => "silence",
            "speechInput" => "speechInput",
            _ => "speechModel",
        });
    }
    let field = if frame.last { "text" } else { "partial" };
    if !v[field]
        .as_str()
        .is_some_and(|s| s.len() <= 8192 && !s.chars().any(char::is_control))
    {
        return Err("speechModel");
    }
    Ok(v)
}

// One recording, one process, one request in flight. Neither audio callbacks
// nor the UI ever wait on inference or model I/O. No accumulating snapshot queue.
struct Worker {
    child: Child,
    frames: SyncSender<Frame>,
    replies: Receiver<Result<Value>>,
    pending: bool,
    previews: u32,
    next: Duration,
}
impl Worker {
    fn start(model: &str) -> Result<Self> {
        Pack::parse(model).ok_or("speechModel")?;
        let exe = program().ok_or("speechModel")?;
        let _guard = LISTEN_HASH
            .map(|expected| snapling::companion::verify(&exe, expected))
            .transpose()
            .map_err(|_| "speechModel")?;
        let mut cmd = Command::new(&exe);
        cmd.current_dir(exe.parent().ok_or("speechModel")?)
            .args(["--session", model])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd.spawn().map_err(|_| "speechModel")?;
        let mut stdin = child.stdin.take().ok_or("speechModel")?;
        let mut stdout = BufReader::new(child.stdout.take().ok_or("speechModel")?);
        let (frames, requests) = sync_channel::<Frame>(1);
        let (response, replies) = sync_channel(1);
        thread::spawn(move || {
            while let Ok(frame) = requests.recv() {
                let last = frame.last;
                let reply = exchange(&mut stdin, &mut stdout, frame);
                let done = last || reply.is_err();
                if response.send(reply).is_err() || done {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            frames,
            replies,
            pending: false,
            previews: 0,
            next: Duration::from_millis(900),
        })
    }

    fn partial(
        &mut self,
        elapsed: Duration,
        snapshot: impl FnOnce() -> Result<Vec<u8>>,
        notify: &mut impl FnMut(Value),
    ) -> Result<()> {
        if self.pending {
            match self.replies.try_recv() {
                Ok(v) => {
                    self.pending = false;
                    let v = v?;
                    if let Some(text) = v["partial"].as_str().filter(|s| !s.is_empty()) {
                        notify(json!({"type":"partial","text":text}));
                    }
                }
                Err(TryRecvError::Empty) => return Ok(()),
                Err(TryRecvError::Disconnected) => return Err("speechModel"),
            }
        }
        if elapsed >= self.next && self.previews < protocol::MAX_PREVIEWS {
            self.frames
                .try_send(Frame {
                    audio: snapshot()?,
                    last: false,
                })
                .map_err(|_| "speechModel")?;
            self.previews += 1;
            // Limit the total work on long recordings. Full-quality decode on release.
            self.next = elapsed
                + Duration::from_millis(match self.previews {
                    1..=3 => 950,
                    4..=7 => 1600,
                    _ => 2600,
                });
            self.pending = true;
        }
        Ok(())
    }

    fn receive(&mut self, signal: &Control, end: Instant) -> Result<Value> {
        loop {
            if signal.load(Ordering::Acquire) == CANCEL {
                return Err("cancelled");
            }
            if Instant::now() > end {
                return Err("speechTimeout");
            }
            match self.replies.recv_timeout(Duration::from_millis(15)) {
                Ok(v) => return v,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Err("speechModel"),
            }
        }
    }

    fn decode(&mut self, pcm: Vec<u8>, signal: &Control) -> Result<String> {
        let end = Instant::now() + Duration::from_secs(30);
        if self.pending {
            self.receive(signal, end)?;
        }
        if signal.load(Ordering::Acquire) == CANCEL {
            return Err("cancelled");
        }
        self.frames
            .try_send(Frame {
                audio: pcm,
                last: true,
            })
            .map_err(|_| "speechModel")?;
        let v = self.receive(signal, end)?;
        if signal.load(Ordering::Acquire) == CANCEL {
            return Err("cancelled");
        }
        v["text"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .ok_or("silence")
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

struct Buffer {
    // Keep the wire format in one allocation. A preview needs a single
    // bounded copy; finishing transfers ownership without re-encoding.
    bytes: Vec<u8>,
    peak: f32,
}
impl Buffer {
    fn new(rate: u32) -> Self {
        let mut bytes = Vec::with_capacity(4 + rate as usize * TIME_LIMIT as usize * 2);
        bytes.extend_from_slice(&rate.to_le_bytes());
        Self { bytes, peak: 0. }
    }
    fn frames(&self) -> usize {
        (self.bytes.len() - 4) / 2
    }
    #[cfg(test)]
    fn samples(&self) -> Vec<i16> {
        self.bytes[4..]
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(i16::from_le_bytes)
            .collect()
    }
    /// The native callback only mixes complete frames and writes into the
    /// preallocated buffer. A stalled UI cannot extend this recording.
    fn append<T: Sample + Copy>(&mut self, data: &[T], channels: usize, max: usize)
    where
        f32: FromSample<T>,
    {
        let remaining = max.saturating_sub(self.frames());
        for frame in data.chunks_exact(channels).take(remaining) {
            let mono = frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / channels as f32;
            let mono = if mono.is_finite() {
                mono.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            self.peak = self.peak.max(mono.abs());
            self.bytes
                .extend_from_slice(&((mono * 32767.0).round() as i16).to_le_bytes());
        }
    }
}
fn microphone_error(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::PermissionDenied => "micDenied",
        ErrorKind::DeviceBusy => "micBusy",
        ErrorKind::DeviceNotAvailable
        | ErrorKind::HostUnavailable
        | ErrorKind::StreamInvalidated => "micUnavailable",
        ErrorKind::UnsupportedConfig => "micFormat",
        _ => MIC,
    }
}

// CPAL reports recoverable notifications through the same callback as failures.
// In particular, WASAPI microphone arrays can signal a discontinuity at startup
// and keep delivering frames. Only ignore these events on an existing stream.
fn report_stream_event(failure: &OnceLock<&'static str>, kind: ErrorKind) {
    if !matches!(
        kind,
        ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged
    ) {
        let _ = failure.set(microphone_error(kind));
    }
}

fn stream<T: Sample + SizedSample + Copy>(
    device: &Device,
    config: &StreamConfig,
    buf: Arc<Mutex<Buffer>>,
    failure: Arc<OnceLock<&'static str>>,
) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    let max = config.sample_rate as usize * TIME_LIMIT as usize;
    device
        .build_input_stream(
            *config,
            move |data: &[T], _| {
                if let Ok(mut audio) = buf.lock() {
                    audio.append(data, channels, max);
                }
            },
            move |e| report_stream_event(&failure, e.kind()),
            None,
        )
        .map_err(|e| microphone_error(e.kind()))
}

fn snapshot(buffer: &Mutex<Buffer>, count: usize) -> Result<Vec<u8>> {
    // Allocate before locking. Incoming callbacks only append after this prefix.
    let len = 4 + 2 * count;
    let mut bytes = Vec::with_capacity(len);
    let audio = buffer.lock().map_err(|_| MIC)?;
    bytes.extend_from_slice(audio.bytes.get(..len).ok_or("speechInput")?);
    Ok(bytes)
}

fn capture(
    signal: &Control,
    worker: &mut Worker,
    notify: &mut impl FnMut(Value),
) -> Result<Vec<u8>> {
    // In debug test runs only, feed a synthetic *waveform* through the real
    // inference path. No transcript or recognized action is injected.
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("SNAPLING_TEST_PCM") {
        let pcm = snapling_assistant::book::read_file(std::path::Path::new(&path), 12_000_000)?;
        let rate = u32::from_le_bytes(pcm.get(..4).ok_or(MIC)?.try_into().map_err(|_| MIC)?);
        if !(8000..=192000).contains(&rate) {
            return Err(MIC);
        }
        let mut position = 4;
        let start = Instant::now();
        notify(json!({"type":"recording"}));
        while signal.load(Ordering::Acquire) == RECORDING && start.elapsed().as_secs() < TIME_LIMIT
        {
            thread::park_timeout(Duration::from_millis(50));
            let end = (4 + (start.elapsed().as_millis() * u128::from(rate) / 1000) as usize * 2)
                .min(pcm.len());
            let peak = pcm[position..end]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| i16::from_le_bytes(*b).unsigned_abs())
                .max()
                .unwrap_or(0);
            position = end;
            worker.partial(start.elapsed(), || Ok(pcm[..end].to_vec()), notify)?;
            notify(
                json!({"type":"level","value":f32::from(peak)/32768.,"seconds":start.elapsed().as_secs()}),
            );
        }
        return Ok(pcm);
    }
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("micUnavailable")?;
    let supported = device
        .default_input_config()
        .map_err(|e| microphone_error(e.kind()))?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let rate = config.sample_rate;
    if !(8000..=192000).contains(&rate) || config.channels == 0 || config.channels > 64 {
        return Err("micFormat");
    }
    let buffer = Arc::new(Mutex::new(Buffer::new(rate)));
    let failure = Arc::new(OnceLock::new());
    macro_rules! open {
        ($t:ty) => {
            stream::<$t>(&device, &config, buffer.clone(), failure.clone())?
        };
    }
    let rec = match format {
        SampleFormat::F32 => open!(f32),
        SampleFormat::F64 => open!(f64),
        SampleFormat::I8 => open!(i8),
        SampleFormat::I16 => open!(i16),
        SampleFormat::I24 => open!(cpal::I24),
        SampleFormat::I32 => open!(i32),
        SampleFormat::I64 => open!(i64),
        SampleFormat::U8 => open!(u8),
        SampleFormat::U16 => open!(u16),
        SampleFormat::U24 => open!(cpal::U24),
        SampleFormat::U32 => open!(u32),
        SampleFormat::U64 => open!(u64),
        _ => return Err("micFormat"),
    };
    if signal.load(Ordering::Acquire) != RECORDING {
        return Err("cancelled");
    }
    rec.play().map_err(|e| microphone_error(e.kind()))?;
    let start = Instant::now();
    let mut last_frame = start;
    let mut frames = 0;
    notify(json!({"type":"recording"}));
    while signal.load(Ordering::Acquire) == RECORDING && start.elapsed().as_secs() < TIME_LIMIT {
        if let Some(&key) = failure.get() {
            return Err(key);
        }
        // A quiet input still supplies frames. A stalled device does not.
        let (count, peak) = {
            let mut audio = buffer.lock().map_err(|_| MIC)?;
            (audio.frames(), std::mem::take(&mut audio.peak))
        };
        if count != frames {
            frames = count;
            last_frame = Instant::now();
        } else if last_frame.elapsed() >= Duration::from_secs(3) {
            return Err("micStalled");
        }
        worker.partial(start.elapsed(), || snapshot(&buffer, count), notify)?;
        notify(json!({"type":"level","value":peak,"seconds":start.elapsed().as_secs()}));
        // Keep the meter inexpensive. Finish/Esc wake this worker immediately
        // instead of waiting for the next meter update. Atomic state stays
        // authoritative even on a spurious wake-up.
        thread::park_timeout(Duration::from_millis(65));
    }
    drop(rec);
    if signal.load(Ordering::Acquire) == CANCEL {
        return Err("cancelled");
    }
    if let Some(&key) = failure.get() {
        return Err(key);
    }
    let mut data = buffer.lock().map_err(|_| MIC)?;
    Ok(std::mem::take(&mut data.bytes))
}
#[cfg(target_os = "macos")]
fn microphone_permission(signal: &Control) -> Result<()> {
    use objc2_av_foundation::{AVAuthorizationStatus as Status, AVCaptureDevice, AVMediaTypeAudio};
    // SAFETY: audio is an AVFoundation constant. Both calls require an audio
    // or video type. The system retains the completion block, which owns a
    // channel only (no UI objects or borrowed data on the callback queue).
    let audio = unsafe { AVMediaTypeAudio }.ok_or(MIC)?;
    match unsafe { AVCaptureDevice::authorizationStatusForMediaType(audio) } {
        Status::Authorized => return Ok(()),
        Status::NotDetermined => {}
        _ => return Err("micDenied"),
    }
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    let reply = block2::RcBlock::new(move |allowed: objc2::runtime::Bool| {
        let _ = send.try_send(allowed.as_bool());
    });
    unsafe {
        AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &reply);
    }
    let start = Instant::now();
    while signal.load(Ordering::Acquire) == RECORDING && start.elapsed().as_secs() < 60 {
        match receive.recv_timeout(Duration::from_millis(100)) {
            Ok(true) => return Ok(()),
            Ok(false) => return Err("micDenied"),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err(MIC),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
    Err("cancelled")
}
pub fn listen(signal: &Control, model: &str, mut notify: impl FnMut(Value)) -> Result<String> {
    if signal.load(Ordering::Acquire) != RECORDING {
        return Err("cancelled");
    }
    #[cfg(target_os = "macos")]
    if !(cfg!(debug_assertions) && std::env::var_os("SNAPLING_TEST_PCM").is_some()) {
        if !installed().contains(&model) {
            return Err("speechModel");
        }
        microphone_permission(signal)?;
        if signal.load(Ordering::Acquire) != RECORDING {
            return Err("cancelled");
        }
    }
    let mut worker = Worker::start(model)?;
    let pcm = capture(signal, &mut worker, &mut notify)?;
    if signal.load(Ordering::Acquire) == CANCEL {
        return Err("cancelled");
    }
    notify(json!({"type":"decoding"}));
    worker.decode(pcm, signal)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_discontinuity_is_not_a_fatal_microphone_error() {
        let failure = OnceLock::new();
        for event in [
            ErrorKind::Xrun,
            ErrorKind::Xrun,
            ErrorKind::RealtimeDenied,
            ErrorKind::DeviceChanged,
        ] {
            report_stream_event(&failure, event);
            assert!(failure.get().is_none());
        }
        report_stream_event(&failure, ErrorKind::PermissionDenied);
        report_stream_event(&failure, ErrorKind::Xrun);
        report_stream_event(&failure, ErrorKind::BackendError);
        assert_eq!(failure.get(), Some(&"micDenied"));
    }
    #[test]
    fn real_capture_failures_remain_fatal_and_actionable() {
        for (kind, key) in [
            (ErrorKind::DeviceBusy, "micBusy"),
            (ErrorKind::StreamInvalidated, "micUnavailable"),
            (ErrorKind::DeviceNotAvailable, "micUnavailable"),
            (ErrorKind::UnsupportedConfig, "micFormat"),
            (ErrorKind::BackendError, MIC),
        ] {
            let failure = OnceLock::new();
            report_stream_event(&failure, kind);
            assert_eq!(failure.get(), Some(&key));
        }
    }
    #[test]
    fn stereo_downmix_skips_partial_frames_and_stops_at_the_recording_limit() {
        let mut b = Buffer::new(16000);
        b.append(&[0.25f32, 0.75, 0.5, -0.5, 0.8], 2, 4);
        assert_eq!(b.samples(), [16384, 0]);
        assert_eq!(b.peak, 0.5);
        b.append(&[f64::NAN, 1.0, 2., 2., 1., 1.], 2, 4);
        b.append(&[1i16], 1, 4);
        assert_eq!(b.samples(), [16384, 0, 0, 32767]);
        assert_eq!(b.peak, 1.);
    }
    #[test]
    fn signed_and_unsigned_pcm_keep_silence_and_polarity() {
        let mut b = Buffer::new(16000);
        b.append(&[0u8, 128, 255], 1, 12);
        b.append(&[i16::MIN, 0, i16::MAX], 1, 12);
        b.append(
            &[
                cpal::I24::new(-8_388_608).unwrap(),
                cpal::I24::EQUILIBRIUM,
                cpal::I24::new(8_388_607).unwrap(),
            ],
            1,
            12,
        );
        b.append(
            &[
                cpal::U24::new(0).unwrap(),
                cpal::U24::EQUILIBRIUM,
                cpal::U24::new(16_777_215).unwrap(),
            ],
            1,
            12,
        );
        assert_eq!(b.samples().len(), 12);
        for triplet in b.samples().as_chunks::<3>().0 {
            assert!(triplet[0] < -32000 && triplet[1] == 0 && triplet[2] > 32000);
        }
    }

    #[test]
    fn array_preview_is_an_immutable_prefix_of_the_final_audio() {
        let mut b = Buffer::new(48_000);
        let start = b.bytes.as_ptr();
        b.append(&[0.0f32, 1., 0., 1.], 4, 2);
        let b = Mutex::new(b);
        let preview = snapshot(&b, 1).unwrap();
        b.lock().unwrap().append(&[-1i16; 8], 4, 2);
        assert_eq!(snapshot(&b, 1).unwrap(), preview);
        assert_eq!(preview, [0x80, 0xbb, 0, 0, 0, 64]);
        assert_eq!(snapshot(&b, 3), Err("speechInput"));
        let b = b.into_inner().unwrap();
        assert_eq!(b.bytes.as_ptr(), start);
        assert_eq!(b.frames(), 2);
        assert_eq!(b.samples(), [16384, -1]);
    }

    #[test]
    fn previews_and_final_results_cannot_be_confused() {
        let send = |last: bool, mut output: &[u8]| {
            let mut sent = Vec::new();
            let answer = exchange(
                &mut sent,
                &mut output,
                Frame {
                    audio: vec![0x80, 0x3e, 0, 0, 0xff, 0xff, 1, 0],
                    last,
                },
            );
            assert_eq!(
                &sent[0..4],
                &(if last { 8 | protocol::LAST } else { 8 }).to_le_bytes()
            );
            assert_eq!(&sent[4..], &[128, 62, 0, 0, 255, 255, 1, 0]);
            answer
        };
        let draft = b"{\"partial\":\"3\"}\n";
        assert_eq!(send(false, draft).unwrap()["partial"], "3");
        assert_eq!(send(true, draft), Err("speechModel"));
        assert_eq!(send(true, b"{\"error\":\"silence\"}\n"), Err("silence"));
        assert_eq!(send(true, b"{\"text\":\"6\"}"), Err("speechModel"));
        assert_eq!(send(false, &[1u8; 20000]), Err("speechModel"));
    }
}
