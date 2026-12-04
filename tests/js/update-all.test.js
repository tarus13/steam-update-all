// Unit tests for button/update-all.js, run against a fake Steam window (jsdom) and a fake of
// Steam's downloads store. Nothing here talks to the real Steam client.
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

const windows = [];
function page(html = DOWNLOADS_PAGE) {
  const win = new JSDOM(`<!DOCTYPE html><body>${html}</body>`).window;
  windows.push(win);
  return win;
}
// The button starts a refresh timer in each window; close them so the test run can finish.
afterEach(() => {
  while (windows.length) windows.pop().close();
});

/** A fake of Steam's downloadsStore: a list per device, a callback list like Steam's. */
function fakeStore(transfers = [], viewing = "0") {
  const subs = [];
  const store = {
    transfers,
    viewing,
    unregistered: 0,
    get AllTransfers() {
      return this.transfers;
    },
    get CurrentViewingRemoteClientID() {
      return this.viewing;
    },
    RegisterForDownloadItemsUpdate(cb) {
      subs.push(cb);
      cb(true);
      return {
        Unregister: () => {
          store.unregistered += 1;
          subs.splice(subs.indexOf(cb), 1);
        },
      };
    },
    /** Like Steam's Dispatch: calls every subscriber in turn. */
    set(list) {
      this.transfers = list;
      for (const cb of [...subs]) cb(true);
    },
    get subscribers() {
      return subs.length;
    },
  };
  return store;
}

function fakeDownloads() {
  const calls = [];
  return { calls, api: { ResumeAppUpdate: (id, client) => calls.push([id, client]) } };
}

/** A Steam main window: page + SteamClient and downloadsStore on its opener (like the real client). */
function steamWindow({ html, localize, store = fakeStore() } = {}) {
  const win = page(html);
  const downloads = fakeDownloads();
  const opener = { SteamClient: { Downloads: downloads.api }, downloadsStore: store };
  if (localize) opener.LocalizationManager = { LocalizeString: localize };
  Object.defineProperty(win, "opener", { value: opener, configurable: true });
  win.requestAnimationFrame = (cb) => cb();
  return { win, downloads, store };
}

const waiting = (...ids) => ids.map((appid) => ({ appid, completed: false, active: false }));
const flush = () => new Promise((r) => setTimeout(r, 0));
const button = (win) => win.document.querySelector(`#${HK.ROW_ID} button`);

describe("waitingAppIds", () => {
  it("returns nothing for missing or malformed input", () => {
    expect(HK.waitingAppIds(undefined)).toEqual([]);
    expect(HK.waitingAppIds(null)).toEqual([]);
    expect(HK.waitingAppIds({})).toEqual([]);
    expect(HK.waitingAppIds([null, undefined])).toEqual([]);
  });

  it("keeps items that are neither finished nor downloading, in order", () => {
    const list = [
      { appid: 1, completed: false, active: false },
      { appid: 2, completed: true, active: false },
      { appid: 3, completed: false, active: true },
      { appid: 4 },
    ];
    expect(HK.waitingAppIds(list)).toEqual([1, 4]);
  });
});

describe("readStore", () => {
  it("reads the waiting updates and the shown device", () => {
    expect(HK.readStore(fakeStore(waiting(5, 6), "123"))).toEqual({ ids: [5, 6], client: "123" });
    expect(HK.readStore(fakeStore(waiting(5), 0))).toEqual({ ids: [5], client: "0" });
  });

  it("falls back to this computer when the device is unknown", () => {
    expect(HK.readStore({ AllTransfers: [] }).client).toBe("0");
    expect(HK.readStore({ AllTransfers: [], CurrentViewingRemoteClientID: null }).client).toBe("0");
  });

  it("treats a store that throws as empty", () => {
    const broken = {
      get AllTransfers() {
        throw new Error("x");
      },
    };
    expect(HK.readStore(broken)).toEqual({ ids: [], client: "0" });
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

  it("doesn't rewrite the label when it hasn't changed", () => {
    HK.renderState(btn, 2);
    const node = btn.firstChild;
    HK.renderState(btn, 2);
    expect(btn.firstChild).toBe(node);
    HK.renderState(btn, 3);
    expect(btn.firstChild).not.toBe(node);
  });

  it("leaves a busy button alone", () => {
    btn.textContent = "Started 2 updates";
    btn.dataset.busy = "1";
    HK.renderState(btn, 5);
    expect(btn.textContent).toBe("Started 2 updates");
  });
});

describe("startAll", () => {
  it("starts each update on the given device and counts them", () => {
    const d = fakeDownloads();
    expect(HK.startAll(d.api, [10, 20], "0")).toBe(2);
    expect(HK.startAll(d.api, [30], "77")).toBe(1);
    expect(d.calls).toEqual([[10, "0"], [20, "0"], [30, "77"]]);
    expect(HK.startAll(d.api, [], "0")).toBe(0);
  });
});

describe("guarded", () => {
  it("runs the function and never lets an error out", () => {
    const fn = vi.fn();
    HK.guarded(fn)();
    expect(fn).toHaveBeenCalledOnce();
    expect(() => HK.guarded(() => { throw new Error("x"); })()).not.toThrow();
  });
});

describe("ensureButton", () => {
  function state(win, store = fakeStore()) {
    return { win, doc: win.document, downloads: fakeDownloads().api, store, heading: "Up Next" };
  }

  it("does nothing off the Downloads page", () => {
    const win = page("<p>Library</p>");
    expect(HK.ensureButton(state(win))).toBe("absent");
    expect(win.document.getElementById(HK.ROW_ID)).toBeNull();
  });

  it("adds the button right above Up Next, sized like Steam's This Device box", () => {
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

  it("keeps the button in place and refreshes its count", () => {
    const win = page();
    const s = state(win);
    HK.ensureButton(s);
    const row = win.document.getElementById(HK.ROW_ID);
    s.store.transfers = waiting(1, 2);
    expect(HK.ensureButton(s)).toBe("present");
    expect(win.document.getElementById(HK.ROW_ID)).toBe(row);
    expect(button(win).textContent).toBe("Update All (2)");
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
    HK.ensureButton(state(win, fakeStore(waiting(1, 2))));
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

  it("counts what Steam's store already lists, right away", () => {
    const { win } = steamWindow({ store: fakeStore(waiting(1, 2, 3)) });
    HK.install(win, "v1");
    expect(button(win).textContent).toBe("Update All (3)");
  });

  it("is a no-op for the same version", () => {
    const { win, store } = steamWindow();
    HK.install(win, "v1");
    const before = win.__hkUpdateAll;
    expect(HK.install(win, "v1")).toBe("already");
    expect(win.__hkUpdateAll).toBe(before);
    expect(store.subscribers).toBe(1);
  });

  it("replaces an older version cleanly", () => {
    const { win, store } = steamWindow();
    HK.install(win, "v1");
    expect(HK.install(win, "v2")).toBe("injected");
    expect(store.unregistered).toBe(1);
    expect(store.subscribers).toBe(1);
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

  it("removes a leftover button even when Steam's controls are missing", () => {
    const win = page();
    const stale = win.document.createElement("div");
    stale.id = HK.ROW_ID;
    win.document.body.appendChild(stale);
    Object.defineProperty(win, "opener", { value: {} });
    expect(HK.install(win, "v1")).toBe("no-api");
    expect(win.document.getElementById(HK.ROW_ID)).toBeNull();
  });

  it("does nothing when Steam's controls or store are missing", () => {
    const resume = { ResumeAppUpdate: () => {} };
    const cases = [
      {},
      { SteamClient: {} },
      { SteamClient: { Downloads: {} }, downloadsStore: fakeStore() },
      { SteamClient: { Downloads: resume } },
      { SteamClient: { Downloads: resume }, downloadsStore: {} },
    ];
    for (const opener of cases) {
      const win = page();
      Object.defineProperty(win, "opener", { value: opener });
      expect(HK.install(win, "v1")).toBe("no-api");
      expect(win.__hkUpdateAll).toBeUndefined();
      expect(win.document.getElementById(HK.ROW_ID)).toBeNull();
    }
  });

  it("uses the window's own Steam objects when there is no opener, or it has none", () => {
    for (const opener of [undefined, {}]) {
      const win = page();
      if (opener) Object.defineProperty(win, "opener", { value: opener });
      win.SteamClient = { Downloads: fakeDownloads().api };
      win.downloadsStore = fakeStore(waiting(7));
      win.requestAnimationFrame = (cb) => cb();
      expect(HK.install(win, "v1")).toBe("injected");
      expect(button(win).textContent).toBe("Update All (1)");
    }
  });

  it("finds a translated Up Next heading", () => {
    const html = DOWNLOADS_PAGE.replace("Up Next", "À suivre");
    const { win } = steamWindow({ html, localize: () => "À suivre" });
    HK.install(win, "v1");
    expect(win.document.getElementById(HK.ROW_ID).nextElementSibling.id).toBe("upnext");
  });

  it("follows Steam's store as it changes", () => {
    const { win, store } = steamWindow();
    HK.install(win, "v1");
    store.set(waiting(1, 2));
    expect(button(win).textContent).toBe("Update All (2)");
    store.set([]);
    expect(button(win).textContent).toBe("Update All");
  });

  it("never breaks Steam's own listeners, even when the button fails", () => {
    const { win, store } = steamWindow();
    HK.install(win, "v1");
    const steamsOwn = vi.fn();
    store.RegisterForDownloadItemsUpdate(steamsOwn);
    steamsOwn.mockClear();
    win.document.querySelector = () => {
      throw new Error("page broke");
    };
    expect(() => store.set(waiting(1))).not.toThrow();
    expect(steamsOwn).toHaveBeenCalledOnce();
  });

  it("refreshes on a timer too, in case a change notice is missed", () => {
    vi.useFakeTimers();
    const store = fakeStore();
    store.RegisterForDownloadItemsUpdate = undefined; // no notices at all
    const { win } = steamWindow({ store });
    win.setInterval = setInterval;
    win.clearInterval = clearInterval;
    expect(HK.install(win, "v1")).toBe("injected");
    store.transfers = waiting(9);
    vi.advanceTimersByTime(HK.REFRESH_MS - 1);
    expect(button(win).textContent).toBe("Update All");
    vi.advanceTimersByTime(1);
    expect(button(win).textContent).toBe("Update All (1)");
    expect(HK.REFRESH_MS).toBe(2000);
  });

  it("ignores store changes while off the Downloads page", () => {
    const { win, store } = steamWindow({ html: "<p>Library</p>" });
    HK.install(win, "v1");
    expect(() => store.set(waiting(1))).not.toThrow();
    expect(button(win)).toBeNull();
  });

  it("starts every waiting update on click, on the shown device, then shows the count again", () => {
    vi.useFakeTimers();
    const store = fakeStore(waiting(11, 12), "4242");
    const { win, downloads } = steamWindow({ store });
    win.setTimeout = setTimeout;
    HK.install(win, "v1");
    const btn = button(win);
    btn.click();
    expect(downloads.calls).toEqual([[11, "4242"], [12, "4242"]]);
    expect(btn.textContent).toBe("Started 2 updates");
    expect(btn.disabled).toBe(true);
    store.set(waiting(13));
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
    expect(downloads.calls).toEqual([]);
    expect(btn.textContent).toBe("Update All");
  });

  it("doesn't react to its own label changing (no endless re-checking)", async () => {
    const { win, store } = steamWindow();
    const frames = [];
    win.requestAnimationFrame = (cb) => frames.push(cb);
    HK.install(win, "v1");
    await flush();
    // Inserting the button is one page change: one check, which finds it in place.
    while (frames.length) frames.shift()();
    await flush();
    expect(frames).toHaveLength(0);
    store.set(waiting(1, 2));
    await flush();
    expect(button(win).textContent).toBe("Update All (2)");
    expect(frames).toHaveLength(0);
    win.document.body.appendChild(win.document.createElement("div"));
    await flush();
    expect(frames).toHaveLength(1);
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

  it("checks at most once per animation frame, and survives a failing check", async () => {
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
    const realGet = win.document.getElementById.bind(win.document);
    win.document.getElementById = () => {
      throw new Error("x");
    };
    expect(() => frames.shift()()).not.toThrow();
    win.document.getElementById = realGet;
    win.document.body.appendChild(win.document.createElement("div"));
    await flush();
    expect(frames).toHaveLength(1);
  });

  it("cleans up completely, including when the window closes", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const { win, store } = steamWindow();
    win.setInterval = setInterval;
    win.clearInterval = clearInterval;
    HK.install(win, "v1");
    expect(vi.getTimerCount()).toBe(1);
    win.__hkUpdateAll.cleanup();
    expect(vi.getTimerCount()).toBe(0);
    expect(store.unregistered).toBe(1);
    expect(store.subscribers).toBe(0);
    expect(win.document.getElementById(HK.ROW_ID)).toBeNull();
    vi.useRealTimers();
    win.document.body.innerHTML = DOWNLOADS_PAGE;
    await flush();
    expect(win.document.getElementById(HK.ROW_ID)).toBeNull();

    const other = steamWindow();
    HK.install(other.win, "v1");
    other.win.dispatchEvent(new other.win.Event("unload"));
    expect(other.store.unregistered).toBe(1);
  });

  it("copes with a subscription that can't be cancelled", () => {
    for (const handle of [undefined, {}]) {
      const store = fakeStore();
      store.RegisterForDownloadItemsUpdate = () => handle;
      const { win } = steamWindow({ store });
      HK.install(win, "v1");
      expect(() => win.__hkUpdateAll.cleanup()).not.toThrow();
    }
  });

  it("cleans up off the Downloads page, where there is no button", () => {
    const { win, store } = steamWindow({ html: "<p>Library</p>" });
    HK.install(win, "v1");
    expect(() => win.__hkUpdateAll.cleanup()).not.toThrow();
    expect(store.unregistered).toBe(1);
  });
});
