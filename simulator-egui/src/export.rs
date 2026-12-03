//! Files the window saves: the inspector log and burn view PNGs, written to
//! Downloads under a name with the time, as the Tauri simulator does.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui::ColorImage;

/// Writes a new file in Downloads (home if there is none) named for the
/// time; returns its path.
pub fn save_download(extension: &str, contents: &[u8]) -> Result<PathBuf, String> {
    let folder = dirs::download_dir()
        .or_else(dirs::home_dir)
        .ok_or("Couldn't find the Downloads folder")?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let path = folder.join(format!("beam-forge-simulator-{stamp}.{extension}"));
    std::fs::write(&path, contents)
        .map_err(|e| format!("Couldn't write {}: {e}", path.display()))?;
    Ok(path)
}

/// Encodes an image as an 8-bit RGBA PNG.
pub fn png_bytes(image: &ColorImage) -> Result<Vec<u8>, String> {
    let [width, height] = image
        .resolution()
        .map(|n| u32::try_from(n).unwrap_or(u32::MAX));
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer
        .write_image_data(image.as_raw())
        .map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;

    #[test]
    fn a_png_has_the_signature_and_size() {
        let image = ColorImage::new([3, 2], vec![Color32::RED; 6]);
        let png = png_bytes(&image).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        // IHDR width and height.
        assert_eq!(&png[16..24], &[0, 0, 0, 3, 0, 0, 0, 2]);
    }
}
