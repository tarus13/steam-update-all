// Safety gate: the button code may only use these parts of Steam, none of which touch the
// account. Checked for both the desktop button and the Big Picture button.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const read = (name) => readFileSync(new URL(`../../button/${name}`, import.meta.url), "utf8");
// Strip comments so the documentation of the rule doesn't count as code.
const code = (source) => source.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:])\/\/.*$/gm, "$1");
const members = (text, objectPattern) =>
  [...text.matchAll(new RegExp(`\\b${objectPattern}\\.(\\w+)`, "g"))].map((m) => m[1]);

const FILES = {
  "update-all.js": {
    downloads: ["ResumeAppUpdate"],
    store: ["AllTransfers", "CurrentViewingRemoteClientID", "RegisterForDownloadItemsUpdate"],
    localization: ["LocalizeString"],
    popups: [],
    steamGlobals: ["SteamClient", "downloadsStore", "LocalizationManager"],
  },
  "native.js": {
    downloads: ["ResumeAppUpdate"],
    store: ["AllTransfers", "CurrentViewingRemoteClientID", "RegisterForDownloadItemsUpdate"],
    localization: ["LocalizeString"],
    popups: ["GetPopups"],
    steamGlobals: ["SteamClient", "downloadsStore", "LocalizationManager", "g_PopupManager"],
  },
};

for (const [file, allowed] of Object.entries(FILES)) {
  const SOURCE = read(file);
  const CODE = code(SOURCE);
  // Under Stryker the file is instrumented with its own helper code; this static check is
  // about the real source only, so it is skipped there (it always runs in normal test runs).
  const INSTRUMENTED = SOURCE.includes("stryNS_");

  describe.skipIf(INSTRUMENTED)(`Steam API allowlist: ${file}`, () => {
    it("only reaches SteamClient.Downloads", () => {
      expect(new Set(members(CODE, "SteamClient"))).toEqual(new Set(["Downloads"]));
    });

    it("only calls the allowed download function", () => {
      const used = [...members(CODE, "downloads"), ...members(CODE, "Downloads")].filter((m) => m !== "Downloads");
      expect(new Set(used)).toEqual(new Set(allowed.downloads));
    });

    it("only reads the allowed parts of Steam's downloads store", () => {
      expect(new Set(members(CODE, "store"))).toEqual(new Set(allowed.store));
      expect(members(CODE, "downloadsStore")).toEqual([]);
    });

    it("only calls the allowed localization function", () => {
      expect(new Set(members(CODE, "localization"))).toEqual(new Set(allowed.localization));
    });

    it("only uses Steam's window list to find windows", () => {
      expect(new Set(members(CODE, "popups"))).toEqual(new Set(allowed.popups));
      expect(members(CODE, "g_PopupManager")).toEqual([]);
    });

    it("never touches the network, storage, navigation or other Steam objects", () => {
      const forbidden = [
        /\bfetch\s*\(/, /XMLHttpRequest/, /WebSocket/, /EventSource/, /sendBeacon/,
        /localStorage/, /sessionStorage/, /indexedDB/, /document\.cookie/,
        /\blocation\b/, /\breload\s*\(/, /window\.open\s*\(/, /\beval\s*\(/, /new\s+Function/,
        /\bimport\s*\(/, /\bAuth\b/, /\bUser\b/, /\bStore\b/, /\bFriends?\b/, /\bSettings\b/,
        /\bApps\.\w+/, /\bInstalls\b/, /\bSystem\b/, /\bBrowser\b/, /\bURL\b/,
        /\bg_(?!PopupManager\b)\w+/, /SteamUIStore/, /App(?:Store|Details)Store/, /webpackChunk/,
      ];
      for (const pattern of forbidden) expect(CODE).not.toMatch(pattern);
    });

    it("reaches Steam objects only through the vetted helper", () => {
      const start = CODE.indexOf("function steamApi(");
      const end = CODE.indexOf("\n  }\n", start);
      expect(start).toBeGreaterThan(-1);
      const inside = CODE.slice(start, end);
      const outside = CODE.slice(0, start) + CODE.slice(end);
      for (const name of allowed.steamGlobals) expect(inside).toContain(name);
      expect(outside).not.toMatch(/SteamClient|downloadsStore|LocalizationManager|g_PopupManager/);
    });
  });
}
