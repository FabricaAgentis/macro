/**
 * Constitor P-9 (constituo issue 2179, D195): inside the Constitor shell, Socius is only the content column.
 * The shell brings the menu, the agent and the breadcrumbs, so the rail and the AI buttons are off and
 * the view sidebar starts closed. Outside a frame nothing changes.
 */

/** The only page that is told where Socius is. The browser drops the message for any other parent. */
const CONSTITOR_ORIGIN = 'https://app.constitor.ai';

/** Framed by Constitor. A browser without ancestorOrigins cannot say who frames us; frame-ancestors decides there. */
export const inConstitorShell: boolean =
  typeof window !== 'undefined' &&
  window.self !== window.top &&
  (window.location.ancestorOrigins?.[0] ?? CONSTITOR_ORIGIN) ===
    CONSTITOR_ORIGIN;

/** The shell needs the page and the mail folder, nothing else from the address (search words, ids). */
function reportPath() {
  const tab = new URLSearchParams(window.location.search).get('s0.mail.tab');
  const query = tab ? `?s0.mail.tab=${encodeURIComponent(tab)}` : '';
  const page = window.location.pathname.split('/').slice(0, 3).join('/');
  window.parent.postMessage(
    {
      type: 'constitor:path',
      path: `${page}${query}`,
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
 * P-14 (constituo issue 2179): the task bar of Constitor. "Start in Battalion" asks the shell to open the task in
 * Constitor, where the run is started. Nothing leaves for an outside tool.
 */
export function startInBattalion(taskId: string, name: string) {
  if (!inConstitorShell) return;
  window.parent.postMessage(
    { type: 'constitor:start-in-battalion', taskId, name },
    CONSTITOR_ORIGIN
  );
}
