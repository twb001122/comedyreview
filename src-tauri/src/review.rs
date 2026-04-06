use std::collections::HashMap;

use regex::Regex;
use reqwest::Client;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};

use crate::{
  config,
  db,
  models::{
    ConnectionTestResult, DetectedPunchline, DocumentPayload, PunchlineReview, ReviewAnalysis,
    ReviewCommentsResponse, ReviewDetectionResponse, ReviewProgressPayload, ReviewRunResult,
    ReviewSummaryResponse, SaveSettingsPayload,
  },
};

#[derive(Debug, Clone)]
struct StagedPunchline {
  id: i64,
  anchor_text: String,
  score: f64,
  dependency: Option<String>,
  suspected: bool,
}

pub async fn run_humor_review(app: &AppHandle, document_id: String) -> Result<ReviewRunResult, String> {
  let conn = db::connect(app)?;
  let source_document = db::load_document_by_id(&conn, &document_id)?;
  let prompt_config = config::read_prompt_config(app)?;
  let review_iteration = next_review_iteration(&conn, &document_id)?;
  let review_title = next_review_title(&conn, &source_document.title, source_document.parent_folder_id.as_deref())?;

  let output_document = db::create_document_with_connection(
    &conn,
    DocumentPayload {
      title: Some(review_title),
      parent_folder_id: source_document.parent_folder_id.clone(),
      source_document_id: Some(source_document.id.clone()),
      kind: Some("review".to_string()),
      review_iteration: Some(review_iteration),
      editor_state: Some(source_document.editor_state.clone()),
      markdown_snapshot: Some(source_document.markdown_snapshot.clone()),
    },
  )?;

  let review_job_id = create_review_job(
    &conn,
    &source_document.id,
    &output_document.id,
    prompt_config.prompt_version.as_str(),
  )?;
  let settings = db::resolve_saved_provider_settings(app)?;

  emit_progress(
    app,
    output_document.id.as_str(),
    "preparing",
    0,
    4,
    "正在准备三阶段检查",
  );

  if settings.base_url.trim().is_empty() || settings.model_id.trim().is_empty() || settings.api_key.trim().is_empty() {
    update_review_job(
      &conn,
      &review_job_id,
      "failed",
      Some("缺少 API 配置。请先在设置页填写 Base URL、Model ID 和 API Key。".to_string()),
    )?;
    return Ok(ReviewRunResult {
      output_document,
      review: None,
      error: Some("缺少 API 配置。请先在设置页填写 Base URL、Model ID 和 API Key。".to_string()),
    });
  }

  emit_progress(
    app,
    output_document.id.as_str(),
    "detecting",
    0,
    4,
    "第一步：正在整篇识别真正的梗",
  );

  match call_review_api(
    settings.base_url.as_str(),
    settings.model_id.as_str(),
    settings.api_key.as_str(),
    settings.max_tokens,
    &prompt_config,
    app,
    output_document.id.as_str(),
    source_document.markdown_snapshot.as_str(),
  )
  .await
  {
    Ok((review, raw_response)) => {
      emit_progress(
        app,
        output_document.id.as_str(),
        "assembling",
        4,
        4,
        "模型已返回，正在生成检查版",
      );
      update_review_job(&conn, &review_job_id, "completed", Some(raw_response))?;
      emit_progress(
        app,
        output_document.id.as_str(),
        "done",
        4,
        4,
        "检查完成，正在打开检查版",
      );
      Ok(ReviewRunResult {
        output_document,
        review: Some(review),
        error: None,
      })
    }
    Err(err) => {
      emit_progress(
        app,
        output_document.id.as_str(),
        "failed",
        0,
        4,
        err.clone(),
      );
      update_review_job(&conn, &review_job_id, "failed", Some(err.clone()))?;
      Ok(ReviewRunResult {
        output_document,
        review: None,
        error: Some(err),
      })
    }
  }
}

pub async fn test_model_connection(
  app: &AppHandle,
  payload: SaveSettingsPayload,
) -> Result<ConnectionTestResult, String> {
  let settings = db::resolve_provider_settings(app, payload)?;
  if settings.base_url.trim().is_empty() || settings.model_id.trim().is_empty() || settings.api_key.trim().is_empty() {
    return Ok(ConnectionTestResult {
      ok: false,
      message: "请先填写 Base URL、Model ID 和 API Key。".to_string(),
    });
  }

  match call_connection_test_api(
    settings.base_url.as_str(),
    settings.model_id.as_str(),
    settings.api_key.as_str(),
  )
  .await
  {
    Ok(message) => Ok(ConnectionTestResult {
      ok: true,
      message,
    }),
    Err(err) => Ok(ConnectionTestResult {
      ok: false,
      message: err,
    }),
  }
}

pub async fn test_review_request(
  app: &AppHandle,
  payload: SaveSettingsPayload,
) -> Result<ConnectionTestResult, String> {
  let settings = db::resolve_provider_settings(app, payload)?;
  let prompt_config = config::read_prompt_config(app)?;
  if settings.base_url.trim().is_empty() || settings.model_id.trim().is_empty() || settings.api_key.trim().is_empty() {
    return Ok(ConnectionTestResult {
      ok: false,
      message: "请先填写 Base URL、Model ID 和 API Key。".to_string(),
    });
  }

  match call_review_probe_api(
    settings.base_url.as_str(),
    settings.model_id.as_str(),
    settings.api_key.as_str(),
    settings.max_tokens,
    &prompt_config,
    prompt_config.review_probe_markdown.as_str(),
  )
  .await
  {
    Ok(message) => Ok(ConnectionTestResult {
      ok: true,
      message,
    }),
    Err(err) => Ok(ConnectionTestResult {
      ok: false,
      message: err,
    }),
  }
}

fn next_review_iteration(conn: &Connection, source_document_id: &str) -> Result<i64, String> {
  let iteration: i64 = conn
    .query_row(
      "SELECT COALESCE(MAX(COALESCE(review_iteration, 1)), 0) FROM documents WHERE source_document_id = ?1",
      [source_document_id],
      |row| row.get(0),
    )
    .map_err(|err| err.to_string())?;
  Ok(iteration + 1)
}

fn next_review_title(conn: &Connection, source_title: &str, parent_folder_id: Option<&str>) -> Result<String, String> {
  let base = format!("{source_title} 检查版");
  let mut candidate = base.clone();
  let mut suffix = 2;

  while title_exists(conn, candidate.as_str(), parent_folder_id)? {
    candidate = format!("{base} {suffix}");
    suffix += 1;
  }

  Ok(candidate)
}

fn title_exists(conn: &Connection, title: &str, parent_folder_id: Option<&str>) -> Result<bool, String> {
  let normalized_parent = parent_folder_id.unwrap_or("__root__");
  let exists: Option<String> = conn
    .query_row(
      "SELECT id FROM documents WHERE title = ?1 AND COALESCE(parent_folder_id, '__root__') = ?2 LIMIT 1",
      params![title, normalized_parent],
      |row| row.get(0),
    )
    .optional()
    .map_err(|err| err.to_string())?;
  Ok(exists.is_some())
}

fn create_review_job(
  conn: &Connection,
  source_document_id: &str,
  output_document_id: &str,
  prompt_version: &str,
) -> Result<String, String> {
  let review_job_id = uuid::Uuid::new_v4().to_string();
  conn
    .execute(
      "INSERT INTO review_jobs (id, source_document_id, output_document_id, provider_config_id, model, status, prompt_version, raw_response, started_at, finished_at)
       VALUES (?1, ?2, ?3, 'local-default', NULL, 'running', ?4, NULL, ?5, NULL)",
      params![review_job_id, source_document_id, output_document_id, prompt_version, db::timestamp()],
    )
    .map_err(|err| err.to_string())?;
  Ok(review_job_id)
}

fn update_review_job(
  conn: &Connection,
  review_job_id: &str,
  status: &str,
  raw_response: Option<String>,
) -> Result<(), String> {
  conn
    .execute(
      "UPDATE review_jobs SET status = ?1, raw_response = ?2, finished_at = ?3 WHERE id = ?4",
      params![status, raw_response, db::timestamp(), review_job_id],
    )
    .map_err(|err| err.to_string())?;
  Ok(())
}

async fn call_review_api(
  base_url: &str,
  model_id: &str,
  api_key: &str,
  max_tokens: i64,
  prompt_config: &crate::models::PromptConfig,
  app: &AppHandle,
  progress_document_id: &str,
  markdown: &str,
) -> Result<(ReviewAnalysis, String), String> {
  let endpoint = normalize_endpoint(base_url);
  let client = Client::builder()
    .connect_timeout(std::time::Duration::from_secs(20))
    .timeout(std::time::Duration::from_secs(420))
    .build()
    .map_err(|err| err.to_string())?;

  let detection_prompt = config::build_detection_system_prompt(prompt_config);
  let detection_user = format!(
    "请阅读下面这篇完整单口喜剧稿件，并只返回真正成立的梗列表与必要的空段提示：\n\n{}",
    markdown
  );
  let detection_body = send_review_request_with_compat(
    &client,
    endpoint.as_str(),
    model_id,
    api_key,
    detection_prompt.as_str(),
    detection_user.as_str(),
    stage_max_tokens(max_tokens, ReviewStage::Detect),
  )
  .await?;
  let detection =
    parse_structured_response::<ReviewDetectionResponse>(detection_body.as_str(), "笑点识别阶段")?;

  let staged_punchlines = detection
    .punchlines
    .iter()
    .enumerate()
    .filter_map(|(index, item)| {
      let anchor_text = item.anchor_text.trim().to_string();
      if anchor_text.is_empty() {
        return None;
      }
      Some(StagedPunchline {
        id: (index + 1) as i64,
        anchor_text,
        score: item.score,
        dependency: item
          .dependency
          .as_ref()
          .map(|value| value.trim().to_string())
          .filter(|value| !value.is_empty()),
        suspected: item.suspected,
      })
    })
    .collect::<Vec<_>>();

  emit_progress(
    app,
    progress_document_id,
    "commenting",
    1,
    4,
    "第二步：正在为已确认的梗撰写点评",
  );

  let comments_prompt = config::build_comment_system_prompt(prompt_config);
  let comments_user = build_comment_user_payload(markdown, staged_punchlines.as_slice())?;
  let comments_body = send_review_request_with_compat(
    &client,
    endpoint.as_str(),
    model_id,
    api_key,
    comments_prompt.as_str(),
    comments_user.as_str(),
    stage_max_tokens(max_tokens, ReviewStage::Comment),
  )
  .await?;
  let comments =
    parse_structured_response::<ReviewCommentsResponse>(comments_body.as_str(), "点评撰写阶段")?;

  emit_progress(
    app,
    progress_document_id,
    "summarizing",
    2,
    4,
    "第三步：正在生成整体汇总与总体评分",
  );

  let summary_prompt = config::build_summary_system_prompt(prompt_config);
  let summary_user = build_summary_user_payload(markdown, staged_punchlines.as_slice())?;
  let summary_body = send_review_request_with_compat(
    &client,
    endpoint.as_str(),
    model_id,
    api_key,
    summary_prompt.as_str(),
    summary_user.as_str(),
    stage_max_tokens(max_tokens, ReviewStage::Summarize),
  )
  .await?;
  let summary =
    parse_structured_response::<ReviewSummaryResponse>(summary_body.as_str(), "整体汇总阶段")?;

  emit_progress(
    app,
    progress_document_id,
    "assembling",
    3,
    4,
    "三步都完成了，正在合并检查结果",
  );

  let analysis = combine_review_analysis(summary, detection, comments, staged_punchlines.as_slice());
  let raw_response = serde_json::to_string_pretty(&json!({
    "detection": detection_body,
    "comments": comments_body,
    "summary": summary_body,
  }))
  .unwrap_or_else(|_| "{}".to_string());

  Ok((analysis, raw_response))
}

async fn send_review_request(
  client: &Client,
  endpoint: &str,
  model_id: &str,
  api_key: &str,
  system_prompt: &str,
  user_prompt: &str,
  max_tokens: i64,
  use_json_response_format: bool,
) -> Result<String, String> {
  let mut request_body = json!({
    "model": model_id,
    "stream": false,
    "temperature": 0.5,
    "max_tokens": max_tokens,
    "messages": [
      { "role": "system", "content": system_prompt },
      {
        "role": "user",
        "content": user_prompt
      }
    ]
  });

  if use_json_response_format {
    request_body["response_format"] = json!({ "type": "json_object" });
  }

  let response = client
    .post(endpoint)
    .bearer_auth(api_key)
    .json(&request_body)
    .send()
    .await
    .map_err(|err| {
      if err.is_timeout() {
        "AI 检查超时：模型在限定时间内没有返回结果。可以重试，或换更快的模型。".to_string()
      } else if err.is_connect() {
        format!("连接模型服务失败：{}", err)
      } else {
        format!("请求模型服务失败：{}", err)
      }
    })?;

  let status = response.status();
  let body = response.text().await.map_err(|err| err.to_string())?;

  if !status.is_success() {
    return Err(format!("AI 请求失败（{}）：{}", status.as_u16(), body));
  }

  Ok(body)
}

async fn send_review_request_with_compat(
  client: &Client,
  endpoint: &str,
  model_id: &str,
  api_key: &str,
  system_prompt: &str,
  user_prompt: &str,
  max_tokens: i64,
) -> Result<String, String> {
  match send_review_request(
    client,
    endpoint,
    model_id,
    api_key,
    system_prompt,
    user_prompt,
    max_tokens,
    true,
  )
  .await
  {
    Ok(body) => Ok(body),
    Err(err) if should_retry_with_compat(err.as_str()) => {
      send_review_request(
        client,
        endpoint,
        model_id,
        api_key,
        system_prompt,
        user_prompt,
        max_tokens.clamp(1024, 4096),
        false,
      )
      .await
      .map_err(|retry_err| format!("{err}；兼容重试也失败：{retry_err}"))
    }
    Err(err) => Err(err),
  }
}

fn parse_structured_response<T: DeserializeOwned>(body: &str, label: &str) -> Result<T, String> {
  let completion: ChatCompletionResponse = serde_json::from_str(body)
    .map_err(|err| format!("无法解析 AI 返回：{} / body={}", err, body))?;
  let content = completion
    .choices
    .first()
    .ok_or_else(|| "AI 返回中没有 choices".to_string())?
    .message
    .extract_text()?;
  let json_text = extract_json_payload(content.as_str())?;
  parse_structured_payload(json_text.as_str())
    .map_err(|err| format!("{label}返回结构不合法：{err} / content={}", json_text))
}

fn parse_structured_payload<T: DeserializeOwned>(json_text: &str) -> Result<T, String> {
  match serde_json::from_str(json_text) {
    Ok(analysis) => Ok(analysis),
    Err(strict_err) => match json5::from_str(json_text) {
      Ok(analysis) => Ok(analysis),
      Err(lenient_err) => {
        let repaired = jsonrepair_rs::jsonrepair(json_text).map_err(|repair_err| {
          format!(
            "AI 返回 JSON 结构不合法：{}；宽松解析也失败：{}；JSON repair 也失败：{}",
            strict_err, lenient_err, repair_err
          )
        })?;

        serde_json::from_str(repaired.as_str()).map_err(|repaired_err| {
          format!(
            "AI 返回 JSON 结构不合法：{}；宽松解析也失败：{}；JSON repair 后仍无法解析：{}；repaired={}",
            strict_err, lenient_err, repaired_err, repaired
          )
        })
      }
    },
  }
}

fn emit_progress(
  app: &AppHandle,
  document_id: &str,
  stage: &str,
  completed_chunks: i64,
  total_chunks: i64,
  message: impl Into<String>,
) {
  let percent = if total_chunks <= 0 {
    0.0
  } else {
    ((completed_chunks as f64 / total_chunks as f64) * 100.0).clamp(0.0, 100.0)
  };

  let payload = ReviewProgressPayload {
    document_id: document_id.to_string(),
    stage: stage.to_string(),
    completed_chunks,
    total_chunks,
    percent,
    message: message.into(),
  };

  let _ = app.emit("review-progress", payload);
}

async fn call_connection_test_api(
  base_url: &str,
  model_id: &str,
  api_key: &str,
) -> Result<String, String> {
  let endpoint = normalize_endpoint(base_url);
  let client = Client::builder()
    .timeout(std::time::Duration::from_secs(30))
    .build()
    .map_err(|err| err.to_string())?;

  let request_body = json!({
    "model": model_id,
    "temperature": 0,
    "max_tokens": 16,
    "messages": [
      { "role": "user", "content": "Reply with OK." }
    ]
  });

  let response = client
    .post(endpoint)
    .bearer_auth(api_key)
    .json(&request_body)
    .send()
    .await
    .map_err(|err| format!("连接失败：{}", err))?;

  let status = response.status();
  let body = response.text().await.map_err(|err| err.to_string())?;

  if !status.is_success() {
    return Err(format!("测试失败（{}）：{}", status.as_u16(), body));
  }

  let completion: ChatCompletionResponse = serde_json::from_str(body.as_str())
    .map_err(|err| format!("模型返回无法解析：{} / body={}", err, body))?;
  let content = completion
    .choices
    .first()
    .ok_or_else(|| "模型返回中没有 choices".to_string())?
    .message
    .extract_text()
    .unwrap_or_else(|_| "连接成功，但没有拿到可读文本。".to_string());

  Ok(format!("连接成功。模型已返回：{}", content.trim()))
}

async fn call_review_probe_api(
  base_url: &str,
  model_id: &str,
  api_key: &str,
  max_tokens: i64,
  prompt_config: &crate::models::PromptConfig,
  probe_markdown: &str,
) -> Result<String, String> {
  let endpoint = normalize_endpoint(base_url);
  let client = Client::builder()
    .connect_timeout(std::time::Duration::from_secs(20))
    .timeout(std::time::Duration::from_secs(90))
    .build()
    .map_err(|err| err.to_string())?;

  let detection_prompt = config::build_detection_system_prompt(prompt_config);
  let detection_user = format!(
    "请阅读下面这篇完整单口喜剧稿件，并只返回真正成立的梗列表与必要的空段提示：\n\n{}",
    probe_markdown
  );
  let detection_body = send_review_request_with_compat(
    &client,
    endpoint.as_str(),
    model_id,
    api_key,
    detection_prompt.as_str(),
    detection_user.as_str(),
    stage_max_tokens(max_tokens, ReviewStage::Detect).clamp(256, 4096),
  )
  .await?;

  let detection = parse_structured_response::<ReviewDetectionResponse>(
    detection_body.as_str(),
    "探测笑点识别阶段",
  )?;
  Ok(format!(
    "正式检查兼容性通过。探测稿件识别出 {} 个梗，平均分 {:.1}，本次探测使用 max_tokens={}.",
    detection.punchlines.len(),
    average_detected_score(detection.punchlines.as_slice()),
    stage_max_tokens(max_tokens, ReviewStage::Detect).clamp(256, 4096)
  ))
}

fn average_detected_score(items: &[DetectedPunchline]) -> f64 {
  if items.is_empty() {
    return 0.0;
  }

  let total = items.iter().map(|item| item.score).sum::<f64>();
  total / items.len() as f64
}

fn combine_review_analysis(
  summary: ReviewSummaryResponse,
  detection: ReviewDetectionResponse,
  comments: ReviewCommentsResponse,
  staged_punchlines: &[StagedPunchline],
) -> ReviewAnalysis {
  let comment_lookup = comments
    .punchlines
    .into_iter()
    .map(|item| (item.id, item.comment.trim().to_string()))
    .collect::<HashMap<_, _>>();

  let detected_lookup = detection
    .punchlines
    .iter()
    .map(|item| (item.anchor_text.trim().to_string(), item))
    .collect::<HashMap<_, _>>();

  let punchlines = staged_punchlines
    .iter()
    .filter_map(|item| {
      let detected = detected_lookup.get(&item.anchor_text)?;
      let comment = comment_lookup
        .get(&item.id)
        .cloned()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "这条梗的点评这次没顺利生成，建议重试一次拿到更完整的点评。".to_string());

      Some(PunchlineReview {
        anchor_text: item.anchor_text.clone(),
        score: detected.score,
        comment,
        dependency: detected.dependency.clone(),
        suspected: detected.suspected,
      })
    })
    .collect::<Vec<_>>();

  ReviewAnalysis {
    summary: summary.summary,
    segments: Vec::new(),
    punchlines,
    empty_sections: detection.empty_sections,
  }
}

fn build_comment_user_payload(markdown: &str, punchlines: &[StagedPunchline]) -> Result<String, String> {
  let payload = json!({
    "article": markdown,
    "punchlines": punchlines.iter().map(|item| {
      json!({
        "id": item.id,
        "anchorText": item.anchor_text,
        "score": item.score,
        "dependency": item.dependency,
        "suspected": item.suspected
      })
    }).collect::<Vec<_>>()
  });

  serde_json::to_string_pretty(&payload)
    .map(|json| format!("请只为下面这些已确认的梗撰写点评，不要重复筛梗：\n\n{json}"))
    .map_err(|err| err.to_string())
}

fn build_summary_user_payload(markdown: &str, punchlines: &[StagedPunchline]) -> Result<String, String> {
  let payload = json!({
    "article": markdown,
    "punchlines": punchlines.iter().map(|item| {
      json!({
        "anchorText": item.anchor_text,
        "score": item.score,
        "dependency": item.dependency,
        "suspected": item.suspected
      })
    }).collect::<Vec<_>>()
  });

  serde_json::to_string_pretty(&payload)
    .map(|json| format!("请只基于下面的完整稿件与已确认梗列表，生成 summary：\n\n{json}"))
    .map_err(|err| err.to_string())
}

#[derive(Debug, Clone, Copy)]
enum ReviewStage {
  Detect,
  Comment,
  Summarize,
}

fn stage_max_tokens(max_tokens: i64, stage: ReviewStage) -> i64 {
  match stage {
    ReviewStage::Detect => stage_budget(max_tokens, 512, 4096),
    ReviewStage::Comment => stage_budget(max_tokens, 1024, 8192),
    ReviewStage::Summarize => stage_budget(max_tokens, 256, 2048),
  }
}

fn stage_budget(requested: i64, floor: i64, ceiling: i64) -> i64 {
  if requested <= 0 {
    return floor;
  }

  if requested < floor {
    return requested.max(64);
  }

  requested.min(ceiling)
}

fn normalize_endpoint(base_url: &str) -> String {
  let trimmed = base_url.trim().trim_end_matches('/');
  if trimmed.ends_with("/chat/completions") {
    trimmed.to_string()
  } else {
    format!("{trimmed}/chat/completions")
  }
}

fn should_retry_with_compat(error: &str) -> bool {
  error.contains("连接模型服务失败")
    || error.contains("error sending request")
    || error.contains("connection closed")
    || error.contains("unexpected eof")
}

fn strip_code_fences(input: &str) -> String {
  let fenced = Regex::new(r"(?s)^```(?:json)?\s*(.*?)\s*```$").expect("valid regex");
  if let Some(captures) = fenced.captures(input.trim()) {
    captures
      .get(1)
      .map(|value| value.as_str().to_string())
      .unwrap_or_else(|| input.trim().to_string())
  } else {
    input.trim().to_string()
  }
}

fn extract_json_payload(input: &str) -> Result<String, String> {
  let think_block = Regex::new(r"(?s)<think>.*?</think>").expect("valid regex");
  let without_think = think_block.replace_all(input, "");
  let stripped = strip_code_fences(without_think.as_ref());

  if stripped.trim_start().starts_with('{') {
    return Ok(stripped);
  }

  if let Some(json) = find_first_json_object(stripped.as_str()) {
    return Ok(json);
  }

  Err(format!(
    "模型没有返回可解析的 JSON。原始内容前 400 字符：{}",
    stripped.chars().take(400).collect::<String>()
  ))
}

fn find_first_json_object(input: &str) -> Option<String> {
  let mut start_index: Option<usize> = None;
  let mut depth = 0usize;
  let mut in_string = false;
  let mut escaped = false;

  for (index, ch) in input.char_indices() {
    if in_string {
      if escaped {
        escaped = false;
        continue;
      }

      match ch {
        '\\' => escaped = true,
        '"' => in_string = false,
        _ => {}
      }
      continue;
    }

    match ch {
      '"' => in_string = true,
      '{' => {
        if depth == 0 {
          start_index = Some(index);
        }
        depth += 1;
      }
      '}' => {
        if depth == 0 {
          continue;
        }
        depth -= 1;
        if depth == 0 {
          if let Some(start) = start_index {
            return Some(input[start..=index].to_string());
          }
        }
      }
      _ => {}
    }
  }

  None
}

#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
  choices: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
struct Choice {
  message: CompletionMessage,
}

#[derive(Debug, Deserialize)]
struct CompletionMessage {
  content: Value,
}

impl CompletionMessage {
  fn extract_text(&self) -> Result<String, String> {
    match &self.content {
      Value::String(value) => Ok(value.clone()),
      Value::Array(items) => {
        let text = items
          .iter()
          .filter_map(|item| item.get("text").and_then(Value::as_str))
          .collect::<Vec<_>>()
          .join("");
        if text.is_empty() {
          Err("AI 返回的 content 数组里没有文本".to_string())
        } else {
          Ok(text)
        }
      }
      _ => Err("AI 返回的 content 不是字符串".to_string()),
    }
  }
}
