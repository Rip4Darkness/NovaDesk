//! What a file can be turned into, and where the result goes.
use std::path::{Path, PathBuf};

/// The endings of each kind of file, and what those can become. Windows itself reads and writes all of them.
const KINDS: [(&[&str], &[&str]); 3] = [
    (&["png", "jpg", "jpeg", "jfif", "bmp", "gif", "tif", "tiff", "webp", "heic", "heif", "avif", "ico"], &["PNG", "JPG"]),
    (&["mp3", "m4a", "wav", "wma", "flac", "aac"], &["MP3", "M4A", "WAV"]),
    (&["mp4", "mov", "mkv", "avi", "wmv", "webm", "m4v"], &["MP4", "MP3"]),
];

fn ending(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

pub fn is_picture(path: &Path) -> bool {
    KINDS[0].0.contains(&ending(path).as_str())
}

/// What all of these files can become. Nothing if one of them can't.
pub fn choices(files: &[PathBuf]) -> Vec<&'static str> {
    let of = |path: &PathBuf| {
        let from = ending(path);
        let same = |to: &str| to.eq_ignore_ascii_case(&from) || (to == "JPG" && ["jpeg", "jfif"].contains(&from.as_str()));
        KINDS.iter().find(|k| k.0.contains(&from.as_str())).map_or(Vec::new(), |k| k.1.iter().copied().filter(|to| !same(to)).collect())
    };
    let Some((first, rest)) = files.split_first() else { return Vec::new() };
    of(first).into_iter().filter(|to| rest.iter().all(|f| of(f).contains(to))).collect()
}

/// Beside the original, with a number if that name is taken.
pub fn result(from: &Path, to: &str) -> PathBuf {
    let (name, to) = (from.file_stem().unwrap_or_default().to_string_lossy(), to.to_lowercase());
    (1..).map(|i| from.with_file_name(if i == 1 { format!("{name}.{to}") } else { format!("{name} ({i}).{to}") })).find(|p| !p.exists()).unwrap_or_default()
}

/// "holiday.mov", or "3 files".
pub fn called(files: &[PathBuf]) -> String {
    match files {
        [one] => one.file_name().unwrap_or_default().to_string_lossy().into(),
        many => format!("{} files", many.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_only_what_every_file_can_become() {
        let of = |names: &[&str]| choices(&names.iter().map(PathBuf::from).collect::<Vec<_>>());
        assert_eq!(of(&["a.PNG"]), ["JPG"]);
        assert_eq!(of(&["a.jpeg"]), ["PNG"]);
        assert_eq!(of(&["a.heic", "b.webp"]), ["PNG", "JPG"]);
        assert_eq!(of(&["a.mov", "b.wav"]), ["MP3"]);
        assert!(of(&["a.png", "b.zip"]).is_empty() && of(&["folder"]).is_empty() && of(&[]).is_empty());
    }

    #[test]
    fn never_writes_over_a_file() {
        let folder = std::env::temp_dir().join(format!("nova-desk-convert-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("a.jpg"), "").unwrap();
        assert_eq!(result(&folder.join("a.png"), "JPG"), folder.join("a (2).jpg"));
        assert_eq!(result(&folder.join("b.v2.png"), "JPG"), folder.join("b.v2.jpg"));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
