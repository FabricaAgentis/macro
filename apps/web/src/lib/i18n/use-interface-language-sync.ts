import { useAnalytics } from '@app/lib/analytics/analytics-context';
import { constitorLanguage } from '@app/lib/constitor-shell';
import { useUserLanguageQuery } from '@queries/auth/user-language';
import { queryReadyGate } from '@queries/gate';
import { useCurrentTeamQuery } from '@queries/team/teams';
import { createEffect } from 'solid-js';
import { browserInterfaceLanguage, setInterfaceLanguage } from './i18n';
import { Language, resolveInterfaceLanguage } from './languages';

/**
 * Keeps the interface language in step with the account: the user's own
 * language, else their team's, else the browser's, else English. Until both
 * settings have loaded the language remembered on this device stays in place.
 * Constitor P-13: inside the Constitor shell the language the shell shows wins.
 */
export function useInterfaceLanguageSync() {
  const analytics = useAnalytics();
  const userLanguage = useUserLanguageQuery();
  const team = useCurrentTeamQuery();

  createEffect(() => {
    if (constitorLanguage) {
      const shown = constitorLanguage === 'nl' ? Language.nl : Language.en;
      setInterfaceLanguage(shown);
      analytics.setInterfaceLanguage(shown);
      return;
    }
    if (!queryReadyGate(userLanguage)) return;
    // A personal language doesn't need the team's, so a failed team request
    // only holds back people who follow the team language.
    if (
      !queryReadyGate(team) &&
      (!team.isError || userLanguage.data.language === null)
    )
      return;
    const language = resolveInterfaceLanguage(
      userLanguage.data.language,
      queryReadyGate(team) ? team.data?.team.language : undefined,
      browserInterfaceLanguage
    );
    setInterfaceLanguage(language);
    analytics.setInterfaceLanguage(language);
  });
}
