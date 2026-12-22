use std::path::Path;
use walkdir::WalkDir;

use crate::core::core_state::AppContext;
use crate::files::read_save::{read_file_by_path, FileReadMode, RecordReadResult};
use crate::utils::errorhandling::ErrFR;

use super::query::RecordFromDb;

async fn insert_file_into_cache_db(
    conn: &mut sqlx::SqliteConnection,
    file: &RecordReadResult,
) -> Result<(), Box<ErrFR>> {
    let path = match file.record.path.as_ref() {
        Some(p) => p,
        None => return Ok(()),
    };

    let attrs = serde_json::to_string(&file.record.attrs).map_err(|e| {
        ErrFR::new("Error when serializing file attributes. This should never happen.").raw(e)
    })?;

    sqlx::query(
        "INSERT INTO files (path, modified, attributes, schema_owner) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(path) DO UPDATE SET schema_owner=excluded.schema_owner, modified=excluded.modified, attributes=excluded.attributes",
    )
    .bind(path.to_string())
    .bind(file.record.modified)
    .bind(&attrs)
    .bind(file.schema.location.schema_owner_folder.to_string_lossy().to_string())
    .execute(conn)
    .await
    .map_err(|e| ErrFR::new("Error when inserting file").raw(e))?;

    Ok(())
}

pub async fn cache_file(
    ctx: &AppContext,
    path_absolute: &Path,
) -> Result<RecordFromDb, Box<ErrFR>> {
    let path_relative = ctx.absolute_path_to_relative(path_absolute).await?;

    match read_file_by_path(ctx, &path_relative, FileReadMode::OnlyMeta).await {
        Ok(file) => {
            let mut conn = ctx
                .database_conn
                .get_conn()
                .await
                .acquire()
                .await
                .map_err(|e| ErrFR::new("Cannot access cache").raw(e))?;
            insert_file_into_cache_db(&mut conn, &file).await?;
            Ok(file.record)
        }
        Err(e) => Err(e),
    }
}

pub async fn remove_file_from_cache(
    ctx: &AppContext,
    path_absolute: &Path,
) -> Result<(), Box<ErrFR>> {
    let path_relative = ctx.absolute_path_to_relative(path_absolute).await?;

    sqlx::query("DELETE FROM files WHERE path=?1")
        .bind(path_relative.to_string_lossy().to_string())
        .execute(&ctx.database_conn.get_conn().await)
        .await
        .map_err(|e| ErrFR::new("Error when removing file from cache").raw(e))?;

    Ok(())
}

pub async fn cache_files_folders_schemas(
    ctx: &AppContext,
    path_absolute: &Path,
) -> Result<(), Box<ErrFR>> {
    let mut err = ErrFR::new("Some library entries could not be indexed");
    let mut tx = ctx
        .database_conn
        .get_conn()
        .await
        .begin()
        .await
        .map_err(|e| ErrFR::new("Cannot start cache transaction").raw(e))?;
    for entry in WalkDir::new(path_absolute) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                err = err.sub(ErrFR::new("Cannot scan path").raw(e));
                continue;
            }
        };
        let path = entry.path();
        let result = if entry.file_type().is_dir() {
            if let Err(e) = ctx
                .schemas_cache
                .cache_schema_absolute_path(ctx, path.into())
                .await
            {
                err = err.sub(*e);
            }
            cache_folder(ctx, path, &mut tx).await
        } else if entry.file_type().is_file() && path.extension().is_some_and(|ext| ext == "md") {
            let relative = ctx.absolute_path_to_relative(path).await?;
            // Markdown outside collections is valid, e.g. an Obsidian vault.
            if ctx.schemas_cache.get_schema(&relative).await.is_none() {
                continue;
            }
            match read_file_by_path(ctx, &relative, FileReadMode::OnlyMeta).await {
                Ok(file) => insert_file_into_cache_db(&mut tx, &file).await,
                Err(e) => Err(e),
            }
        } else {
            continue;
        };
        if let Err(e) = result {
            err = err.sub(e.info(&path.to_string_lossy()));
        }
    }
    tx.commit()
        .await
        .map_err(|e| ErrFR::new("Cannot commit cache transaction").raw(e))?;
    if !err.sub_errors.is_empty() {
        return Err(Box::new(err));
    }
    Ok(())
}

async fn cache_folder(
    ctx: &AppContext,
    path_absolute: &Path,
    conn: &mut sqlx::SqliteConnection,
) -> Result<(), Box<ErrFR>> {
    let folder_name = match path_absolute.file_name() {
        Some(s) => s.to_string_lossy().to_string(),
        // None is root path(technically it's also "some/folder/" but I assume this will never happen)
        None => "/".to_string(),
    };

    if folder_name.starts_with('.') {
        return Ok(());
    }

    let path_relative = ctx.absolute_path_to_relative(path_absolute).await?;

    sqlx::query("INSERT INTO folders (path, name) VALUES (?1, ?2) ON CONFLICT(path) DO UPDATE SET name=excluded.name")
    .bind(path_relative.to_string_lossy().to_string())
    .bind(folder_name)
    .execute(conn)
    .await
    .map_err(|e| {
        Box::new(ErrFR::new("Error when caching folder").raw(e))
    })?;

    Ok(())
}

pub async fn remove_folder_from_cache(
    ctx: &AppContext,
    path_absolute: &Path,
) -> Result<(), Box<ErrFR>> {
    let path_relative = ctx.absolute_path_to_relative(path_absolute).await?;

    sqlx::query("DELETE FROM folders WHERE ?1 = '' OR path = ?1 OR instr(path, ?1 || ?2) = 1")
        .bind(path_relative.to_string_lossy().to_string())
        .bind(std::path::MAIN_SEPARATOR.to_string())
        .execute(&ctx.database_conn.get_conn().await)
        .await
        .map_err(|e| ErrFR::new("Error when removing folder from cache").raw(e))?;

    Ok(())
}

pub async fn remove_files_in_folder_from_cache(
    ctx: &AppContext,
    path_relative: &Path,
) -> Result<(), Box<ErrFR>> {
    sqlx::query("DELETE FROM files WHERE ?1 = '' OR path = ?1 OR instr(path, ?1 || ?2) = 1")
        .bind(path_relative.to_string_lossy().to_string())
        .bind(std::path::MAIN_SEPARATOR.to_string())
        .execute(&ctx.database_conn.get_conn().await)
        .await
        .map_err(|e| ErrFR::new("Error when removing folder from cache").raw(e))?;

    Ok(())
}
