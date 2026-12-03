import { expect, test } from "bun:test";
import { isSessionCookieDomain, parseLoginUrl } from "./login-target";

test("builds the login URL from a bare host or an HTTPS portal URL", () => {
  expect(parseLoginUrl("account.freshdesk.com")?.href).toBe(
    "https://account.freshdesk.com/agent/login",
  );
  const portal = parseLoginUrl("HTTPS://Help.Example.org:8443/support?view=all");
  expect(portal?.href).toBe("https://help.example.org:8443/agent/login");
  expect(portal?.hostname).toBe("help.example.org");
});

test("rejects invalid or insecure login URLs", () => {
  expect(parseLoginUrl("not a hostname")).toBeNull();
  expect(parseLoginUrl("http://help.example.org")).toBeNull();
  expect(parseLoginUrl("https://user@help.example.org")).toBeNull();
});

test("keeps only Freshdesk domains and the exact configured portal host", () => {
  const portal = "help.example.org";
  for (const domain of [
    "freshdesk.com",
    ".freshdesk.com",
    ".Account.Freshdesk.Com",
    ".HELP.EXAMPLE.ORG",
  ]) {
    expect(isSessionCookieDomain(domain, portal)).toBe(true);
  }
  for (const domain of [
    "notfreshdesk.com",
    "freshdesk.com.example.org",
    "other.help.example.org",
    "help.example.org.invalid",
    "example.org",
  ]) {
    expect(isSessionCookieDomain(domain, portal)).toBe(false);
  }
});
