import { create } from 'zustand'

import * as desktop from '../lib/desktop'
import type {
  CommentRecord,
  DocumentRecord,
  DocumentResponse,
  ReviewProgressEvent,
  ReviewRunResult,
  SettingsPayload,
  TreeNode,
} from '../lib/types'

interface WorkbenchState {
  tree: TreeNode[]
  currentDocument: DocumentRecord | null
  comments: CommentRecord[]
  settings: SettingsPayload
  currentDocumentId: string | null
  isBooting: boolean
  isReviewing: boolean
  reviewProgress: ReviewProgressEvent | null
  saveState: 'idle' | 'saving' | 'saved'
  errorMessage: string | null
  boot: () => Promise<void>
  refreshTree: (preferDocumentId?: string | null) => Promise<void>
  openDocument: (documentId: string) => Promise<void>
  createDocument: (parentFolderId?: string | null) => Promise<void>
  createFolder: (parentId?: string | null) => Promise<void>
  renameNode: (nodeId: string, nodeKind: 'folder' | 'document', name: string) => Promise<void>
  deleteNode: (nodeId: string, nodeKind: 'folder' | 'document') => Promise<void>
  moveNode: (
    nodeId: string,
    nodeKind: 'folder' | 'document',
    parentId?: string | null,
    targetSortOrder?: number | null,
  ) => Promise<void>
  setDraftDocument: (document: DocumentRecord) => void
  setComments: (comments: CommentRecord[]) => void
  setSaveState: (saveState: 'idle' | 'saving' | 'saved') => void
  setReviewProgress: (progress: ReviewProgressEvent | null) => void
  saveSettings: (payload: SettingsPayload) => Promise<void>
  runReview: (documentId: string) => Promise<ReviewRunResult>
  setErrorMessage: (message: string | null) => void
}

const EMPTY_SETTINGS: SettingsPayload = {
  configMode: 'manual',
  officialProfileId: '',
  baseUrl: '',
  modelId: '',
  apiKey: '',
  maxTokens: 16384,
  officialProfiles: [],
  promptVersion: '',
  configDirectory: '',
}

export const useWorkbenchStore = create<WorkbenchState>((set, get) => ({
  tree: [],
  currentDocument: null,
  comments: [],
  settings: EMPTY_SETTINGS,
  currentDocumentId: null,
  isBooting: true,
  isReviewing: false,
  reviewProgress: null,
  saveState: 'idle',
  errorMessage: null,
  boot: async () => {
    set({ isBooting: true, errorMessage: null })
    try {
      const [treeResponse, settings] = await Promise.all([
        desktop.getTree(),
        desktop.getSettings(),
      ])

      const firstDocumentId = findFirstDocumentId(treeResponse.nodes)
      set({
        tree: treeResponse.nodes,
        settings,
        currentDocumentId: firstDocumentId,
      })

      if (firstDocumentId) {
        await get().openDocument(firstDocumentId)
      }
    } catch (error) {
      set({
        errorMessage: error instanceof Error ? error.message : String(error),
      })
    } finally {
      set({ isBooting: false })
    }
  },
  refreshTree: async (preferDocumentId) => {
    const treeResponse = await desktop.getTree()
    const preferredDocumentId = preferDocumentId ?? get().currentDocumentId
    const nextDocumentId =
      preferredDocumentId && treeContainsDocumentId(treeResponse.nodes, preferredDocumentId)
        ? preferredDocumentId
        : findFirstDocumentId(treeResponse.nodes)
    set({
      tree: treeResponse.nodes,
      currentDocumentId: nextDocumentId,
    })
  },
  openDocument: async (documentId) => {
    set({ currentDocumentId: documentId, errorMessage: null })
    const response = await desktop.getDocument(documentId)
    if (get().currentDocumentId === documentId) {
      applyDocumentResponse(set, response)
    }
  },
  createDocument: async (parentFolderId) => {
    const document = await desktop.createDocument({
      parentFolderId,
      title: '未命名稿件',
      kind: 'original',
    })
    await get().refreshTree(document.id)
    await get().openDocument(document.id)
  },
  createFolder: async (parentId) => {
    await desktop.createFolder({ parentId, name: '新文件夹' })
    await get().refreshTree()
  },
  renameNode: async (nodeId, nodeKind, name) => {
    await desktop.renameNode({ nodeId, nodeKind, name })
    await get().refreshTree(nodeKind === 'document' ? nodeId : undefined)
    if (nodeKind === 'document' && get().currentDocument?.id === nodeId) {
      set((state) => ({
        currentDocument: state.currentDocument
          ? { ...state.currentDocument, title: name }
          : null,
      }))
    }
  },
  deleteNode: async (nodeId, nodeKind) => {
    const activeDocumentId = get().currentDocumentId
    const deletingActiveDocument =
      activeDocumentId !== null &&
      treeContainsNodeOrActiveDocument(get().tree, nodeId, nodeKind, activeDocumentId)

    await desktop.deleteNode({ nodeId, nodeKind })
    const treeResponse = await desktop.getTree()
    const currentDocumentId = deletingActiveDocument
      ? findFirstDocumentId(treeResponse.nodes)
      : activeDocumentId && treeContainsDocumentId(treeResponse.nodes, activeDocumentId)
        ? activeDocumentId
        : findFirstDocumentId(treeResponse.nodes)
    set({
      tree: treeResponse.nodes,
      currentDocumentId,
      currentDocument: deletingActiveDocument ? null : get().currentDocument,
      comments: deletingActiveDocument ? [] : get().comments,
    })
    if (currentDocumentId) {
      await get().openDocument(currentDocumentId)
    }
  },
  moveNode: async (nodeId, nodeKind, parentId, targetSortOrder) => {
    await desktop.moveNode({ nodeId, nodeKind, parentId, targetSortOrder })
    await get().refreshTree(get().currentDocumentId)
  },
  setDraftDocument: (document) => set({ currentDocument: document }),
  setComments: (comments) => set({ comments }),
  setSaveState: (saveState) => set({ saveState }),
  setReviewProgress: (reviewProgress) => set({ reviewProgress }),
  saveSettings: async (payload) => {
    const settings = await desktop.saveSettings(payload)
    set({ settings })
  },
  runReview: async (documentId) => {
    set({
      isReviewing: true,
      reviewProgress: {
        documentId,
        stage: 'starting',
        completedChunks: 0,
        totalChunks: 4,
        percent: 0,
        message: '第一步：正在整篇识别真正的梗',
      },
    })
    try {
      return await desktop.runHumorReview(documentId)
    } finally {
      set({ isReviewing: false })
    }
  },
  setErrorMessage: (message) => set({ errorMessage: message }),
}))

function applyDocumentResponse(
  set: (partial: Partial<WorkbenchState> | ((state: WorkbenchState) => Partial<WorkbenchState>)) => void,
  response: DocumentResponse,
) {
  set({
    currentDocument: response.document,
    comments: response.comments,
    currentDocumentId: response.document.id,
    saveState: 'saved',
    errorMessage: null,
  })
}

function findFirstDocumentId(nodes: TreeNode[]): string | null {
  for (const node of nodes) {
    if (node.kind === 'document') {
      return node.id
    }
    const childMatch = findFirstDocumentId(node.children)
    if (childMatch) {
      return childMatch
    }
  }
  return null
}

function treeContainsDocumentId(nodes: TreeNode[], documentId: string) {
  for (const node of nodes) {
    if (node.kind === 'document' && node.id === documentId) {
      return true
    }
    if (treeContainsDocumentId(node.children, documentId)) {
      return true
    }
  }
  return false
}

function treeContainsNodeOrActiveDocument(
  nodes: TreeNode[],
  targetNodeId: string,
  targetNodeKind: 'folder' | 'document',
  activeDocumentId: string,
) {
  for (const node of nodes) {
    if (node.id !== targetNodeId || node.kind !== targetNodeKind) {
      if (treeContainsNodeOrActiveDocument(node.children, targetNodeId, targetNodeKind, activeDocumentId)) {
        return true
      }
      continue
    }

    if (node.kind === 'document') {
      return node.id === activeDocumentId
    }

    return treeContainsDocumentId(node.children, activeDocumentId)
  }

  return false
}
