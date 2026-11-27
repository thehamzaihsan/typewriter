//! Documents live as .md files in ~/Documents/typewriter. OWNER: agent "data".
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug, PartialEq)]
pub struct DocEntry {
    pub path: PathBuf,
    /// File stem, e.g. "Letter to Ann".
    pub name: String,
    pub modified: SystemTime,
}

pub(crate) fn home_dir() -> PathBuf {
    // HOME on Linux/macOS; USERPROFILE on Windows.
    ["HOME", "USERPROFILE"]
        .iter()
        .find_map(|k| std::env::var_os(k).filter(|h| !h.is_empty()))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

/// ~/Documents/typewriter (created if missing).
pub fn docs_dir() -> PathBuf {
    let dir = home_dir().join("Documents").join("typewriter");
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("typewriter: cannot create {}: {e}", dir.display());
    }
    dir
}

fn is_md(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md"))
}

fn list_in(dir: &Path) -> Vec<DocEntry> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut docs: Vec<DocEntry> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let path = e.path();
            let hidden = path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
            if hidden || !is_md(&path) {
                return None;
            }
            let meta = e.metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            Some(DocEntry { name: display_name(&path), path, modified })
        })
        .collect();
    docs.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name.cmp(&b.name)));
    docs
}

/// All .md files in docs_dir, most recently modified first.
pub fn list_docs() -> Vec<DocEntry> { list_in(&docs_dir()) }

fn unique_in(dir: &Path, stem: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.md"));
    if !first.exists() {
        return first;
    }
    (2..)
        .map(|n| dir.join(format!("{stem} ({n}).md")))
        .find(|p| !p.exists())
        .expect("unbounded search")
}

/// A fresh unique path like "Untitled 2026-11-27 20.14.03.md" (file not created).
pub fn new_doc_path() -> PathBuf {
    let stem = chrono::Local::now().format("Untitled %Y-%m-%d %H.%M.%S").to_string();
    unique_in(&docs_dir(), &stem)
}

pub fn load(path: &Path) -> std::io::Result<String> { std::fs::read_to_string(path) }

/// Atomic write (temp file + rename).
pub fn save(path: &Path, text: &str) -> std::io::Result<()> {
    let dir = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => PathBuf::from("."),
    };
    std::fs::create_dir_all(&dir)?;
    let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "doc.md".into());
    let tmp = dir.join(format!(".{file_name}.{}.tmp", std::process::id()));
    let result = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Display name (file stem) for a path.
pub fn display_name(path: &Path) -> String { path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("typewriter-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn save_load_list_unique() {
        let d = scratch("storage");
        let a = d.join("A.md");
        save(&a, "one\n").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        save(&d.join("B.md"), "two\n").unwrap();
        std::fs::write(d.join("notes.txt"), "x").unwrap();
        assert_eq!(load(&a).unwrap(), "one\n");
        save(&a, "uno\n").unwrap();
        assert_eq!(load(&a).unwrap(), "uno\n");
        let names: Vec<_> = list_in(&d).into_iter().map(|e| e.name).collect();
        assert_eq!(names, vec!["A", "B"]);
        assert_eq!(unique_in(&d, "A"), d.join("A (2).md"));
        save(&d.join("A (2).md"), "").unwrap();
        assert_eq!(unique_in(&d, "A"), d.join("A (3).md"));
        assert_eq!(unique_in(&d, "C"), d.join("C.md"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
