use noyalib::compat::serde_yaml as yaml;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use ts_rs::TS;

use crate::cache::query::RecordFromDb;
use crate::core::core_state::AppContext;
use crate::files::utils::get_unique_path;
use crate::schema::schema_cache::SchemaResult;
use crate::schema::types::{AttrValue, AttrValueOnDisk};
use crate::utils::errorhandling::{ErrFR, ErrFRActionCode};

use super::metadata::parse_metadata;
use super::utils::{get_file_content, get_file_modified_time, parse_content};

pub enum FileReadMode {
    OnlyMeta,
    FullFile,
}

#[derive(serde::Serialize, serde::Deserialize, TS)]
#[ts(export)]
pub struct RecordReadResult {
    pub record: RecordFromDb,
    pub parsing_error: Option<ErrFR>,
    pub schema: SchemaResult,
}

pub async fn read_file_by_path(
    ctx: &AppContext,
    path_relative: &Path,
    read_mode: FileReadMode,
) -> Result<RecordReadResult, Box<ErrFR>> {
    let absolute_path = ctx.relative_path_to_absolute(path_relative).await?;

    let file_modified = get_file_modified_time(&absolute_path).map_err(|e| {
        ErrFR::new("Could not read file")
            .info(absolute_path.to_string_lossy().as_ref())
            .raw(e)
            .action_c(ErrFRActionCode::FileReadRetry, "Retry")
    })?;

    let files_schema = match ctx.schemas_cache.get_schema(path_relative).await {
        Some(v) => v,
        None => {
            return Err(Box::new(
                ErrFR::new("Schema not found").raw(path_relative.to_string_lossy()),
            ))
        }
    };

    let content = get_file_content(&absolute_path, &read_mode);

    match content {
        Ok(c) => {
            let parsed_meta = parse_metadata(&c.front_matter, &files_schema.schema);

            Ok(RecordReadResult {
                record: RecordFromDb {
                    path: Some(path_relative.to_string_lossy().to_string()),
                    markdown: match read_mode {
                        FileReadMode::OnlyMeta => None,
                        FileReadMode::FullFile => Some(c.content),
                    },
                    modified: Some(file_modified),
                    attrs: parsed_meta.metadata,
                },
                parsing_error: parsed_meta.parsing_error,
                schema: files_schema,
            })
        }
        Err(e) => Err(Box::new(
            ErrFR::new("Could not read file")
                .raw(e)
                .action_c(ErrFRActionCode::FileReadRetry, "Retry"),
        )),
    }
}

#[derive(serde::Serialize, serde::Deserialize, TS)]
#[ts(export)]
pub struct RecordSaveResult {
    pub path: String,
    #[ts(type = "number")]
    pub modified: i64, // UNIX milliseconds
}

pub async fn save_file(
    ctx: &AppContext,
    record: RecordFromDb,
    forced: bool,
    create_new: bool,
) -> Result<RecordSaveResult, Box<ErrFR>> {
    let mut path = match record.path {
        Some(v) => v,
        None => {
            return Err(Box::new(ErrFR::new("No path in record").info(
                "This is likely a frontend bug. Copy unsaved content and restart the app",
            )));
        }
    };

    let relative = Path::new(&path);
    if relative.extension().is_none_or(|ext| ext != "md") {
        return Err(Box::new(ErrFR::new("Expected a Markdown file")));
    }
    let mut path_absolute = ctx.mutation_path(relative).await?;

    if create_new {
        path_absolute = get_unique_path(&path_absolute);
        path = ctx
            .absolute_path_to_relative(&path_absolute)
            .await?
            .to_string_lossy()
            .to_string();
    } else if !forced {
        if let Some(v) = record.modified {
            let modified_before = match get_file_modified_time(&path_absolute) {
                Ok(v) => v,
                Err(e) => return Err(Box::new(
                    ErrFR::new("Unable to get modified date from file on disk")
                        .info(
                            "Retry only if you are sure there is no important data in file on disk",
                        )
                        .action_c(ErrFRActionCode::FileSaveRetryForced, "Save anyway")
                        .raw(e),
                )),
            };

            if v != modified_before {
                return Err(Box::new(
                    ErrFR::new("File was modified by something else")
                        .action_c(ErrFRActionCode::FileSaveRetryForced, "Overwrite"),
                ));
            }
        }
    }

    let markdown = record.markdown.unwrap_or_default();
    let creating = create_new || (forced && !path_absolute.try_exists().map_err(write_error)?);
    let file = if creating {
        serialize_note(&transform_attr_values_to_on_disk(record.attrs), &markdown)?
    } else {
        let schema = ctx.schemas_cache.get_schema_safe(Path::new(&path)).await?;
        let original = fs::read_to_string(&path_absolute).map_err(write_error)?;
        merge_note(&original, &schema.schema, record.attrs, &markdown)?
    };

    let mut tmp = tempfile::Builder::new()
        .prefix(".asom-")
        .suffix(".tmp")
        .tempfile_in(path_absolute.parent().unwrap())
        .map_err(write_error)?;
    tmp.write_all(file.as_bytes()).map_err(write_error)?;
    if !creating {
        let permissions = fs::metadata(&path_absolute)
            .map_err(write_error)?
            .permissions();
        if permissions.readonly() {
            return Err(Box::new(ErrFR::new("File is read-only")));
        }
        tmp.as_file()
            .set_permissions(permissions)
            .map_err(write_error)?;
    }
    tmp.as_file().sync_all().map_err(write_error)?;
    if creating {
        tmp.persist_noclobber(&path_absolute)
            .map_err(|e| write_error(e.error))?;
    } else {
        if !forced && get_file_modified_time(&path_absolute).ok() != record.modified {
            return Err(Box::new(
                ErrFR::new("File changed while saving")
                    .action_c(ErrFRActionCode::FileSaveRetryForced, "Overwrite"),
            ));
        }
        tmp.persist(&path_absolute)
            .map_err(|e| write_error(e.error))?;
    }

    match get_file_modified_time(&path_absolute) {
        Ok(v) => Ok(RecordSaveResult { path, modified: v }),
        Err(e) => Err(Box::new(
            ErrFR::new("Error getting update file modification date")
                .info("File should be saved. Expect to get a warning next time you save this file")
                .raw(e),
        )),
    }
}

pub fn transform_attr_values_to_on_disk(
    attrs: HashMap<String, AttrValue>,
) -> BTreeMap<String, AttrValueOnDisk> {
    attrs.into_iter().map(|(k, v)| (k, v.into())).collect()
}

fn write_error(e: io::Error) -> Box<ErrFR> {
    Box::new(
        ErrFR::new("Could not save file")
            .raw(e)
            .action_c(ErrFRActionCode::FileSaveRetry, "Retry"),
    )
}

fn serialize_note(value: &impl serde::Serialize, markdown: &str) -> Result<String, Box<ErrFR>> {
    let yaml = yaml::to_string(value)
        .map_err(|e| ErrFR::new("Error serializing record metadata").raw(e))?;
    let separator = if yaml.ends_with('\n') { "" } else { "\n" };
    Ok(format!("---\n{yaml}{separator}---\n{markdown}"))
}

fn merge_note(
    original: &str,
    schema: &crate::schema::types::Schema,
    mut attrs: HashMap<String, AttrValue>,
    markdown: &str,
) -> Result<String, Box<ErrFR>> {
    let parsed =
        parse_content(original.as_bytes(), &FileReadMode::FullFile).map_err(write_error)?;
    let before = parse_metadata(&parsed.front_matter, schema);
    attrs.retain(|key, value| before.metadata.get(key) != Some(value));
    if attrs.is_empty() {
        // Keep the entire header, including comments, BOM, separators and line endings.
        let header = &original[..original.len() - parsed.content.len()];
        let newline = if !header.is_empty() && !header.ends_with('\n') && !markdown.is_empty() {
            "\n"
        } else {
            ""
        };
        return Ok(format!("{header}{newline}{markdown}"));
    }
    if let Some(error) = before.parsing_error {
        return Err(Box::new(error));
    }
    let mut fields: BTreeMap<String, yaml::Value> = if parsed.front_matter.trim().is_empty() {
        BTreeMap::new()
    } else {
        yaml::from_str(&parsed.front_matter)
            .map_err(|e| ErrFR::new("Cannot edit invalid YAML").raw(e))?
    };
    for (key, value) in transform_attr_values_to_on_disk(attrs) {
        fields.insert(
            key,
            yaml::to_value(value).map_err(|e| ErrFR::new("Cannot encode metadata").raw(e))?,
        );
    }
    serialize_note(&fields, markdown)
}

pub async fn rename_file(ctx: &AppContext, path: &Path, name: &str) -> Result<PathBuf, Box<ErrFR>> {
    let name = name.trim();
    if name.is_empty()
        || name.contains(['/', '\\', ':'])
        || matches!(name, "." | "..")
        || path.extension().is_none_or(|ext| ext != "md")
    {
        return Err(Box::new(ErrFR::new("Invalid file name")));
    }
    let source = ctx.mutation_path(path).await?;
    if !source.is_file() {
        return Err(Box::new(ErrFR::new("File not found")));
    }
    let new_path = path.with_file_name(format!("{name}.md"));
    if new_path == path {
        return Ok(new_path);
    }
    let destination = ctx.mutation_path(&new_path).await?;
    #[cfg(any(target_vendor = "apple", target_os = "linux", target_os = "android"))]
    {
        use rustix::fs::{renameat_with, RenameFlags, CWD};
        renameat_with(CWD, &source, CWD, &destination, RenameFlags::NOREPLACE)
            .map_err(|e| ErrFR::new("Could not rename file").raw(e))?;
    }
    #[cfg(not(any(target_vendor = "apple", target_os = "linux", target_os = "android")))]
    {
        // Reserve the new name without replacing another note.
        fs::hard_link(&source, &destination)
            .map_err(|e| ErrFR::new("Could not rename file").raw(e))?;
        fs::remove_file(source)
            .map_err(|e| ErrFR::new("New name created, but the original still exists").raw(e))?;
    }
    Ok(new_path)
}
