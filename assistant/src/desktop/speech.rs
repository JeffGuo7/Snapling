//! Microphone is opened only for a single explicit gesture. This thread owns
//! the stream; no audio callbacks, model or worker stay resident after a turn.
use cpal::{
    Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use serde_json::{Value, json};
use snapling_assistant::Result;
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, Ordering},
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
pub fn installed() -> bool {
    program().is_some_and(|p| {
        p.with_file_name("sensevoice/model.int8.onnx").is_file()
            && p.with_file_name("sensevoice/tokens.txt").is_file()
    })
}

struct Worker(Child);
impl Worker {
    fn start() -> Result<Self> {
        let exe = program().ok_or("speechModel")?;
        let _guard = LISTEN_HASH
            .map(|expected| snapling::companion::verify(&exe, expected))
            .transpose()
            .map_err(|_| "speechModel")?;
        let mut cmd = Command::new(&exe);
        cmd.current_dir(exe.parent().ok_or("speechModel")?)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        Ok(Self(cmd.spawn().map_err(|_| "speechModel")?))
    }

    fn decode(&mut self, pcm: Vec<u8>, signal: &Control) -> Result<String> {
        let mut stdin = self.0.stdin.take().ok_or("speechModel")?;
        let stdout = self.0.stdout.take().ok_or("speechModel")?;
        let pipe = thread::spawn(move || {
            let _ = stdin.write_all(&pcm);
            drop(stdin);
            let mut bytes = Vec::new();
            stdout
                .take(16385)
                .read_to_end(&mut bytes)
                .map_err(|_| "speechModel")?;
            serde_json::from_slice::<Value>(&bytes).map_err(|_| "speechModel")
        });
        let end = Instant::now() + Duration::from_secs(30);
        while !pipe.is_finished() {
            if signal.load(Ordering::Acquire) == CANCEL {
                return Err("cancelled");
            }
            if Instant::now() > end {
                return Err("speechTimeout");
            }
            thread::sleep(Duration::from_millis(15));
        }
        let v = pipe.join().map_err(|_| "speechModel")??;
        if signal.load(Ordering::Acquire) == CANCEL {
            return Err("cancelled");
        }
        if let Some(text) = v["text"].as_str().filter(|s| s.len() <= 8192) {
            return Ok(text.into());
        }
        Err(match v["error"].as_str() {
            Some("silence") => "silence",
            Some("speechInput") => "speechInput",
            _ => "speechModel",
        })
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

#[derive(Default)]
struct Buffer {
    pcm: Vec<i16>,
    peak: f32,
}
impl Buffer {
    /// The native callback only mixes complete frames and writes into the
    /// preallocated buffer. A stalled UI cannot extend this recording.
    fn append<T: Sample + Copy>(&mut self, data: &[T], channels: usize, max: usize)
    where
        f32: FromSample<T>,
    {
        let remaining = max.saturating_sub(self.pcm.len());
        for frame in data.chunks_exact(channels).take(remaining) {
            let mono = frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / channels as f32;
            let mono = if mono.is_finite() {
                mono.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            self.peak = self.peak.max(mono.abs());
            self.pcm.push((mono * 32767.0).round() as i16);
        }
    }
}
fn stream<T: Sample + SizedSample + Copy>(
    device: &Device,
    config: &StreamConfig,
    buf: Arc<Mutex<Buffer>>,
    failed: Arc<AtomicBool>,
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
            move |_| failed.store(true, Ordering::Release),
            None,
        )
        .map_err(|_| MIC)
}

fn capture(signal: &Control, notify: &mut impl FnMut(Value)) -> Result<Vec<u8>> {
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
            thread::sleep(Duration::from_millis(50));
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
            notify(
                json!({"type":"level","value":f32::from(peak)/32768.,"seconds":start.elapsed().as_secs()}),
            );
        }
        return Ok(pcm);
    }
    let device = cpal::default_host().default_input_device().ok_or(MIC)?;
    let supported = device.default_input_config().map_err(|_| MIC)?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let rate = config.sample_rate;
    if !(8000..=192000).contains(&rate) || config.channels == 0 || config.channels > 64 {
        return Err(MIC);
    }
    let buffer = Arc::new(Mutex::new(Buffer {
        pcm: Vec::with_capacity(rate as usize * TIME_LIMIT as usize),
        peak: 0.,
    }));
    let failed = Arc::new(AtomicBool::new(false));
    macro_rules! open {
        ($t:ty) => {
            stream::<$t>(&device, &config, buffer.clone(), failed.clone())?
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
        _ => return Err(MIC),
    };
    if signal.load(Ordering::Acquire) != RECORDING {
        return Err("cancelled");
    }
    rec.play().map_err(|_| MIC)?;
    let start = Instant::now();
    notify(json!({"type":"recording"}));
    while signal.load(Ordering::Acquire) == RECORDING && start.elapsed().as_secs() < TIME_LIMIT {
        if failed.load(Ordering::Acquire) {
            return Err(MIC);
        }
        let peak = std::mem::take(&mut buffer.lock().map_err(|_| MIC)?.peak);
        notify(json!({"type":"level","value":peak,"seconds":start.elapsed().as_secs()}));
        thread::sleep(Duration::from_millis(65));
    }
    drop(rec);
    if signal.load(Ordering::Acquire) == CANCEL {
        return Err("cancelled");
    }
    let mut bytes = rate.to_le_bytes().to_vec();
    let mut data = buffer.lock().map_err(|_| MIC)?;
    bytes.reserve(data.pcm.len() * 2);
    for value in data.pcm.drain(..) {
        bytes.extend_from_slice(&value.to_le_bytes())
    }
    Ok(bytes)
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
        _ => return Err(MIC),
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
            Ok(false) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err(MIC),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
    Err("cancelled")
}
pub fn listen(signal: &Control, mut notify: impl FnMut(Value)) -> Result<String> {
    if signal.load(Ordering::Acquire) != RECORDING {
        return Err("cancelled");
    }
    #[cfg(target_os = "macos")]
    if !(cfg!(debug_assertions) && std::env::var_os("SNAPLING_TEST_PCM").is_some()) {
        if !installed() {
            return Err("speechModel");
        }
        microphone_permission(signal)?;
        if signal.load(Ordering::Acquire) != RECORDING {
            return Err("cancelled");
        }
    }
    let mut worker = Worker::start()?;
    let pcm = capture(signal, &mut notify)?;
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
    fn stereo_downmix_skips_partial_frames_and_stops_at_the_recording_limit() {
        let mut b = Buffer::default();
        b.append(&[0.25f32, 0.75, 0.5, -0.5, 0.8], 2, 4);
        assert_eq!(b.pcm, [16384, 0]);
        assert_eq!(b.peak, 0.5);
        b.append(&[f64::NAN, 1.0, 2., 2., 1., 1.], 2, 4);
        b.append(&[1i16], 1, 4);
        assert_eq!(b.pcm, [16384, 0, 0, 32767]);
        assert_eq!(b.peak, 1.);
    }
    #[test]
    fn signed_and_unsigned_pcm_keep_silence_and_polarity() {
        let mut b = Buffer::default();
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
        assert_eq!(b.pcm.len(), 12);
        for triplet in b.pcm.as_chunks::<3>().0 {
            assert!(triplet[0] < -32000 && triplet[1] == 0 && triplet[2] > 32000);
        }
    }
}
