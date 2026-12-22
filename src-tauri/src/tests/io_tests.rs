use std::{path::Path, time::Duration};

use tauri::Manager;

use crate::{
    cache::query::get_files_by_path,
    core::core_state::CoreStateManager,
    files::read_save::{read_file_by_path, save_file, FileReadMode},
    schema::types::AttrValue,
    tests::test_utils::{
        app_creator, cleanup_test_case, prepare_test_case, wait_for_condition_async,
        DEFAULT_RETRY_COUNT,
    },
};

use super::test_utils::TestCaseName;

#[tokio::test(flavor = "multi_thread")]
async fn test_library_link_lookup_and_open() {
    use crate::links::{find_links, open_link};

    let app = app_creator().await;
    let (dir, _) = prepare_test_case(&app, TestCaseName::Basic).await;
    let root = dir.to_string_lossy().to_string();
    let find = |name: &str| {
        find_links(
            app.clone(),
            root.clone(),
            "books/How to Take Smart Notes.md".into(),
            name.into(),
            false,
            None,
        )
    };
    let hits = find("How to Read a Book").await.unwrap();
    assert_eq!(hits.len(), 1);
    let local = open_link(
        app.clone(),
        root.clone(),
        hits[0].path.clone(),
        String::new(),
        false,
        false,
    )
    .await
    .unwrap();
    assert_eq!(
        local,
        Some(Path::new("books").join("How to Read a Book.md"))
    );
    assert!(open_link(
        app.clone(),
        root.clone(),
        dir.join("books/.asom/schema.yaml"),
        String::new(),
        true,
        false
    )
    .await
    .is_err());

    std::fs::write(dir.join("cover.jpg"), []).unwrap();
    assert!(
        wait_for_condition_async(|| async { find("cover.jpg").await.unwrap().len() == 1 }, 7).await
    );
    cleanup_test_case(dir).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn test_yaml_round_trip_preserves_metadata_and_markdown() {
    let app = app_creator().await;
    let core = app.state::<CoreStateManager>();
    let (test_dir, _) = prepare_test_case(&app, TestCaseName::Basic).await;
    let path = Path::new("books").join("How to Read a Book.md");
    let original = read_file_by_path(&core.context, &path, FileReadMode::FullFile)
        .await
        .unwrap();
    assert!(original.parsing_error.is_none());
    let mut record = original.record;
    record.attrs.insert(
        "ISBN13".into(),
        AttrValue::String(Some("0012345678901".into())),
    );
    record
        .attrs
        .insert("myRating".into(), AttrValue::Float(Some(3.5)));
    save_file(&core.context, record.clone(), false, false)
        .await
        .unwrap();

    let saved = read_file_by_path(&core.context, &path, FileReadMode::FullFile)
        .await
        .unwrap();
    assert!(saved.parsing_error.is_none());
    assert_eq!(saved.record.attrs, record.attrs);
    assert_eq!(saved.record.markdown, record.markdown);
    cleanup_test_case(test_dir).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn test_c_get_files_by_path_with_subschema() {
    let app = app_creator().await;
    let core = app.state::<CoreStateManager>();

    let (dir, _) = prepare_test_case(&app, TestCaseName::Nested).await;
    let books = Path::new("books");
    let files = get_files_by_path(&core.context, books).await.unwrap();
    assert_eq!(files.records.len(), 2);

    // Removing the nested schema should move its records to the inherited schema.
    std::fs::remove_file(dir.join("books/audiobooks/.asom/schema.yaml")).unwrap();
    assert!(
        wait_for_condition_async(
            || async {
                get_files_by_path(&core.context, books)
                    .await
                    .is_ok_and(|list| list.records.len() == 3)
            },
            DEFAULT_RETRY_COUNT
        )
        .await
    );
    cleanup_test_case(dir).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn test_new_schema_file_appears() {
    let app = app_creator().await;
    let core = app.state::<CoreStateManager>();

    let (path, _) = prepare_test_case(&app, TestCaseName::Basic).await;

    let files = get_files_by_path(&core.context, Path::new("books")).await;

    assert!(files.unwrap().records.iter().len() == 2);

    std::fs::create_dir_all(path.clone().join("books_copy").join(".asom")).unwrap();

    std::fs::copy(
        path.clone()
            .join("books")
            .join("How to Take Smart Notes.md"),
        path.clone()
            .join("books_copy")
            .join("How to Take Smart Notes.md"),
    )
    .unwrap();

    std::fs::copy(
        path.clone().join("books").join("How to Read a Book.md"),
        path.clone()
            .join("books_copy")
            .join("How to Read a Book.md"),
    )
    .unwrap();

    tokio::time::sleep(Duration::from_millis(300)).await;

    std::fs::copy(
        path.clone().join("books").join(".asom").join("schema.yaml"),
        path.clone()
            .join("books_copy")
            .join(".asom")
            .join("schema.yaml"),
    )
    .unwrap();

    let state_check = || async {
        let files = get_files_by_path(&core.context, Path::new("books_copy")).await;
        if files.is_err() {
            println!("files error: {:?}", files.err().unwrap());
            return false;
        }

        println!("files: {:?}", files.as_ref().unwrap().records.iter().len());

        files.as_ref().unwrap().records.iter().len() == 2
    };

    let result = wait_for_condition_async(state_check, DEFAULT_RETRY_COUNT).await;
    assert!(
        result,
        "After creating new schema file, relevant files were parsed"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn preserves_unmanaged_yaml_and_refuses_to_replace_invalid_metadata() {
    let app = app_creator().await;
    let core = app.state::<CoreStateManager>();
    let ctx = &core.context;
    let (dir, _) = prepare_test_case(&app, TestCaseName::Basic).await;
    let path = Path::new("books").join("example.md");
    let header =
        "\u{feff}---\r\n# custom data\r\naliases: [other]\r\nyear: '1997'\r\ntitle: A\r\n---\r\n";
    std::fs::write(dir.join(&path), format!("{header}body")).unwrap();
    let mut record = read_file_by_path(ctx, &path, FileReadMode::FullFile)
        .await
        .unwrap()
        .record;
    record.markdown = Some("new body".into());
    let saved = save_file(ctx, record.clone(), false, false).await.unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join(&path)).unwrap(),
        format!("{header}new body")
    );
    record.modified = Some(saved.modified);
    record
        .attrs
        .insert("title".into(), AttrValue::String(Some("B".into())));
    save_file(ctx, record, false, false).await.unwrap();
    let saved =
        crate::files::utils::get_file_content(&dir.join(&path), &FileReadMode::FullFile).unwrap();
    let fields: noyalib::compat::serde_yaml::Value =
        noyalib::compat::serde_yaml::from_str(&saved.front_matter).unwrap();
    assert_eq!(fields["aliases"][0].as_str(), Some("other"));
    assert_eq!(fields["year"].as_str(), Some("1997"));
    assert_eq!(fields["title"].as_str(), Some("B"));
    let invalid = "---\ntitle: [\n---\ntext";
    std::fs::write(dir.join(&path), invalid).unwrap();
    let mut broken = read_file_by_path(ctx, &path, FileReadMode::FullFile)
        .await
        .unwrap()
        .record;
    broken
        .attrs
        .insert("title".into(), AttrValue::String(Some("B".into())));
    assert!(save_file(ctx, broken, false, false).await.is_err());
    assert_eq!(std::fs::read_to_string(dir.join(&path)).unwrap(), invalid);
    cleanup_test_case(dir).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn mutations_require_library_children_and_rename_never_overwrites() {
    use crate::files::read_save::rename_file;
    let app = app_creator().await;
    let core = app.state::<CoreStateManager>();
    let ctx = &core.context;
    let (dir, _) = prepare_test_case(&app, TestCaseName::Basic).await;
    for invalid in ["", ".", "..", "books/..", "../outside.md"] {
        assert!(ctx.mutation_path(Path::new(invalid)).await.is_err());
    }
    assert!(ctx.mutation_path(&dir).await.is_err());
    assert!(ctx.check_library("different").await.is_err());
    #[cfg(unix)]
    {
        let other = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(other.path(), dir.join("outside")).unwrap();
        assert!(ctx
            .mutation_path(Path::new("outside/file.md"))
            .await
            .is_err());
    }
    let old = Path::new("books").join("How to Read a Book.md");
    let original = std::fs::read(dir.join(&old)).unwrap();
    assert!(rename_file(ctx, &old, "How to Take Smart Notes")
        .await
        .is_err());
    assert!(rename_file(ctx, &old, "../elsewhere").await.is_err());
    let new = rename_file(ctx, &old, "Renamed").await.unwrap();
    assert_eq!(new, Path::new("books").join("Renamed.md"));
    assert_eq!(std::fs::read(dir.join(new)).unwrap(), original);
    assert!(!dir.join(old).exists());
    cleanup_test_case(dir).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn folder_queries_and_events_respect_schema_and_path_boundaries() {
    use crate::{
        cache::{cache_thing::cache_files_folders_schemas, query::get_all_tags},
        watcher::event_handlers::handle_event,
    };
    use notify::{event::RemoveKind, Event, EventKind};
    let app = app_creator().await;
    let core = app.state::<CoreStateManager>();
    let ctx = &core.context;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    core.test_only_set_root_path(root.to_string_lossy().to_string())
        .await;
    let books = root.join("books");
    std::fs::create_dir_all(books.join(".asom")).unwrap();
    std::fs::copy(
        "src/tests/cases/basic/books/.asom/schema.yaml",
        books.join(".asom/schema.yaml"),
    )
    .unwrap();
    for folder in ["a_", "a1", "a_backup", "a%"] {
        std::fs::create_dir(books.join(folder)).unwrap();
        std::fs::write(books.join(folder).join("A.md"), "---\ntags: [ok]\n---\n").unwrap();
    }
    cache_files_folders_schemas(ctx, root).await.unwrap();
    assert_eq!(get_all_tags(ctx).await.unwrap(), vec!["ok"]);
    for folder in ["a_", "a%"] {
        assert_eq!(
            get_files_by_path(ctx, &Path::new("books").join(folder))
                .await
                .unwrap()
                .records
                .len(),
            1
        );
    }
    let event = Event::new(EventKind::Remove(RemoveKind::File)).add_path(books.join("other.yaml"));
    assert!(handle_event(ctx, event).await.events.is_empty());
    assert!(ctx
        .schemas_cache
        .get_schema(Path::new("books"))
        .await
        .is_some());
    std::fs::remove_dir_all(books.join("a_")).unwrap();
    let event = Event::new(EventKind::Remove(RemoveKind::Folder)).add_path(books.join("a_"));
    assert!(handle_event(ctx, event).await.errors.is_empty());
    assert_eq!(
        get_files_by_path(ctx, Path::new("books"))
            .await
            .unwrap()
            .records
            .len(),
        3
    );
    std::fs::write(books.join(".asom/schema.yaml"), "items: [").unwrap();
    assert!(cache_files_folders_schemas(ctx, root).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn atomic_save_refreshes_cache_without_duplicate_records_and_rejects_stale_edits() {
    let app = app_creator().await;
    let core = app.state::<CoreStateManager>();
    let ctx = &core.context;
    let (dir, _) = prepare_test_case(&app, TestCaseName::Basic).await;
    let path = Path::new("books").join("How to Read a Book.md");
    let mut record = read_file_by_path(ctx, &path, FileReadMode::FullFile)
        .await
        .unwrap()
        .record;
    let title = AttrValue::String(Some("New title".into()));
    record.attrs.insert("title".into(), title.clone());
    let saved = save_file(ctx, record.clone(), false, false).await.unwrap();
    let content = std::fs::read(dir.join(&path)).unwrap();
    record.modified = Some(saved.modified - 1);
    record.markdown = Some("stale edit".into());
    assert!(save_file(ctx, record, false, false).await.is_err());
    assert_eq!(std::fs::read(dir.join(path)).unwrap(), content);
    assert!(
        wait_for_condition_async(
            || async {
                get_files_by_path(ctx, Path::new("books"))
                    .await
                    .is_ok_and(|list| {
                        list.records.len() == 2
                            && list
                                .records
                                .iter()
                                .any(|r| r.attrs.get("title") == Some(&title))
                    })
            },
            DEFAULT_RETRY_COUNT
        )
        .await
    );
    cleanup_test_case(dir).await;
}
