import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@app/lib/constitor-shell', () => ({
  inConstitorShell: true,
  CONSTITOR_PARENT_ORIGIN: 'https://app.constitor.ai',
}));

const posts: Array<{ data: unknown; origin: string }> = [];

beforeEach(() => {
  posts.length = 0;
  vi.resetModules();
});

async function loadTaskWrite() {
  vi.stubGlobal('window', {
    parent: {
      postMessage(data: unknown, origin: string) {
        posts.push({ data, origin });
      },
    },
    addEventListener(type: string, handler: EventListener) {
      if (type === 'message') {
        (window as unknown as { __handler: EventListener }).__handler = handler;
      }
    },
  });
  vi.stubGlobal('crypto', { randomUUID: () => 'req-1' });
  return import('./constitor-shell-task-write');
}

describe('constitor:task-write adapter', () => {
  it('posts create writes to the shell origin and resolves results', async () => {
    const mod = await loadTaskWrite();
    const pending = mod.requestConstitorTaskWrite('create', { title: 'T' });
    expect(posts).toEqual([
      {
        origin: 'https://app.constitor.ai',
        data: {
          type: 'constitor:task-write',
          requestId: 'req-1',
          action: 'create',
          payload: { title: 'T' },
        },
      },
    ]);
    const handler = (window as unknown as { __handler: EventListener })
      .__handler;
    handler({
      origin: 'https://app.constitor.ai',
      data: {
        type: 'constitor:task-write-result',
        requestId: 'req-1',
        ok: true,
        task: { id: 'co-1' },
      },
    } as MessageEvent);
    await expect(pending).resolves.toEqual({ ok: true, task: { id: 'co-1' } });
  });

  it('propagates passthrough: true from shell task-write-result', async () => {
    const mod = await loadTaskWrite();
    const pending = mod.requestConstitorTaskWrite('create', { title: 'T' });
    const handler = (window as unknown as { __handler: EventListener })
      .__handler;
    handler({
      origin: 'https://app.constitor.ai',
      data: {
        type: 'constitor:task-write-result',
        requestId: 'req-1',
        ok: true,
        passthrough: true,
      },
    } as MessageEvent);
    await expect(pending).resolves.toEqual({ ok: true, passthrough: true });
  });
});
