import { hasLoginCookie } from '@core/util/cookies';
import { createSignal } from 'solid-js';

/**
 * First path segment of signed-out pages. A deep link into the app, such as
 * `/app/tasks` after the hosted OAuth callback, is not one of these.
 */
const SIGNED_OUT_ROOTS = new Set([
  'account-manager',
  'agent-setup',
  'book',
  'booking',
  'channel-invite',
  'connect',
  'email-signup-callback',
  'form',
  'inbox-link-callback',
  'internal',
  'invite',
  'login',
  'meet',
  'mobile-email-signup',
  'onboarding',
  'signup',
  'task-slug',
  'team-invite',
  'welcome',
]);

/**
 * The hosted OAuth callback sets only HttpOnly session cookies and returns to
 * `original_url`. That page never ran the sign-in screen that writes the login
 * hint, so an app deep link has to probe identity or it stays on the sign-up
 * gate. The bare `/app` entry and the signed-out pages stay quiet.
 */
export function appPathNeedsIdentityProbe(pathname: string): boolean {
  const relative =
    pathname === '/app' || pathname === '/app/'
      ? '/'
      : pathname.startsWith('/app/')
        ? pathname.slice('/app'.length)
        : pathname;
  const [root] = relative.split('/').filter(Boolean);
  if (!root) return false;
  return !SIGNED_OUT_ROOTS.has(root);
}

function landingNeedsIdentityProbe(): boolean {
  return (
    typeof window !== 'undefined' &&
    (window.location.hostname.endsWith('.preview.macro.com') ||
      appPathNeedsIdentityProbe(window.location.pathname))
  );
}

// Preview hosts share HttpOnly dev auth cookies on .macro.com, but not the
// host-only login hint or localStorage from dev.macro.com. App deep links have
// the same gap after a server-side sign-in. Probe identity there even without
// a hint; account services still require confirmed authentication.
const [shouldQueryUserInfo, setShouldQueryUserInfo] = createSignal(
  hasLoginCookie() || landingNeedsIdentityProbe()
);

export { shouldQueryUserInfo };

export function enableUserInfoQuery() {
  setShouldQueryUserInfo(true);
}

// A login popup or sibling tab updates the shared login marker. It is only a
// hint to check identity, never proof that account services may start.
if (typeof window !== 'undefined') {
  window.addEventListener('storage', () => {
    if (hasLoginCookie()) enableUserInfoQuery();
  });
}
