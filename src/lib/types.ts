export type NodeKind = 'folder' | 'document'
export type AuthorType = 'ai' | 'user'
export type DocumentKind = 'original' | 'review'

export interface TreeNode {
  id: string
  kind: NodeKind
  name: string
  parentId: string | null
  sortOrder: number
  documentKind?: string | null
  children: TreeNode[]
}

export interface TreeResponse {
  nodes: TreeNode[]
}

export interface DocumentRecord {
  id: string
  title: string
  parentFolderId: string | null
  sortOrder: number
  sourceDocumentId: string | null
  kind: DocumentKind
  reviewIteration: number | null
  editorState: Record<string, unknown>
  markdownSnapshot: string
  createdAt: string
  updatedAt: string
}

export interface AnchorRange {
  from: number
  to: number
}

export interface CommentRecord {
  id: string
  documentId: string
  anchorRange: AnchorRange
  quoteText: string
  body: string
  authorType: AuthorType
  score: number | null
  status: string
  createdAt: string
}

export interface DocumentResponse {
  document: DocumentRecord
  comments: CommentRecord[]
}

export interface SettingsPayload {
  configMode: 'manual' | 'official'
  officialProfileId: string
  baseUrl: string
  modelId: string
  apiKey: string
  maxTokens: number
  officialProfiles?: OfficialModelProfile[]
  promptVersion?: string
  configDirectory?: string
}

export interface OfficialModelProfile {
  id: string
  name: string
  providerLabel: string
  description: string
  baseUrl: string
  modelId: string
  maxTokens: number
  apiKey?: string | null
}

export interface ConnectionTestResult {
  ok: boolean
  message: string
}

export interface ReviewSummary {
  totalPunchlines: number
  averageScore: number
  highestScore: number
  lowestScore: number
  overallScore: number
  overallComment: string
}

export interface ReviewSegment {
  text: string
  premise: string
  setup: string
  turn: string
  punchline: string
  isPunchline: boolean
  reason?: string | null
}

export interface PunchlineReview {
  anchorText: string
  score: number
  comment: string
  dependency?: string | null
  suspected: boolean
}

export interface EmptySectionReview {
  anchorText: string
  reason: string
}

export interface ReviewAnalysis {
  summary: ReviewSummary
  segments: ReviewSegment[]
  punchlines: PunchlineReview[]
  emptySections: EmptySectionReview[]
}

export interface ReviewRunResult {
  outputDocument: DocumentRecord
  review: ReviewAnalysis | null
  error: string | null
}

export interface ReviewProgressEvent {
  documentId: string
  stage: string
  completedChunks: number
  totalChunks: number
  percent: number
  message: string
}
