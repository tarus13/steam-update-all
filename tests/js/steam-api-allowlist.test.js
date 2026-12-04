// Safety gate: the button may only use these parts of Steam, none of which touch the account.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const SOURCE = readFileSync(new URL("../../button/update-all.js", import.meta.url), "utf8");
// Strip comments so the documentation of the rule doesn't count as code.
const CODE = SOURCE.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:])\/\/.*$/gm, "$1");

const ALLOWED = {
  downloads: ["ResumeAppUpdate"],
  store: ["AllTransfers", "CurrentViewingRemoteClientID", "RegisterForDownloadItemsUpdate"],
  localization: ["LocalizeString"],
};

const members = (objectPattern) =>
  [...CODE.matchAll(new RegExp(`\\b${objectPattern}\\.(\\w+)`, "g"))].map((m) => m[1]);

// Under Stryker the file is instrumented with its own helper code; this static check is
// about the real source only, so it is skipped there (it always runs in normal test runs).
const INSTRUMENTED = SOURCE.includes("stryNS_");

describe.skipIf(INSTRUMENTED)("Steam API allowlist", () => {
  it("only reaches SteamClient.Downloads", () => {
    expect(new Set(members("SteamClient"))).toEqual(new Set(["Downloads"]));
  });

  it("only calls the allowed download functions", () => {
    const used = [...members("downloads"), ...members("Downloads")].filter((m) => m !== "Downloads");
    for (const name of used) expect(ALLOWED.downloads).toContain(name);
    expect(new Set(used)).toEqual(new Set(ALLOWED.downloads));
  });

  it("only reads the allowed parts of Steam's downloads store", () => {
    // `store.` is the downloadsStore everywhere in the button; `.AllTransfers` etc. via `in` too.
    const used = members("store").filter((m) => m !== "store");
    expect(new Set(used)).toEqual(new Set(ALLOWED.store));
    expect(members("downloadsStore")).toEqual([]);
  });

  it("only calls the allowed localization function", () => {
    expect(new Set(members("localization"))).toEqual(new Set(ALLOWED.localization));
  });

  it("never touches the network, storage, navigation or other Steam objects", () => {
    const forbidden = [
      /\bfetch\s*\(/, /XMLHttpRequest/, /WebSocket/, /EventSource/, /sendBeacon/,
      /localStorage/, /sessionStorage/, /indexedDB/, /document\.cookie/,
      /\blocation\b/, /\breload\s*\(/, /window\.open\s*\(/, /\beval\s*\(/, /new\s+Function/,
      /\bimport\s*\(/, /\bAuth\b/, /\bUser\b/, /\bStore\b/, /\bFriends?\b/, /\bSettings\b/,
      /\bApps\.\w+/, /\bInstalls\b/, /\bSystem\b/, /\bBrowser\b/, /\bURL\b/,
      /\bg_\w+/, /SteamUIStore/, /App(?:Store|Details)Store/,
    ];
    for (const pattern of forbidden) expect(CODE).not.toMatch(pattern);
  });

  it("reaches Steam objects only through the vetted helper", () => {
    // Every SteamClient / downloadsStore / LocalizationManager reference lives inside steamApi().
    const start = CODE.indexOf("function steamApi(");
    const end = CODE.indexOf("\n  }\n", start);
    const outside = CODE.slice(0, start) + CODE.slice(end);
    expect(outside).not.toMatch(/SteamClient|downloadsStore|LocalizationManager/);
  });
});
