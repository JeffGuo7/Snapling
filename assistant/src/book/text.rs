//! Excel "Unicode text" is often UTF-16. For a legacy CSV without a BOM,
//! never guess a code page from the UI language. Require a readable preview
//! and an explicit choice before the user can issue edits.
use super::{Book, MAX_BYTES, Result};
use encoding_rs::{EUC_KR, Encoding, GB18030, SHIFT_JIS, UTF_8, WINDOWS_1252};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{borrow::Cow, path::PathBuf};

const LEGACY: [&Encoding; 4] = [GB18030, SHIFT_JIS, EUC_KR, WINDOWS_1252];
pub enum Input {
    Ready(Book),
    Choose(EncodedTable),
}
pub struct EncodedTable {
    pub(super) path: PathBuf,
    pub(super) bytes: Vec<u8>,
}
pub(super) fn unicode(bytes: &[u8]) -> Result<Option<Cow<'_, str>>> {
    if let Some((encoding, skip)) = Encoding::for_bom(bytes) {
        let value = encoding
            .decode_without_bom_handling_and_without_replacement(&bytes[skip..])
            .ok_or("format")?;
        return Ok(Some(value));
    }
    Ok(UTF_8.decode_without_bom_handling_and_without_replacement(bytes))
}
impl EncodedTable {
    fn decode(&self, codec: &'static Encoding) -> Result<Cow<'_, str>> {
        let text = codec
            .decode_without_bom_handling_and_without_replacement(&self.bytes)
            .ok_or("format")?;
        if text.len() > MAX_BYTES || text.contains('\0') {
            return Err("format");
        }
        Ok(text)
    }
    pub fn choices(&self) -> Result<Value> {
        let choices = LEGACY
            .iter()
            .enumerate()
            .filter_map(|(index, codec)| {
                let txt = self.decode(codec).ok()?;
                let preview = txt.chars().take(320).collect::<String>();
                let lines = preview.lines().take(3).collect::<Vec<_>>().join("\n");
                Some(json!({"id":index,"label":codec.name(),"preview":lines}))
            })
            .collect::<Vec<_>>();
        if choices.is_empty() {
            return Err("format");
        }
        Ok(json!(choices))
    }
    pub fn choose(self, index: usize) -> Result<Book> {
        let mut book = Book::text(&self.decode(LEGACY.get(index).ok_or("invalid")?)?)?;
        book.identify(&self.path, Sha256::digest(&self.bytes).into())?;
        Ok(book)
    }
}
