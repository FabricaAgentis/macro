import { constitorLanguage } from '@app/lib/constitor-shell';

/**
 * Constitor P-17 (constituo issue 2040): inside Constitor nobody makes a Socius
 * team by hand. Someone without a team and without an invite reads why, instead
 * of being asked to create a workspace.
 */
const COPY = {
  en: {
    title: 'No Socius team yet',
    body: 'Your organisation has no Socius team yet. You do not have to create anything. An owner or administrator of your organisation can arrange it. Reload the page afterwards.',
  },
  nl: {
    title: 'Nog geen Socius-team',
    body: 'Jouw organisatie heeft nog geen Socius-team. Je hoeft zelf niets aan te maken. Een eigenaar of beheerder van je organisatie kan dit regelen. Ververs daarna de pagina.',
  },
} as const;

export function NoTeamNotice() {
  const copy = COPY[constitorLanguage ?? 'en'];
  return (
    <div class="flex flex-col gap-3 text-center" role="status">
      <h1 class="text-xl text-ink">{copy.title}</h1>
      <p class="text-sm text-ink-muted">{copy.body}</p>
    </div>
  );
}
