// Unit tests for button/update-all.js, run against a fake Steam window (jsdom).
// Nothing here talks to the real Steam client.
import { createRequire } from "node:module";
import { JSDOM } from "jsdom";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const require = createRequire(import.meta.url);
const HK = require("../../button/update-all.js");

const DOWNLOADS_PAGE = `
  <div id="sections">
    <div class="Panel" id="upnext">
      <h3><div><span>Up Next&nbsp;</span><span>(0)</span></div><div></div></h3>
      <p>There are no downloads in the queue</p>
    </div>
    <div class="Panel" id="scheduled"><h3><div><span>Scheduled </span></div></h3></div>
  </div>`;

function page(html = DOWNLOADS_PAGE) {
  const dom = new JSDOM(`<!DOCTYPE html><body>${html}</body>`);
  return dom.window;
}

/** A fake SteamClient.Downloads that records calls. */
function fakeDownloads() {
  const calls = { resume: [], unregister: 0 };
  let listener = null;
  return {
    calls,
    push(items) {
      listener(false, items);
    },
    get listener() {
      return listener;
    },
    api: {
      ResumeAppUpdate: (id, client) => calls.resume.push([id, client]),
      RegisterForDownloadItems: (cb) => {
        listener = cb;
        return { unregister: () => (calls.unregister += 1) };
      },
    },
  };
}

/** A Steam main window: page + SteamClient on its opener (like the real client). */
function steamWindow({ html, localize } = {}) {
  const win = page(html);
  const downloads = fakeDownloads();
  const opener = { SteamClient: { Downloads: downloads.api } };
  if (localize) opener.LocalizationManager = { LocalizeString: localize };
  Object.defineProperty(win, "opener", { value: opener, configurable: true });
  win.requestAnimationFrame = (cb) => cb();
  return { win, downloads };
}

const local = (item_data) => ({ remote_client_id: "0", item_data });
const flush = () => new Promise((r) => setTimeout(r, 0));
const button = (win) => win.document.querySelector(`#${HK.ROW_ID} button`);

describe("pendingAppIds", () => {
  it("returns nothing for missing or malformed input", () => {
    expect(HK.pendingAppIds(undefined)).toEqual([]);
    expect(HK.pendingAppIds(null)).toEqual([]);
    expect(HK.pendingAppIds({})).toEqual([]);
    expect(HK.pendingAppIds([null, { remote_client_id: "0" }])).toEqual([]);
    expect(HK.pendingAppIds([{ remote_client_id: "0", item_data: "x" }])).toEqual([]);
  });

  it("keeps only waiting items on this computer, in order", () => {
    const items = [
      local([
        { appid: 1, completed: false, active: false },
        { appid: 2, completed: true, active: false },
        { appid: 3, completed: false, active: true },
        null,
        { appid: 4 },
      ]),
      { remote_client_id: "123", item_data: [{ appid: 9 }] },
      { remote_client_id: 0, item_data: [{ appid: 5 }] },
    ];
    expect(HK.pendingAppIds(items)).toEqual([1, 4, 5]);
  });
});

describe("upNextHeading", () => {
  it("uses Steam's translation of the heading", () => {
    const loc = { LocalizeString: vi.fn(() => "À suivre") };
    expect(HK.upNextHeading(loc)).toBe("À suivre");
    expect(loc.LocalizeString).toHaveBeenCalledWith("#Downloads_Section_Current");
  });

  it.each([
    ["no localization manager", undefined],
    ["a lookup that throws", { LocalizeString: () => { throw new Error("x"); } }],
    ["an untranslated token", { LocalizeString: (t) => t }],
    ["an empty string", { LocalizeString: () => "" }],
    ["a non-string", { LocalizeString: () => 42 }],
  ])("falls back to English for %s", (_name, loc) => {
    expect(HK.upNextHeading(loc)).toBe("Up Next");
  });
});

describe("findUpNextPanel", () => {
  it("finds the panel whose heading starts with the text, ignoring case and spaces", () => {
    const doc = page().document;
    expect(HK.findUpNextPanel(doc, "Up Next").id).toBe("upnext");
    expect(HK.findUpNextPanel(doc, "  up next ").id).toBe("upnext");
    expect(HK.findUpNextPanel(doc, "Scheduled").id).toBe("scheduled");
    const padded = page('<div class="Panel" id="p"><h3><span>  Up Next </span></h3></div>').document;
    expect(HK.findUpNextPanel(padded, "Up Next").id).toBe("p");
  });

  it("returns null when the heading isn't there", () => {
    expect(HK.findUpNextPanel(page().document, "Nope")).toBeNull();
    expect(HK.findUpNextPanel(page("<h3>Up Next</h3>").document, "Up Next")).toBeNull();
    expect(HK.findUpNextPanel(page("<h3><span>Up Next</span></h3>").document, "Up Next")).toBeNull();
  });

  it("only matches the start of the heading", () => {
    const doc = page('<div class="Panel"><h3><span>Not Up Next</span></h3></div>').document;
    expect(HK.findUpNextPanel(doc, "Up Next")).toBeNull();
  });
});

describe("labels", () => {
  it("shows the count only when something is waiting", () => {
    expect(HK.label(0)).toBe("Update All");
    expect(HK.label(1)).toBe("Update All (1)");
    expect(HK.label(7)).toBe("Update All (7)");
  });

  it("uses singular and plural correctly", () => {
    expect(HK.tooltip(0)).toBe("No updates are waiting");
    expect(HK.tooltip(1)).toBe("Start all 1 waiting update now");
    expect(HK.tooltip(2)).toBe("Start all 2 waiting updates now");
    expect(HK.startedLabel(1)).toBe("Started 1 update");
    expect(HK.startedLabel(3)).toBe("Started 3 updates");
  });
});

describe("renderState", () => {
  let btn;
  beforeEach(() => {
    btn = page().document.createElement("button");
  });

  it("is grey and disabled with nothing waiting", () => {
    HK.renderState(btn, 0);
    expect(btn.textContent).toBe("Update All");
    expect(btn.title).toBe("No updates are waiting");
    expect(btn.disabled).toBe(true);
    expect(btn.style.opacity).toBe("0.5");
    expect(btn.style.getPropertyValue("background")).toBe("");
    expect(btn.style.getPropertyValue("color")).toBe("");
  });

  it("is blue, white and enabled when updates wait", () => {
    HK.renderState(btn, 3);
    expect(btn.textContent).toBe("Update All (3)");
    expect(btn.title).toBe("Start all 3 waiting updates now");
    expect(btn.disabled).toBe(false);
    expect(btn.style.opacity).toBe("1");
    expect(btn.style.getPropertyValue("background")).toContain("linear-gradient");
    expect(btn.style.getPropertyPriority("background")).toBe("important");
    expect(btn.style.getPropertyValue("color")).toBe("rgb(255, 255, 255)");
    expect(btn.style.getPropertyPriority("color")).toBe("important");
  });

  it("goes back to grey when the count drops to zero", () => {
    HK.renderState(btn, 2);
    HK.renderState(btn, 0);
    expect(btn.style.getPropertyValue("background")).toBe("");
    expect(btn.style.getPropertyValue("color")).toBe("");
    expect(btn.disabled).toBe(true);
  });

  it("leaves a busy button alone", () => {
    btn.textContent = "Started 2 updates";
    btn.dataset.busy = "1";
    HK.renderState(btn, 5);
    expect(btn.textContent).toBe("Started 2 updates");
  });
});

describe("startAll", () => {
  it("starts each update on this computer and counts them", () => {
    const d = fakeDownloads();
    expect(HK.startAll(d.api, [10, 20])).toBe(2);
    expect(d.calls.resume).toEqual([[10, "0"], [20, "0"]]);
    expect(HK.startAll(d.api, [])).toBe(0);
  });
});

describe("ensureButton", () => {
  function state(win) {
    return { win, doc: win.document, downloads: fakeDownloads().api, heading: "Up Next", pending: [] };
  }

  it("does nothing off the Downloads page", () => {
    const win = page("<p>Library</p>");
    expect(HK.ensureButton(state(win))).toBe("absent");
    expect(win.document.getElementById(HK.ROW_ID)).toBeNull();
  });

  it("adds the button right above Up Next, styled like Steam's buttons", () => {
    const win = page();
    expect(HK.ensureButton(state(win))).toBe("added");
    const row = win.document.getElementById(HK.ROW_ID);
    expect(row.nextElementSibling.id).toBe("upnext");
    expect(row.style.justifyContent).toBe("flex-end");
    const btn = row.firstChild;
    expect(btn.tagName).toBe("BUTTON");
    expect(btn.type).toBe("button");
    expect(btn.className).toBe("DialogButton _DialogLayout Secondary Focusable");
    expect(btn.style.width).toBe("auto");
    expect(btn.style.padding).toBe("6px 12px");
    expect(btn.style.lineHeight).toBe("18px");
    expect(btn.style.fontSize).toBe("14px");
    expect(btn.style.height).toBe("auto");
    expect(btn.style.minHeight).toBe("0px");
    expect(btn.textContent).toBe("Update All");
  });

  it("is a no-op when the button is already in place", () => {
    const win = page();
    const s = state(win);
    HK.ensureButton(s);
    const row = win.document.getElementById(HK.ROW_ID);
    expect(HK.ensureButton(s)).toBe("present");
    expect(win.document.getElementById(HK.ROW_ID)).toBe(row);
  });

  it("moves a misplaced button back above Up Next", () => {
    const win = page();
    const s = state(win);
    HK.ensureButton(s);
    win.document.body.appendChild(win.document.getElementById(HK.ROW_ID));
    expect(HK.ensureButton(s)).toBe("added");
    expect(win.document.querySelectorAll(`#${HK.ROW_ID}`)).toHaveLength(1);
    expect(win.document.getElementById(HK.ROW_ID).nextElementSibling.id).toBe("upnext");
  });

  it("shows the waiting count when it is added", () => {
    const win = page();
    const s = state(win);
    s.pending = [1, 2];
    HK.ensureButton(s);
    expect(button(win).textContent).toBe("Update All (2)");
  });
});

describe("install", () => {
  afterEach(() => vi.useRealTimers());

  it("adds the button and reports success", () => {
    const { win } = steamWindow();
    expect(HK.install(win, "v1")).toBe("injected");
    expect(button(win).textContent).toBe("Update All");
    expect(win.__hkUpdateAll.v).toBe("v1");
  });

  it("is a no-op for the same version", () => {
    const { win } = steamWindow();
    HK.install(win, "v1");
    const before = win.__hkUpdateAll;
    expect(HK.install(win, "v1")).toBe("already");
    expect(win.__hkUpdateAll).toBe(before);
  });

  it("replaces an older version cleanly", () => {
    const { win, downloads } = steamWindow();
    HK.install(win, "v1");
    expect(HK.install(win, "v2")).toBe("injected");
    expect(downloads.calls.unregister).toBe(1);
    expect(win.document.querySelectorAll(`#${HK.ROW_ID}`)).toHaveLength(1);
    expect(win.__hkUpdateAll.v).toBe("v2");
  });

  it("survives an older copy whose cleanup fails or is missing", () => {
    const { win } = steamWindow();
    win.__hkUpdateAll = { v: "old", cleanup: () => { throw new Error("boom"); } };
    expect(HK.install(win, "v2")).toBe("injected");
    const { win: win2 } = steamWindow();
    win2.__hkUpdateAll = { v: "old" };
    expect(HK.install(win2, "v2")).toBe("injected");
  });

  it("removes a leftover button from an older copy", () => {
    const { win } = steamWindow();
    const stale = win.document.createElement("div");
    stale.id = HK.ROW_ID;
    win.document.body.appendChild(stale);
    HK.install(win, "v1");
    expect(win.document.querySelectorAll(`#${HK.ROW_ID}`)).toHaveLength(1);
    expect(win.document.getElementById(HK.ROW_ID)).not.toBe(stale);
  });

  it("removes a leftover button even when Steam's download controls are missing", () => {
    const win = page();
    const stale = win.document.createElement("div");
    stale.id = HK.ROW_ID;
    win.document.body.appendChild(stale);
    Object.defineProperty(win, "opener", { value: {} });
    expect(HK.install(win, "v1")).toBe("no-api");
    expect(win.document.getElementById(HK.ROW_ID)).toBeNull();
  });

  it("does nothing when Steam's download controls are missing", () => {
    const cases = [
      {},
      { SteamClient: {} },
      { SteamClient: { Downloads: { RegisterForDownloadItems: () => ({}) } } },
      { SteamClient: { Downloads: { ResumeAppUpdate: () => {} } } },
    ];
    for (const opener of cases) {
      const win = page();
      Object.defineProperty(win, "opener", { value: opener });
      expect(HK.install(win, "v1")).toBe("no-api");
      expect(win.__hkUpdateAll).toBeUndefined();
      expect(win.document.getElementById(HK.ROW_ID)).toBeNull();
    }
  });

  it("uses the window's own SteamClient when there is no opener", () => {
    const win = page();
    const downloads = fakeDownloads();
    win.SteamClient = { Downloads: downloads.api };
    win.requestAnimationFrame = (cb) => cb();
    expect(HK.install(win, "v1")).toBe("injected");
    downloads.push([local([{ appid: 7 }])]);
    expect(button(win).textContent).toBe("Update All (1)");
  });

  it("uses the window's own SteamClient when the opener has none", () => {
    const win = page();
    const downloads = fakeDownloads();
    Object.defineProperty(win, "opener", { value: {} });
    win.SteamClient = { Downloads: downloads.api };
    win.requestAnimationFrame = (cb) => cb();
    expect(HK.install(win, "v1")).toBe("injected");
  });

  it("cleans up off the Downloads page, where there is no button", () => {
    const { win, downloads } = steamWindow({ html: "<p>Library</p>" });
    HK.install(win, "v1");
    expect(() => win.__hkUpdateAll.cleanup()).not.toThrow();
    expect(downloads.calls.unregister).toBe(1);
  });

  it("finds a translated Up Next heading", () => {
    const html = DOWNLOADS_PAGE.replace("Up Next", "À suivre");
    const { win } = steamWindow({ html, localize: () => "À suivre" });
    HK.install(win, "v1");
    expect(win.document.getElementById(HK.ROW_ID).nextElementSibling.id).toBe("upnext");
  });

  it("follows Steam's download list", () => {
    const { win, downloads } = steamWindow();
    HK.install(win, "v1");
    downloads.push([local([{ appid: 1 }, { appid: 2 }])]);
    expect(button(win).textContent).toBe("Update All (2)");
    downloads.push([local([])]);
    expect(button(win).textContent).toBe("Update All");
  });

  it("ignores download-list updates while off the Downloads page", () => {
    const { win, downloads } = steamWindow({ html: "<p>Library</p>" });
    HK.install(win, "v1");
    expect(() => downloads.push([local([{ appid: 1 }])])).not.toThrow();
    expect(button(win)).toBeNull();
  });

  it("starts every waiting update on click, then shows the count again", () => {
    vi.useFakeTimers();
    const { win, downloads } = steamWindow();
    HK.install(win, "v1");
    downloads.push([local([{ appid: 11 }, { appid: 12 }])]);
    const btn = button(win);
    btn.disabled = false;
    btn.click();
    expect(downloads.calls.resume).toEqual([[11, "0"], [12, "0"]]);
    expect(btn.textContent).toBe("Started 2 updates");
    expect(btn.disabled).toBe(true);
    downloads.push([local([{ appid: 13 }])]);
    expect(btn.textContent).toBe("Started 2 updates");
    vi.advanceTimersByTime(2499);
    expect(btn.textContent).toBe("Started 2 updates");
    vi.advanceTimersByTime(1);
    expect(btn.dataset.busy).toBeUndefined();
    expect(btn.textContent).toBe("Update All (1)");
  });

  it("does nothing on click when nothing is waiting", () => {
    const { win, downloads } = steamWindow();
    HK.install(win, "v1");
    const btn = button(win);
    btn.disabled = false;
    btn.click();
    expect(downloads.calls.resume).toEqual([]);
    expect(btn.textContent).toBe("Update All");
  });

  it("puts the button back when Steam re-renders the page", async () => {
    const { win } = steamWindow({ html: "<p>Library</p>" });
    HK.install(win, "v1");
    win.document.body.innerHTML = DOWNLOADS_PAGE;
    await flush();
    expect(win.document.getElementById(HK.ROW_ID).nextElementSibling.id).toBe("upnext");
    win.document.getElementById(HK.ROW_ID).remove();
    await flush();
    expect(win.document.getElementById(HK.ROW_ID)).not.toBeNull();
  });

  it("checks at most once per animation frame", async () => {
    const { win } = steamWindow({ html: "<p>Library</p>" });
    const frames = [];
    win.requestAnimationFrame = (cb) => frames.push(cb);
    HK.install(win, "v1");
    win.document.body.appendChild(win.document.createElement("div"));
    await flush();
    win.document.body.appendChild(win.document.createElement("div"));
    await flush();
    expect(frames).toHaveLength(1);
    win.document.body.innerHTML = DOWNLOADS_PAGE;
    frames.shift()();
    expect(win.document.getElementById(HK.ROW_ID)).not.toBeNull();
    win.document.body.appendChild(win.document.createElement("div"));
    await flush();
    expect(frames).toHaveLength(1);
  });

  it("cleans up completely, including when the window closes", async () => {
    const { win, downloads } = steamWindow();
    HK.install(win, "v1");
    win.__hkUpdateAll.cleanup();
    expect(downloads.calls.unregister).toBe(1);
    expect(win.document.getElementById(HK.ROW_ID)).toBeNull();
    win.document.body.innerHTML = DOWNLOADS_PAGE;
    await flush();
    expect(win.document.getElementById(HK.ROW_ID)).toBeNull();

    const other = steamWindow();
    HK.install(other.win, "v1");
    other.win.dispatchEvent(new other.win.Event("unload"));
    expect(other.downloads.calls.unregister).toBe(1);
  });

  it("copes with a download-list handle that can't unregister", () => {
    const { win, downloads } = steamWindow();
    downloads.api.RegisterForDownloadItems = () => undefined;
    HK.install(win, "v1");
    expect(() => win.__hkUpdateAll.cleanup()).not.toThrow();
    const other = steamWindow();
    other.downloads.api.RegisterForDownloadItems = () => ({});
    HK.install(other.win, "v1");
    expect(() => other.win.__hkUpdateAll.cleanup()).not.toThrow();
  });
});
