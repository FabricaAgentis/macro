/**
 * Constitor patch P-19: connections are made once, centrally, in Constitor.
 * Socius makes none of its own: no reconnect prompts, and no rows for GitHub,
 * Granola, Slack import, the app catalog, custom servers or AI providers.
 * Gmail and Outlook stay until Constitor has a central mail route.
 * Set at build time with VITE_NO_OWN_CONNECTIONS=true. Unset changes nothing.
 */
export const NO_OWN_CONNECTIONS: boolean =
  import.meta.env.VITE_NO_OWN_CONNECTIONS === 'true';
