//! Development helper. Compile WAT to a manifest field, without executing it.
use base64::{Engine as _, engine::general_purpose::STANDARD};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("Expected a .wat file")?;
    let bytes = wat::parse_file(path)?;
    if bytes.len() > 16_384 {
        return Err("Module exceeds 16 KiB".into());
    }
    println!("{}", STANDARD.encode(bytes));
    Ok(())
}
