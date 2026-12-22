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

    let (_, _) = prepare_test_case(&app, TestCaseName::Nested).await;

    let files = get_files_by_path(&core.context, Path::new("books")).await;

    assert!(files.is_ok());

    let files = files.unwrap();
    println!(
        "files: {:?}",
        files
            .records
            .iter()
            .map(|r| r.path.clone().unwrap())
            .collect::<Vec<String>>()
    );

    // TODO: There is a third file but it is assigned to another schema in subfolder
    // assert_eq!(files.records.len(), 2);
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
