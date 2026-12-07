/**
 * Constitor P-9 (constituo issue 2179, D195): inside the Constitor shell, Socius is only the content column.
 * The shell brings the menu, the agent and the breadcrumbs, so the rail and the AI buttons are off and
 * the view sidebar starts closed. Outside a frame nothing changes.
 */

/** The only page that is told where Socius is. The browser drops the message for any other parent. */
const CONSTITOR_ORIGIN = 'https://app.constitor.ai';

export const inConstitorShell: boolean =
  typeof window !== 'undefined' && window.self !== window.top;

function reportPath() {
  window.parent.postMessage(
    {
      type: 'constitor:path',
      path: `${window.location.pathname}${window.location.search}`,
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
