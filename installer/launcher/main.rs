//! The NSIS stub probes TEMP before it runs .onInit. Check the install context
//! first and provide a private workspace to the installer process only.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg(windows)]
mod dialog;
#[cfg(windows)]
mod native;

#[cfg(windows)]
fn main() {
    // The only unattended mode we support. Never forward arbitrary switches or
    // let an argument select a program or installation directory.
    let silent = std::env::args_os().skip(1).any(|arg| arg == "/S");
    let code = match native::install(silent) {
        Ok(code) => code,
        Err(error) => {
            if !silent {
                dialog::show(&error);
            }
            error.code()
        }
    };
    std::process::exit(code);
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Snapling Setup is only available for Windows.");
}
