use std::fs;

use chrono::Utc;
use keyring::Entry;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::models::{
  AddCommentPayload, AnchorRange, CommentRecord, DeleteNodePayload, DocumentPayload,
  DocumentRecord, DocumentResponse, FolderPayload, FolderRecord, MoveNodePayload,
  OfficialModelProfile, RenameNodePayload, SaveDocumentPayload, SaveSettingsPayload,
  SettingsResponse, TreeNode, TreeResponse,
};
use crate::config;

const KEYRING_SERVICE: &str = "com.mada.punchlineworkbench";
const KEYRING_ACCOUNT: &str = "openai-compatible-api-key";
const CONFIG_MODE_MANUAL: &str = "manual";
const CONFIG_MODE_OFFICIAL: &str = "official";

#[derive(Debug, Clone)]
pub struct ResolvedProviderSettings {
  pub base_url: String,
  pub model_id: String,
  pub api_key: String,
  pub max_tokens: i64,
}

pub fn init_database(app: &AppHandle) -> Result<(), String> {
  let conn = connect(app)?;

  conn
    .execute_batch(
      "
      CREATE TABLE IF NOT EXISTS folders (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        parent_id TEXT,
        sort_order INTEGER NOT NULL DEFAULT 0,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
      );

      CREATE TABLE IF NOT EXISTS documents (
        id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        parent_folder_id TEXT,
        sort_order INTEGER NOT NULL DEFAULT 0,
        source_document_id TEXT,
        kind TEXT NOT NULL,
        review_iteration INTEGER,
        editor_state TEXT NOT NULL,
        markdown_snapshot TEXT NOT NULL,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
      );

      CREATE TABLE IF NOT EXISTS comments (
        id TEXT PRIMARY KEY,
        document_id TEXT NOT NULL,
        anchor_from INTEGER NOT NULL,
        anchor_to INTEGER NOT NULL,
        quote_text TEXT NOT NULL,
        body TEXT NOT NULL,
        author_type TEXT NOT NULL,
        score REAL,
        status TEXT NOT NULL DEFAULT 'active',
        created_at TEXT NOT NULL
      );

      CREATE TABLE IF NOT EXISTS review_jobs (
        id TEXT PRIMARY KEY,
        source_document_id TEXT NOT NULL,
        output_document_id TEXT NOT NULL,
        provider_config_id TEXT,
        model TEXT,
        status TEXT NOT NULL,
        prompt_version TEXT NOT NULL,
        raw_response TEXT,
        started_at TEXT NOT NULL,
        finished_at TEXT
      );

      CREATE TABLE IF NOT EXISTS settings (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        config_mode TEXT NOT NULL DEFAULT 'manual',
        official_profile_id TEXT NOT NULL DEFAULT '',
        base_url TEXT NOT NULL DEFAULT '',
        model_id TEXT NOT NULL DEFAULT '',
        max_tokens INTEGER NOT NULL DEFAULT 16384,
        updated_at TEXT NOT NULL
      );
      ",
    )
    .map_err(|err| err.to_string())?;

  let _ = conn.execute(
    "ALTER TABLE settings ADD COLUMN config_mode TEXT NOT NULL DEFAULT 'manual'",
    [],
  );

  let _ = conn.execute(
    "ALTER TABLE settings ADD COLUMN official_profile_id TEXT NOT NULL DEFAULT ''",
    [],
  );

  let _ = conn.execute(
    "ALTER TABLE settings ADD COLUMN max_tokens INTEGER NOT NULL DEFAULT 16384",
    [],
  );

  let settings_exists: Option<i64> = conn
    .query_row("SELECT id FROM settings WHERE id = 1", [], |row| row.get(0))
    .optional()
    .map_err(|err| err.to_string())?;

  if settings_exists.is_none() {
    conn
      .execute(
        "INSERT INTO settings (id, config_mode, official_profile_id, base_url, model_id, max_tokens, updated_at) VALUES (1, 'manual', '', '', '', 16384, ?1)",
        [timestamp()],
      )
      .map_err(|err| err.to_string())?;
  }

  let doc_count: i64 = conn
    .query_row("SELECT COUNT(*) FROM documents", [], |row| row.get(0))
    .map_err(|err| err.to_string())?;

  if doc_count == 0 {
    seed_welcome_data(&conn)?;
  }

  Ok(())
}

fn seed_welcome_data(conn: &Connection) -> Result<(), String> {
  let now = timestamp();
  let folder_id = Uuid::new_v4().to_string();
  let document_id = Uuid::new_v4().to_string();

  conn
    .execute(
      "INSERT INTO folders (id, name, parent_id, sort_order, created_at, updated_at) VALUES (?1, ?2, NULL, 0, ?3, ?3)",
      params![folder_id, "开场素材", now],
    )
    .map_err(|err| err.to_string())?;

  let welcome_markdown = "# 欢迎使用\n\n这是你的第一篇稿件。\n\n试着写一段段子，然后点击右上角的“检查笑点”。";
  let welcome_editor = json!({
    "type": "doc",
    "content": [
      {
        "type": "heading",
        "attrs": { "level": 1 },
        "content": [{ "type": "text", "text": "欢迎使用" }]
      },
      {
        "type": "paragraph",
        "content": [{ "type": "text", "text": "这是你的第一篇稿件。" }]
      },
      {
        "type": "paragraph",
        "content": [{ "type": "text", "text": "试着写一段段子，然后点击右上角的“检查笑点”。" }]
      }
    ]
  });

  conn
    .execute(
      "INSERT INTO documents (id, title, parent_folder_id, sort_order, source_document_id, kind, review_iteration, editor_state, markdown_snapshot, created_at, updated_at)
       VALUES (?1, ?2, ?3, 0, NULL, 'original', NULL, ?4, ?5, ?6, ?6)",
      params![
        document_id,
        "欢迎使用",
        folder_id,
        serde_json::to_string(&welcome_editor).map_err(|err| err.to_string())?,
        welcome_markdown,
        now
      ],
    )
    .map_err(|err| err.to_string())?;

  Ok(())
}

pub fn connect(app: &AppHandle) -> Result<Connection, String> {
  let app_dir = app.path().app_data_dir().map_err(|err| err.to_string())?;
  fs::create_dir_all(&app_dir).map_err(|err| err.to_string())?;
  let db_path = app_dir.join("punchline-workbench.sqlite");
  let conn = Connection::open(db_path).map_err(|err| err.to_string())?;
  conn.pragma_update(None, "foreign_keys", "ON")
    .map_err(|err| err.to_string())?;
  Ok(conn)
}

pub fn get_tree(app: &AppHandle) -> Result<TreeResponse, String> {
  let conn = connect(app)?;
  let folders = load_folders(&conn)?;
  let documents = load_documents(&conn)?;
  Ok(TreeResponse {
    nodes: build_tree(None, &folders, &documents),
  })
}

fn build_tree(
  parent_id: Option<&str>,
  folders: &[FolderRecord],
  documents: &[DocumentRecord],
) -> Vec<TreeNode> {
  let mut nodes: Vec<TreeNode> = folders
    .iter()
    .filter(|folder| folder.parent_id.as_deref() == parent_id)
    .map(|folder| TreeNode {
      id: folder.id.clone(),
      kind: "folder".to_string(),
      name: folder.name.clone(),
      parent_id: folder.parent_id.clone(),
      sort_order: folder.sort_order,
      document_kind: None,
      children: build_tree(Some(folder.id.as_str()), folders, documents),
    })
    .collect();

  let document_nodes: Vec<TreeNode> = documents
    .iter()
    .filter(|document| document.parent_folder_id.as_deref() == parent_id)
    .map(|document| TreeNode {
      id: document.id.clone(),
      kind: "document".to_string(),
      name: document.title.clone(),
      parent_id: document.parent_folder_id.clone(),
      sort_order: document.sort_order,
      document_kind: Some(document.kind.clone()),
      children: Vec::new(),
    })
    .collect();

  nodes.extend(document_nodes);
  nodes.sort_by(|left, right| left.sort_order.cmp(&right.sort_order).then(left.name.cmp(&right.name)));
  nodes
}

fn load_folders(conn: &Connection) -> Result<Vec<FolderRecord>, String> {
  let mut stmt = conn
    .prepare(
      "SELECT id, name, parent_id, sort_order, created_at, updated_at
       FROM folders
       ORDER BY sort_order ASC, created_at ASC",
    )
    .map_err(|err| err.to_string())?;

  let rows = stmt
    .query_map([], |row| {
      Ok(FolderRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        parent_id: row.get(2)?,
        sort_order: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
      })
    })
    .map_err(|err| err.to_string())?;

  rows
    .collect::<Result<Vec<_>, _>>()
    .map_err(|err| err.to_string())
}

fn load_documents(conn: &Connection) -> Result<Vec<DocumentRecord>, String> {
  let mut stmt = conn
    .prepare(
      "SELECT id, title, parent_folder_id, sort_order, source_document_id, kind, review_iteration, editor_state, markdown_snapshot, created_at, updated_at
       FROM documents
       ORDER BY sort_order ASC, created_at ASC",
    )
    .map_err(|err| err.to_string())?;

  let rows = stmt
    .query_map([], |row| row_to_document(row))
    .map_err(|err| err.to_string())?;

  rows
    .collect::<Result<Vec<_>, _>>()
    .map_err(|err| err.to_string())
}

pub fn create_folder(app: &AppHandle, payload: FolderPayload) -> Result<FolderRecord, String> {
  let conn = connect(app)?;
  let now = timestamp();
  let parent_id = payload.parent_id;
  let folder = FolderRecord {
    id: Uuid::new_v4().to_string(),
    name: payload.name.unwrap_or_else(|| "新文件夹".to_string()),
    parent_id: parent_id.clone(),
    sort_order: next_sort_order(&conn, parent_id.as_deref())?,
    created_at: now.clone(),
    updated_at: now.clone(),
  };

  conn
    .execute(
      "INSERT INTO folders (id, name, parent_id, sort_order, created_at, updated_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
      params![
        folder.id,
        folder.name,
        folder.parent_id,
        folder.sort_order,
        folder.created_at,
        folder.updated_at
      ],
    )
    .map_err(|err| err.to_string())?;

  Ok(folder)
}

pub fn create_document(app: &AppHandle, payload: DocumentPayload) -> Result<DocumentRecord, String> {
  let conn = connect(app)?;
  create_document_with_connection(&conn, payload)
}

pub fn create_document_with_connection(
  conn: &Connection,
  payload: DocumentPayload,
) -> Result<DocumentRecord, String> {
  let now = timestamp();
  let title = payload.title.unwrap_or_else(|| "未命名稿件".to_string());
  let parent_folder_id = payload.parent_folder_id;
  let editor_state = payload
    .editor_state
    .unwrap_or_else(|| default_editor_state(&title));
  let markdown_snapshot = payload
    .markdown_snapshot
    .unwrap_or_else(|| format!("# {}\n\n", title));
  let document = DocumentRecord {
    id: Uuid::new_v4().to_string(),
    title,
    parent_folder_id: parent_folder_id.clone(),
    sort_order: next_sort_order(conn, parent_folder_id.as_deref())?,
    source_document_id: payload.source_document_id,
    kind: payload.kind.unwrap_or_else(|| "original".to_string()),
    review_iteration: payload.review_iteration,
    editor_state,
    markdown_snapshot,
    created_at: now.clone(),
    updated_at: now,
  };

  conn
    .execute(
      "INSERT INTO documents (id, title, parent_folder_id, sort_order, source_document_id, kind, review_iteration, editor_state, markdown_snapshot, created_at, updated_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
      params![
        document.id,
        document.title,
        document.parent_folder_id,
        document.sort_order,
        document.source_document_id,
        document.kind,
        document.review_iteration,
        serde_json::to_string(&document.editor_state).map_err(|err| err.to_string())?,
        document.markdown_snapshot,
        document.created_at,
        document.updated_at
      ],
    )
    .map_err(|err| err.to_string())?;

  Ok(document)
}

pub fn get_document(app: &AppHandle, document_id: String) -> Result<DocumentResponse, String> {
  let conn = connect(app)?;
  let document = load_document_by_id(&conn, &document_id)?;
  let comments = load_comments_for_document(&conn, &document_id)?;
  Ok(DocumentResponse { document, comments })
}

pub fn save_document(app: &AppHandle, payload: SaveDocumentPayload) -> Result<DocumentRecord, String> {
  let conn = connect(app)?;
  let now = timestamp();
  conn
    .execute(
      "UPDATE documents SET title = ?1, editor_state = ?2, markdown_snapshot = ?3, updated_at = ?4 WHERE id = ?5",
      params![
        payload.title,
        serde_json::to_string(&payload.editor_state).map_err(|err| err.to_string())?,
        payload.markdown_snapshot,
        now,
        payload.id
      ],
    )
    .map_err(|err| err.to_string())?;
  load_document_by_id(&conn, &payload.id)
}

pub fn rename_node(app: &AppHandle, payload: RenameNodePayload) -> Result<(), String> {
  let conn = connect(app)?;
  let now = timestamp();
  match payload.node_kind.as_str() {
    "folder" => conn
      .execute(
        "UPDATE folders SET name = ?1, updated_at = ?2 WHERE id = ?3",
        params![payload.name, now, payload.node_id],
      )
      .map_err(|err| err.to_string())?,
    "document" => conn
      .execute(
        "UPDATE documents SET title = ?1, updated_at = ?2 WHERE id = ?3",
        params![payload.name, now, payload.node_id],
      )
      .map_err(|err| err.to_string())?,
    _ => return Err("Unsupported node kind".to_string()),
  };
  Ok(())
}

pub fn delete_node(app: &AppHandle, payload: DeleteNodePayload) -> Result<(), String> {
  let conn = connect(app)?;
  match payload.node_kind.as_str() {
    "folder" => delete_folder_recursive(&conn, &payload.node_id),
    "document" => {
      let node_id = payload.node_id;
      conn
        .execute("DELETE FROM comments WHERE document_id = ?1", [node_id.clone()])
        .map_err(|err| err.to_string())?;
      conn
        .execute(
          "DELETE FROM review_jobs WHERE output_document_id = ?1 OR source_document_id = ?1",
          [node_id.clone()],
        )
        .map_err(|err| err.to_string())?;
      conn
        .execute("DELETE FROM documents WHERE id = ?1", [node_id])
        .map_err(|err| err.to_string())?;
      Ok(())
    }
    _ => Err("Unsupported node kind".to_string()),
  }
}

fn delete_folder_recursive(conn: &Connection, folder_id: &str) -> Result<(), String> {
  let mut child_folders_stmt = conn
    .prepare("SELECT id FROM folders WHERE parent_id = ?1")
    .map_err(|err| err.to_string())?;
  let child_folder_ids = child_folders_stmt
    .query_map([folder_id], |row| row.get::<_, String>(0))
    .map_err(|err| err.to_string())?
    .collect::<Result<Vec<_>, _>>()
    .map_err(|err| err.to_string())?;

  for child_id in child_folder_ids {
    delete_folder_recursive(conn, child_id.as_str())?;
  }

  let mut child_docs_stmt = conn
    .prepare("SELECT id FROM documents WHERE parent_folder_id = ?1")
    .map_err(|err| err.to_string())?;
  let child_doc_ids = child_docs_stmt
    .query_map([folder_id], |row| row.get::<_, String>(0))
    .map_err(|err| err.to_string())?
    .collect::<Result<Vec<_>, _>>()
    .map_err(|err| err.to_string())?;

  for document_id in child_doc_ids {
    conn
      .execute("DELETE FROM comments WHERE document_id = ?1", [document_id.clone()])
      .map_err(|err| err.to_string())?;
    conn
      .execute(
        "DELETE FROM review_jobs WHERE output_document_id = ?1 OR source_document_id = ?1",
        [document_id.clone()],
      )
      .map_err(|err| err.to_string())?;
    conn
      .execute("DELETE FROM documents WHERE id = ?1", [document_id])
      .map_err(|err| err.to_string())?;
  }

  conn
    .execute("DELETE FROM folders WHERE id = ?1", [folder_id])
    .map_err(|err| err.to_string())?;
  Ok(())
}

pub fn move_node(app: &AppHandle, payload: MoveNodePayload) -> Result<(), String> {
  let conn = connect(app)?;
  let target_sort_order = match payload.target_sort_order {
    Some(value) => value,
    None => next_sort_order(&conn, payload.parent_id.as_deref())?,
  };
  match payload.node_kind.as_str() {
    "folder" => conn
      .execute(
        "UPDATE folders SET parent_id = ?1, sort_order = ?2, updated_at = ?3 WHERE id = ?4",
        params![payload.parent_id, target_sort_order, timestamp(), payload.node_id],
      )
      .map_err(|err| err.to_string())?,
    "document" => conn
      .execute(
      "UPDATE documents SET parent_folder_id = ?1, sort_order = ?2, updated_at = ?3 WHERE id = ?4",
      params![payload.parent_id, target_sort_order, timestamp(), payload.node_id],
      )
      .map_err(|err| err.to_string())?,
    _ => return Err("Unsupported node kind".to_string()),
  };
  Ok(())
}

fn next_sort_order(conn: &Connection, parent_id: Option<&str>) -> Result<i64, String> {
  let normalized_parent = parent_id.unwrap_or("__root__");
  let next_value: i64 = conn
    .query_row(
      "
      SELECT COALESCE(MAX(sort_order), -1) + 1 FROM (
        SELECT sort_order FROM folders WHERE COALESCE(parent_id, '__root__') = ?1
        UNION ALL
        SELECT sort_order FROM documents WHERE COALESCE(parent_folder_id, '__root__') = ?1
      )
      ",
      [normalized_parent],
      |row| row.get(0),
    )
    .map_err(|err| err.to_string())?;
  Ok(next_value)
}

pub fn add_comment(app: &AppHandle, payload: AddCommentPayload) -> Result<CommentRecord, String> {
  let conn = connect(app)?;
  let comment = CommentRecord {
    id: payload.id.unwrap_or_else(|| Uuid::new_v4().to_string()),
    document_id: payload.document_id,
    anchor_range: payload.anchor_range,
    quote_text: payload.quote_text,
    body: payload.body,
    author_type: payload.author_type,
    score: payload.score,
    status: "active".to_string(),
    created_at: timestamp(),
  };

  conn
    .execute(
      "INSERT INTO comments (id, document_id, anchor_from, anchor_to, quote_text, body, author_type, score, status, created_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
      params![
        comment.id,
        comment.document_id,
        comment.anchor_range.from,
        comment.anchor_range.to,
        comment.quote_text,
        comment.body,
        comment.author_type,
        comment.score,
        comment.status,
        comment.created_at
      ],
    )
    .map_err(|err| err.to_string())?;

  Ok(comment)
}

pub fn delete_comment(app: &AppHandle, comment_id: String) -> Result<(), String> {
  let conn = connect(app)?;
  conn
    .execute("UPDATE comments SET status = 'deleted' WHERE id = ?1", [comment_id])
    .map_err(|err| err.to_string())?;
  Ok(())
}

fn load_comments_for_document(conn: &Connection, document_id: &str) -> Result<Vec<CommentRecord>, String> {
  let mut stmt = conn
    .prepare(
      "SELECT id, document_id, anchor_from, anchor_to, quote_text, body, author_type, score, status, created_at
       FROM comments
       WHERE document_id = ?1 AND status = 'active'
       ORDER BY created_at ASC",
    )
    .map_err(|err| err.to_string())?;

  let rows = stmt
    .query_map([document_id], |row| {
      Ok(CommentRecord {
        id: row.get(0)?,
        document_id: row.get(1)?,
        anchor_range: AnchorRange {
          from: row.get(2)?,
          to: row.get(3)?,
        },
        quote_text: row.get(4)?,
        body: row.get(5)?,
        author_type: row.get(6)?,
        score: row.get(7)?,
        status: row.get(8)?,
        created_at: row.get(9)?,
      })
    })
    .map_err(|err| err.to_string())?;

  rows
    .collect::<Result<Vec<_>, _>>()
    .map_err(|err| err.to_string())
}

pub fn get_settings(app: &AppHandle) -> Result<SettingsResponse, String> {
  let conn = connect(app)?;
  let (config_mode, official_profile_id, base_url, model_id, max_tokens): (String, String, String, String, i64) = conn
    .query_row(
      "SELECT config_mode, official_profile_id, base_url, model_id, max_tokens FROM settings WHERE id = 1",
      [],
      |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
    )
    .map_err(|err| err.to_string())?;

  let entry = Entry::new(KEYRING_SERVICE, KEYRING_ACCOUNT).map_err(|err| err.to_string())?;
  let api_key = entry.get_password().unwrap_or_default();
  let official_profiles = config::read_official_profiles(app)?;
  let prompt_config = config::read_prompt_config(app)?;

  Ok(SettingsResponse {
    config_mode: normalize_config_mode(config_mode.as_str()).to_string(),
    official_profile_id: official_profile_id_for_response(
      official_profile_id.as_str(),
      official_profiles.as_slice(),
    ),
    base_url,
    model_id,
    api_key,
    max_tokens: sanitize_max_tokens(max_tokens),
    official_profiles,
    prompt_version: prompt_config.prompt_version,
    config_directory: config::config_directory_string(app)?,
  })
}

pub fn save_settings(app: &AppHandle, payload: SaveSettingsPayload) -> Result<SettingsResponse, String> {
  let conn = connect(app)?;
  let max_tokens = sanitize_max_tokens(payload.max_tokens);
  let config_mode = normalize_config_mode(payload.config_mode.as_str()).to_string();
  conn
    .execute(
      "UPDATE settings SET config_mode = ?1, official_profile_id = ?2, base_url = ?3, model_id = ?4, max_tokens = ?5, updated_at = ?6 WHERE id = 1",
      params![
        config_mode,
        payload.official_profile_id,
        payload.base_url,
        payload.model_id,
        max_tokens,
        timestamp()
      ],
    )
    .map_err(|err| err.to_string())?;

  let entry = Entry::new(KEYRING_SERVICE, KEYRING_ACCOUNT).map_err(|err| err.to_string())?;
  if payload.api_key.trim().is_empty() {
    let _ = entry.delete_credential();
  } else {
    entry
      .set_password(payload.api_key.as_str())
      .map_err(|err| err.to_string())?;
  }

  get_settings(app)
}

pub fn resolve_saved_provider_settings(app: &AppHandle) -> Result<ResolvedProviderSettings, String> {
  let settings = get_settings(app)?;
  resolve_provider_settings(
    app,
    SaveSettingsPayload {
      config_mode: settings.config_mode,
      official_profile_id: settings.official_profile_id,
      base_url: settings.base_url,
      model_id: settings.model_id,
      api_key: settings.api_key,
      max_tokens: settings.max_tokens,
    },
  )
}

pub fn resolve_provider_settings(
  app: &AppHandle,
  payload: SaveSettingsPayload,
) -> Result<ResolvedProviderSettings, String> {
  let config_mode = normalize_config_mode(payload.config_mode.as_str()).to_string();

  if config_mode == CONFIG_MODE_OFFICIAL {
    let official_profiles = config::read_official_profiles(app)?;
    let profile = resolve_official_profile(
      official_profiles.as_slice(),
      payload.official_profile_id.as_str(),
    )?;
    let api_key = profile
      .api_key
      .clone()
      .filter(|value| !value.trim().is_empty())
      .unwrap_or_else(|| payload.api_key.trim().to_string());

    return Ok(ResolvedProviderSettings {
      base_url: profile.base_url.clone(),
      model_id: profile.model_id.clone(),
      api_key,
      max_tokens: sanitize_max_tokens(profile.max_tokens),
    });
  }

  Ok(ResolvedProviderSettings {
    base_url: payload.base_url.trim().to_string(),
    model_id: payload.model_id.trim().to_string(),
    api_key: payload.api_key.trim().to_string(),
    max_tokens: sanitize_max_tokens(payload.max_tokens),
  })
}

pub fn load_document_by_id(conn: &Connection, document_id: &str) -> Result<DocumentRecord, String> {
  conn
    .query_row(
      "SELECT id, title, parent_folder_id, sort_order, source_document_id, kind, review_iteration, editor_state, markdown_snapshot, created_at, updated_at
       FROM documents
       WHERE id = ?1",
      [document_id],
      |row| row_to_document(row),
    )
    .map_err(|err| err.to_string())
}

fn row_to_document(row: &rusqlite::Row<'_>) -> rusqlite::Result<DocumentRecord> {
  let editor_state_string: String = row.get(7)?;
  let editor_state = serde_json::from_str::<Value>(&editor_state_string)
    .unwrap_or_else(|_| default_editor_state("未命名稿件"));
  Ok(DocumentRecord {
    id: row.get(0)?,
    title: row.get(1)?,
    parent_folder_id: row.get(2)?,
    sort_order: row.get(3)?,
    source_document_id: row.get(4)?,
    kind: row.get(5)?,
    review_iteration: row.get(6)?,
    editor_state,
    markdown_snapshot: row.get(8)?,
    created_at: row.get(9)?,
    updated_at: row.get(10)?,
  })
}

fn default_editor_state(title: &str) -> Value {
  json!({
    "type": "doc",
    "content": [
      {
        "type": "paragraph",
        "content": [{ "type": "text", "text": format!("开始写《{}》的第一段吧。", title) }]
      }
    ]
  })
}

pub fn timestamp() -> String {
  Utc::now().to_rfc3339()
}

fn sanitize_max_tokens(value: i64) -> i64 {
  value.clamp(1, 40_000)
}

fn normalize_config_mode(value: &str) -> &'static str {
  if value.trim() == CONFIG_MODE_OFFICIAL {
    CONFIG_MODE_OFFICIAL
  } else {
    CONFIG_MODE_MANUAL
  }
}

fn official_profile_id_for_response(selected_id: &str, profiles: &[OfficialModelProfile]) -> String {
  if let Ok(profile) = resolve_official_profile(profiles, selected_id) {
    profile.id.clone()
  } else {
    String::new()
  }
}

fn resolve_official_profile<'a>(
  profiles: &'a [OfficialModelProfile],
  selected_id: &str,
) -> Result<&'a OfficialModelProfile, String> {
  if profiles.is_empty() {
    return Err("官方模型配置文件里没有可用档案。".to_string());
  }

  if let Some(profile) = profiles.iter().find(|profile| profile.id == selected_id) {
    return Ok(profile);
  }

  Ok(&profiles[0])
}
