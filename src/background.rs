//! Reference images for the edit canvas: decoding and texture caching.
//!
//! Documents store only the image path and its placement. Files are decoded
//! lazily, cached per path, and re-read when their modification time changes so
//! edited scans update without reopening the document.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};

/// A ready-to-draw texture with its pixel dimensions.
#[derive(Clone, Copy, Debug)]
pub struct ImageTexture {
    pub id: egui::TextureId,
    pub size: [u32; 2],
}

struct Entry {
    modified: Option<SystemTime>,
    image: Result<ImageTexture, String>,
    /// Keeps the GPU texture alive for as long as the entry exists.
    _texture: Option<TextureHandle>,
}

#[derive(Default)]
pub struct ImageCache {
    entries: HashMap<PathBuf, Entry>,
}

impl ImageCache {
    /// Returns the decoded texture for `path`, loading it on first use and
    /// reloading it when the file changes on disk. Errors are cached too so a
    /// missing file is reported without hitting the disk every frame.
    pub fn get(&mut self, ctx: &egui::Context, path: &str) -> Result<ImageTexture, String> {
        let file = PathBuf::from(path);
        let modified = std::fs::metadata(&file)
            .ok()
            .and_then(|meta| meta.modified().ok());
        let reload = match self.entries.get(&file) {
            Some(entry) => {
                entry.modified != modified || (modified.is_none() && entry.image.is_ok())
            }
            None => true,
        };
        if reload {
            let (image, texture) = match load(ctx, &file) {
                Ok((texture, size)) => (
                    Ok(ImageTexture {
                        id: texture.id(),
                        size,
                    }),
                    Some(texture),
                ),
                Err(error) => (Err(error), None),
            };
            self.entries.insert(
                file.clone(),
                Entry {
                    modified,
                    image,
                    _texture: texture,
                },
            );
        }
        self.entries
            .get(&file)
            .map(|entry| entry.image.clone())
            .unwrap_or_else(|| Err(format!("{}: not loaded", file.display())))
    }

    /// Drops a cached entry, for example after replacing the source file.
    pub fn forget(&mut self, path: &Path) {
        self.entries.remove(path);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

fn load(ctx: &egui::Context, path: &Path) -> Result<(TextureHandle, [u32; 2]), String> {
    let file = std::fs::File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let reader = image::ImageReader::new(std::io::BufReader::new(file))
        .with_guessed_format()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let image = reader
        .decode()
        .map_err(|error| format!("{}: {error}", path.display()))?
        .to_rgba8();
    let size = [image.width(), image.height()];
    if size[0] == 0 || size[1] == 0 {
        return Err(format!("{}: the image is empty", path.display()));
    }
    let pixels = ColorImage::from_rgba_unmultiplied(
        [size[0] as usize, size[1] as usize],
        image.as_raw(),
    );
    let texture = ctx.load_texture(
        format!("background:{}", path.display()),
        pixels,
        TextureOptions::LINEAR,
    );
    Ok((texture, size))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_png(name: &str, width: u32, height: u32) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("runes-{stamp}-{name}.png"));
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([30, 60, 90, 255]));
        image.save(&path).unwrap();
        path
    }

    #[test]
    fn loads_and_reuses_reference_textures() {
        let path = temp_png("reference", 8, 6);
        let ctx = egui::Context::default();
        let mut cache = ImageCache::default();
        let first = cache.get(&ctx, path.to_str().unwrap()).unwrap();
        assert_eq!(first.size, [8, 6]);
        let second = cache.get(&ctx, path.to_str().unwrap()).unwrap();
        assert_eq!(first.id, second.id, "unchanged files reuse their texture");
        cache.forget(&path);
        cache.clear();
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn missing_files_report_an_error_without_panicking() {
        let ctx = egui::Context::default();
        let mut cache = ImageCache::default();
        let missing = std::env::temp_dir().join("runes-does-not-exist-reference.png");
        let error = cache.get(&ctx, missing.to_str().unwrap()).unwrap_err();
        assert!(error.contains("runes-does-not-exist-reference.png"));
        // The cached error is returned again.
        assert!(cache.get(&ctx, missing.to_str().unwrap()).is_err());
    }
}
