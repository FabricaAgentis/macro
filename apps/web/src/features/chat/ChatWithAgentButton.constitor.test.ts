import { beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  startPendingSession: vi.fn(),
  openWithSplit: vi.fn(),
  openAgentComposer: vi.fn(),
  askBattalion: vi.fn(() => true),
}));

vi.mock('@app/lib/constitor-shell', async (original) => ({
  ...(await original<typeof import('@app/lib/constitor-shell')>()),
  inConstitorShell: true,
  askBattalion: mocks.askBattalion,
}));
vi.mock('@app/features/agents-view/primitives/open-composer', () => ({
  openAgentComposer: mocks.openAgentComposer,
}));
vi.mock('@app/signal/splitLayout', () => ({
  globalSplitManager: () => ({ openWithSplit: mocks.openWithSplit }),
}));
vi.mock('@app/features/block-agent/context/pending-session', () => ({
  startPendingSession: mocks.startPendingSession,
}));
vi.mock('@core/component/LexicalMarkdown/plugins/mentions', () => ({
  INSERT_DOCUMENT_MENTION_COMMAND: {},
}));
vi.mock('@core/component/Toast/Toast', () => ({
  toast: { failure: vi.fn() },
}));
vi.mock('@core/constant/allBlocks', () => ({
  fileTypeToBlockName: (fileType: string | null | undefined) =>
    fileType ?? 'unknown',
}));
vi.mock('@ui', () => ({
  Button: () => null,
}));

import { shellAskText } from '@app/lib/constitor-shell';
import {
  openChatWithAgent,
  openChatWithInput,
  openChatWithMessage,
} from './ChatWithAgentButton';

describe('P-23: inside Constitor, Ask goes to Battalion', () => {
  beforeEach(() => vi.clearAllMocks());

  it('sends a PDF to the shell and opens no session of the supplier', async () => {
    expect(
      await openChatWithAgent({
        type: 'document',
        id: 'pdf-id',
        name: 'Contract',
        fileType: 'pdf',
      })
    ).toBe(true);
    expect(mocks.askBattalion).toHaveBeenCalledWith(
      { kind: 'document', id: 'pdf-id', name: 'Contract', fileType: 'pdf' },
      ''
    );
    expect(mocks.startPendingSession).not.toHaveBeenCalled();
    expect(mocks.openWithSplit).not.toHaveBeenCalled();
    expect(mocks.openAgentComposer).not.toHaveBeenCalled();
  });

  it('sends a mail with the words typed after it', async () => {
    await openChatWithAgent(
      { type: 'email', id: 'thread-id', name: 'Offer' },
      'Summarise'
    );
    expect(mocks.askBattalion).toHaveBeenCalledWith(
      { kind: 'email', id: 'thread-id', name: 'Offer' },
      'Summarise'
    );
  });

  it('sends free words, and a message, without the supplier assistant', async () => {
    await openChatWithInput('Draft', { instructions: 'Private context' });
    await openChatWithMessage('Find my latest invoices');
    expect(mocks.askBattalion).toHaveBeenNthCalledWith(1, null, 'Draft');
    expect(mocks.askBattalion).toHaveBeenNthCalledWith(
      2,
      null,
      'Find my latest invoices'
    );
    expect(mocks.startPendingSession).not.toHaveBeenCalled();
    expect(mocks.openAgentComposer).not.toHaveBeenCalled();
  });
});

describe('shellAskText', () => {
  it('turns mention markup into the name it shows', () => {
    expect(
      shellAskText(
        '<m-document-mention>{"documentId":"d1","documentName":"Plan"}</m-document-mention> and more'
      )
    ).toBe('Plan and more');
  });

  it('drops markup it cannot read', () => {
    expect(shellAskText('<m-x>not json</m-x> hello')).toBe('hello');
  });
});
