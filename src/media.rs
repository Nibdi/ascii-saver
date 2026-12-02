//! Media folder scan.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Image,
    Video,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MediaItem {
    pub path: PathBuf,
    pub kind: MediaKind,
}

pub fn kind_for(path: &Path) -> Option<MediaKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" => Some(MediaKind::Image),
        "mp4" | "webm" | "mkv" | "mov" => Some(MediaKind::Video),
        _ => None,
    }
}

/// Non-recursive scan of supported files, hidden files skipped, sorted by path.
/// A missing or unreadable folder gives an empty list.
pub fn scan(folder: &Path) -> Vec<MediaItem> {
    let Ok(rd) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut items: Vec<MediaItem> = rd
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|e| {
            let path = e.path();
            kind_for(&path).map(|kind| MediaItem { path, kind })
        })
        .collect();
    items.sort_by(|a, b| a.path.cmp(&b.path));
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn kind_by_extension_case_insensitive() {
        assert_eq!(kind_for(Path::new("a.PNG")), Some(MediaKind::Image));
        assert_eq!(kind_for(Path::new("b.Mp4")), Some(MediaKind::Video));
        assert_eq!(kind_for(Path::new("c.txt")), None);
        assert_eq!(kind_for(Path::new("noext")), None);
    }

    #[test]
    fn scan_missing_folder_is_empty() {
        assert_eq!(scan(Path::new("/nonexistent/x")), vec![]);
    }

    #[test]
    fn scan_filters_and_sorts() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        for f in ["b.mp4", "a.png", ".hidden.png", "notes.txt"] {
            fs::write(d.join(f), b"x").unwrap();
        }
        fs::create_dir(d.join("subdir")).unwrap();
        assert_eq!(
            scan(d),
            vec![
                MediaItem { path: d.join("a.png"), kind: MediaKind::Image },
                MediaItem { path: d.join("b.mp4"), kind: MediaKind::Video },
            ]
        );
    }
}
