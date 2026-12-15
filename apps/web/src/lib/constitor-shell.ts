/**
 * Constitor Socius shell (T-1948, D195, ME-225): framed at `app.constitor.ai` with `constitor_shell=1`.
 * The narrow icon rail is hidden; module sidebars and workspaces stay native. Agents and bottom SaaS
 * chrome are off. Path reporting, language sync, parent navigation, task writes, and the task bar
 * stay for the shell. Outside embed mode nothing changes.
 */

/** The only page that is told where Socius is. The browser drops the message for any other parent. */
export const CONSTITOR_PARENT_ORIGIN = 'https://app.constitor.ai';

const CONSTITOR_ORIGIN = CONSTITOR_PARENT_ORIGIN;

export function isConstitorShellQuery(search: string): boolean {
  return new URLSearchParams(search).get('constitor_shell') === '1';
}

/** Framed by Constitor. A browser without ancestorOrigins cannot say who frames us; frame-ancestors decides there. */
export const inConstitorShell: boolean =
  typeof window !== 'undefined' &&
  window.self !== window.top &&
  (window.location.ancestorOrigins?.[0] ?? CONSTITOR_ORIGIN) ===
    CONSTITOR_ORIGIN;

/** JM 12 Dec 2026 (ME-225): Constitor owns the left icon rail; hide Socius's narrow strip only. */
export const constitorShellHidesIconRail = inConstitorShell;

/** Rail destinations and similar chrome that Constitor replaces with Battalion. */
export function isConstitorShellStrippedNavItem(id: string): boolean {
  return inConstitorShell && id === 'agents';
}

const MAIL_TAB = 's0.mail.tab';
const TASKS_TAB = 's0.tasks.tab';
const CRM_TAB = 's0.crm.tab';

/**
 * The page Socius reports to Constitor (issue 2179): the section path and the query keys the
 * shell menu understands — mail folder, tasks tab, CRM tab, or a named project on Projects.
 */
export function constitorShellReportedPath(
  pathname: string,
  search: string
): string {
  const params = new URLSearchParams(search);
  const segments = pathname.split('/').filter(Boolean);

  let base: string;
  const queryParts: string[] = [];

  if (
    segments[0] === 'app' &&
    segments[1] === 'tasks' &&
    segments[2] === 'projects'
  ) {
    base = '/app/tasks/projects';
    const project = params.get('project');
    if (project) queryParts.push(`project=${encodeURIComponent(project)}`);
  } else if (segments[0] === 'app' && segments[1] === 'tasks') {
    base = '/app/tasks';
    const tab = params.get(TASKS_TAB);
    if (tab) queryParts.push(`${TASKS_TAB}=${encodeURIComponent(tab)}`);
  } else if (segments[0] === 'app' && segments[1] === 'mail') {
    base = '/app/mail';
    const tab = params.get(MAIL_TAB);
    if (tab) queryParts.push(`${MAIL_TAB}=${encodeURIComponent(tab)}`);
  } else if (segments[0] === 'app' && segments[1] === 'companies') {
    base = '/app/companies';
    const tab = params.get(CRM_TAB);
    if (tab) queryParts.push(`${CRM_TAB}=${encodeURIComponent(tab)}`);
  } else {
    base = pathname.split('/').slice(0, 3).join('/') || pathname;
  }

  return queryParts.length ? `${base}?${queryParts.join('&')}` : base;
}

/** Constitor opens `/app/tasks/projects?project=<name>`; Socius resolves the name once the list is ready. */
export function constitorProjectDeepLinkName(
  pathname: string,
  search: string
): string | undefined {
  if (!inConstitorShell) return undefined;
  const segments = pathname.split('/').filter(Boolean);
  if (
    segments[0] !== 'app' ||
    segments[1] !== 'tasks' ||
    segments[2] !== 'projects'
  ) {
    return undefined;
  }
  if (segments.length > 3) return undefined;
  const name = new URLSearchParams(search).get('project');
  return name ?? undefined;
}

function reportPath() {
  window.parent.postMessage(
    {
      type: 'constitor:path',
      path: constitorShellReportedPath(
        window.location.pathname,
        window.location.search
      ),
    },
    CONSTITOR_ORIGIN
  );
}

if (inConstitorShell) {
  for (const name of ['pushState', 'replaceState'] as const) {
    const original = window.history[name].bind(window.history);
    window.history[name] = (...args) => {
      original(...args);
      reportPath();
    };
  }
  window.addEventListener('popstate', reportPath);
  reportPath();
}

/**
 * Constitor P-10 (constituo issue 2179): parts of Customers without an address of their own. The Constitor menu
 * asks for one through the list tab (`s0.crm.tab=constitor:<tool>`). Outside the shell the tab means nothing.
 */
const CRM_TOOLS = ['pipelines', 'import', 'export'] as const;

export function constitorCrmTool(
  tab: string | undefined
): (typeof CRM_TOOLS)[number] | undefined {
  if (!inConstitorShell) return undefined;
  return CRM_TOOLS.find((tool) => tab === `constitor:${tool}`);
}

/**
 * Constitor P-13 (constituo issue 2040): one language choice for both apps. The shell puts the language it shows
 * in the frame address (`lang=nl` or `lang=en`), and Socius follows it, whatever language the account holds.
 * The choice is kept for the tab, because a page inside Socius loads again without that address.
 */
const SHELL_LANGUAGE_KEY = 'constitor:lang';

export type ShellLanguage = 'nl' | 'en';

function isShellLanguage(value: unknown): value is ShellLanguage {
  return value === 'nl' || value === 'en';
}

/** The language the shell asked for: the address first, else the one kept for this tab. */
export function shellLanguageFrom(
  search: string,
  stored: string | null | undefined
): ShellLanguage | undefined {
  const asked = new URLSearchParams(search).get('lang');
  if (isShellLanguage(asked)) return asked;
  return isShellLanguage(stored) ? stored : undefined;
}

function readShellLanguage(): ShellLanguage | undefined {
  if (!inConstitorShell) return undefined;
  let stored: string | null = null;
  try {
    stored = window.sessionStorage.getItem(SHELL_LANGUAGE_KEY);
  } catch {
    // Storage may be unavailable; the address still decides for this load.
  }
  const language = shellLanguageFrom(window.location.search, stored);
  if (language && language !== stored) {
    try {
      window.sessionStorage.setItem(SHELL_LANGUAGE_KEY, language);
    } catch {
      // The language still applies to this load.
    }
  }
  return language;
}

/** Set only inside the Constitor shell, and only when the shell said which language it shows. */
export const constitorLanguage: ShellLanguage | undefined = readShellLanguage();

/**
 * P-14 (constituo issue 2179, T-1755): the task bar of Constitor. The bar tells the shell which task is
 * open, then "Start in Battalion", "Start in Cursor", "Start in Claude Code" and "Start in OpenCode" ask
 * the shell to start that task. Each message stays inside the frame.
 */
type ShellTaskMessage =
  | 'constitor:task-context'
  | 'constitor:start-in-battalion'
  | 'constitor:start-in-cursor'
  | 'constitor:start-in-claude-code'
  | 'constitor:start-in-opencode';

function postShellTask(type: ShellTaskMessage, taskId: string, name: string) {
  if (!inConstitorShell) return;
  window.parent.postMessage({ type, taskId, name }, CONSTITOR_ORIGIN);
}

/** The open task, so the shell can enable its own start buttons before a click on the bar. */
export function reportTaskContext(taskId: string, name: string) {
  postShellTask('constitor:task-context', taskId, name);
}

export function startInBattalion(taskId: string, name: string) {
  postShellTask('constitor:start-in-battalion', taskId, name);
}

export function startInCursor(taskId: string, name: string) {
  postShellTask('constitor:start-in-cursor', taskId, name);
}

export function startInClaudeCode(taskId: string, name: string) {
  postShellTask('constitor:start-in-claude-code', taskId, name);
}

export function startInOpenCode(taskId: string, name: string) {
  postShellTask('constitor:start-in-opencode', taskId, name);
}

/**
 * P-23 (Socius and Battalion 2): inside the shell every "Ask" button asks Battalion. The item goes to the agent
 * column of Constitor; the supplier's assistant does not open. Outside the shell nothing changes.
 */
export const ASK_BATTALION_LABEL = 'Ask Battalion';

export type ShellAskItem = {
  kind: 'email' | 'document' | 'project' | 'chat' | 'channel' | 'pr';
  id: string;
  name: string;
  fileType?: string;
};

const ASK_TEXT_LIMIT = 4_000;

/** Mention markup becomes the name it shows, so the shell receives plain words. */
export function shellAskText(text: string): string {
  return text
    .replace(/<m-[a-z-]+>([\s\S]*?)<\/m-[a-z-]+>/g, (_whole, body: string) => {
      try {
        const row = JSON.parse(body) as Record<string, unknown>;
        const name = row.documentName ?? row.name ?? row.label;
        return typeof name === 'string' ? name : '';
      } catch {
        return '';
      }
    })
    .trim();
}

export function askBattalion(item: ShellAskItem | null, text: string): boolean {
  if (!inConstitorShell) return false;
  window.parent.postMessage(
    {
      type: 'constitor:ask-battalion',
      item,
      text: text.trim().slice(0, ASK_TEXT_LIMIT),
    },
    CONSTITOR_ORIGIN
  );
  return true;
}
