import { Component, type ReactNode, useEffect, useMemo, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { EditorContent, useEditor } from '@tiptap/react'
import { listen } from '@tauri-apps/api/event'
import { HashRouter, Route, Routes, useLocation, useNavigate } from 'react-router-dom'
import {
  AlertTriangle,
  Ellipsis,
  FilePlus2,
  LoaderCircle,
  MessageSquarePlus,
  MoveRight,
  PanelLeftOpen,
  Settings2,
  Sparkles,
  Trash2,
  X,
} from 'lucide-react'

import './App.css'
import * as desktop from './lib/desktop'
import {
  applyReviewToEditorState,
  createEditorExtensions,
  markdownFromEditor,
  stripCommentAnchorFromJson,
} from './lib/editor'
import type {
  CommentRecord,
  ConnectionTestResult,
  DocumentRecord,
  OfficialModelProfile,
  ReviewRunResult,
  ReviewProgressEvent,
  SettingsPayload,
  TreeNode,
} from './lib/types'
import { useWorkbenchStore } from './stores/workbench-store'

const REVIEW_LOADING_MESSAGES = [
  '正在检查你的前提是否精简到还剩尊严。',
  '正在检查你的笑点是否干净，没夹带三斤铺垫。',
  '正在检查这条谐音梗是否已经触犯喜剧法。',
  '正在检查铺垫是否长到观众开始思考人生。',
  '正在检查是否和地球上另外 17 个演员撞梗。',
  '正在检查这个反转到底是惊喜，还是绕路。',
  '正在检查你的包袱落点有没有踩空。',
  '正在检查这句口语化得像人话，还是像 PPT。',
  '正在检查观众会不会比你先想到这个结尾。',
  '正在检查这句是不是只对你自己特别好笑。',
  '正在检查误导是否成立，而不是单纯误会。',
  '正在检查这条观察是不是已经老到能领退休金。',
  '正在检查你的节奏有没有偷偷变成散文朗诵。',
  '正在检查这个 callback 回来的时候还认不认得路。',
  '正在检查你是不是在用音量掩盖逻辑漏洞。',
  '正在检查这段松弛感有没有松到掉地上。',
  '正在检查观众的笑点是不是被你提前剧透了。',
  '正在检查这句夸张有没有夸到隔壁片场去。',
  '正在检查这个梗是不是需要律师，而不是观众。',
  '正在检查这篇稿子距离“能打”还差几次删改。',
] as const

export default function App() {
  useEffect(() => {
    void useWorkbenchStore.getState().boot()

    const handleWindowError = (event: ErrorEvent) => {
      const message = event.error instanceof Error ? event.error.message : event.message
      console.error('[window.error]', event.error ?? event.message)
      useWorkbenchStore.getState().setErrorMessage(message)
    }

    const handleUnhandledRejection = (event: PromiseRejectionEvent) => {
      const message =
        event.reason instanceof Error ? event.reason.message : String(event.reason)
      console.error('[unhandledrejection]', event.reason)
      useWorkbenchStore.getState().setErrorMessage(message)
    }

    window.addEventListener('error', handleWindowError)
    window.addEventListener('unhandledrejection', handleUnhandledRejection)

    return () => {
      window.removeEventListener('error', handleWindowError)
      window.removeEventListener('unhandledrejection', handleUnhandledRejection)
    }
  }, [])

  return (
    <AppErrorBoundary>
      <HashRouter>
        <Routes>
          <Route path="/" element={<WorkbenchPage />} />
          <Route path="/settings" element={<SettingsPage />} />
        </Routes>
      </HashRouter>
    </AppErrorBoundary>
  )
}

class AppErrorBoundary extends Component<{ children: ReactNode }, { error: Error | null }> {
  state = { error: null as Error | null }

  static getDerivedStateFromError(error: Error) {
    return { error }
  }

  componentDidCatch(error: Error) {
    console.error('[react.error-boundary]', error)
  }

  render() {
    if (this.state.error) {
      return (
        <div className="boot-screen">
          <div className="boot-card">
            <span className="boot-badge">Runtime Error</span>
            <h1>界面刚刚遇到了一个未捕获错误</h1>
            <p>{this.state.error.message}</p>
          </div>
        </div>
      )
    }

    return this.props.children
  }
}

function WorkbenchPage() {
  const navigate = useNavigate()
  const location = useLocation()
  const tree = useWorkbenchStore((state) => state.tree)
  const currentDocument = useWorkbenchStore((state) => state.currentDocument)
  const currentDocumentId = useWorkbenchStore((state) => state.currentDocumentId)
  const comments = useWorkbenchStore((state) => state.comments)
  const isBooting = useWorkbenchStore((state) => state.isBooting)
  const isReviewing = useWorkbenchStore((state) => state.isReviewing)
  const reviewProgress = useWorkbenchStore((state) => state.reviewProgress)
  const saveState = useWorkbenchStore((state) => state.saveState)
  const errorMessage = useWorkbenchStore((state) => state.errorMessage)
  const openDocument = useWorkbenchStore((state) => state.openDocument)
  const createDocument = useWorkbenchStore((state) => state.createDocument)
  const renameNode = useWorkbenchStore((state) => state.renameNode)
  const deleteNode = useWorkbenchStore((state) => state.deleteNode)
  const moveNode = useWorkbenchStore((state) => state.moveNode)
  const refreshTree = useWorkbenchStore((state) => state.refreshTree)
  const setDraftDocument = useWorkbenchStore((state) => state.setDraftDocument)
  const setComments = useWorkbenchStore((state) => state.setComments)
  const setSaveState = useWorkbenchStore((state) => state.setSaveState)
  const setReviewProgress = useWorkbenchStore((state) => state.setReviewProgress)
  const runReview = useWorkbenchStore((state) => state.runReview)
  const setErrorMessage = useWorkbenchStore((state) => state.setErrorMessage)
  const [reviewStartedAt, setReviewStartedAt] = useState<number | null>(null)
  const [visualReviewPercent, setVisualReviewPercent] = useState(0)
  const [reviewMessageIndex, setReviewMessageIndex] = useState(0)
  const [pendingDelete, setPendingDelete] = useState<{
    nodeId: string
    nodeKind: 'folder' | 'document'
    name: string
  } | null>(null)

  useEffect(() => {
    if (location.pathname === '/settings') {
      setErrorMessage(null)
    }
  }, [location.pathname, setErrorMessage])

  useEffect(() => {
    let isDisposed = false
    let unlisten: null | (() => void) = null

    void listen<ReviewProgressEvent>('review-progress', (event) => {
      if (isDisposed) {
        return
      }
      setReviewProgress(event.payload)
    }).then((cleanup) => {
      if (isDisposed) {
        cleanup()
        return
      }
      unlisten = cleanup
    })

    return () => {
      isDisposed = true
      if (unlisten) {
        unlisten()
      }
    }
  }, [setReviewProgress])

  useEffect(() => {
    if (!isReviewing || reviewStartedAt === null) {
      setVisualReviewPercent(0)
      return
    }

    const tick = () => {
      const elapsed = Date.now() - reviewStartedAt
      const percent = Math.min(95, (elapsed / 75_000) * 100)
      setVisualReviewPercent(percent)
    }

    tick()
    const timer = window.setInterval(tick, 250)
    return () => window.clearInterval(timer)
  }, [isReviewing, reviewStartedAt])

  useEffect(() => {
    if (!isReviewing) {
      setReviewMessageIndex(0)
      return
    }

    setReviewMessageIndex(Math.floor(Math.random() * REVIEW_LOADING_MESSAGES.length))
    const timer = window.setInterval(() => {
      setReviewMessageIndex((current) => (current + 1) % REVIEW_LOADING_MESSAGES.length)
    }, 3000)

    return () => window.clearInterval(timer)
  }, [isReviewing])

  const breadcrumbs = useMemo(
    () => buildBreadcrumbs(tree, currentDocument?.id ?? null),
    [tree, currentDocument?.id],
  )

  const handlePersistDocument = async (draft: DocumentRecord) => {
    setSaveState('saving')
    try {
      const saved = await desktop.saveDocument({
        id: draft.id,
        title: draft.title,
        editorState: draft.editorState,
        markdownSnapshot: draft.markdownSnapshot,
      })
      const activeDocumentId = useWorkbenchStore.getState().currentDocumentId
      if (activeDocumentId === saved.id) {
        setDraftDocument(saved)
        setSaveState('saved')
      }
      await refreshTree(activeDocumentId ?? saved.id)
      return saved
    } catch (error) {
      setSaveState('idle')
      setErrorMessage(error instanceof Error ? error.message : String(error))
      throw error
    }
  }

  const handleAddComment = async (
    payload: Omit<CommentRecord, 'documentId' | 'status' | 'createdAt'>,
  ) => {
    if (!currentDocument) {
      return
    }
    const comment = await desktop.addComment({
      id: payload.id,
      documentId: currentDocument.id,
      anchorRange: payload.anchorRange,
      quoteText: payload.quoteText,
      body: payload.body,
      authorType: payload.authorType,
      score: payload.score,
    })
    setComments([...comments, comment])
  }

  const handleDeleteComment = async (commentId: string) => {
    await desktop.deleteComment(commentId)
    setComments(comments.filter((comment) => comment.id !== commentId))
  }

  const handleRunReview = async () => {
    if (!currentDocument) {
      return
    }

    setErrorMessage(null)
    setReviewStartedAt(Date.now())

    let result: ReviewRunResult
    try {
      result = await runReview(currentDocument.id)
    } catch (error) {
      setReviewStartedAt(null)
      setReviewProgress(null)
      setErrorMessage(error instanceof Error ? error.message : String(error))
      return
    }

    if (result.review) {
      const transformed = applyReviewToEditorState(
        result.outputDocument.editorState as Record<string, unknown>,
        result.review,
      )
      const savedOutput = await desktop.saveDocument({
        id: result.outputDocument.id,
        title: result.outputDocument.title,
        editorState: transformed.editorState,
        markdownSnapshot: transformed.markdownSnapshot,
      })
      const createdComments = []
      for (const generated of transformed.comments) {
        const created = await desktop.addComment({
          id: generated.id,
          documentId: savedOutput.id,
          anchorRange: generated.anchorRange,
          quoteText: generated.quoteText,
          body: generated.body,
          authorType: generated.authorType,
          score: generated.score,
        })
        createdComments.push(created)
      }
      await refreshTree(savedOutput.id)
      setDraftDocument(savedOutput)
      setComments(createdComments)
      setReviewProgress(null)
      setReviewStartedAt(null)
      setVisualReviewPercent(100)
      await openDocument(savedOutput.id)
      return
    }

    setReviewProgress(null)
    setReviewStartedAt(null)
    setVisualReviewPercent(100)
    const failureMessage = result.error ?? '检查失败，请稍后重试。'

    if (isTransportFailure(failureMessage)) {
      setErrorMessage(failureMessage)
      return
    }

    try {
      const failureDocument = await desktop.saveDocument({
        id: result.outputDocument.id,
        title: result.outputDocument.title,
        editorState: injectFailureBanner(
          result.outputDocument.editorState as Record<string, unknown>,
          failureMessage,
        ),
        markdownSnapshot: result.outputDocument.markdownSnapshot,
      })
      await refreshTree(failureDocument.id)
      setDraftDocument(failureDocument)
      setComments([])
      await openDocument(failureDocument.id)
      setErrorMessage(failureMessage)
    } catch (error) {
      console.error('[review.failure-path]', error)
      setErrorMessage(
        `${failureMessage}（另外，失败记录写入本地时也失败了。）`,
      )
    }
  }

  if (isBooting) {
    return (
      <div className="boot-screen">
        <div className="boot-card">
          <span className="boot-badge">Punchline Workbench</span>
          <h1>正在整理你的稿件工作台</h1>
          <p>数据库、目录树和 AI 配置正在加载。</p>
        </div>
      </div>
    )
  }

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="sidebar__header">
          <div>
            <p className="eyebrow">Mac Writer</p>
            <h1>Punchline Workbench</h1>
            <p className="sidebar__subcopy">Drafting Room</p>
          </div>
        </div>

        <div className="sidebar__actions">
          <button type="button" className="action-button" onClick={() => void createDocument()}>
            <FilePlus2 size={16} />
            新建稿件
          </button>
        </div>

        <div className="tree">
          {tree.length === 0 ? (
            <div className="empty-card">
              <p>还没有内容。</p>
            </div>
          ) : (
            tree.map((node) => (
              <TreeBranch
                key={node.id}
                node={node}
                currentDocumentId={currentDocumentId}
                onOpenDocument={(documentId) => void openDocument(documentId)}
                onCreateDocument={(parentId) => void createDocument(parentId)}
                onRename={(nodeId, nodeKind, name) => void renameNode(nodeId, nodeKind, name)}
                onRequestDelete={(nodeId, nodeKind, name) =>
                  setPendingDelete({ nodeId, nodeKind, name })
                }
                onMove={(nodeId, nodeKind, parentId) => void moveNode(nodeId, nodeKind, parentId)}
              />
            ))
          )}
        </div>
      </aside>

      <main className="workspace">
        <header className="workspace__toolbar">
          <div className="toolbar__identity">
            <div className="toolbar__caption">Review Workspace</div>
            <div className="breadcrumbs">
              <PanelLeftOpen size={16} />
              {breadcrumbs.length > 0 ? breadcrumbs.join(' / ') : '选择一篇稿件开始'}
            </div>
          </div>
          <div className="toolbar__actions">
            <span className="save-pill">
              {saveState === 'saving' ? '正在保存…' : saveState === 'saved' ? '本地已保存' : '待保存'}
            </span>
            <button
              type="button"
              className="ghost-button"
              onClick={() => navigate('/settings')}
            >
              <Settings2 size={16} />
              模型设置
            </button>
            <button
              type="button"
              className="review-button"
              disabled={!currentDocument || isReviewing}
              onClick={() => void handleRunReview()}
            >
              {isReviewing ? <LoaderCircle size={16} className="spin" /> : <Sparkles size={16} />}
              检查笑点
            </button>
          </div>
        </header>

        {errorMessage ? (
          <div className="error-banner">
            <div className="error-banner__content">
              <AlertTriangle size={16} />
              <span>{errorMessage}</span>
            </div>
            <button
              type="button"
              className="error-banner__close"
              aria-label="关闭错误提示"
              onClick={() => setErrorMessage(null)}
            >
              <X size={14} />
            </button>
          </div>
        ) : null}

        {reviewProgress && isReviewing ? (
          <div className="progress-card">
            <div className="progress-card__meta">
              <strong>{reviewProgress.message}</strong>
              <span>
                {Math.round(visualReviewPercent)}%
              </span>
            </div>
            <div className="progress-track">
              <div
                className="progress-track__fill"
                style={{ width: `${Math.max(visualReviewPercent, reviewProgress.percent)}%` }}
              />
            </div>
            <div className="progress-card__ticker" aria-live="polite">
              <span key={reviewMessageIndex} className="progress-card__ticker-text">
                {REVIEW_LOADING_MESSAGES[reviewMessageIndex]}
              </span>
            </div>
          </div>
        ) : null}

        {currentDocument ? (
          <EditorSurface
            key={currentDocument.id}
            document={currentDocument}
            comments={comments}
            onSave={handlePersistDocument}
            onAddComment={handleAddComment}
            onDeleteComment={handleDeleteComment}
          />
        ) : (
          <div className="workspace__empty">
            <h2>左侧选择一篇稿件</h2>
            <p>新建文档后，就可以开始写梗、加评论和生成检查版。</p>
          </div>
        )}
      </main>

      {pendingDelete ? (
        <DeleteConfirmModal
          itemName={pendingDelete.name}
          itemKind={pendingDelete.nodeKind}
          onCancel={() => setPendingDelete(null)}
          onConfirm={async () => {
            try {
              await deleteNode(pendingDelete.nodeId, pendingDelete.nodeKind)
            } finally {
              setPendingDelete(null)
            }
          }}
        />
      ) : null}
    </div>
  )
}

function SettingsPage() {
  const navigate = useNavigate()
  const settings = useWorkbenchStore((state) => state.settings)
  const saveSettings = useWorkbenchStore((state) => state.saveSettings)
  const [form, setForm] = useState<SettingsPayload>(normalizeSettingsForm(settings))
  const [isSaving, setIsSaving] = useState(false)
  const [isTesting, setIsTesting] = useState(false)
  const [isTestingReview, setIsTestingReview] = useState(false)
  const [testResult, setTestResult] = useState<ConnectionTestResult | null>(null)

  useEffect(() => {
    setForm(normalizeSettingsForm(settings))
  }, [settings])

  const officialProfiles = form.officialProfiles ?? []
  const selectedOfficialProfile = getSelectedOfficialProfile(
    officialProfiles,
    form.officialProfileId,
  )

  return (
    <div className="settings-shell">
      <div className="settings-card">
        <div className="settings-card__header">
          <div>
            <p className="eyebrow">AI Provider</p>
            <h1>模型配置</h1>
            <p>支持手动配置，也支持从本地官方配置文件读取推荐模型方案。</p>
          </div>
          <button type="button" className="ghost-button" onClick={() => navigate('/')}>
            返回工作台
          </button>
        </div>

        <div className="settings-mode-switch" role="tablist" aria-label="配置模式">
          <button
            type="button"
            className={`settings-mode-switch__option ${
              form.configMode === 'manual' ? 'is-active' : ''
            }`}
            onClick={() => setForm((prev) => ({ ...prev, configMode: 'manual' }))}
          >
            手动配置
          </button>
          <button
            type="button"
            className={`settings-mode-switch__option ${
              form.configMode === 'official' ? 'is-active' : ''
            }`}
            onClick={() =>
              setForm((prev) => ({
                ...prev,
                configMode: 'official',
                officialProfileId:
                  getSelectedOfficialProfile(prev.officialProfiles ?? [], prev.officialProfileId)
                    ?.id ??
                  prev.officialProfiles?.[0]?.id ??
                  '',
              }))
            }
          >
            使用官方配置
          </button>
        </div>

        {form.configMode === 'manual' ? (
          <>
            <label className="field">
              <span>Base URL</span>
              <input
                value={form.baseUrl}
                onChange={(event) =>
                  setForm((prev) => ({ ...prev, baseUrl: event.target.value }))
                }
                placeholder="https://api.openai.com/v1"
              />
            </label>

            <label className="field">
              <span>Model ID</span>
              <input
                value={form.modelId}
                onChange={(event) =>
                  setForm((prev) => ({ ...prev, modelId: event.target.value }))
                }
                placeholder="gpt-4.1-mini"
              />
            </label>

            <label className="field">
              <span>API Key</span>
              <input
                type="password"
                value={form.apiKey}
                onChange={(event) =>
                  setForm((prev) => ({ ...prev, apiKey: event.target.value }))
                }
                placeholder="sk-..."
              />
            </label>

            <label className="field">
              <span>Max Tokens</span>
              <input
                type="number"
                min={1}
                max={40000}
                step={1}
                value={form.maxTokens}
                onChange={(event) =>
                  setForm((prev) => ({
                    ...prev,
                    maxTokens: clampMaxTokensInput(event.target.value),
                  }))
                }
                placeholder="16384"
              />
              <small className="subtle">
                可调范围 1 - 40000，当前用于整篇检查请求的输出上限。
              </small>
            </label>
          </>
        ) : (
          <>
            <label className="field">
              <span>官方档案</span>
              <select
                value={selectedOfficialProfile?.id ?? ''}
                onChange={(event) =>
                  setForm((prev) => ({
                    ...prev,
                    officialProfileId: event.target.value,
                  }))
                }
              >
                {officialProfiles.map((profile) => (
                  <option key={profile.id} value={profile.id}>
                    {profile.name}
                  </option>
                ))}
              </select>
              <small className="subtle">
                当前官方配置从本地文件读取，后续可以替换为云端下发。
              </small>
            </label>

            <div className="settings-preview-card">
              <div className="settings-preview-card__header">
                <div>
                  <p className="eyebrow">Official Profile</p>
                  <h2>{selectedOfficialProfile?.name ?? '暂无官方档案'}</h2>
                </div>
                <span className="settings-preview-pill">
                  {selectedOfficialProfile?.providerLabel ?? '未配置'}
                </span>
              </div>
              <p className="settings-preview-copy">
                {selectedOfficialProfile?.description ??
                  '你可以先编辑本地官方配置文件，再切回这里选择对应档案。'}
              </p>
              <dl className="settings-preview-grid">
                <div>
                  <dt>Base URL</dt>
                  <dd>{selectedOfficialProfile?.baseUrl ?? '—'}</dd>
                </div>
                <div>
                  <dt>Model ID</dt>
                  <dd>{selectedOfficialProfile?.modelId ?? '—'}</dd>
                </div>
                <div>
                  <dt>Max Tokens</dt>
                  <dd>{selectedOfficialProfile?.maxTokens ?? '—'}</dd>
                </div>
                <div>
                  <dt>Prompt 版本</dt>
                  <dd>{form.promptVersion || '—'}</dd>
                </div>
              </dl>
            </div>

            <label className="field">
              <span>API Key（可选）</span>
              <input
                type="password"
                value={form.apiKey}
                onChange={(event) =>
                  setForm((prev) => ({ ...prev, apiKey: event.target.value }))
                }
                placeholder="如果官方档案未内置，将使用这里的 key"
              />
              <small className="subtle">
                官方档案如果没有内置 key，会回退到这里保存的 API Key。
              </small>
            </label>
          </>
        )}

        <div className="settings-meta">
          <span>Prompt 版本：{form.promptVersion || '—'}</span>
          <span>本地配置目录：{form.configDirectory || '—'}</span>
        </div>

        <div className="settings-card__footer">
          <button
            type="button"
            className="ghost-button"
            disabled={isSaving || isTesting || isTestingReview}
            onClick={async () => {
              setIsTesting(true)
              setTestResult(null)
              try {
                const result = await desktop.testModelConnection(
                  toSaveSettingsPayload(form),
                )
                setTestResult(result)
              } finally {
                setIsTesting(false)
              }
            }}
          >
            {isTesting ? <LoaderCircle size={16} className="spin" /> : <Sparkles size={16} />}
            测试连接
          </button>
          <button
            type="button"
            className="ghost-button"
            disabled={isSaving || isTesting || isTestingReview}
            onClick={async () => {
              setIsTestingReview(true)
              setTestResult(null)
              try {
                const result = await desktop.testReviewRequest(
                  toSaveSettingsPayload(form),
                )
                setTestResult(result)
              } finally {
                setIsTestingReview(false)
              }
            }}
          >
            {isTestingReview ? <LoaderCircle size={16} className="spin" /> : <Sparkles size={16} />}
            测试正式检查
          </button>
          <button
            type="button"
            className="review-button"
            disabled={isSaving || isTesting || isTestingReview}
            onClick={async () => {
              setIsSaving(true)
              try {
                await saveSettings(toSaveSettingsPayload(form))
                navigate('/')
              } finally {
                setIsSaving(false)
              }
            }}
          >
            {isSaving ? <LoaderCircle size={16} className="spin" /> : <Settings2 size={16} />}
            保存配置
          </button>
        </div>

        {testResult ? (
          <div className={`test-result ${testResult.ok ? 'is-success' : 'is-failure'}`}>
            <strong>{testResult.ok ? '连接成功' : '连接失败'}</strong>
            <span>{testResult.message}</span>
          </div>
        ) : null}
      </div>
    </div>
  )
}

function EditorSurface(props: {
  document: DocumentRecord
  comments: CommentRecord[]
  onSave: (draft: DocumentRecord) => Promise<DocumentRecord>
  onAddComment: (
    payload: Omit<CommentRecord, 'documentId' | 'status' | 'createdAt'>,
  ) => Promise<void>
  onDeleteComment: (commentId: string) => Promise<void>
}) {
  const { document, comments, onSave, onAddComment, onDeleteComment } = props
  const setErrorMessage = useWorkbenchStore((state) => state.setErrorMessage)
  const setSaveState = useWorkbenchStore((state) => state.setSaveState)
  const documentRef = useRef(document)
  const isRevertingTooLongRef = useRef(false)
  const commentRefs = useRef<Record<string, HTMLElement | null>>({})
  const [draft, setDraft] = useState(document)
  const [characterCount, setCharacterCount] = useState(
    countPlainTextFromEditorState(document.editorState),
  )
  const [selection, setSelection] = useState<{ from: number; to: number; text: string } | null>(
    null,
  )
  const [activeCommentId, setActiveCommentId] = useState<string | null>(null)
  const [pendingCommentBody, setPendingCommentBody] = useState('')
  const [isCommentModalOpen, setIsCommentModalOpen] = useState(false)

  const editor = useEditor({
    immediatelyRender: false,
    extensions: createEditorExtensions('开始写今天的段子……'),
    content: document.editorState,
    editorProps: {
      attributes: {
        class: 'document-editor__canvas',
      },
    },
    onUpdate: ({ editor: current }) => {
      if (isRevertingTooLongRef.current) {
        isRevertingTooLongRef.current = false
        return
      }

      const nextCharacterCount = current.state.doc.textContent.length
      if (nextCharacterCount > 3000) {
        isRevertingTooLongRef.current = true
        current.commands.setContent(documentRef.current.editorState as never, {
          emitUpdate: false,
        })
        setErrorMessage('正文最多 3000 字，请拆成多篇处理。')
        return
      }

      setCharacterCount(nextCharacterCount)
      const nextDraft: DocumentRecord = {
        ...documentRef.current,
        title: draft.title,
        editorState: current.getJSON() as Record<string, unknown>,
        markdownSnapshot: markdownFromEditor(current),
      }
      documentRef.current = nextDraft
      setDraft(nextDraft)
      setSaveState('idle')
    },
    onSelectionUpdate: ({ editor: current }) => {
      const { from, to } = current.state.selection
      const text = current.state.doc.textBetween(from, to, ' ').trim()
      setSelection(text ? { from, to, text } : null)
    },
  })

  useEffect(() => {
    documentRef.current = document
  }, [document])

  useEffect(() => {
    const saveTimer = window.setTimeout(async () => {
      if (!editor) {
        return
      }
      const snapshot = JSON.stringify({
        title: draft.title,
        editorState: draft.editorState,
        markdownSnapshot: draft.markdownSnapshot,
      })
      const persisted = JSON.stringify({
        title: document.title,
        editorState: document.editorState,
        markdownSnapshot: document.markdownSnapshot,
      })
      if (snapshot === persisted) {
        return
      }
      try {
        const saved = await onSave(draft)
        documentRef.current = saved
        setDraft(saved)
      } catch {
        // The global store already surfaces the error.
      }
    }, 850)

    return () => window.clearTimeout(saveTimer)
  }, [draft, document, editor, onSave])

  const focusCommentCard = (commentId: string) => {
    setActiveCommentId(commentId)
    commentRefs.current[commentId]?.scrollIntoView({
      behavior: 'smooth',
      block: 'center',
    })
  }

  const jumpToComment = (comment: CommentRecord) => {
    if (!editor) {
      return
    }

    focusCommentCard(comment.id)
    editor
      .chain()
      .focus()
      .setTextSelection({ from: comment.anchorRange.from, to: comment.anchorRange.to })
      .scrollIntoView()
      .run()
  }

  const openCommentComposer = () => {
    if (!selection) {
      setErrorMessage('请先在正文里选中一段文字，再添加评论。')
      return
    }
    setPendingCommentBody('')
    setIsCommentModalOpen(true)
  }

  const addManualComment = async () => {
    if (!editor || !selection) {
      setErrorMessage('请先在正文里选中一段文字，再添加评论。')
      return
    }
    const body = pendingCommentBody.trim()
    if (!body) {
      return
    }

    const commentId = crypto.randomUUID()
    editor.commands.setTextSelection({ from: selection.from, to: selection.to })
    editor.commands.setMark('commentAnchor', { commentId, authorType: 'user' })

    const nextDraft: DocumentRecord = {
      ...draft,
      editorState: editor.getJSON() as Record<string, unknown>,
      markdownSnapshot: markdownFromEditor(editor),
    }
    setDraft(nextDraft)
    const saved = await onSave(nextDraft)
    documentRef.current = saved
    setDraft(saved)
    setCharacterCount(countPlainTextFromEditorState(saved.editorState))
    setPendingCommentBody('')
    setIsCommentModalOpen(false)
    await onAddComment({
      id: commentId,
      anchorRange: { from: selection.from, to: selection.to },
      quoteText: selection.text,
      body,
      authorType: 'user',
      score: null,
    })
  }

  const removeComment = async (comment: CommentRecord) => {
    if (!editor) {
      return
    }

    const nextJson = stripCommentAnchorFromJson(
      editor.getJSON() as Record<string, unknown>,
      comment.id,
    )
    editor.commands.setContent(nextJson)

    const nextDraft: DocumentRecord = {
      ...draft,
      editorState: nextJson,
      markdownSnapshot: markdownFromEditor(editor),
    }
    setDraft(nextDraft)
    const saved = await onSave(nextDraft)
    documentRef.current = saved
    setDraft(saved)
    setCharacterCount(countPlainTextFromEditorState(saved.editorState))
    await onDeleteComment(comment.id)
  }

  return (
    <div className="editor-layout">
      <section className="editor-column">
        <div className="editor-header">
          <input
            className="title-input"
            value={draft.title}
            onChange={(event) => {
              const nextDraft = { ...draft, title: event.target.value }
              documentRef.current = nextDraft
              setDraft(nextDraft)
              setSaveState('idle')
            }}
            placeholder="未命名稿件"
          />
        </div>

        <div className="format-strip">
          <span>Markdown 风格所见即所得编辑</span>
          <div className="format-strip__meta">
            <span>支持标题、列表、引用、代码块、表格</span>
            <span className={characterCount > 2600 ? 'format-strip__count is-warning' : 'format-strip__count'}>
              {characterCount}/3000 字
            </span>
          </div>
        </div>

        <div
          className="editor-frame"
          onClickCapture={(event) => {
            const target = event.target instanceof HTMLElement ? event.target : null
            const commentAnchor = target?.closest<HTMLElement>('[data-comment-id]')
            const commentId = commentAnchor?.dataset.commentId
            if (!commentId) {
              return
            }
            focusCommentCard(commentId)
          }}
        >
          {editor ? <EditorContent editor={editor} /> : null}
        </div>
      </section>

      <aside className="comments-panel">
        <div className="comments-panel__header">
          <div>
            <p className="eyebrow">Analysis &amp; Feedback</p>
            <h2>评论与检查结果</h2>
          </div>
          <span>{comments.length} 条反馈</span>
        </div>

        {comments.length === 0 ? (
          <div className="empty-card compact">
            <p>还没有评论。</p>
            <p className="subtle">选中文本后添加评论，或运行“检查笑点”。</p>
          </div>
        ) : (
          <div className="comments-list">
            {comments.map((comment) => (
              <article
                key={comment.id}
                ref={(node) => {
                  commentRefs.current[comment.id] = node
                }}
                className={`comment-card comment-card--${comment.authorType}${activeCommentId === comment.id ? ' is-active' : ''}`}
                onClick={() => jumpToComment(comment)}
              >
                <div className="comment-card__meta">
                  <div className="comment-card__chips">
                    <span
                      className={`comment-badge comment-badge--${comment.authorType}`}
                      aria-label={comment.authorType === 'ai' ? 'AI 评论' : '手动评论'}
                    >
                      {comment.authorType === 'ai' ? 'AI' : '手'}
                    </span>
                    {comment.score !== null ? (
                      <strong className="comment-score">Score: {comment.score.toFixed(1)}/10</strong>
                    ) : (
                      <span className="comment-score comment-score--muted">手动标注</span>
                    )}
                  </div>
                  <button
                    type="button"
                    className="ghost-button danger comment-card__delete"
                    onClick={(event) => {
                      event.stopPropagation()
                      void removeComment(comment)
                    }}
                  >
                    <Trash2 size={14} />
                    删除
                  </button>
                </div>
                <h3>{comment.quoteText}</h3>
                <p>{stripLeadingScore(comment.body)}</p>
                <div className="comment-card__footer">
                  <span className="comment-reference">
                    定位正文 #{Math.max(1, Math.round(comment.anchorRange.from / 40))}
                  </span>
                  <span className="comment-linkish">
                    {comment.authorType === 'ai' ? '点击查看锚点' : '点击返回原文'}
                  </span>
                </div>
              </article>
            ))}
          </div>
        )}

        <div className="comment-hint">
          <MoveRight size={14} />
          点击评论可跳到原文。
        </div>

        <button
          type="button"
          className="ghost-button full"
          onClick={openCommentComposer}
        >
          <MessageSquarePlus size={16} />
          添加评论
        </button>
      </aside>

      {isCommentModalOpen && selection ? (
        <CommentComposeModal
          quoteText={selection.text}
          value={pendingCommentBody}
          onChange={setPendingCommentBody}
          onCancel={() => {
            setPendingCommentBody('')
            setIsCommentModalOpen(false)
          }}
          onSubmit={() => void addManualComment()}
        />
      ) : null}
    </div>
  )
}

function TreeBranch(props: {
  node: TreeNode
  currentDocumentId: string | null
  onOpenDocument: (documentId: string) => void
  onCreateDocument: (parentId?: string | null) => void
  onRename: (nodeId: string, nodeKind: 'folder' | 'document', name: string) => void
  onRequestDelete: (nodeId: string, nodeKind: 'folder' | 'document', name: string) => void
  onMove: (nodeId: string, nodeKind: 'folder' | 'document', parentId?: string | null) => void
}) {
  const {
    node,
    currentDocumentId,
    onOpenDocument,
    onCreateDocument,
    onRename,
    onRequestDelete,
    onMove,
  } =
    props
  const [isMenuOpen, setIsMenuOpen] = useState(false)
  const [menuPosition, setMenuPosition] = useState<{ top: number; left: number } | null>(null)
  const menuRef = useRef<HTMLDivElement | null>(null)
  const menuPanelRef = useRef<HTMLDivElement | null>(null)
  const menuTriggerRef = useRef<HTMLButtonElement | null>(null)

  useEffect(() => {
    if (!isMenuOpen) {
      return
    }

    const handlePointerDown = (event: MouseEvent) => {
      const target = event.target as Node
      if (menuRef.current?.contains(target) || menuPanelRef.current?.contains(target)) {
        return
      }
      setIsMenuOpen(false)
    }

    const handleLayoutChange = () => {
      setIsMenuOpen(false)
    }

    window.addEventListener('mousedown', handlePointerDown)
    window.addEventListener('resize', handleLayoutChange)
    window.addEventListener('scroll', handleLayoutChange, true)
    return () => {
      window.removeEventListener('mousedown', handlePointerDown)
      window.removeEventListener('resize', handleLayoutChange)
      window.removeEventListener('scroll', handleLayoutChange, true)
    }
  }, [isMenuOpen])

  const handleRename = () => {
    const nextName = window.prompt('新的名字？', node.name)
    if (nextName?.trim()) {
      onRename(node.id, node.kind, nextName.trim())
    }
    setIsMenuOpen(false)
  }

  const handleDelete = () => {
    onRequestDelete(node.id, node.kind, node.name)
    setIsMenuOpen(false)
  }

  return (
    <div
      className="tree-branch"
      draggable
      onDragStart={(event) => {
        event.dataTransfer.setData(
          'application/x-node',
          JSON.stringify({ nodeId: node.id, nodeKind: node.kind }),
        )
      }}
      onDragOver={(event) => event.preventDefault()}
      onDrop={(event) => {
        event.preventDefault()
        const payload = event.dataTransfer.getData('application/x-node')
        if (!payload) {
          return
        }
        const parsed = JSON.parse(payload) as { nodeId: string; nodeKind: 'folder' | 'document' }
        if (parsed.nodeId === node.id) {
          return
        }
        const parentId = node.kind === 'folder' ? node.id : node.parentId
        onMove(parsed.nodeId, parsed.nodeKind, parentId)
      }}
    >
      <div
        className={`tree-row ${node.kind === 'document' && currentDocumentId === node.id ? 'is-active' : ''}`}
      >
        <button
          type="button"
          className="tree-label"
          onClick={() => {
            if (node.kind === 'document') {
              onOpenDocument(node.id)
              return
            }
            const firstChildDocumentId = findFirstDocumentIdInTree([node])
            if (firstChildDocumentId) {
              onOpenDocument(firstChildDocumentId)
            }
          }}
        >
          <span className={`tree-dot tree-dot--${node.kind}`} />
          <span>{node.name}</span>
        </button>

        <div className="tree-row__actions">
          <div className={`tree-action-menu${isMenuOpen ? ' is-open' : ''}`} ref={menuRef}>
            <button
              type="button"
              className="ghost-button tree-action-menu__trigger"
              aria-label="更多操作"
              ref={menuTriggerRef}
              onClick={(event) => {
                event.stopPropagation()
                if (isMenuOpen) {
                  setIsMenuOpen(false)
                  return
                }
                const rect = menuTriggerRef.current?.getBoundingClientRect()
                if (rect) {
                  setMenuPosition({
                    top: rect.bottom + 8,
                    left: rect.right - 158,
                  })
                }
                setIsMenuOpen(true)
              }}
              onMouseDown={(event) => event.stopPropagation()}
            >
              <Ellipsis size={16} />
            </button>

            {isMenuOpen && menuPosition
              ? createPortal(
                  <div
                    ref={menuPanelRef}
                    className="tree-action-menu__panel"
                    style={{
                      top: menuPosition.top,
                      left: Math.max(12, menuPosition.left),
                    }}
                    onMouseDown={(event) => event.stopPropagation()}
                  >
                    {node.kind === 'folder' ? (
                      <>
                        <button
                          type="button"
                          className="tree-action-menu__item"
                          onClick={() => {
                            onCreateDocument(node.id)
                            setIsMenuOpen(false)
                          }}
                        >
                          <FilePlus2 size={14} />
                          新建稿件
                        </button>
                        <div className="tree-action-menu__divider" />
                      </>
                    ) : null}
                    <button
                      type="button"
                      className="tree-action-menu__item"
                      onClick={handleRename}
                    >
                      重命名
                    </button>
                    <button
                      type="button"
                      className="tree-action-menu__item is-danger"
                      onClick={handleDelete}
                    >
                      删除
                    </button>
                  </div>,
                  document.body,
                )
              : null}
          </div>
        </div>
      </div>

      {node.children.length > 0 ? (
        <div className="tree-children">
          {node.children.map((child) => (
            <TreeBranch
              key={child.id}
              node={child}
              currentDocumentId={currentDocumentId}
              onOpenDocument={onOpenDocument}
              onCreateDocument={onCreateDocument}
              onRename={onRename}
              onRequestDelete={onRequestDelete}
              onMove={onMove}
            />
          ))}
        </div>
      ) : null}
    </div>
  )
}

function DeleteConfirmModal(props: {
  itemName: string
  itemKind: 'folder' | 'document'
  onCancel: () => void
  onConfirm: () => void | Promise<void>
}) {
  const { itemName, itemKind, onCancel, onConfirm } = props
  const [isDeleting, setIsDeleting] = useState(false)

  return (
    <div className="modal-backdrop" onClick={onCancel}>
      <div
        className="modal-card"
        onClick={(event) => event.stopPropagation()}
        role="dialog"
        aria-modal="true"
        aria-labelledby="delete-modal-title"
      >
        <p className="eyebrow">Delete</p>
        <h2 id="delete-modal-title">
          删除这个{itemKind === 'folder' ? '文件夹' : '文档'}？
        </h2>
        <p className="modal-copy">
          你将删除「{itemName}」。
          {itemKind === 'folder'
            ? ' 如果里面还有稿件，它们也会一起被删除。'
            : ' 这个操作会移除文档和关联评论。'}
        </p>

        <div className="modal-actions">
          <button type="button" className="ghost-button" onClick={onCancel} disabled={isDeleting}>
            取消
          </button>
          <button
            type="button"
            className="ghost-button danger solid-danger"
            disabled={isDeleting}
            onClick={async () => {
              setIsDeleting(true)
              try {
                await onConfirm()
              } finally {
                setIsDeleting(false)
              }
            }}
          >
            {isDeleting ? <LoaderCircle size={16} className="spin" /> : <Trash2 size={16} />}
            确认删除
          </button>
        </div>
      </div>
    </div>
  )
}

function CommentComposeModal(props: {
  quoteText: string
  value: string
  onChange: (value: string) => void
  onCancel: () => void
  onSubmit: () => void
}) {
  const { quoteText, value, onChange, onCancel, onSubmit } = props

  return (
    <div className="modal-backdrop" onClick={onCancel}>
      <div
        className="modal-card"
        onClick={(event) => event.stopPropagation()}
        role="dialog"
        aria-modal="true"
        aria-labelledby="comment-modal-title"
      >
        <p className="eyebrow">Comment</p>
        <h2 id="comment-modal-title">添加评论</h2>
        <p className="modal-copy">将评论附加到这段文本：</p>
        <div className="quote-chip">{quoteText}</div>
        <label className="field">
          <span>评论内容</span>
          <textarea
            className="comment-textarea"
            value={value}
            onChange={(event) => onChange(event.target.value)}
            placeholder="这句为什么好笑，或者哪里还不够稳？"
            autoFocus
          />
        </label>
        <div className="modal-actions">
          <button type="button" className="ghost-button" onClick={onCancel}>
            取消
          </button>
          <button
            type="button"
            className="review-button"
            disabled={!value.trim()}
            onClick={onSubmit}
          >
            <MessageSquarePlus size={16} />
            保存评论
          </button>
        </div>
      </div>
    </div>
  )
}

function buildBreadcrumbs(nodes: TreeNode[], documentId: string | null) {
  if (!documentId) {
    return []
  }

  const walk = (items: TreeNode[], trail: string[]): string[] | null => {
    for (const item of items) {
      const nextTrail = [...trail, item.name]
      if (item.kind === 'document' && item.id === documentId) {
        return nextTrail
      }
      const child = walk(item.children, nextTrail)
      if (child) {
        return child
      }
    }
    return null
  }

  return walk(nodes, []) ?? []
}

function findFirstDocumentIdInTree(nodes: TreeNode[]): string | null {
  for (const node of nodes) {
    if (node.kind === 'document') {
      return node.id
    }
    const childMatch = findFirstDocumentIdInTree(node.children)
    if (childMatch) {
      return childMatch
    }
  }

  return null
}

function injectFailureBanner(
  baseEditorState: Record<string, unknown>,
  message: string,
): Record<string, unknown> {
  const content = Array.isArray(baseEditorState.content) ? baseEditorState.content : []
  return {
    type: 'doc',
    content: [
      {
        type: 'blockquote',
        content: [
          {
            type: 'paragraph',
            content: [{ type: 'text', text: `AI 检查没有成功完成：${message}` }],
          },
        ],
      },
      { type: 'horizontalRule' },
      ...content,
    ],
  }
}

function clampMaxTokensInput(value: string) {
  const parsed = Number.parseInt(value, 10)
  if (Number.isNaN(parsed)) {
    return 16384
  }

  return normalizeMaxTokens(parsed)
}

function normalizeSettingsForm(value: SettingsPayload): SettingsPayload {
  const officialProfiles = value.officialProfiles ?? []
  const selectedOfficialProfile = getSelectedOfficialProfile(
    officialProfiles,
    value.officialProfileId,
  )

  return {
    ...value,
    configMode: value.configMode === 'official' ? 'official' : 'manual',
    officialProfileId: selectedOfficialProfile?.id ?? '',
    officialProfiles,
    promptVersion: value.promptVersion ?? '',
    configDirectory: value.configDirectory ?? '',
    maxTokens: normalizeMaxTokens(value.maxTokens),
  }
}

function getSelectedOfficialProfile(
  profiles: OfficialModelProfile[],
  officialProfileId: string,
) {
  return profiles.find((profile) => profile.id === officialProfileId) ?? profiles[0] ?? null
}

function toSaveSettingsPayload(form: SettingsPayload): SettingsPayload {
  return {
    configMode: form.configMode === 'official' ? 'official' : 'manual',
    officialProfileId:
      form.configMode === 'official'
        ? getSelectedOfficialProfile(form.officialProfiles ?? [], form.officialProfileId)?.id ?? ''
        : '',
    baseUrl: form.baseUrl,
    modelId: form.modelId,
    apiKey: form.apiKey,
    maxTokens: normalizeMaxTokens(form.maxTokens),
  }
}

function countPlainTextFromEditorState(value: unknown): number {
  if (!value || typeof value !== 'object') {
    return 0
  }

  const visit = (node: unknown): string => {
    if (!node || typeof node !== 'object') {
      return ''
    }

    if (Array.isArray(node)) {
      return node.map((item) => visit(item)).join('')
    }

    const record = node as Record<string, unknown>
    const text = typeof record.text === 'string' ? record.text : ''
    const content = visit(record.content)
    return `${text}${content}`
  }

  return visit(value).length
}

function stripLeadingScore(value: string) {
  return value
    .replace(/^得分：\s*\d+(?:\.\d+)?\/10；?\s*/u, '')
    .replace(/^Score:\s*\d+(?:\.\d+)?\/10；?\s*/iu, '')
    .trim()
}

function isTransportFailure(message: string) {
  return (
    message.includes('连接模型服务失败') ||
    message.includes('请求模型服务失败') ||
    message.includes('error sending request') ||
    message.includes('connection closed') ||
    message.includes('unexpected eof')
  )
}

function normalizeMaxTokens(value: number) {
  return Math.min(40000, Math.max(1, Math.trunc(value)))
}
