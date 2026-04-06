import { invoke } from '@tauri-apps/api/core'

import type {
  CommentRecord,
  ConnectionTestResult,
  DocumentRecord,
  DocumentResponse,
  ReviewRunResult,
  SettingsPayload,
  TreeResponse,
} from './types'

export async function getTree() {
  return invoke<TreeResponse>('get_tree')
}

export async function createFolder(payload: { name?: string; parentId?: string | null }) {
  return invoke('create_folder', { payload })
}

export async function createDocument(payload: {
  title?: string
  parentFolderId?: string | null
  sourceDocumentId?: string | null
  kind?: string
  reviewIteration?: number | null
  editorState?: Record<string, unknown>
  markdownSnapshot?: string
}) {
  return invoke<DocumentRecord>('create_document', { payload })
}

export async function moveNode(payload: {
  nodeId: string
  nodeKind: 'folder' | 'document'
  parentId?: string | null
  targetSortOrder?: number | null
}) {
  return invoke<void>('move_node', { payload })
}

export async function renameNode(payload: {
  nodeId: string
  nodeKind: 'folder' | 'document'
  name: string
}) {
  return invoke<void>('rename_node', { payload })
}

export async function deleteNode(payload: {
  nodeId: string
  nodeKind: 'folder' | 'document'
}) {
  return invoke<void>('delete_node', { payload })
}

export async function getDocument(documentId: string) {
  return invoke<DocumentResponse>('get_document', { documentId })
}

export async function saveDocument(payload: {
  id: string
  title: string
  editorState: Record<string, unknown>
  markdownSnapshot: string
}) {
  return invoke<DocumentRecord>('save_document', { payload })
}

export async function addComment(payload: {
  id?: string
  documentId: string
  anchorRange: { from: number; to: number }
  quoteText: string
  body: string
  authorType: 'ai' | 'user'
  score?: number | null
}) {
  return invoke<CommentRecord>('add_comment', { payload })
}

export async function deleteComment(commentId: string) {
  return invoke<void>('delete_comment', { commentId })
}

export async function getSettings() {
  return invoke<SettingsPayload>('get_settings')
}

export async function saveSettings(payload: SettingsPayload) {
  return invoke<SettingsPayload>('save_settings', { payload })
}

export async function testModelConnection(payload: SettingsPayload) {
  return invoke<ConnectionTestResult>('test_model_connection', { payload })
}

export async function testReviewRequest(payload: SettingsPayload) {
  return invoke<ConnectionTestResult>('test_review_request', { payload })
}

export async function runHumorReview(documentId: string) {
  return invoke<ReviewRunResult>('run_humor_review', { documentId })
}
