use arboard::{Clipboard, ImageData};
use std::borrow::Cow;

/// Copies raw RGBA8 pixel bytes to the Windows clipboard completely free of EXIF/GPS/XMP metadata.
pub fn copy_clean_rgba_to_clipboard(width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| "Image dimensions overflow".to_string())?;
    if rgba.len() < expected {
        return Err("RGBA buffer shorter than declared dimensions".to_string());
    }

    let mut clipboard =
        Clipboard::new().map_err(|e| format!("Failed opening system clipboard: {e}"))?;
    clipboard
        .set_image(ImageData {
            width: width as usize,
            height: height as usize,
            bytes: Cow::Borrowed(&rgba[..expected]),
        })
        .map_err(|e| format!("Failed writing clean image to clipboard: {e}"))?;
    Ok(())
}
