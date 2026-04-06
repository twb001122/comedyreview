import { Editor, Mark, mergeAttributes } from '@tiptap/core'
import { Node as ProseMirrorNode } from '@tiptap/pm/model'
import { Color } from '@tiptap/extension-color'
import { Placeholder } from '@tiptap/extension-placeholder'
import { Table } from '@tiptap/extension-table'
import { TableCell } from '@tiptap/extension-table-cell'
import { TableHeader } from '@tiptap/extension-table-header'
import { TableRow } from '@tiptap/extension-table-row'
import { TextStyle } from '@tiptap/extension-text-style'
import Underline from '@tiptap/extension-underline'
import StarterKit from '@tiptap/starter-kit'
import TurndownService from 'turndown'

import type { ReviewAnalysis } from './types'

const turndown = new TurndownService({
  headingStyle: 'atx',
  bulletListMarker: '-',
  codeBlockStyle: 'fenced',
})

const CommentAnchor = Mark.create({
  name: 'commentAnchor',
  inclusive: false,
  addAttributes() {
    return {
      commentId: { default: null },
      authorType: { default: 'user' },
    }
  },
  parseHTML() {
    return [{ tag: 'span[data-comment-id]' }]
  },
  renderHTML({ HTMLAttributes }) {
    const { commentId, authorType, ...rest } = HTMLAttributes
    return [
      'span',
      mergeAttributes(rest, {
        'data-comment-id': commentId,
        'data-author-type': authorType,
        class: `comment-anchor comment-anchor--${authorType}`,
      }),
      0,
    ]
  },
})

const PunchlineHighlight = Mark.create({
  name: 'punchlineHighlight',
  inclusive: false,
  parseHTML() {
    return [{ tag: 'strong[data-punchline-highlight]' }]
  },
  renderHTML({ HTMLAttributes }) {
    return [
      'strong',
      mergeAttributes(HTMLAttributes, {
        'data-punchline-highlight': 'true',
        class: 'punchline-highlight',
      }),
      0,
    ]
  },
})

export function createEditorExtensions(placeholder = '开始写今天的段子……') {
  return [
    StarterKit.configure({
      heading: { levels: [1, 2, 3] },
    }),
    TextStyle,
    Color,
    Underline,
    Placeholder.configure({ placeholder }),
    Table.configure({ resizable: true }),
    TableRow,
    TableHeader,
    TableCell,
    CommentAnchor,
    PunchlineHighlight,
  ]
}

export function markdownFromEditor(editor: Editor) {
  return turndown.turndown(editor.getHTML())
}

export function stripCommentAnchorFromJson(
  value: Record<string, unknown>,
  commentId: string,
): Record<string, unknown> {
  const walk = (node: unknown): unknown => {
    if (Array.isArray(node)) {
      return node
        .map((item) => walk(item))
        .filter((item) => item !== null)
    }

    if (!node || typeof node !== 'object') {
      return node
    }

    const record = node as Record<string, unknown>
    const next: Record<string, unknown> = {}

    for (const [key, rawValue] of Object.entries(record)) {
      if (key === 'marks' && Array.isArray(rawValue)) {
        const marks = rawValue
          .map((mark) => walk(mark))
          .filter((mark) => {
            if (!mark || typeof mark !== 'object') {
              return false
            }
            const current = mark as Record<string, unknown>
            if (current.type !== 'commentAnchor') {
              return true
            }
            const attrs = current.attrs as Record<string, unknown> | undefined
            return attrs?.commentId !== commentId
          })
        if (marks.length > 0) {
          next[key] = marks
        }
      } else {
        next[key] = walk(rawValue)
      }
    }

    return next
  }

  return walk(value) as Record<string, unknown>
}

interface GeneratedComment {
  id: string
  anchorRange: { from: number; to: number }
  quoteText: string
  body: string
  authorType: 'ai' | 'user'
  score: number | null
}

export function applyReviewToEditorState(
  baseEditorState: Record<string, unknown>,
  review: ReviewAnalysis,
) {
  const summaryNodes = buildSummaryNodes(review)
  const content = normalizeDocContent(baseEditorState)
  const editor = new Editor({
    editable: false,
    content: {
      type: 'doc',
      content: [...summaryNodes, ...content],
    },
    extensions: createEditorExtensions(''),
  })

  const generatedComments: GeneratedComment[] = []
  let cursor = 0

  for (const punchline of review.punchlines) {
    const range = findTextRange(editor.state.doc, punchline.anchorText, cursor)
    if (!range) {
      continue
    }

    const commentId = crypto.randomUUID()
    editor.commands.setTextSelection(range)
    editor.commands.setMark('punchlineHighlight')
    editor.commands.setMark('commentAnchor', { commentId, authorType: 'ai' })

    generatedComments.push({
      id: commentId,
      anchorRange: range,
      quoteText: punchline.anchorText,
      body: `得分：${punchline.score.toFixed(1)}/10；点评：${punchline.comment}${punchline.dependency ? ` 依赖：${punchline.dependency}` : ''}${punchline.suspected ? '（疑似梗）' : ''}`,
      authorType: 'ai',
      score: punchline.score,
    })
    cursor = range.to
  }

  for (const section of review.emptySections) {
    const range = findTextRange(editor.state.doc, section.anchorText, 0)
    if (!range) {
      continue
    }
    const commentId = crypto.randomUUID()
    editor.commands.setTextSelection(range)
    editor.commands.setMark('commentAnchor', { commentId, authorType: 'ai' })
    generatedComments.push({
      id: commentId,
      anchorRange: range,
      quoteText: section.anchorText,
      body: `这段没有形成有效梗：${section.reason}`,
      authorType: 'ai',
      score: null,
    })
  }

  const markdownSnapshot = markdownFromEditor(editor)
  const editorState = editor.getJSON() as Record<string, unknown>
  editor.destroy()

  return {
    editorState,
    markdownSnapshot,
    comments: generatedComments,
  }
}

function normalizeDocContent(baseEditorState: Record<string, unknown>) {
  const content = baseEditorState.content
  if (Array.isArray(content)) {
    return content
  }
  return [
    {
      type: 'paragraph',
      content: [{ type: 'text', text: '开始写你的第一段段子。' }],
    },
  ]
}

function buildSummaryNodes(review: ReviewAnalysis) {
  return [
    headingNode('整体汇总与总体评分'),
    {
      type: 'table',
      content: [
        {
          type: 'tableRow',
          content: [
            summaryCellNode(
              '梗总数',
              String(review.summary.totalPunchlines),
              `最高 ${review.summary.highestScore.toFixed(1)}`,
            ),
            summaryCellNode(
              '平均分',
              `${review.summary.averageScore.toFixed(1)}/10`,
              `最低 ${review.summary.lowestScore.toFixed(1)}`,
            ),
            summaryCellNode(
              '总体评分',
              `${review.summary.overallScore.toFixed(1)}/10`,
              overallLabel(review.summary.overallScore),
            ),
          ],
        },
      ],
    },
    {
      type: 'paragraph',
      content: [
        {
          type: 'text',
          text: `总评：${review.summary.overallComment}`,
        },
      ],
    },
    { type: 'horizontalRule' },
  ]
}

function summaryCellNode(label: string, value: string, detail: string) {
  return {
    type: 'tableCell',
    content: [
      {
        type: 'paragraph',
        attrs: { textAlign: 'left' },
        content: [{ type: 'text', text: label }],
      },
      {
        type: 'heading',
        attrs: { level: 3 },
        content: [{ type: 'text', text: value }],
      },
      {
        type: 'paragraph',
        attrs: { textAlign: 'left' },
        content: [{ type: 'text', text: detail }],
      },
    ],
  }
}

function overallLabel(score: number) {
  if (score >= 8.5) {
    return '很能打'
  }
  if (score >= 7) {
    return '成形了'
  }
  if (score >= 5.5) {
    return '可继续打磨'
  }
  return '需要重写'
}

function headingNode(text: string) {
  return {
    type: 'heading',
    attrs: { level: 2 },
    content: [{ type: 'text', text }],
  }
}

function findTextRange(doc: ProseMirrorNode, query: string, startIndex: number) {
  const needle = query.trim()
  if (!needle) {
    return null
  }

  const mapping: Array<number | null> = []
  let text = ''

  doc.descendants((node, pos) => {
    if (node.isText && node.text) {
      for (let index = 0; index < node.text.length; index += 1) {
        mapping.push(pos + index)
        text += node.text[index]
      }
      return
    }

    if (node.isBlock) {
      mapping.push(null)
      text += '\n'
    }
  })

  const candidates = [needle, needle.replace(/\s+/g, ' ').trim(), needle.slice(0, 24)]
  for (const candidate of candidates) {
    if (!candidate) {
      continue
    }
    let foundAt = text.indexOf(candidate, startIndex)
    if (foundAt === -1) {
      foundAt = text.indexOf(candidate)
    }
    if (foundAt === -1) {
      continue
    }

    const from = mapping[foundAt]
    const to = mapping[foundAt + candidate.length - 1]
    if (typeof from === 'number' && typeof to === 'number') {
      return { from, to: to + 1 }
    }
  }

  return null
}
