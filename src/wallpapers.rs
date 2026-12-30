//! Finds the backgrounds that are installed on this computer.

use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

const PICTURE_ENDINGS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];
/// How deep folders with backgrounds are searched.
const MAX_DEPTH: usize = 2;
/// More pictures than this would make the page slow.
const MAX_WALLPAPERS: usize = 60;
/// Larger pictures take long to load and look the same.
const LARGEST_WIDTH: u32 = 3840;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wallpaper {
    pub file: PathBuf,
    /// A smaller file with the same picture, or the file itself.
    pub preview: PathBuf,
}

fn is_picture(file: &Path) -> bool {
    let ending = file.extension().map(|ending| ending.to_string_lossy().to_lowercase());
    ending.is_some_and(|ending| PICTURE_ENDINGS.contains(&ending.as_str()))
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut files: Vec<PathBuf> = entries.map(|entry| entry.path()).collect();
    files.sort();
    files
}

/// Splits a name such as `Blue_1920x1080` into `Blue` and its size.
fn name_and_size(file: &Path) -> (String, Option<(u32, u32)>) {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    let mut size = None;
    let is_other = |part: &&str| {
        let numbers = part.split_once('x');
        let found = numbers.and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)));
        size = size.or(found);
        found.is_none()
    };
    let name = stem.split('_').filter(is_other).collect::<Vec<_>>().join("_");
    (name, size)
}

/// Returns how well a size fits a usual screen, where more is better.
fn fitness(size: Option<(u32, u32)>) -> (bool, u32) {
    size.map_or((true, 0), |(width, height)| {
        (width > height && width <= LARGEST_WIDTH, width)
    })
}

/// Keeps the best size of every picture in a list of files.
fn best_sizes(files: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut best: BTreeMap<(Option<PathBuf>, String), PathBuf> = BTreeMap::new();
    for file in files.into_iter().filter(|file| is_picture(file)) {
        let (name, size) = name_and_size(&file);
        let key = (file.parent().map(Path::to_owned), name);
        let is_better = |known: &PathBuf| fitness(size) > fitness(name_and_size(known).1);
        if best.get(&key).is_none_or(is_better) {
            best.insert(key, file);
        }
    }
    best.into_values().collect()
}

/// Reads a folder made for Plasma, which holds one picture in many sizes.
fn packaged(folder: &Path) -> Option<Wallpaper> {
    let contents = folder.join("contents");
    let sizes = best_sizes(files_in(&contents.join("images")));
    let file = sizes.into_iter().next()?;
    let preview = ["screenshot.jpg", "screenshot.png"].map(|name| contents.join(name));
    let preview = preview.into_iter().find(|preview| preview.exists());
    Some(Wallpaper {
        preview: preview.unwrap_or_else(|| file.clone()),
        file,
    })
}

fn collect(folder: &Path, depth: usize, found: &mut Vec<Wallpaper>) {
    let files = files_in(folder);
    let (folders, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|path| path.is_dir());
    for file in best_sizes(files) {
        found.push(Wallpaper {
            preview: file.clone(),
            file,
        });
    }
    for inner in folders {
        if let Some(wallpaper) = packaged(&inner) {
            found.push(wallpaper);
        } else if depth < MAX_DEPTH {
            collect(&inner, depth + 1, found);
        }
    }
}

/// Lists all backgrounds, those of the user first.
pub fn find() -> Vec<Wallpaper> {
    let own = env::home_dir().map(|home| home.join(".local/share"));
    let shared = [PathBuf::from("/usr/local/share"), PathBuf::from("/usr/share")];
    let mut found = Vec::new();
    for folder in own.into_iter().chain(shared) {
        for name in ["backgrounds", "wallpapers"] {
            collect(&folder.join(name), 0, &mut found);
        }
    }
    found.truncate(MAX_WALLPAPERS);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn one_picture_in_many_sizes_appears_once() {
        let files = paths(&[
            "/b/Blue_1136x640.png",
            "/b/Blue_1920x1080.png",
            "/b/Blue_7680x4320.png",
            "/b/Blue_1080x1920.png",
            "/b/Hills.jpg",
            "/b/readme.txt",
        ]);
        assert_eq!(best_sizes(files), paths(&["/b/Blue_1920x1080.png", "/b/Hills.jpg"]));
    }

    #[test]
    fn packages_use_a_size_for_screens_in_landscape() {
        let files = paths(&["/k/1080x1920.jpg", "/k/2560x1440.jpg", "/k/5120x2880.png"]);
        assert_eq!(best_sizes(files), paths(&["/k/2560x1440.jpg"]));
    }
}
