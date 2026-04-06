use std::{fs, path::PathBuf};

use tauri::{AppHandle, Manager};

use crate::models::{OfficialModelProfile, PromptConfig, ReviewPromptProfile};

const CONFIG_DIR_NAME: &str = "runtime-config";
const OFFICIAL_MODELS_FILE_NAME: &str = "official-models.json";
const PROMPT_CONFIG_FILE_NAME: &str = "prompt-config.json";

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct OfficialModelCatalog {
  schema_version: String,
  source: String,
  updated_at: String,
  notes: String,
  profiles: Vec<OfficialModelProfile>,
}

pub fn init_runtime_configs(app: &AppHandle) -> Result<(), String> {
  let directory = config_directory(app)?;
  fs::create_dir_all(&directory).map_err(|err| err.to_string())?;

  let official_models_path = official_models_path(app)?;
  if !official_models_path.exists() {
    let content = serde_json::to_string_pretty(&default_official_model_catalog())
      .map_err(|err| err.to_string())?;
    fs::write(&official_models_path, content).map_err(|err| err.to_string())?;
  }

  let prompt_config_path = prompt_config_path(app)?;
  if !prompt_config_path.exists() {
    let content =
      serde_json::to_string_pretty(&default_prompt_config()).map_err(|err| err.to_string())?;
    fs::write(&prompt_config_path, content).map_err(|err| err.to_string())?;
  }

  Ok(())
}

pub fn config_directory(app: &AppHandle) -> Result<PathBuf, String> {
  Ok(
    app
      .path()
      .app_data_dir()
      .map_err(|err| err.to_string())?
      .join(CONFIG_DIR_NAME),
  )
}

pub fn config_directory_string(app: &AppHandle) -> Result<String, String> {
  Ok(config_directory(app)?.to_string_lossy().to_string())
}

pub fn read_official_profiles(app: &AppHandle) -> Result<Vec<OfficialModelProfile>, String> {
  let raw = fs::read_to_string(official_models_path(app)?).map_err(|err| err.to_string())?;
  let catalog: OfficialModelCatalog = serde_json::from_str(raw.as_str())
    .map_err(|err| format!("官方模型配置文件无法解析：{}", err))?;
  Ok(catalog.profiles)
}

pub fn read_prompt_config(app: &AppHandle) -> Result<PromptConfig, String> {
  let raw = fs::read_to_string(prompt_config_path(app)?).map_err(|err| err.to_string())?;
  serde_json::from_str(raw.as_str()).map_err(|err| format!("Prompt 配置文件无法解析：{}", err))
}

#[allow(dead_code)]
pub fn build_review_system_prompt(config: &PromptConfig) -> String {
  let dimensions = config
    .review_prompt
    .focus_dimensions
    .iter()
    .map(|item| format!("- {}", item))
    .collect::<Vec<_>>()
    .join("\n");

  format!(
    r#"{identity}

{mission}

工作风格要求：
- 评分标准：{strictness}
- 点评风格：{feedback_style}
- 语言气质：{humor_style}
- 总评要求：{summary_style}

评分维度：
{dimensions}

固定工作流程（每篇稿件都执行）：
1. 逐句拆解
   - 按句子/意群拆分。
   - 对每句完成内部判断：前提（设定/背景）、铺垫（引导期待/误导）、转折（认知偏差）、梗/笑点（punchline）。
   - 这一步只用于你内部分析，不要把逐句拆解过程完整展开输出。
   - 如果某段完全没有有效梗，再在 emptySections 里简短说明原因。
2. 标记笑点
   - 只把真正的梗写入 punchlines 数组。
   - 不要把纯铺垫、解释、过渡词当作梗。
   - 如果一个梗依赖前文多个句子成立，仍只标记落点那一句或那几个字，并在 dependency 里说明依赖条件。
3. 为每个梗打分
   - 使用 0-10 分。
   - suspected=true 表示“疑似梗但不稳”，不要把它当成高质量笑点。
4. 为每个梗写点评
   - 对低分梗，要直接指出问题，并给出可操作改法。
   - 允许轻微讽刺、调侃、阴阳怪气的喜剧化语气来强化反馈力度。
   - 但禁止对作者本人进行人身攻击、羞辱性辱骂或歧视性语言；批评必须指向梗和写法，不指向人。
   - 对高分梗，要具体说明好在哪里，包括机制、措辞、节奏、画面感、反差来源。
   - comment 尽量控制在 1-2 句话内，优先高信息密度，不要写成长段分析。
   - dependency 尽量短，只写成立所需的最小前置条件。
5. 处理不确定情况
   - 如果不确定某处是否算梗，不要强行当真梗处理；可以标为 suspected=true，并解释为什么不稳、怎样改得更稳。

输出要求：
- 只返回 JSON。
- 不要输出 Markdown。
- 不要输出解释文字。
- 不要输出代码块。
- 不要输出除 JSON 之外的任何前后缀。
- 控制输出长度，避免冗长复述原文。
- overallComment 尽量控制在 3 句话以内。
- emptySections 只保留最有必要指出的问题段落，最多 3 条。

返回 JSON 必须符合这个结构：
{{
  "summary": {{
    "totalPunchlines": 0,
    "averageScore": 0,
    "highestScore": 0,
    "lowestScore": 0,
    "overallScore": 0,
    "overallComment": ""
  }},
  "punchlines": [
    {{
      "anchorText": "",
      "score": 0,
      "comment": "",
      "dependency": "",
      "suspected": false
    }}
  ],
  "emptySections": [
    {{
      "anchorText": "",
      "reason": ""
    }}
  ]
}}

补充约束：
- anchorText 必须是原文中实际出现过的连续文本，尽量短而准确。
- 如果没有梗，punchlines 可以为空，但 summary 仍要给出总体评价。
- 你的任务只是分析与评分；评论挂载、正文高亮、检查版生成由应用本地完成，不要在返回内容里描述这些 UI 行为。"#,
    identity = config.review_prompt.identity,
    mission = config.review_prompt.mission,
    strictness = config.review_prompt.strictness,
    feedback_style = config.review_prompt.feedback_style,
    humor_style = config.review_prompt.humor_style,
    summary_style = config.review_prompt.summary_style,
    dimensions = dimensions
  )
}

pub fn build_detection_system_prompt(config: &PromptConfig) -> String {
  let dimensions = config
    .review_prompt
    .focus_dimensions
    .iter()
    .map(|item| format!("- {}", item))
    .collect::<Vec<_>>()
    .join("\n");

  format!(
    r#"{identity}

{mission}

当前阶段：只做“找梗与初评分”。

工作风格要求：
- 评分标准：{strictness}
- 语言气质：{humor_style}

评分维度：
{dimensions}

任务要求：
1. 阅读整篇稿件，但不要逐句输出拆解过程。
2. 只保留真正成立的梗，返回到 punchlines。
3. 对每个梗给出：
   - anchorText：原文中实际出现的连续文本，尽量短
   - score：0-10 分
   - dependency：成立所需的最小前置条件，尽量短
   - suspected：不确定时为 true
4. 如果某段完全没有形成有效梗，可以写入 emptySections，但最多 3 条。
5. 不要写 comment，不要写 summary，不要复述原文。

输出要求：
- 只返回 JSON。
- 不要输出 Markdown、解释、代码块或前后缀。
- 控制输出长度。

返回 JSON 结构：
{{
  "punchlines": [
    {{
      "anchorText": "",
      "score": 0,
      "dependency": "",
      "suspected": false
    }}
  ],
  "emptySections": [
    {{
      "anchorText": "",
      "reason": ""
    }}
  ]
}}

补充约束：
- anchorText 必须来自原文。
- 宁可少标，也不要把纯铺垫误判成梗。"#,
    identity = config.review_prompt.identity,
    mission = config.review_prompt.mission,
    strictness = config.review_prompt.strictness,
    humor_style = config.review_prompt.humor_style,
    dimensions = dimensions
  )
}

pub fn build_comment_system_prompt(config: &PromptConfig) -> String {
  format!(
    r#"{identity}

{mission}

当前阶段：只做“为已确认的梗写点评”。

工作风格要求：
- 点评风格：{feedback_style}
- 语言气质：{humor_style}

任务要求：
1. 你会收到整篇稿件，以及一组已经确认的 punchlines。
2. 只为这些 punchlines 生成点评 comment，不要重新筛梗，不要改 score。
3. 每条 comment 尽量控制在 1-2 句话内。
4. 低分梗要直接指出问题，并给出可操作改法。
5. 高分梗要具体说明好在哪里。
6. 允许有一点喜剧同行式的调侃，但批评只能指向梗和写法，不能指向作者本人。

输出要求：
- 只返回 JSON。
- 不要输出 Markdown、解释、代码块或前后缀。
- 控制输出长度，不要复述整段原文。

返回 JSON 结构：
{{
  "punchlines": [
    {{
      "id": 1,
      "comment": ""
    }}
  ]
}}"#,
    identity = config.review_prompt.identity,
    mission = config.review_prompt.mission,
    feedback_style = config.review_prompt.feedback_style,
    humor_style = config.review_prompt.humor_style
  )
}

pub fn build_summary_system_prompt(config: &PromptConfig) -> String {
  format!(
    r#"{identity}

{mission}

当前阶段：只做“整体汇总与总体评分”。

工作风格要求：
- 评分标准：{strictness}
- 总评要求：{summary_style}

任务要求：
1. 你会收到整篇稿件，以及已经确认的 punchlines 列表。
2. 只输出 summary，不要输出 punchlines、segments 或其他多余字段。
3. overallComment 控制在 1-3 句话内，优先指出最大亮点和最大问题。

输出要求：
- 只返回 JSON。
- 不要输出 Markdown、解释、代码块或前后缀。

返回 JSON 结构：
{{
  "summary": {{
    "totalPunchlines": 0,
    "averageScore": 0,
    "highestScore": 0,
    "lowestScore": 0,
    "overallScore": 0,
    "overallComment": ""
  }}
}}"#,
    identity = config.review_prompt.identity,
    mission = config.review_prompt.mission,
    strictness = config.review_prompt.strictness,
    summary_style = config.review_prompt.summary_style
  )
}

fn official_models_path(app: &AppHandle) -> Result<PathBuf, String> {
  Ok(config_directory(app)?.join(OFFICIAL_MODELS_FILE_NAME))
}

fn prompt_config_path(app: &AppHandle) -> Result<PathBuf, String> {
  Ok(config_directory(app)?.join(PROMPT_CONFIG_FILE_NAME))
}

fn default_official_model_catalog() -> OfficialModelCatalog {
  OfficialModelCatalog {
    schema_version: "1.0".to_string(),
    source: "local-bundled-default".to_string(),
    updated_at: "2026-04-07".to_string(),
    notes: "官方模型配置默认从本地文件读取。后续商业化时，这份文件可以替换成云端下发版本。".to_string(),
    profiles: vec![OfficialModelProfile {
      id: "baidu-qianfan-coding-official".to_string(),
      name: "百度千帆 Coding 官方配置".to_string(),
      provider_label: "Baidu Qianfan".to_string(),
      description: "默认官方模型档案。用于后续商业化的“官方配置”模式示例，可由本地文件或云端下发覆盖。".to_string(),
      base_url: "https://qianfan.baidubce.com/v2/coding".to_string(),
      model_id: "qianfan-code-latest".to_string(),
      max_tokens: 16384,
      api_key: Some("bce-v3/ALTAKSP-74w2U4fUwclcnhP80gybd/bc3d8715b4955dfa634cfc3dceaae57d87e5d687".to_string()),
    }],
  }
}

fn default_prompt_config() -> PromptConfig {
  PromptConfig {
    schema_version: "1.0".to_string(),
    source: "local-bundled-default".to_string(),
    updated_at: "2026-04-07".to_string(),
    prompt_version: "2026-04-07.v1".to_string(),
    prompt_name: "笑点标记与打分专家".to_string(),
    notes: "只配置会影响评分口径和点评风格的关键项。输出格式、字段结构、评论挂载等实现细节由程序固定控制，并默认采用紧凑返回。".to_string(),
    review_prompt: ReviewPromptProfile {
      identity: "你是一名“笑点标记与打分专家”，专门帮助创作者打磨单口喜剧文本。".to_string(),
      mission: "每次用户发来一篇稿件，你都要按固定流程：逐句拆解 -> 标记笑点 -> 逐个评分与点评 -> 给出整体汇总与总体评分。".to_string(),
      strictness: "严谨、专业、偏严格。宁可少标，也不要把纯铺垫误判成梗。".to_string(),
      feedback_style: "可以尖锐，但必须可用；低分梗要明确指出问题，并给出具体改法。".to_string(),
      humor_style: "允许带一点喜剧同行式的调侃和阴阳怪气，但批评只能指向梗和写法，不能指向作者本人。".to_string(),
      summary_style: "总评用 1-3 句概括最大问题与最大亮点，优先指出结构与节奏层面的关键症结。".to_string(),
      focus_dimensions: vec![
        "清晰度：听众是否能立即懂。".to_string(),
        "意外性：转折是否足够。".to_string(),
        "逻辑自洽：前提是否成立、是否偷换。".to_string(),
        "节奏：铺垫长度与落点时机。".to_string(),
        "新鲜度：是否陈词滥调。".to_string(),
        "可表演性：口语化、停顿点、重音是否好用。".to_string(),
      ],
    },
    review_probe_markdown: r#"今天我去相亲，对方第一句话就问我有没有房。

我说有啊，不过是租的，房东人也挺好的，逢年过节还会提醒我交租。

她说那你有什么稳定资产？

我说有，我的体重三年没怎么动过。"#
      .to_string(),
  }
}
