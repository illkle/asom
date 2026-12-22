mod index;

use crate::core::core_state::CoreStateManager;
use index::Hit;
pub use index::LinkIndex;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_store::StoreExt;

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Application {
    #[default]
    System,
    Obsidian,
    VsCode,
    Custom(PathBuf),
}

#[derive(Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    in_library: bool,
    suggest: bool,
    images: bool,
    pdf: bool,
    audio: bool,
    video: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            in_library: true,
            suggest: true,
            images: true,
            pdf: true,
            audio: true,
            video: true,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    folders: Vec<PathBuf>,
    markdown: Application,
    attachments: Application,
    options: Options,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Choice {
    System,
    Obsidian,
    VsCode,
    Pick,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Change {
    AddFolder,
    RemoveFolder { path: PathBuf },
    Application { markdown: bool, choice: Choice },
    Options { options: Options },
    Refresh,
}

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

async fn settings<R: Runtime>(
    app: &AppHandle<R>,
    root: &str,
) -> Result<(PathBuf, Settings), String> {
    let current = app
        .state::<CoreStateManager>()
        .context
        .root_path_option()
        .await;
    if current.as_deref() != Some(root) {
        return Err("Library changed. Reopen this note.".into());
    }
    let path = dunce::canonicalize(root).map_err(error)?;
    let store = app.store("links.json").map_err(error)?;
    let config = store
        .get(path.to_string_lossy())
        .map(serde_json::from_value)
        .transpose()
        .map_err(error)?
        .unwrap_or_default();
    Ok((path, config))
}

#[tauri::command]
pub async fn link_settings<R: Runtime>(
    app: AppHandle<R>,
    root: String,
    change: Option<Change>,
) -> Result<Settings, String> {
    let (library, mut config) = settings(&app, &root).await?;
    let Some(change) = change else {
        return Ok(config);
    };
    // Only native picker results may add trusted directories or programs.
    match change {
        Change::AddFolder => {
            let Some(folder) = app
                .dialog()
                .file()
                .set_title("Search for links in…")
                .blocking_pick_folder()
            else {
                return Ok(config);
            };
            let folder = dunce::canonicalize(folder.into_path().map_err(error)?).map_err(error)?;
            if folder == library || config.folders.contains(&folder) {
                return Ok(config);
            }
            config.folders.push(folder);
        }
        Change::RemoveFolder { path } => config.folders.retain(|p| p != &path),
        Change::Application { markdown, choice } => {
            let value = match choice {
                Choice::System => Application::System,
                Choice::Obsidian if markdown => Application::Obsidian,
                Choice::VsCode if markdown => Application::VsCode,
                Choice::Pick => {
                    let Some(file) = app
                        .dialog()
                        .file()
                        .set_title("Choose an application")
                        .blocking_pick_file()
                    else {
                        return Ok(config);
                    };
                    let path = file.into_path().map_err(error)?;
                    if !path.is_absolute() {
                        return Err("Choose a local application.".into());
                    }
                    Application::Custom(path)
                }
                _ => return Err("Unsupported application.".into()),
            };
            if markdown {
                config.markdown = value
            } else {
                config.attachments = value
            }
        }
        Change::Options { options } => config.options = options,
        Change::Refresh => {
            app.state::<LinkIndex>().reset();
            return Ok(config);
        }
    }
    let store = app.store("links.json").map_err(error)?;
    store.set(
        library.to_string_lossy(),
        serde_json::to_value(&config).map_err(error)?,
    );
    store.save().map_err(error)?;
    app.state::<LinkIndex>().reset();
    Ok(config)
}

fn roots(library: PathBuf, config: &Settings) -> Vec<PathBuf> {
    std::iter::once(library)
        .chain(config.folders.iter().cloned())
        .collect()
}

#[tauri::command]
pub async fn find_links<R: Runtime>(
    app: AppHandle<R>,
    root: String,
    source: String,
    query: String,
    suggest: bool,
    vault: Option<String>,
) -> Result<Vec<Hit>, String> {
    let (library, config) = settings(&app, &root).await?;
    if suggest && !config.options.suggest {
        return Ok(vec![]);
    }
    app.state::<LinkIndex>()
        .lookup(roots(library, &config), source, query, suggest, vault)
        .await
}

fn markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|v| v.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("md") || s.eq_ignore_ascii_case("markdown"))
}

fn obsidian_uri(path: &Path, fragment: &str) -> String {
    let target = format!("{}{}", path.display(), fragment);
    format!("obsidian://open?path={}", urlencoding::encode(&target))
}

// A returned path is relative to the library and can be opened in an asom tab.
#[tauri::command]
pub async fn open_link<R: Runtime>(
    app: AppHandle<R>,
    root: String,
    path: PathBuf,
    fragment: String,
    external: bool,
    obsidian: bool,
) -> Result<Option<PathBuf>, String> {
    let (library, config) = settings(&app, &root).await?;
    app.state::<LinkIndex>()
        .check(roots(library.clone(), &config), path.clone())
        .await?;
    let is_note = markdown(&path);
    if path.extension().is_some_and(|ext| ext == "md")
        && !external
        && !obsidian
        && config.options.in_library
    {
        if let Ok(relative) = path.strip_prefix(&library) {
            if !relative.iter().any(|part| part == ".assets")
                && app
                    .state::<CoreStateManager>()
                    .context
                    .schemas_cache
                    .get_schema(relative)
                    .await
                    .is_some()
            {
                return Ok(Some(relative.to_owned()));
            }
        }
    }
    let opener = app.opener();
    let application = if obsidian {
        &Application::Obsidian
    } else if is_note {
        &config.markdown
    } else {
        &config.attachments
    };
    let file = path.to_string_lossy().to_string();
    match application {
        Application::System => opener.open_path(file, None::<String>),
        Application::Custom(program) => {
            opener.open_path(file, Some(program.to_string_lossy().to_string()))
        }
        Application::Obsidian => opener.open_url(obsidian_uri(&path, &fragment), None::<String>),
        Application::VsCode => {
            let url = tauri::Url::from_file_path(path).map_err(|_| "Invalid file path.")?;
            opener.open_url(format!("vscode://file{}", url.path()), None::<String>)
        }
    }
    .map_err(error)?;
    Ok(None)
}
