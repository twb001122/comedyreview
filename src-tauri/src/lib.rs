mod config;
mod db;
mod models;
mod review;

use models::{
  AddCommentPayload, DeleteNodePayload, DocumentPayload, DocumentResponse, FolderPayload,
  MoveNodePayload, RenameNodePayload, ReviewRunResult, SaveDocumentPayload,
  SaveSettingsPayload, SettingsResponse, TreeResponse, ConnectionTestResult,
};
use tauri::AppHandle;

#[tauri::command]
fn get_tree(app: AppHandle) -> Result<TreeResponse, String> {
  db::get_tree(&app)
}

#[tauri::command]
fn create_folder(app: AppHandle, payload: FolderPayload) -> Result<models::FolderRecord, String> {
  db::create_folder(&app, payload)
}

#[tauri::command]
fn create_document(
  app: AppHandle,
  payload: DocumentPayload,
) -> Result<models::DocumentRecord, String> {
  db::create_document(&app, payload)
}

#[tauri::command]
fn move_node(app: AppHandle, payload: MoveNodePayload) -> Result<(), String> {
  db::move_node(&app, payload)
}

#[tauri::command]
fn rename_node(app: AppHandle, payload: RenameNodePayload) -> Result<(), String> {
  db::rename_node(&app, payload)
}

#[tauri::command]
fn delete_node(app: AppHandle, payload: DeleteNodePayload) -> Result<(), String> {
  db::delete_node(&app, payload)
}

#[tauri::command]
fn get_document(app: AppHandle, document_id: String) -> Result<DocumentResponse, String> {
  db::get_document(&app, document_id)
}

#[tauri::command]
fn save_document(
  app: AppHandle,
  payload: SaveDocumentPayload,
) -> Result<models::DocumentRecord, String> {
  db::save_document(&app, payload)
}

#[tauri::command]
fn add_comment(
  app: AppHandle,
  payload: AddCommentPayload,
) -> Result<models::CommentRecord, String> {
  db::add_comment(&app, payload)
}

#[tauri::command]
fn delete_comment(app: AppHandle, comment_id: String) -> Result<(), String> {
  db::delete_comment(&app, comment_id)
}

#[tauri::command]
fn get_settings(app: AppHandle) -> Result<SettingsResponse, String> {
  db::get_settings(&app)
}

#[tauri::command]
fn save_settings(app: AppHandle, payload: SaveSettingsPayload) -> Result<SettingsResponse, String> {
  db::save_settings(&app, payload)
}

#[tauri::command]
async fn run_humor_review(
  app: AppHandle,
  document_id: String,
) -> Result<ReviewRunResult, String> {
  review::run_humor_review(&app, document_id).await
}

#[tauri::command]
async fn test_model_connection(
  app: AppHandle,
  payload: SaveSettingsPayload,
) -> Result<ConnectionTestResult, String> {
  review::test_model_connection(&app, payload).await
}

#[tauri::command]
async fn test_review_request(
  app: AppHandle,
  payload: SaveSettingsPayload,
) -> Result<ConnectionTestResult, String> {
  review::test_review_request(&app, payload).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .setup(|app| {
      config::init_runtime_configs(app.handle())?;
      db::init_database(app.handle())?;
      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }
      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
      get_tree,
      create_folder,
      create_document,
      move_node,
      rename_node,
      delete_node,
      get_document,
      save_document,
      add_comment,
      delete_comment,
      get_settings,
      save_settings,
      run_humor_review,
      test_model_connection,
      test_review_request
    ])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
