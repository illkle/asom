use notify::{
    event::ModifyKind, Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher,
};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    path::{Component, Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use unicode_normalization::UnicodeNormalization;
use walkdir::WalkDir;

// Never hand executables, shortcuts or arbitrary URI schemes to the OS.
fn supported(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "md" | "markdown"
            | "txt"
            | "pdf"
            | "epub"
            | "doc"
            | "docx"
            | "ppt"
            | "pptx"
            | "xls"
            | "xlsx"
            | "csv"
            | "odt"
            | "ods"
            | "rtf"
            | "zip"
            | "png"
            | "jpg"
            | "jpeg"
            | "webp"
            | "avif"
            | "bmp"
            | "gif"
            | "svg"
            | "mp3"
            | "m4a"
            | "aac"
            | "flac"
            | "wav"
            | "ogg"
            | "opus"
            | "mp4"
            | "mov"
            | "webm"
            | "mkv"
            | "m4v"
    )
}

fn visible(name: &str) -> bool {
    (!name.starts_with('.') || name == ".assets")
        && name != "node_modules"
        && !name.ends_with(".app")
        && !name.contains(['\n', '\r', '\\', ':'])
}

fn changes_index(event: &Event, roots: &[PathBuf]) -> bool {
    if event.need_rescan() || event.paths.is_empty() {
        return true;
    }
    if matches!(
        event.kind,
        EventKind::Access(_) | EventKind::Modify(ModifyKind::Data(_) | ModifyKind::Metadata(_))
    ) {
        return false;
    }
    // Obsidian frequently rewrites workspace files under .obsidian.
    event.paths.iter().any(|path| {
        roots.iter().any(|root| {
            path.strip_prefix(root).is_ok_and(|relative| {
                relative
                    .iter()
                    .all(|part| part.to_str().is_some_and(visible))
            })
        })
    })
}

fn key(text: &str) -> String {
    text.replace('\\', "/")
        .nfc()
        .collect::<String>()
        .to_lowercase()
}

fn lexical(path: &Path) -> Option<PathBuf> {
    let mut result = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => (),
            Component::ParentDir => {
                if !result.pop() {
                    return None;
                }
            }
            _ => result.push(part),
        }
    }
    Some(result)
}

#[derive(Serialize, Debug)]
pub struct Hit {
    pub path: PathBuf,
    pub target: String,
}

struct Entry {
    path: PathBuf,
    full: String,
    relative: String,
    search: String,
    name: String,
}

struct Index {
    roots: Vec<PathBuf>,
    entries: Vec<Entry>,
    names: HashMap<String, Vec<usize>>,
    dirty: Arc<AtomicBool>,
    _watcher: Option<RecommendedWatcher>,
    retry: Option<Instant>,
}

impl Index {
    fn build(roots: Vec<PathBuf>) -> Self {
        let dirty = Arc::new(AtomicBool::new(false));
        let flag = dirty.clone();
        let watched = roots.clone();
        let mut watcher = RecommendedWatcher::new(
            move |event: notify::Result<Event>| {
                if event.map_or(true, |e| changes_index(&e, &watched)) {
                    flag.store(true, Ordering::Release);
                }
            },
            Config::default().with_follow_symlinks(false),
        )
        .ok();
        let mut entries = Vec::new();
        let mut seen = HashSet::new();
        let mut retry = None;
        for root in &roots {
            if dunce::canonicalize(root).as_ref().ok() != Some(root) {
                retry = Some(Instant::now() + Duration::from_secs(30));
                continue;
            }
            if watcher
                .as_mut()
                .is_none_or(|w| w.watch(root, RecursiveMode::Recursive).is_err())
            {
                retry = Some(Instant::now() + Duration::from_secs(30));
            }
            let walk = WalkDir::new(root)
                .follow_root_links(false)
                .into_iter()
                .filter_entry(|e| e.depth() == 0 || e.file_name().to_str().is_some_and(visible));
            for file in walk.flatten() {
                let path = file.path();
                if !file.file_type().is_file() || !supported(path) || !seen.insert(path.to_owned())
                {
                    continue;
                }
                let relative = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                entries.push(Entry {
                    path: path.to_owned(),
                    full: key(&path.to_string_lossy()),
                    name: key(&file.file_name().to_string_lossy()),
                    search: key(&relative),
                    relative,
                });
            }
        }
        entries.sort_by(|a, b| a.relative.cmp(&b.relative));
        let mut names = HashMap::<String, Vec<usize>>::new();
        for (i, entry) in entries.iter().enumerate() {
            names.entry(entry.name.clone()).or_default().push(i);
        }
        Self {
            roots,
            entries,
            names,
            dirty,
            _watcher: watcher,
            retry,
        }
    }

    fn query(&self, source: &str, query: &str, suggest: bool, vault: Option<&str>) -> Vec<Hit> {
        let target = key(query.trim());
        let source = self.roots[0].join(source.replace('\\', "/"));
        let Some(dir) = source.parent() else {
            return vec![];
        };
        if suggest {
            let mut candidates: Vec<_> = self
                .entries
                .iter()
                .filter(|e| {
                    !e.relative.contains(['#', '|', '[', ']']) && e.search.contains(&target)
                })
                .collect();
            candidates
                .sort_by_key(|e| (!e.name.starts_with(&target), e.path.parent() != Some(dir)));
            return candidates
                .into_iter()
                .take(40)
                .map(|e| {
                    let mut target = if self.names[&e.name].len() == 1 {
                        e.path.file_name().unwrap().to_string_lossy().to_string()
                    } else {
                        pathdiff::diff_paths(&e.path, dir)
                            .map(|p| p.to_string_lossy().replace('\\', "/"))
                            .unwrap_or_else(|| e.relative.clone())
                    };
                    if e.name
                        .strip_suffix(".md")
                        .is_some_and(|stem| !self.names.contains_key(stem))
                    {
                        target.truncate(target.len() - 3);
                    }
                    Hit {
                        path: e.path.clone(),
                        target,
                    }
                })
                .collect();
        }
        if target.is_empty()
            || target.contains('\0')
            || target.starts_with("//")
            || (target.contains(':') && !Path::new(&target).is_absolute())
        {
            return vec![];
        }
        // Legacy images use ./.assets relative to the library, even in nested notes.
        let target = if target.starts_with("./.assets/") {
            &target[2..]
        } else {
            &target
        };
        // A named Obsidian vault must resolve within the selected folder, even
        // when a note with the same name lives next to the source file.
        let vault = vault.map(key);
        let scope: Vec<_> = self
            .roots
            .iter()
            .filter(|root| {
                vault.as_ref().is_none_or(|name| {
                    root.file_name()
                        .is_some_and(|s| key(&s.to_string_lossy()) == *name)
                })
            })
            .collect();
        let explicit = target.starts_with("./") || target.starts_with("../");
        let mut hits = vec![];
        let mut best = u8::MAX;
        for candidate in [
            target.to_owned(),
            format!("{target}.md"),
            format!("{target}.markdown"),
        ] {
            let basename = candidate.rsplit('/').next().unwrap();
            let local = lexical(&dir.join(&candidate)).map(|p| key(&p.to_string_lossy()));
            for &id in self.names.get(basename).into_iter().flatten() {
                let e = &self.entries[id];
                if !scope.iter().any(|r| e.path.starts_with(r)) {
                    continue;
                }
                let score = if candidate == e.full
                    || (vault.is_none()
                        && !candidate.starts_with('/')
                        && local.as_ref() == Some(&e.full))
                {
                    0
                } else if explicit || candidate.split('/').any(|p| p == "..") {
                    continue;
                } else if scope.iter().any(|r| {
                    key(&r.join(candidate.trim_start_matches('/')).to_string_lossy()) == e.full
                }) {
                    1
                } else if !candidate.starts_with('/') && e.full.ends_with(&format!("/{candidate}"))
                {
                    2
                } else {
                    continue;
                };
                if score > best || !self.valid(&e.path) {
                    continue;
                }
                if score < best {
                    hits.clear();
                    best = score;
                }
                hits.push(Hit {
                    path: e.path.clone(),
                    target: e.relative.clone(),
                });
            }
            if !hits.is_empty() {
                break;
            }
        }
        hits
    }

    fn valid(&self, path: &Path) -> bool {
        path.is_file()
            && dunce::canonicalize(path).is_ok_and(|p| p == path)
            && self.roots.iter().any(|root| path.starts_with(root))
    }

    fn contains(&self, path: &Path) -> bool {
        let name = key(&path.file_name().unwrap_or_default().to_string_lossy());
        self.names
            .get(&name)
            .is_some_and(|ids| ids.iter().any(|&i| self.entries[i].path == path))
            && self.valid(path)
    }
}

#[derive(Default, Clone)]
pub struct LinkIndex(Arc<Mutex<Option<Index>>>);

impl LinkIndex {
    pub fn reset(&self) {
        self.0.lock().unwrap().take();
    }

    // Only the worker pool waits for a directory walk. Concurrent image requests share the scan.
    pub async fn lookup(
        &self,
        roots: Vec<PathBuf>,
        source: String,
        query: String,
        suggest: bool,
        vault: Option<String>,
    ) -> Result<Vec<Hit>, String> {
        self.with_index(roots, move |index| {
            index.query(&source, &query, suggest, vault.as_deref())
        })
        .await
    }

    pub async fn check(&self, roots: Vec<PathBuf>, path: PathBuf) -> Result<(), String> {
        self.with_index(roots, move |index| index.contains(&path))
            .await?
            .then_some(())
            .ok_or("File is outside the search folders or no longer available.".into())
    }

    async fn with_index<T: Send + 'static>(
        &self,
        roots: Vec<PathBuf>,
        f: impl FnOnce(&Index) -> T + Send + 'static,
    ) -> Result<T, String> {
        let cache = self.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let mut guard = cache.0.lock().unwrap();
            if guard.as_ref().is_some_and(|i| {
                i.roots != roots
                    || i.dirty.load(Ordering::Acquire)
                    || i.retry.is_some_and(|t| t <= Instant::now())
            }) {
                *guard = None;
            }
            f(guard.get_or_insert_with(|| Index::build(roots)))
        })
        .await
        .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let vault = dunce::canonicalize(temp.path()).unwrap();
        let library = vault.join("Library");
        for name in [
            "Library/Books/Source.md",
            "Library/Books/Dune.md",
            "Library/.assets/Cover.jpg",
            "Notes/Дюна.md",
            "People/Dune.md",
            "People/Herbert.md",
            "Notes/Herbert.md",
            "Notes/Cafe\u{301}.md",
            "Notes/a b.pdf",
            "Notes/track.mp3",
            "Notes/video.mp4",
            ".obsidian/private.md",
            ".trash/removed.md",
            "Library/.asom/hidden.md",
            "Notes/launcher.cmd",
            "node_modules/example.md",
            "Notes/Spirit.MD",
        ] {
            let path = vault.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        (temp, vault, library)
    }

    #[test]
    fn resolves_relative_paths_alias_targets_and_overlapping_roots() {
        let (_temp, vault, library) = fixture();
        let index = Index::build(vec![library.clone(), vault.clone()]);
        let find = |q: &str| index.query("Books/Source.md", q, false, None);
        assert_eq!(find("Dune")[0].path, library.join("Books/Dune.md"));
        assert_eq!(find("People/Dune")[0].path, vault.join("People/Dune.md"));
        assert_eq!(find("Library/Books/Dune.md").len(), 1);
        assert_eq!(
            find(&vault.join("Notes/Дюна.md").to_string_lossy()).len(),
            1
        );
        assert_eq!(
            find("./.assets/Cover.jpg")[0].path,
            library.join(".assets/Cover.jpg")
        );
        assert_eq!(
            find("../../Notes/ДЮНА")[0].path,
            vault.join("Notes/Дюна.md")
        );
        assert_eq!(find("Café").len(), 1);
        assert_eq!(find("herbert").len(), 2);
        for name in ["cover.jpg", "a b.pdf", "track.mp3", "video.mp4", "spirit"] {
            assert_eq!(find(name).len(), 1, "{name}");
        }
        assert!(index
            .query("Books/Source.md", "Herbert", false, Some("Library"))
            .is_empty());
        assert_eq!(
            index.query("Books/Source.md", "Dune", false, Some("Library"))[0].path,
            library.join("Books/Dune.md")
        );
        let choices = index.query("Books/Source.md", "Herb", true, None);
        assert_eq!(choices.len(), 2);
        for choice in choices {
            assert_eq!(find(&choice.target)[0].path, choice.path);
        }
    }

    #[test]
    fn refuses_hidden_paths_gone_files_and_unapproved_folders() {
        let (_temp, vault, library) = fixture();
        let index = Index::build(vec![library.clone()]);
        assert!(index
            .query("Books/Source.md", "../../Notes/Дюна", false, None)
            .is_empty());
        assert!(!index.contains(&vault.join("Notes/Дюна.md")));
        assert!(index
            .query(
                "Books/Source.md",
                &vault.join("Notes/Дюна.md").to_string_lossy(),
                false,
                None
            )
            .is_empty());
        let index = Index::build(vec![library.clone(), vault.clone()]);
        for name in [
            "private",
            "removed",
            "hidden",
            "launcher.cmd",
            "example",
            "https://example.com/cover.jpg",
            "../../../Dune",
        ] {
            assert!(
                index.query("Books/Source.md", name, false, None).is_empty(),
                "{name}"
            );
        }
        let path = library.join(".assets/Cover.jpg");
        fs::remove_file(&path).unwrap();
        assert!(!index.contains(&path));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(vault.join("Notes/track.mp3"), &path).unwrap();
            assert!(!index.contains(&path));
            assert!(index
                .query("Books/Source.md", "cover.jpg", false, None)
                .is_empty());
        }
    }
}
