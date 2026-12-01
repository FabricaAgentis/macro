/** One-time codes are six digits. */
const CODE_LENGTH = 6;

/** Seconds before the verify step offers to resend the code. */
export const RESEND_AFTER_SECONDS = 45;

export const isCompleteCode = (code: string) => code.length === CODE_LENGTH;

/**
 * The session code the auth service appended to the return URL. A redirect
 * URL with duplicate `token` params yields an array; the last is the newest.
 */
export function sessionTokenParam(value: unknown): string | undefined {
  const token = Array.isArray(value) ? value[value.length - 1] : value;
  return typeof token === 'string' && token.length > 0 ? token : undefined;
}

/**
 * Read `?token=` from the address bar at once, without waiting for the
 * router. A late `useSearchParams` read can miss it and start SSO first.
 * Duplicate params: the last is the newest, as with `sessionTokenParam`.
 */
export function sessionTokenFromLocation(): string | undefined {
  if (typeof window === 'undefined') return undefined;
  const values = new URLSearchParams(window.location.search).getAll('token');
  return sessionTokenParam(values.length > 1 ? values : values[0]);
}
