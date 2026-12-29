//! Blocking WinHTTP, only used on the update worker. No credential or cookie reuse.
use super::{Error, Result};
use crate::platform::wide;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn new(raw: *mut c_void) -> Result<Self> {
        if raw.is_null() {
            #[cfg(test)]
            eprintln!("WinHTTP: {}", std::io::Error::last_os_error());
            Err(Error::Network)
        } else {
            Ok(Self(raw))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn ok(value: i32) -> Result<()> {
    if value == 0 {
        Err(Error::Network)
    } else {
        Ok(())
    }
}

const ASSETS: &str = "release-assets.githubusercontent.com";
fn asset_path(url: &str) -> Result<&str> {
    url.strip_prefix("https://")
        .and_then(|s| s.strip_prefix(ASSETS))
        .filter(|s| s.starts_with('/') && s.bytes().all(|b| b.is_ascii_graphic() && b != b'\\'))
        .ok_or(Error::Invalid)
}

struct Response {
    req: Handle,
    _conn: Handle,
    _session: Handle,
}
impl Response {
    fn read(&self, buf: &mut [u8]) -> Result<usize> {
        let mut n = 0;
        unsafe {
            ok(WinHttpReadData(
                self.req.0,
                buf.as_mut_ptr().cast(),
                buf.len().min(65536) as u32,
                &mut n,
            ))?
        }
        Ok(n as usize)
    }
}

fn request(host: &str, path: &str, range: Option<(usize, usize, usize)>) -> Result<Response> {
    let mut target = host;
    let mut route = path.to_owned();
    // Redirects are disabled for the manifest. Release assets get one HTTPS hop
    // to GitHub's asset host. No server may select a different destination.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            wide("Snapling Update").as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        ok(WinHttpSetTimeouts(session.0, 5000, 10000, 10000, 25000))?;
        loop {
            let conn = Handle::new(WinHttpConnect(session.0, wide(target).as_ptr(), 443, 0))?;
            let req = Handle::new(WinHttpOpenRequest(
                conn.0,
                null(),
                wide(&route).as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            let disable = WINHTTP_DISABLE_REDIRECTS
                | WINHTTP_DISABLE_COOKIES
                | WINHTTP_DISABLE_AUTHENTICATION;
            ok(WinHttpSetOption(
                req.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&disable as *const u32).cast(),
                4,
            ))?;
            let headers =
                range.map(|(start, end, _)| wide(&format!("Range: bytes={start}-{end}\r\n")));
            ok(WinHttpSendRequest(
                req.0,
                headers.as_ref().map_or(null(), |h| h.as_ptr()),
                headers.as_ref().map_or(0, |h| h.len() as u32 - 1),
                null(),
                0,
                0,
                0,
            ))?;
            ok(WinHttpReceiveResponse(req.0, null_mut()))?;
            let mut status = 0u32;
            ok(WinHttpQueryHeaders(
                req.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&mut status as *mut u32).cast(),
                &mut 4,
                null_mut(),
            ))?;
            if matches!(status, 301 | 302 | 303 | 307 | 308) && target == "github.com" {
                let mut location = [0u16; 8192];
                let mut bytes = std::mem::size_of_val(&location) as u32;
                ok(WinHttpQueryHeaders(
                    req.0,
                    WINHTTP_QUERY_LOCATION,
                    null(),
                    location.as_mut_ptr().cast(),
                    &mut bytes,
                    null_mut(),
                ))?;
                let url = String::from_utf16(&location[..bytes as usize / 2])
                    .map_err(|_| Error::Invalid)?;
                route = asset_path(&url)?.to_owned();
                target = ASSETS;
                continue;
            }
            if let Some((start, end, size)) = range {
                if status != 206 {
                    return Err(Error::Network);
                }
                let mut content = [0; 128];
                let mut bytes = std::mem::size_of_val(&content) as u32;
                ok(WinHttpQueryHeaders(
                    req.0,
                    WINHTTP_QUERY_CONTENT_RANGE,
                    null(),
                    content.as_mut_ptr().cast(),
                    &mut bytes,
                    null_mut(),
                ))?;
                if String::from_utf16_lossy(&content[..bytes as usize / 2])
                    != format!("bytes {start}-{end}/{size}")
                {
                    return Err(Error::Invalid);
                }
            } else if status != 200 {
                return Err(Error::Network);
            }
            return Ok(Response {
                req,
                _conn: conn,
                _session: session,
            });
        }
    }
}

pub fn get(host: &str, path: &str, limit: usize) -> Result<Vec<u8>> {
    get_progress(host, path, limit, |_| {})
}
pub fn get_progress(
    host: &str,
    path: &str,
    limit: usize,
    mut progress: impl FnMut(usize),
) -> Result<Vec<u8>> {
    let mut data = Vec::with_capacity(limit.min(65536));
    let mut buf = [0; 65536];
    let start = Instant::now();
    let response = request(host, path, None)?;
    while data.len() <= limit {
        if start.elapsed() > Duration::from_secs(if host == "github.com" { 180 } else { 45 }) {
            return Err(Error::Network);
        }
        let n = response.read(&mut buf)?;
        if n == 0 {
            return Ok(data);
        }
        if n > limit - data.len() {
            return Err(Error::Invalid);
        }
        data.extend_from_slice(&buf[..n]);
        progress(data.len());
    }
    Err(Error::Invalid)
}

// Reconnect from the first missing byte. A range must describe exactly the
// requested interval of this release, including its full expected length.
fn fill(
    part: &mut [u8],
    mut receive: impl FnMut(usize, &mut [u8]) -> Result<usize>,
    mut progress: impl FnMut(usize) -> Result<()>,
) -> Result<()> {
    let mut pos = 0;
    let mut failures = 0;
    while pos < part.len() {
        progress(0)?;
        match receive(pos, &mut part[pos..]) {
            Ok(0) | Err(Error::Network) if failures < 4 => {
                failures += 1;
                #[cfg(not(test))]
                std::thread::sleep(Duration::from_millis(350 * failures));
            }
            Ok(0) => return Err(Error::Network),
            Ok(n) => {
                pos += n;
                progress(n)?;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub fn download(
    path: &str,
    size: usize,
    mut progress: impl FnMut(usize) -> Result<()> + Send,
) -> Result<Vec<u8>> {
    use std::sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    };
    progress(0)?;
    let mut data = Vec::new();
    data.try_reserve_exact(size).map_err(|_| Error::Storage)?;
    data.resize(size, 0);
    let start = Instant::now();
    let mut bytes = 0;
    let stopped = AtomicBool::new(false);
    let report = Mutex::new(move |n| {
        bytes += n;
        progress(bytes)
    });
    let advance = |n| {
        if stopped.load(Ordering::Relaxed) || start.elapsed() > Duration::from_secs(1800) {
            return Err(Error::Network);
        }
        report.lock().map_err(|_| Error::Network)?(n)
    };
    let width = size.div_ceil(8).max(512 * 1024);
    std::thread::scope(|scope| {
        let mut tasks = Vec::new();
        for (i, part) in data.chunks_mut(width).enumerate() {
            let offset = width * i;
            let end = offset + part.len() - 1;
            let stopped = &stopped;
            tasks.push(
                std::thread::Builder::new()
                    .spawn_scoped(scope, move || {
                        let mut response = None;
                        let r = fill(
                            part,
                            |pos, buf| {
                                if response.is_none() {
                                    response = Some(request(
                                        "github.com",
                                        path,
                                        Some((offset + pos, end, size)),
                                    )?);
                                }
                                let n = response.as_ref().ok_or(Error::Network)?.read(buf);
                                if !matches!(n, Ok(1..)) {
                                    response = None;
                                }
                                n
                            },
                            advance,
                        );
                        if r.is_err() {
                            stopped.store(true, Ordering::Relaxed)
                        }
                        r
                    })
                    .map_err(|_| Error::Storage)?,
            );
        }
        for job in tasks {
            job.join().map_err(|_| Error::Network)??;
        }
        Ok::<_, Error>(())
    })?;
    Ok(data)
}

#[cfg(test)]
#[test]
fn interrupted_range_resumes_without_repeating_bytes() {
    let mut data = [0; 5];
    let mut offsets = vec![];
    let mut total = 0;
    fill(
        &mut data,
        |i, buf| {
            offsets.push(i);
            if offsets.len() == 2 {
                return Err(Error::Network);
            }
            let n = buf.len().min(3);
            buf[..n].copy_from_slice(&b"abcde"[i..i + n]);
            Ok(n)
        },
        |n| {
            total += n;
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(offsets, [0, 3, 3]);
    assert_eq!(total, 5);
    assert_eq!(&data, b"abcde");
    assert_eq!(
        fill(&mut data, |_, _| Ok(0), |_| Ok(())),
        Err(Error::Network)
    );
}

#[cfg(test)]
#[test]
fn reject_offsite_and_insecure_redirects() {
    for bad in [
        "http://release-assets.githubusercontent.com/a",
        "https://release-assets.githubusercontent.com.bad/a",
        "https://release-assets.githubusercontent.com@other/a",
        "https://github.com/other",
        "https://release-assets.githubusercontent.com/a\r\nx",
    ] {
        assert!(asset_path(bad).is_err());
    }
    assert_eq!(
        asset_path("https://release-assets.githubusercontent.com/a?b=c%20x").unwrap(),
        "/a?b=c%20x"
    );
}
