// Runs the button exactly as the helper injects it: wrapped in an expression and evaluated
// inside a window where `module` doesn't exist (like Steam's). Keep in sync with
// payload::expression_for in src/payload.rs (tests/payload.rs checks the Rust side).
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import { describe, expect, it } from "vitest";

const SOURCE = readFileSync(new URL("../../button/update-all.js", import.meta.url), "utf8");
const expression = (version) =>
  `(() => {\n${SOURCE}\n;return HKUpdateAll.install(window, ${JSON.stringify(version)});\n})()`;

function steam() {
  const dom = new JSDOM(
    `<!DOCTYPE html><body><div><div class="Panel" id="upnext"><h3><span>Up Next</span></h3></div></div></body>`,
    { runScripts: "outside-only" },
  );
  // Under Stryker, share its mutant switch so the injected copy runs the mutant too.
  if (globalThis.__stryker__) dom.window.__stryker__ = globalThis.__stryker__;
  const resumed = [];
  dom.window.eval(`window.SteamClient = { Downloads: {
      ResumeAppUpdate: (id, c) => window.__resumed.push([id, c]),
      RegisterForDownloadItems: (cb) => { window.__push = cb; return { unregister() {} }; } } };`);
  dom.window.__resumed = resumed;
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
    win.__push(false, [{ remote_client_id: "0", item_data: [{ appid: 42 }] }]);
    const btn = win.document.querySelector("#hk-update-all-row button");
    expect(btn.textContent).toBe("Update All (1)");
    btn.click();
    expect(resumed).toEqual([[42, "0"]]);
  });
});
