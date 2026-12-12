import { beforeEach, describe, expect, it, vi } from 'vitest';

type Post = { data: unknown; origin: string };

function installWindow(posts: Post[], framed: boolean) {
  const self = {};
  vi.stubGlobal('window', {
    self,
    top: framed ? {} : self,
    location: {
      ancestorOrigins: ['https://app.constitor.ai'],
      search: 'constitor_shell=1',
      pathname: '/d/tasks',
    },
    parent: {
      postMessage(data: unknown, origin: string) {
        posts.push({ data, origin });
      },
    },
    history: {
      pushState() {},
      replaceState() {},
    },
    addEventListener() {},
    sessionStorage: {
      getItem: () => null,
      setItem() {},
    },
  });
}

async function loadShell() {
  vi.resetModules();
  return import('./constitor-shell');
}

describe('task messages to the Constitor shell', () => {
  beforeEach(() => {
    vi.unstubAllGlobals();
    vi.resetModules();
  });

  it('posts the task, then Cursor, Claude Code, OpenCode and Battalion, to the shell origin', async () => {
    const posts: Post[] = [];
    installWindow(posts, true);
    const shell = await loadShell();
    const taskId = '11111111-1111-4111-8111-111111111111';

    shell.reportTaskContext(taskId, 'Fix the bar');
    shell.startInCursor(taskId, 'Fix the bar');
    shell.startInClaudeCode(taskId, 'Fix the bar');
    shell.startInOpenCode(taskId, 'Fix the bar');
    shell.startInBattalion(taskId, 'Fix the bar');

    const tasks = posts.filter(
      (post) =>
        typeof post.data === 'object' &&
        post.data !== null &&
        'taskId' in post.data
    );
    expect(tasks.map((post) => post.data)).toEqual([
      {
        type: 'constitor:task-context',
        taskId,
        name: 'Fix the bar',
      },
      {
        type: 'constitor:start-in-cursor',
        taskId,
        name: 'Fix the bar',
      },
      {
        type: 'constitor:start-in-claude-code',
        taskId,
        name: 'Fix the bar',
      },
      {
        type: 'constitor:start-in-opencode',
        taskId,
        name: 'Fix the bar',
      },
      {
        type: 'constitor:start-in-battalion',
        taskId,
        name: 'Fix the bar',
      },
    ]);
    expect(
      tasks.every((post) => post.origin === 'https://app.constitor.ai')
    ).toBe(true);
  });

  it('posts the tasks tab and named project in the path report', async () => {
    const posts: Post[] = [];
    const self = {};
    vi.stubGlobal('window', {
      self,
      top: {},
      location: {
        ancestorOrigins: ['https://app.constitor.ai'],
        search: 'constitor_shell=1&s0.tasks.tab=team-tasks',
        pathname: '/app/tasks',
      },
      parent: {
        postMessage(data: unknown, origin: string) {
          posts.push({ data, origin });
        },
      },
      history: { pushState() {}, replaceState() {} },
      addEventListener: () => {},
      sessionStorage: { getItem: () => null, setItem() {} },
    });
    await loadShell();
    expect(
      posts.find(
        (post) =>
          typeof post.data === 'object' &&
          post.data !== null &&
          'type' in post.data &&
          (post.data as { type: string }).type === 'constitor:path'
      )?.data
    ).toEqual({
      type: 'constitor:path',
      path: '/app/tasks?s0.tasks.tab=team-tasks',
    });
  });

  it('posts nothing about the task when the page is not inside the shell', async () => {
    const posts: Post[] = [];
    installWindow(posts, false);
    const shell = await loadShell();
    shell.reportTaskContext('task', 'Name');
    shell.startInCursor('task', 'Name');
    shell.startInClaudeCode('task', 'Name');
    shell.startInOpenCode('task', 'Name');
    shell.startInBattalion('task', 'Name');
    expect(
      posts.filter((post) => {
        const data = post.data as { type?: string } | null;
        return (
          typeof data?.type === 'string' && data.type.startsWith('constitor:')
        );
      })
    ).toEqual([]);
  });
});
