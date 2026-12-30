//! Snapling reuses its existing Pi transport and credential store only on a
//! one-shot user's approval. No provider-selected path, script or command.
use snapling::provider::{self, Choice};
use snapling_assistant::Result;
use std::path::PathBuf;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Selected {
    base: PathBuf,
    choice: Choice,
}
impl Selected {
    pub fn name(&self) -> String {
        format!("{} · {}", self.choice.provider, self.choice.model)
    }
    pub fn active() -> Option<Self> {
        // Only the installed host owns the Windows credentials. Do not
        // search an arbitrary preview, document or working directory for Pi.
        #[cfg(windows)]
        let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs/Snapling");
        #[cfg(not(windows))]
        let base = std::env::current_exe().ok()?.parent()?.to_owned();
        #[cfg(target_os = "macos")]
        let base = if base.ends_with("Contents/MacOS") {
            base.with_file_name("Resources")
        } else {
            base
        };
        let folder = config()?;
        let choice = Choice::read(&folder.join("provider.json"))?;
        if !provider::models(&base, &choice.provider).contains(&choice.model) {
            return None;
        }
        Some(Self { base, choice })
    }
    pub fn complete(
        &self,
        instruction: &str,
        text: &str,
        cancel: impl Fn() -> bool,
    ) -> Result<String> {
        if cancel() {
            return Err("cancelled");
        }
        if Self::active().as_ref() != Some(self) {
            return Err("stale");
        }
        let key = key(&self.choice.provider).ok_or("modelKey")?;
        provider::plugin(&self.base, &self.choice, key, instruction, text, &cancel)
            .map_err(|_| if cancel() { "cancelled" } else { "modelFailed" })
    }
}

#[cfg(windows)]
fn key(id: &str) -> Option<String> {
    use windows_sys::Win32::Security::Credentials::*;
    let name: Vec<u16> = format!("Snapling/{id}").encode_utf16().chain([0]).collect();
    let mut ptr = std::ptr::null_mut();
    // SAFETY: the API allocates a credential on success. Read its bounded
    // bytes before CredFree and never expose a credential to the web view.
    unsafe {
        if CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) == 0 || ptr.is_null() {
            return None;
        }
        let cred = &*ptr;
        let data =
            if !cred.CredentialBlob.is_null() && (1..=4096).contains(&cred.CredentialBlobSize) {
                std::str::from_utf8(std::slice::from_raw_parts(
                    cred.CredentialBlob,
                    cred.CredentialBlobSize as usize,
                ))
                .ok()
                .map(str::to_owned)
            } else {
                None
            };
        CredFree(ptr.cast());
        data
    }
}
#[cfg(not(windows))]
fn key(id: &str) -> Option<String> {
    use std::process::Command;
    #[cfg(target_os = "linux")]
    let secret = Command::new("/usr/bin/secret-tool")
        .args(["lookup", "application", "Snapling", "provider", id])
        .output()
        .ok()?;
    #[cfg(target_os = "macos")]
    let secret = Command::new("/usr/bin/security")
        .args(["find-generic-password", "-s", "Snapling", "-a", id, "-w"])
        .output()
        .ok()?;
    if !secret.status.success() || secret.stdout.len() > 4098 {
        return None;
    }
    Some(
        std::str::from_utf8(&secret.stdout)
            .ok()?
            .trim_end()
            .to_owned(),
    )
}

pub(super) fn config() -> Option<PathBuf> {
    #[cfg(windows)]
    let folder = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs/Snapling");
    #[cfg(target_os = "linux")]
    let folder = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|p| p.join(".config"))
        })?
        .join("snapling");
    #[cfg(target_os = "macos")]
    let folder =
        PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/Snapling");
    Some(folder)
}
