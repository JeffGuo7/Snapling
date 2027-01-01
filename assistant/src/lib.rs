//! Local, permission-bounded tasks shared by the desktop and stdio adapter.
#![deny(unsafe_code)]
pub mod action;
mod clarification;
mod compute;
pub mod conversation;
pub mod grid;
pub mod registry;
mod sandbox;

pub type Error = &'static str;
pub type Result<T> = std::result::Result<T, Error>;

/// Fail closed on invisible controls in identifiers, commands and newly written text.
fn visible(s: &str, max: usize) -> bool {
    s.len() <= max && !s.chars().any(|c| {
        (c.is_control() && !matches!(c, '\t'|'\n'|'\r'))
            || matches!(c,'\u{061c}'|'\u{200b}'|'\u{200e}'|'\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{feff}'|'\u{fffe}'|'\u{ffff}')
    })
}
pub mod book;

pub mod insight;
pub mod inspect;
pub mod intent;

pub mod session;

mod lookup;
pub mod planner;

pub mod mcp;
