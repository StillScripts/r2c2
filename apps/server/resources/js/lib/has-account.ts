/**
 * Whether this device has been used to sign in, so the front door opens on "Sign in"
 * rather than "Create account". Only a hint for the UI, kept in localStorage.
 */
const key = "lofty:has-account"

export function hasAccount(): boolean {
  try {
    return localStorage.getItem(key) === "1"
  } catch {
    return true
  }
}

export function rememberAccount(): void {
  try {
    localStorage.setItem(key, "1")
  } catch {
    // Storage blocked: the front door just keeps opening on "Sign in".
  }
}
