use crate::{Error, Result, session::Ticket, vault::Vault};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{io::Cursor, path::Path};

const KEY: &str = "user.avatar";

// Electron stores a square, canvas-generated PNG as standard base64.
fn validate_avatar(raw: &str) -> Result<()> {
    let invalid = || Error::Invalid("Expected a 256 × 256 PNG profile picture".into());
    if raw.len() > 512 * 1024 {
        return Err(invalid());
    }
    let bytes = STANDARD.decode(raw).map_err(|_| invalid())?;
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_limits(png::Limits { bytes: 4 * 1024 * 1024 });
    let mut reader = decoder.read_info().map_err(|_| invalid())?;
    let info = reader.info();
    if info.width != 256 || info.height != 256 || info.animation_control.is_some() {
        return Err(invalid());
    }
    let mut frame = vec![0; reader.output_buffer_size().ok_or_else(invalid)?];
    reader.next_frame(&mut frame).map_err(|_| invalid())?;
    reader.finish().map_err(|_| invalid())?;
    Ok(())
}

impl Vault {
    pub fn profile_avatar(&self) -> Result<Option<&str>> {
        match self.body["kv"].get(KEY) {
            None | Some(serde_json::Value::Null) => Ok(None),
            Some(serde_json::Value::String(raw)) if raw.is_empty() => Ok(None),
            Some(serde_json::Value::String(raw)) => {
                validate_avatar(raw)?;
                Ok(Some(raw))
            }
            _ => Err(Error::Invalid("Unsupported profile picture".into())),
        }
    }

    pub fn save_profile_avatar(
        &mut self,
        avatar: Option<String>,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        if let Some(raw) = &avatar {
            validate_avatar(raw)?;
        }
        self.persist_preference(KEY, avatar, path, ticket)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(side: u32) -> Vec<u8> {
        let mut bytes = vec![];
        {
            let encoder = png::Encoder::new(&mut bytes, side, side);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&vec![0; (side * side) as usize]).unwrap();
        }
        bytes
    }

    #[test]
    fn avatar_accepts_electron_png_and_rejects_bad_dimensions_or_payload() {
        let png = fixture(256);
        validate_avatar(&STANDARD.encode(&png)).unwrap();
        for bad in [
            STANDARD.encode(fixture(1)),
            STANDARD.encode(&png[..png.len() / 2]),
            STANDARD.encode(b"<svg/>"),
            "invalid!".into(),
            "a".repeat(512 * 1024 + 1),
        ] {
            assert!(validate_avatar(&bad).is_err());
        }
    }
}
