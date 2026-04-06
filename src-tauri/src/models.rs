use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeNode {
  pub id: String,
  pub kind: String,
  pub name: String,
  pub parent_id: Option<String>,
  pub sort_order: i64,
  pub document_kind: Option<String>,
  pub children: Vec<TreeNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeResponse {
  pub nodes: Vec<TreeNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderRecord {
  pub id: String,
  pub name: String,
  pub parent_id: Option<String>,
  pub sort_order: i64,
  pub created_at: String,
  pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentRecord {
  pub id: String,
  pub title: String,
  pub parent_folder_id: Option<String>,
  pub sort_order: i64,
  pub source_document_id: Option<String>,
  pub kind: String,
  pub review_iteration: Option<i64>,
  pub editor_state: Value,
  pub markdown_snapshot: String,
  pub created_at: String,
  pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnchorRange {
  pub from: i64,
  pub to: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentRecord {
  pub id: String,
  pub document_id: String,
  pub anchor_range: AnchorRange,
  pub quote_text: String,
  pub body: String,
  pub author_type: String,
  pub score: Option<f64>,
  pub status: String,
  pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentResponse {
  pub document: DocumentRecord,
  pub comments: Vec<CommentRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficialModelProfile {
  pub id: String,
  pub name: String,
  pub provider_label: String,
  pub description: String,
  pub base_url: String,
  pub model_id: String,
  pub max_tokens: i64,
  pub api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewPromptProfile {
  pub identity: String,
  pub mission: String,
  pub strictness: String,
  pub feedback_style: String,
  pub humor_style: String,
  pub summary_style: String,
  pub focus_dimensions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptConfig {
  pub schema_version: String,
  pub source: String,
  pub updated_at: String,
  pub prompt_version: String,
  pub prompt_name: String,
  pub notes: String,
  pub review_prompt: ReviewPromptProfile,
  pub review_probe_markdown: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsResponse {
  pub config_mode: String,
  pub official_profile_id: String,
  pub base_url: String,
  pub model_id: String,
  pub api_key: String,
  pub max_tokens: i64,
  pub official_profiles: Vec<OfficialModelProfile>,
  pub prompt_version: String,
  pub config_directory: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderPayload {
  pub name: Option<String>,
  pub parent_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentPayload {
  pub title: Option<String>,
  pub parent_folder_id: Option<String>,
  pub source_document_id: Option<String>,
  pub kind: Option<String>,
  pub review_iteration: Option<i64>,
  pub editor_state: Option<Value>,
  pub markdown_snapshot: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDocumentPayload {
  pub id: String,
  pub title: String,
  pub editor_state: Value,
  pub markdown_snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameNodePayload {
  pub node_id: String,
  pub node_kind: String,
  pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteNodePayload {
  pub node_id: String,
  pub node_kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveNodePayload {
  pub node_id: String,
  pub node_kind: String,
  pub parent_id: Option<String>,
  pub target_sort_order: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddCommentPayload {
  pub id: Option<String>,
  pub document_id: String,
  pub anchor_range: AnchorRange,
  pub quote_text: String,
  pub body: String,
  pub author_type: String,
  pub score: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSettingsPayload {
  pub config_mode: String,
  pub official_profile_id: String,
  pub base_url: String,
  pub model_id: String,
  pub api_key: String,
  pub max_tokens: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionTestResult {
  pub ok: bool,
  pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewProgressPayload {
  pub document_id: String,
  pub stage: String,
  pub completed_chunks: i64,
  pub total_chunks: i64,
  pub percent: f64,
  pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewSummary {
  pub total_punchlines: i64,
  pub average_score: f64,
  pub highest_score: f64,
  pub lowest_score: f64,
  pub overall_score: f64,
  pub overall_comment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewSegment {
  pub text: String,
  pub premise: String,
  pub setup: String,
  pub turn: String,
  pub punchline: String,
  pub is_punchline: bool,
  pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PunchlineReview {
  pub anchor_text: String,
  pub score: f64,
  pub comment: String,
  pub dependency: Option<String>,
  pub suspected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmptySectionReview {
  pub anchor_text: String,
  pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewDetectionResponse {
  #[serde(default)]
  pub punchlines: Vec<DetectedPunchline>,
  #[serde(default)]
  pub empty_sections: Vec<EmptySectionReview>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedPunchline {
  pub anchor_text: String,
  pub score: f64,
  pub dependency: Option<String>,
  pub suspected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewCommentsResponse {
  #[serde(default)]
  pub punchlines: Vec<PunchlineCommentDraft>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PunchlineCommentDraft {
  pub id: i64,
  pub comment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewSummaryResponse {
  pub summary: ReviewSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewAnalysis {
  pub summary: ReviewSummary,
  #[serde(default)]
  pub segments: Vec<ReviewSegment>,
  #[serde(default)]
  pub punchlines: Vec<PunchlineReview>,
  #[serde(default)]
  pub empty_sections: Vec<EmptySectionReview>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewRunResult {
  pub output_document: DocumentRecord,
  pub review: Option<ReviewAnalysis>,
  pub error: Option<String>,
}
