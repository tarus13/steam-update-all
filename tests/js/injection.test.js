// Runs the button exactly as the helper injects it: wrapped in an expression and evaluated
// inside a window where `module` doesn't exist (like Steam's). Keep in sync with
// payload::expression_for in src/payload.rs (tests/payload.rs checks the Rust side).
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import { afterEach, describe, expect, it } from "vitest";

const SOURCE = readFileSync(new URL("../../button/update-all.js", import.meta.url), "utf8");
const expression = (version) =>
  `(() => {\n${SOURCE}\n;return HKUpdateAll.install(window, ${JSON.stringify(version)});\n})()`;

const opened = [];
afterEach(() => {
  while (opened.length) opened.pop().close();
});

function steam() {
  const dom = new JSDOM(
    `<!DOCTYPE html><body><div><div class="Panel" id="upnext"><h3><span>Up Next</span></h3></div></div></body>`,
    { runScripts: "outside-only" },
  );
  // Under Stryker, share its mutant switch so the injected copy runs the mutant too.
  if (globalThis.__stryker__) dom.window.__stryker__ = globalThis.__stryker__;
  const resumed = [];
  dom.window.eval(`window.SteamClient = { Downloads: {
      ResumeAppUpdate: (id, c) => window.__resumed.push([id, c]) } };
    window.downloadsStore = { list: [], subs: [], CurrentViewingRemoteClientID: "0",
      get AllTransfers() { return this.list; },
      RegisterForDownloadItemsUpdate(cb) { this.subs.push(cb); cb(true); return { Unregister() {} }; } };
    window.__push = (list) => { downloadsStore.list = list; downloadsStore.subs.forEach((c) => c(true)); };`);
  dom.window.__resumed = resumed;
  opened.push(dom.window);
  return { win: dom.window, resumed };
}

describe("injected expression", () => {
  it("installs in a window without CommonJS and leaves no globals behind", () => {
    const { win } = steam();
    expect(win.eval(expression("abc"))).toBe("injected");
    expect(win.eval("typeof HKUpdateAll")).toBe("undefined");
    expect(win.document.getElementById("hk-update-all-row")).not.toBeNull();
  });

  it("can be evaluated again: same version is a no-op, a new one swaps in", () => {
    const { win } = steam();
    win.eval(expression("abc"));
    expect(win.eval(expression("abc"))).toBe("already");
    expect(win.eval(expression("def"))).toBe("injected");
    expect(win.document.querySelectorAll("#hk-update-all-row")).toHaveLength(1);
  });

  it("works end to end: list arrives, click starts the updates", () => {
    const { win, resumed } = steam();
    win.eval(expression("abc"));
    win.__push([{ appid: 42, completed: false, active: false }]);
    const btn = win.document.querySelector("#hk-update-all-row button");
    expect(btn.textContent).toBe("Update All (1)");
    btn.click();
    expect(resumed).toEqual([[42, "0"]]);
  });
});

describe("injected Big Picture expression", () => {
  const NATIVE = readFileSync(new URL("../../button/native.js", import.meta.url), "utf8");
  const nativeExpression = (version) =>
    `(() => {\n${NATIVE}\n;return HKNative.install(window, ${JSON.stringify(version)});\n})()`;

  function background() {
    const dom = new JSDOM("<!DOCTYPE html><body></body>", { runScripts: "outside-only" });
    if (globalThis.__stryker__) dom.window.__stryker__ = globalThis.__stryker__;
    dom.window.eval(`window.SteamClient = { Downloads: { ResumeAppUpdate() {} } };
      window.downloadsStore = { AllTransfers: [], CurrentViewingRemoteClientID: "0" };
      window.g_PopupManager = { GetPopups: () => [][Symbol.iterator]() };`);
    opened.push(dom.window);
    return dom.window;
  }

  it("installs in Steam's background context without CommonJS and leaves no globals behind", () => {
    const win = background();
    expect(win.eval(nativeExpression("abc"))).toBe("injected");
    expect(win.eval("typeof HKNative")).toBe("undefined");
    expect(win.eval(nativeExpression("abc"))).toBe("already");
    win.eval("window.__hkUpdateAllNative.cleanup()");
  });
});
