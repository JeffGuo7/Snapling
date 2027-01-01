//! Local, task-scoped media. Never pass bytes, paths or handles to the planner.
use super::tr;
use snapling::plugins::actions::Media;
use snapling_assistant::{Result, book::read_file};
use std::io::{Cursor, Write};
const BAD: &str = "mediaInvalid";
const LIMIT: usize = 16 * 1024 * 1024;

pub struct Asset {
    ext: &'static str,
    bytes: Vec<u8>,
    pub summary: String,
}
impl Asset {
    pub fn save(self, stop: impl Fn() -> bool) -> Result<String> {
        let p = rfd::FileDialog::new()
            .set_file_name(format!("Snapling.{}", self.ext))
            .add_filter(self.ext, &[self.ext])
            .save_file()
            .ok_or("cancelled")?;
        if stop() {
            return Err("cancelled");
        }
        self.persist(&p, &stop)?;
        Ok(format!(
            "{} · {}",
            tr("saved"),
            p.file_name().unwrap_or_default().to_string_lossy()
        ))
    }
    fn persist(&self, p: &std::path::Path, stop: &impl Fn() -> bool) -> Result<()> {
        if !p
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case(self.ext))
            || p.file_name()
                .is_none_or(|s| s.to_string_lossy().contains(':'))
        {
            return Err("saveError");
        }
        let mut tmp = tempfile::NamedTempFile::new_in(p.parent().ok_or("saveError")?)
            .map_err(|_| "saveError")?;
        tmp.write_all(&self.bytes)
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|_| "saveError")?;
        if stop() {
            return Err("cancelled");
        }
        tmp.persist_noclobber(p).map_err(|_| "saveError")?;
        Ok(())
    }
}
pub enum Output {
    Text(String),
    File(Asset),
}

pub fn run(ops: &[Media], stop: &impl Fn() -> bool) -> Result<Output> {
    let ext = ops.first().ok_or(BAD)?.ext();
    let p = rfd::FileDialog::new()
        .add_filter(ext, &[ext])
        .pick_file()
        .ok_or("cancelled")?;
    if stop() {
        return Err("cancelled");
    }
    if !p.extension().is_some_and(|s| s.eq_ignore_ascii_case(ext)) {
        return Err(BAD);
    }
    let data = read_file(&p, LIMIT).map_err(|_| BAD)?;
    apply(ops, data, stop)
}
fn apply(ops: &[Media], mut bytes: Vec<u8>, stop: &impl Fn() -> bool) -> Result<Output> {
    for (i, &op) in ops.iter().enumerate() {
        if stop() {
            return Err("cancelled");
        }
        let out = match op {
            Media::Gray | Media::ImageInfo => image(op, &bytes, stop)?,
            Media::Mono | Media::AudioInfo => wave(op, &bytes, stop)?,
        };
        if i + 1 == ops.len() {
            return Ok(out);
        }
        let Output::File(asset) = out else {
            return Err(BAD);
        };
        if asset.ext != ops[i + 1].ext() {
            return Err(BAD);
        }
        bytes = asset.bytes;
    }
    Err(BAD)
}
fn image(op: Media, bytes: &[u8], stop: &impl Fn() -> bool) -> Result<Output> {
    use png::{BitDepth::Eight, ColorType::*};
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_limits(png::Limits { bytes: LIMIT * 2 });
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|_| BAD)?;
    let (w, h) = reader.info().size();
    if reader.info().animation_control.is_some()
        || w > 16384
        || h > 16384
        || u64::from(w) * u64::from(h) > 8_388_608
    {
        return Err(BAD);
    }
    let mut data = vec![
        0;
        reader
            .output_buffer_size()
            .filter(|&n| n <= LIMIT * 2)
            .ok_or(BAD)?
    ];
    let frame = reader.next_frame(&mut data).map_err(|_| BAD)?;
    reader.finish().map_err(|_| BAD)?;
    let summary = format!("PNG · {w} × {h} px");
    if op.returns_text() {
        return Ok(Output::Text(summary));
    }
    let alpha = matches!(frame.color_type, Rgba | GrayscaleAlpha);
    let stride = frame.color_type.samples();
    let out_stride = if alpha { 2 } else { 1 };
    for i in 0..w as usize * h as usize {
        if i % 65536 == 0 && stop() {
            return Err("cancelled");
        }
        let p = i * stride;
        let luma = match frame.color_type {
            Grayscale | GrayscaleAlpha => data[p],
            Rgb | Rgba => {
                ((77 * u32::from(data[p])
                    + 150 * u32::from(data[p + 1])
                    + 29 * u32::from(data[p + 2])
                    + 128)
                    >> 8) as u8
            }
            _ => return Err(BAD),
        };
        data[i * out_stride] = luma;
        if alpha {
            data[i * out_stride + 1] = data[p + stride - 1]
        }
    }
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(if alpha { GrayscaleAlpha } else { Grayscale });
    enc.set_depth(Eight);
    enc.set_compression(png::Compression::Fast);
    let mut writer = enc.write_header().map_err(|_| BAD)?;
    writer
        .write_image_data(&data[..w as usize * h as usize * out_stride])
        .map_err(|_| BAD)?;
    writer.finish().map_err(|_| BAD)?;
    if out.len() > LIMIT {
        return Err(BAD);
    }
    Ok(Output::File(Asset {
        bytes: out,
        summary,
        ext: "png",
    }))
}
// Deliberately accept only uncompressed little-endian PCM16. Rebuild the
// header so the copy carries no private metadata or stale channel offsets.
fn wave(op: Media, bytes: &[u8], stop: &impl Fn() -> bool) -> Result<Output> {
    let le = |b: &[u8]| u32::from_le_bytes(b[..4].try_into().unwrap());
    if bytes.len() < 44
        || &bytes[..4] != b"RIFF"
        || &bytes[8..12] != b"WAVE"
        || le(&bytes[4..]) as usize != bytes.len() - 8
    {
        return Err(BAD);
    }
    let (mut fmt, mut samples) = (None, None);
    let mut tail = &bytes[12..];
    while !tail.is_empty() {
        if tail.len() < 8 {
            return Err(BAD);
        }
        let size = le(&tail[4..]) as usize;
        let chunk = tail.get(8..8 + size).ok_or(BAD)?;
        match &tail[..4] {
            b"fmt " if fmt.is_none() && size >= 16 => fmt = Some(chunk),
            b"data" if samples.is_none() => samples = Some(chunk),
            b"fmt " | b"data" => return Err(BAD),
            _ => {}
        }
        tail = tail.get(8 + size + size % 2..).ok_or(BAD)?;
    }
    let fmt = fmt.ok_or(BAD)?;
    let samples = samples.ok_or(BAD)?;
    let channels = u16::from_le_bytes([fmt[2], fmt[3]]);
    let rate = le(&fmt[4..]);
    if fmt[..2] != [1, 0]
        || fmt[14..16] != [16, 0]
        || !(1..=2).contains(&channels)
        || !(1..=384000).contains(&rate)
        || fmt[12..14] != (channels * 2).to_le_bytes()
        || le(&fmt[8..]) != rate * 2 * u32::from(channels)
        || samples.is_empty()
        || !samples.len().is_multiple_of(channels as usize * 2)
    {
        return Err(BAD);
    }
    let frames = samples.len() / (channels as usize * 2);
    let describe = |count| {
        format!(
            "WAV · {rate} Hz · {count} ch · {:.2} s",
            frames as f64 / rate as f64
        )
    };
    if op.returns_text() {
        return Ok(Output::Text(describe(channels)));
    }
    let size = frames as u32 * 2;
    let mut out = Vec::with_capacity(size as usize + 44);
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend(b"\x02\0\x10\0data");
    out.extend(size.to_le_bytes());
    if channels == 1 {
        out.extend(samples)
    } else {
        for (i, pair) in samples.as_chunks::<4>().0.iter().enumerate() {
            if i % 65536 == 0 && stop() {
                return Err("cancelled");
            }
            let sample = |a, b| i32::from(i16::from_le_bytes([a, b]));
            let mean = (sample(pair[0], pair[1]) + sample(pair[2], pair[3])) / 2;
            out.extend((mean as i16).to_le_bytes());
        }
    }
    Ok(Output::File(Asset {
        bytes: out,
        summary: describe(1),
        ext: "wav",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn picture() -> Vec<u8> {
        let mut bytes = vec![];
        let mut enc = png::Encoder::new(&mut bytes, 2, 1);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        writer
            .write_image_data(&[255, 0, 0, 127, 0, 255, 0, 255])
            .unwrap();
        writer.finish().unwrap();
        bytes
    }
    fn stereo() -> Vec<u8> {
        let mut b=b"RIFF\x2c\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x40\x1f\0\0\x00\x7d\0\0\x04\0\x10\0data\x08\0\0\0".to_vec();
        for v in [i16::MAX, i16::MAX, i16::MIN, i16::MIN] {
            b.extend(v.to_le_bytes());
        }
        b
    }
    #[test]
    fn png_preserves_alpha_and_rejects_wrong_extension_and_overwrites() {
        let Output::File(asset) = apply(&[Media::Gray], picture(), &|| false).unwrap() else {
            panic!()
        };
        let mut reader = png::Decoder::new(Cursor::new(&asset.bytes))
            .read_info()
            .unwrap();
        let mut buf = [0; 4];
        reader.next_frame(&mut buf).unwrap();
        assert_eq!(buf, [77, 127, 149, 255]);
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("copy.png");
        assert!(asset.persist(&p.with_extension("wav"), &|| false).is_err());
        assert_eq!(asset.persist(&p, &|| true), Err("cancelled"));
        assert!(!p.exists());
        asset.persist(&p, &|| false).unwrap();
        assert!(asset.persist(&p, &|| false).is_err());
        assert_eq!(std::fs::read(&p).unwrap(), asset.bytes);
    }
    #[test]
    fn wave_is_rebuilt_and_safe_for_full_scale_pcm() {
        let Output::File(asset) = apply(&[Media::Mono], stereo(), &|| false).unwrap() else {
            panic!()
        };
        assert_eq!(&asset.bytes[44..], &[255, 127, 0, 128]);
        let Output::Text(info) =
            apply(&[Media::Mono, Media::AudioInfo], stereo(), &|| false).unwrap()
        else {
            panic!()
        };
        assert!(info.contains("8000 Hz · 1 ch"));
        let mut invalid = stereo();
        invalid[22] = 0;
        assert!(apply(&[Media::AudioInfo], invalid, &|| false).is_err());
        assert!(apply(&[Media::Mono, Media::Gray], stereo(), &|| false).is_err());
        assert!(apply(&[Media::Gray], picture(), &|| true).is_err());
        for i in 0..stereo().len() {
            assert!(apply(&[Media::Mono], stereo()[..i].to_vec(), &|| false).is_err());
        }
    }
}
