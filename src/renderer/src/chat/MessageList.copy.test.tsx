import { fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { MessageList } from './MessageList'

vi.mock('../settings/useSettings', () => ({
  useSettings: () => ({ settings: { basic: { language: 'en' } } }),
}))

// Original component contract used by the native Copy port. No OS clipboard
// access: ChatView forwards this exact callback payload to writeText.
describe('original completed-message Copy contract', () => {
  it('copies original Markdown/citation text from every finished assistant only', () => {
    const raw = '**Grüße 🌍** [doc:1, chunk:11]\n\n`literal [2]`\n<em>source</em>'
    const onCopy = vi.fn()
    const onRegenerate = vi.fn()
    render(
      <MessageList
        messages={[
          { id: 'user', role: 'user', content: 'Question' },
          {
            id: 'older', role: 'assistant', content: raw, streaming: false,
            citations: [{ documentId: 1, chunkId: 11 }],
          },
          { id: 'empty', role: 'assistant', content: '', streaming: false },
          { id: 'latest', role: 'assistant', content: 'Second answer [1]', streaming: false },
          { id: 'live', role: 'assistant', content: 'Provisional text', streaming: true },
        ]}
        documents={[]}
        keepPipelineVisible={false}
        onCopy={onCopy}
        onCitationClick={vi.fn()}
        onRegenerate={onRegenerate}
      />,
    )
    const buttons = screen.getAllByRole('button', { name: 'Copy', exact: true })
    expect(buttons).toHaveLength(2)
    expect(buttons[0]).toHaveClass('chat__msg-action')
    fireEvent.click(buttons[0]!)
    fireEvent.click(buttons[1]!)
    expect(onCopy.mock.calls).toEqual([[raw], ['Second answer [1]']])
    expect(screen.getAllByRole('button', { name: 'Regenerate', exact: true })).toHaveLength(1)
    expect(onRegenerate).not.toHaveBeenCalled()
  })

  it('does not trim a nonempty message before copying', () => {
    const onCopy = vi.fn()
    render(
      <MessageList
        messages={[{ id: 'spaces', role: 'assistant', content: '  \n\t', streaming: false }]}
        documents={[]}
        keepPipelineVisible={false}
        onCopy={onCopy}
        onCitationClick={vi.fn()}
      />,
    )
    fireEvent.click(screen.getByRole('button', { name: 'Copy', exact: true }))
    expect(onCopy).toHaveBeenCalledWith('  \n\t')
  })
})
