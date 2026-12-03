export function parseLoginUrl(server: string): URL | null {
  const portal = URL.parse(/^[a-z][\w+.-]*:\/\//i.test(server) ? server : `https://${server}`);
  if (!portal || portal.protocol !== "https:" || portal.username || portal.password) {
    return null;
  }
  return new URL("/agent/login", portal);
}

export function isSessionCookieDomain(domain: string, serverHost: string): boolean {
  // Playwright prefixes domain cookies with a dot.
  const host = domain.replace(/^\./, "").toLowerCase();
  // A custom portal can also yield cookies on the canonical Freshdesk domain.
  return host === serverHost || host === "freshdesk.com" || host.endsWith(".freshdesk.com");
}
