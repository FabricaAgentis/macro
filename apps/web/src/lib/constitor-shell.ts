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
