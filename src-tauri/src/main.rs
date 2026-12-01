#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use forever_storage::{ChangeRequest, Error, Profile, Store, Summary};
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
            change_character
        ])
        .run(tauri::generate_context!())
        .expect("desktop runtime failed");
}
