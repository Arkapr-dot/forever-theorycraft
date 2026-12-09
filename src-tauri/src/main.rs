#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use forever_storage::{
    ChangeRequest, Error, Profile, Store, Summary,
    calculations::{self, Basis},
};
use tauri::ipc::Response;
use tauri::{Manager, State};
use uuid::Uuid;

type Database = Result<Store, Error>;

async fn with_db<T: Send + 'static>(
    state: State<'_, Database>,
    operation: impl FnOnce(Store) -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    let store = state.inner().clone()?;
    tauri::async_runtime::spawn_blocking(move || operation(store))
        .await
        .map_err(|_| Error::unavailable())?
}

#[tauri::command]
async fn list_characters(db: State<'_, Database>) -> Result<Vec<Summary>, Error> {
    with_db(db, |s| s.list()).await
}

#[tauri::command]
async fn open_character(db: State<'_, Database>, id: Uuid) -> Result<Profile, Error> {
    with_db(db, move |s| s.open(id)).await
}

#[tauri::command]
async fn change_character(
    db: State<'_, Database>,
    request: ChangeRequest,
) -> Result<Option<Profile>, Error> {
    with_db(db, move |s| s.apply(&request)).await
}

#[tauri::command]
fn pack_compatibility(build: forever_data::Build, observed: Option<String>) -> &'static str {
    forever_data::compatibility(&build, observed.as_deref())
}

const INCLUDED: &[u8] = include_bytes!("../../data/packs/wowf-warlock-71139.json");

#[tauri::command]
async fn pack_library(db: State<'_, Database>) -> Result<forever_storage::packs::Library, Error> {
    with_db(db, |s| s.pack_library()).await
}

#[tauri::command]
async fn preview_pack(
    db: State<'_, Database>,
    content: Option<String>,
) -> Result<forever_data::Inspection, Error> {
    with_db(db, move |_| {
        Store::preview_pack(content.as_deref().map(str::as_bytes).unwrap_or(INCLUDED))
    })
    .await
}

#[tauri::command]
async fn activate_pack(
    db: State<'_, Database>,
    content: Option<String>,
    digest: String,
    expected: Option<String>,
) -> Result<(), Error> {
    with_db(db, move |s| {
        s.activate_pack(
            Some(content.as_deref().map(str::as_bytes).unwrap_or(INCLUDED)),
            &digest,
            expected.as_deref(),
        )
    })
    .await
}

#[tauri::command]
async fn select_pack(
    db: State<'_, Database>,
    digest: String,
    expected: Option<String>,
) -> Result<(), Error> {
    with_db(db, move |s| {
        s.activate_pack(None, &digest, expected.as_deref())
    })
    .await
}

#[tauri::command]
fn stat_catalog() -> &'static [forever_engine::composition::Stat] {
    forever_engine::composition::STATS
}

#[tauri::command]
async fn calculate_character_stats(
    db: State<'_, Database>,
    id: Uuid,
    revision: Uuid,
    digest: String,
    basis: Basis,
) -> Result<Response, Error> {
    with_db(db, move |s| {
        s.calculate_character_stats(id, revision, &digest, basis)
    })
    .await
    .map(Response::new)
}

#[tauri::command]
async fn check_stat_selection(
    db: State<'_, Database>,
    id: Uuid,
    revision: Uuid,
    digest: String,
) -> Result<(), Error> {
    with_db(db, move |s| s.check_stat_selection(id, revision, &digest)).await
}

#[tauri::command]
fn stat_demo_pack() -> Result<forever_data::Inspection, Error> {
    calculations::demo_inspection()
}

#[tauri::command]
async fn calculate_stat_demo(basis: Basis) -> Result<Response, Error> {
    tauri::async_runtime::spawn_blocking(move || calculations::calculate_demo(basis))
        .await
        .map_err(|_| Error::unavailable())?
        .map(Response::new)
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let database = app
                .path()
                .app_local_data_dir()
                .map(|dir| Store::new(dir.join("characters.sqlite3")))
                .map_err(|_| Error::unavailable());
            app.manage(database);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_characters,
            open_character,
            change_character,
            pack_compatibility,
            pack_library,
            preview_pack,
            activate_pack,
            select_pack,
            stat_catalog,
            calculate_character_stats,
            check_stat_selection,
            calculate_stat_demo,
            stat_demo_pack
        ])
        .run(tauri::generate_context!())
        .expect("desktop runtime failed");
}
