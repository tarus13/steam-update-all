// Unit tests for button/native.js (the Big Picture button), against a fake of Steam's
// interface internals: DOM pages with React fibers attached, a fake Component class, a fake
// section wrapper and a fake downloads store. Nothing here talks to the real Steam client.
import { createRequire } from "node:module";
import { JSDOM } from "jsdom";
import { afterEach, describe, expect, it, vi } from "vitest";

const require = createRequire(import.meta.url);
const N = require("../../button/native.js");

const FORWARD_REF = Symbol.for("react.forward_ref");
const FRAGMENT = Symbol.for("react.fragment");
const ELEMENT = Symbol.for("react.element");
const FIBER = "__reactFiber$test";

// ---- fakes ------------------------------------------------------------------------------

class FakeComponent {
  constructor(props) {
    this.props = props || {};
    this.updates = 0;
  }
  forceUpdate() {
    this.updates += 1;
  }
}

class Section extends FakeComponent {}

const SAMPLE = { $$typeof: ELEMENT, type: "span", key: null, ref: null, props: {}, _owner: null };
const DialogButton = { $$typeof: FORWARD_REF, render: () => null, name: "DialogButton" };
const Inner = { $$typeof: FORWARD_REF, render: () => null, name: "Inner" };

function fakeStore(transfers = [], viewing = "0") {
  const subs = [];
  return {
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
      return { Unregister: () => (this.unregistered += 1) };
    },
    notify() {
      for (const cb of subs) cb(true);
    },
  };
}

const waiting = (...ids) => ids.map((appid) => ({ appid, completed: false, active: false }));

/** A Downloads page: "Up Next" and "Completed" sections with Steam-like fibers attached. */
function downloadsPage({ heading = "Up Next", clearAll = true, headerClass = "hdrCls", wrapper } = {}) {
  const dom = new JSDOM(`<!DOCTYPE html><body><div id="list">
    <div class="Panel" id="upnext"><h3 id="h-up"><div><span>${heading} </span><span>(0)</span></div></h3></div>
    <div class="Panel" id="done"><h3 id="h-done"><div><span>Completed </span></div>${
      clearAll ? `<button id="clear" class="DialogButton _DialogLayout Secondary ${headerClass} Focusable">Clear All</button>` : ""
    }</h3></div></div></body>`);
  const doc = dom.window.document;
  const W = wrapper || { $$typeof: FORWARD_REF, render: vi.fn(() => ({ $$typeof: ELEMENT, type: "section", key: null, props: {} })) };
  const wrapperFiber = { type: W, memoizedProps: { eSection: 1 }, return: null };
  const section = new Section({ eSection: 1 });
  const sectionFiber = {
    type: Section,
    memoizedProps: { eSection: 1 },
    stateNode: section,
    return: wrapperFiber,
    child: { type: "div", memoizedProps: { children: ["text", SAMPLE] }, child: null },
  };
  const headerFiber = { type: function Header() {}, memoizedProps: { count: 0 }, return: sectionFiber };
  doc.getElementById("h-up")[FIBER] = { type: "h3", memoizedProps: {}, return: headerFiber };
  if (clearAll) {
    const h3Host = { type: "h3", memoizedProps: {}, return: null };
    const outer = { type: DialogButton, memoizedProps: { children: "Clear All", onClick() {} }, return: h3Host };
    const inner = { type: Inner, memoizedProps: {}, return: outer };
    doc.getElementById("clear")[FIBER] = { type: "button", memoizedProps: {}, return: inner };
  }
  return { dom, doc, W, section, sectionFiber };
}

/** Steam's background context: SteamClient, downloadsStore, popups, timers. */
function sharedContext({ pages = [], store = fakeStore(), localize } = {}) {
  const calls = [];
  const win = {
    SteamClient: { Downloads: { ResumeAppUpdate: (id, client) => calls.push([id, client]) } },
    downloadsStore: store,
    g_PopupManager: {
      GetPopups: () => pages.map((p) => ({ window: p ? { document: p.doc } : null }))[Symbol.iterator](),
    },
    setInterval,
    clearInterval,
    setTimeout,
    clearTimeout,
  };
  if (localize) win.LocalizationManager = { LocalizeString: localize };
  return { win, calls, store };
}

afterEach(() => vi.useRealTimers());

// ---- the download list ------------------------------------------------------------------

describe("download list", () => {
  it("counts waiting updates and reads the shown device", () => {
    expect(N.waitingAppIds(undefined)).toEqual([]);
    expect(N.waitingAppIds({})).toEqual([]);
    expect(N.waitingAppIds([null, { appid: 1 }, { appid: 2, completed: true }, { appid: 3, active: true }])).toEqual([1]);
    expect(N.readStore(fakeStore(waiting(5), "9"))).toEqual({ ids: [5], client: "9" });
    expect(N.readStore(fakeStore(waiting(5), 0)).client).toBe("0");
    expect(N.readStore({ AllTransfers: [] }).client).toBe("0");
    expect(N.readStore({ AllTransfers: [], CurrentViewingRemoteClientID: null }).client).toBe("0");
    const broken = { get AllTransfers() { throw new Error("x"); } };
    expect(N.readStore(broken)).toEqual({ ids: [], client: "0" });
  });

  it("starts updates and words the labels", () => {
    const calls = [];
    expect(N.startAll({ ResumeAppUpdate: (i, c) => calls.push([i, c]) }, [1, 2], "7")).toBe(2);
    expect(calls).toEqual([[1, "7"], [2, "7"]]);
    expect(N.label(0)).toBe("Update All");
    expect(N.label(3)).toBe("Update All (3)");
    expect(N.startedLabel(1)).toBe("Started 1 update");
    expect(N.startedLabel(2)).toBe("Started 2 updates");
  });

  it("finds the Up Next heading in the user's language", () => {
    expect(N.upNextHeading({ LocalizeString: (t) => (t === "#Downloads_Section_Current" ? "À suivre" : t) })).toBe("À suivre");
    for (const bad of [undefined, { LocalizeString: () => { throw new Error(); } }, { LocalizeString: (t) => t }, { LocalizeString: () => "" }, { LocalizeString: () => 3 }]) {
      expect(N.upNextHeading(bad)).toBe("Up Next");
    }
  });

  it("never lets errors out, and can fall back", () => {
    const ok = N.guarded(function (a) { return [this && this.x, a]; });
    expect(ok.call({ x: 1 }, 2)).toEqual([1, 2]);
    expect(N.guarded(() => { throw new Error(); })()).toBeUndefined();
    expect(N.guarded(() => { throw new Error(); }, (a) => `fallback ${a}`)("b")).toBe("fallback b");
    expect(N.guarded(() => { throw new Error(); }, "not a function")()).toBeUndefined();
  });
});

// ---- reading Steam's interface structure --------------------------------------------------

describe("interface structure", () => {
  it("finds a node's fiber", () => {
    const node = { [FIBER]: "f", other: 1 };
    expect(N.fiberOf(node)).toBe("f");
    expect(N.fiberOf({ a: 1 })).toBeNull();
    expect(N.fiberOf(null)).toBeNull();
  });

  it("finds the section above a fiber, within reach", () => {
    const section = { memoizedProps: { eSection: 4 }, stateNode: {} };
    const leaf = { memoizedProps: {}, return: { memoizedProps: null, return: { memoizedProps: "text", return: section } } };
    expect(N.sectionFiber(leaf)).toBe(section);
    expect(N.sectionFiber({ memoizedProps: { eSection: 1 }, stateNode: null, return: null })).toBeNull();
    const other = { memoizedProps: { count: 1 }, stateNode: {}, return: section };
    expect(N.sectionFiber(other)).toBe(section);
    expect(N.sectionFiber({ memoizedProps: null, stateNode: {}, return: section })).toBe(section);
    expect(N.sectionFiber(null)).toBeNull();
    // 40 levels is the limit.
    let deep = section;
    for (let i = 0; i < 39; i += 1) deep = { memoizedProps: {}, return: deep };
    expect(N.sectionFiber(deep)).toBe(section);
    expect(N.sectionFiber({ memoizedProps: {}, return: deep })).toBeNull();
  });

  it("finds Steam's DialogButton above a <button>", () => {
    const { doc } = downloadsPage();
    expect(N.buttonTypeFrom(doc.getElementById("clear"))).toBe(DialogButton);
    expect(N.buttonTypeFrom(doc.createElement("button"))).toBeNull();
    const bare = doc.createElement("button");
    bare[FIBER] = { type: "button", return: { type: "div", return: null } };
    expect(N.buttonTypeFrom(bare)).toBeNull();
    const fnOnly = doc.createElement("button");
    fnOnly[FIBER] = { type: "button", return: { type: function F() {}, return: null } };
    expect(N.buttonTypeFrom(fnOnly)).toBeNull();
    // Stops at the first plain element: the heading component above <h3> is not the button.
    const Heading = { $$typeof: FORWARD_REF, name: "Heading" };
    const above = doc.createElement("button");
    above[FIBER] = {
      type: "button",
      return: { type: DialogButton, return: { type: "h3", return: { type: Heading, return: null } } },
    };
    expect(N.buttonTypeFrom(above)).toBe(DialogButton);
  });

  it("picks the most common button type", () => {
    const { doc } = downloadsPage();
    const make = (type) => {
      const b = doc.createElement("button");
      b[FIBER] = { type: "button", return: { type, return: { type: "div" } } };
      return b;
    };
    const Other = { $$typeof: FORWARD_REF };
    expect(N.commonButtonType([make(Other), make(DialogButton), make(DialogButton), doc.createElement("button")])).toBe(DialogButton);
    expect(N.commonButtonType([make(Other)])).toBe(Other);
    const plain = () => doc.createElement("button");
    expect(N.commonButtonType([plain(), plain(), make(DialogButton)])).toBe(DialogButton);
    expect(N.commonButtonType([make(Other), make(DialogButton)])).toBe(Other);
    expect(N.commonButtonType([])).toBeNull();
  });

  it("finds an element to copy the format from", () => {
    expect(N.sampleElement({ memoizedProps: { children: SAMPLE } })).toBe(SAMPLE);
    expect(N.sampleElement({ memoizedProps: { children: [null, "x", SAMPLE] } })).toBe(SAMPLE);
    expect(N.sampleElement({ memoizedProps: {}, child: { memoizedProps: { children: [SAMPLE] } } })).toBe(SAMPLE);
    expect(N.sampleElement({ memoizedProps: { children: [{ notAnElement: 1 }] }, child: null })).toBeNull();
    expect(N.sampleElement(null)).toBeNull();
    const fn = Object.assign(() => {}, { $$typeof: ELEMENT });
    expect(N.sampleElement({ memoizedProps: { children: [fn] }, child: null })).toBeNull();
    let deep = { memoizedProps: { children: SAMPLE }, child: null };
    for (let i = 0; i < 39; i += 1) deep = { memoizedProps: {}, child: deep };
    expect(N.sampleElement(deep)).toBe(SAMPLE);
    expect(N.sampleElement({ memoizedProps: {}, child: deep })).toBeNull();
  });

  it("collects everything from a Downloads page", () => {
    const { doc, W } = downloadsPage();
    const parts = N.findParts(doc, "Up Next");
    expect(parts.wrapper).toBe(W);
    expect(parts.Button).toBe(DialogButton);
    expect(parts.Component).toBe(FakeComponent);
    expect(parts.sample).toBe(SAMPLE);
    expect(parts.section.stateNode).toBeInstanceOf(Section);
    expect(parts.doc).toBe(doc);
    expect(parts.headerClass).toBe("hdrCls");
    expect(N.findParts(doc, "  up next ").wrapper).toBe(W);
    expect(N.findParts(doc, "Up").wrapper).toBe(W);
    const padded = downloadsPage({ heading: "   Up Next" });
    expect(N.findParts(padded.doc, "Up Next").wrapper).toBe(padded.W);
  });

  it("gives up when any part is missing", () => {
    expect(N.findParts(downloadsPage().doc, "Nope")).toBeNull();
    expect(N.findParts(downloadsPage({ clearAll: false }).doc, "Up Next")).toBeNull();
    expect(N.findParts(downloadsPage({ wrapper: { $$typeof: Symbol.for("react.memo"), render() {} } }).doc, "Up Next")).toBeNull();
    expect(N.findParts(downloadsPage({ wrapper: { $$typeof: FORWARD_REF, render: "no" } }).doc, "Up Next")).toBeNull();
    const noParent = downloadsPage();
    noParent.sectionFiber.return = null;
    expect(N.findParts(noParent.doc, "Up Next")).toBeNull();
    const noTypeParent = downloadsPage();
    noTypeParent.sectionFiber.return = { type: null };
    expect(N.findParts(noTypeParent.doc, "Up Next")).toBeNull();
    const noSample = downloadsPage();
    noSample.sectionFiber.child = null;
    noSample.sectionFiber.memoizedProps = { eSection: 1 };
    expect(N.findParts(noSample.doc, "Up Next")).toBeNull();
    for (const parent of [null, function Plain() {}, { prototype: null }]) {
      const p = downloadsPage();
      const Odd = function Odd() {};
      Object.setPrototypeOf(Odd, parent || Object.prototype);
      p.sectionFiber.type = parent === null ? Object.setPrototypeOf(function X() {}, null) : Odd;
      expect(N.findParts(p.doc, "Up Next")).toBeNull();
    }
    const headingWithoutSpan = new JSDOM("<h3>Up Next</h3>").window.document;
    expect(N.findParts(headingWithoutSpan, "Up Next")).toBeNull();
  });

  it("borrows the class Steam gives heading buttons", () => {
    expect(N.headerButtonClass(downloadsPage().doc)).toBe("hdrCls");
    expect(N.headerButtonClass(downloadsPage({ clearAll: false }).doc)).toBeNull();
    for (const shared of ["gpfocus", "Primary", "Disabled", "gpfocuswithin"]) {
      expect(N.headerButtonClass(downloadsPage({ headerClass: shared }).doc)).toBeNull();
    }
  });

  it("makes elements in Steam's format", () => {
    const el = N.elementMaker({ ...SAMPLE, _owner: "o", ref: "r" });
    expect(el("div", { a: 1 }, "k")).toEqual({ $$typeof: ELEMENT, type: "div", key: "k", ref: null, props: { a: 1 }, _owner: "o" });
    expect(el("div", {}).key).toBeNull();
  });

  it("knows when it is inside Big Picture", () => {
    const at = (flag) => ({ _reactInternals: { memoizedProps: "x", return: { memoizedProps: { bInGamepadUI: flag }, return: null } } });
    expect(N.inGamepadUI(at(true))).toBe(true);
    expect(N.inGamepadUI(at(false))).toBe(false);
    expect(N.inGamepadUI({ _reactInternals: { memoizedProps: { bInGamepadUI: "yes" }, return: null } })).toBe(false);
    expect(N.inGamepadUI({})).toBe(false);
    expect(N.inGamepadUI({ _reactInternals: { memoizedProps: null, return: { memoizedProps: { bInGamepadUI: true } } } })).toBe(true);
    let deep = { memoizedProps: { bInGamepadUI: true }, return: null };
    for (let i = 0; i < 59; i += 1) deep = { memoizedProps: {}, return: deep };
    expect(N.inGamepadUI({ _reactInternals: deep })).toBe(true);
    expect(N.inGamepadUI({ _reactInternals: { memoizedProps: {}, return: deep } })).toBe(false);
    expect(N.inGamepadUI(null)).toBe(false);
  });
});

// ---- the button --------------------------------------------------------------------------

function button({ gamepad = true, store = fakeStore(), headerClass = "hdrCls", pages = [] } = {}) {
  vi.useFakeTimers();
  const ctx = sharedContext({ store, pages });
  const parts = { Component: FakeComponent, Button: DialogButton, sample: SAMPLE, headerClass };
  const api = N.steamApi(ctx.win);
  const Button = N.makeButtonClass(api, parts);
  const b = new Button({});
  b._reactInternals = { memoizedProps: { bInGamepadUI: gamepad }, return: null };
  return { b, ctx, store };
}

const buttonProps = (tree) => tree.props.children[0].props;

describe("the Big Picture button", () => {
  it("draws nothing on the desktop", () => {
    expect(button({ gamepad: false, store: fakeStore(waiting(1, 2)) }).b.render()).toBeNull();
  });

  it("is a Steam DialogButton in a right-aligned row, looking like Clear All", () => {
    const { b } = button({ store: fakeStore(waiting(1, 2)) });
    const tree = b.render();
    expect(tree.type).toBe("div");
    expect(tree.props.className).toBe(N.ROW_CLASS);
    expect(N.ROW_CLASS).toBe("hk-update-all-native");
    expect(tree.props.style).toBe(N.ROW_STYLE);
    expect(N.ROW_STYLE).toEqual({ display: "flex", justifyContent: "flex-end", padding: "16px 16px 0 24px" });
    const btn = tree.props.children[0];
    expect(btn.type).toBe(DialogButton);
    expect(btn.key).toBe("button");
    expect(btn.props.className).toBe("hdrCls");
    expect(btn.props.style).toBe(N.BUTTON_STYLE);
    expect(N.BUTTON_STYLE).toEqual({ width: "auto", flex: "0 0 auto" });
    expect(btn.props.disabled).toBe(false);
    expect(btn.props.children).toBe("Update All (2)");
  });

  it("is only there when updates are waiting, like Clear All", () => {
    const store = fakeStore();
    const { b } = button({ store });
    expect(b.render()).toBeNull();
    store.transfers = waiting(1);
    expect(buttonProps(b.render()).children).toBe("Update All (1)");
    store.transfers = [];
    expect(b.render()).toBeNull();
  });

  it("looks for Clear All's look later if it wasn't on screen when hooking", () => {
    const page = downloadsPage({ headerClass: "laterCls" });
    const { b } = button({ headerClass: null, store: fakeStore(waiting(1)), pages: [null, page] });
    expect(buttonProps(b.render()).className).toBe("laterCls");
  });

  it("works without Clear All's look anywhere", () => {
    const { b } = button({ headerClass: null, store: fakeStore(waiting(1)), pages: [downloadsPage({ clearAll: false })] });
    expect("className" in buttonProps(b.render())).toBe(false);
  });

  it("starts every waiting update on the shown device, then shows the count again", () => {
    const store = fakeStore(waiting(11, 12), "4242");
    const { b, ctx } = button({ store });
    b.componentDidMount();
    const before = b.updates;
    buttonProps(b.render()).onClick();
    expect(b.updates).toBe(before + 1);
    expect(ctx.calls).toEqual([[11, "4242"], [12, "4242"]]);
    expect(buttonProps(b.render()).children).toBe("Started 2 updates");
    store.transfers = [];
    expect(buttonProps(b.render()).children).toBe("Started 2 updates"); // stays while "Started"
    store.transfers = waiting(13);
    vi.advanceTimersByTime(2499);
    expect(buttonProps(b.render()).children).toBe("Started 2 updates");
    const beforeReset = b.updates;
    vi.advanceTimersByTime(1);
    expect(b.updates).toBe(beforeReset + 1);
    expect(buttonProps(b.render()).children).toBe("Update All (1)");
    b.componentWillUnmount();
  });

  it("ignores a press that arrives after the list emptied", () => {
    const store = fakeStore(waiting(1));
    const { b, ctx } = button({ store });
    b.componentDidMount();
    const press = buttonProps(b.render()).onClick;
    store.transfers = [];
    const updates = b.updates;
    press();
    expect(ctx.calls).toEqual([]);
    expect(b.updates).toBe(updates);
    b.componentWillUnmount();
  });

  it("redraws when the list changes and every 2 seconds, and stops when removed", () => {
    const { b, store } = button();
    b.componentDidMount();
    store.notify();
    expect(b.updates).toBe(1);
    vi.advanceTimersByTime(N.REFRESH_MS);
    expect(b.updates).toBe(2);
    expect(N.REFRESH_MS).toBe(2000);
    b.componentWillUnmount();
    expect(store.unregistered).toBe(1);
    vi.advanceTimersByTime(10 * N.REFRESH_MS);
    expect(b.updates).toBe(2);
  });

  it("cancels a pending 'Started' reset when removed", () => {
    const { b } = button({ store: fakeStore(waiting(1)) });
    b.componentDidMount();
    buttonProps(b.render()).onClick();
    b.componentWillUnmount();
    const before = b.updates;
    vi.advanceTimersByTime(5000);
    expect(b.updates).toBe(before);
  });

  it("copes with a store without change notices, or one that can't unsubscribe", () => {
    const store = fakeStore();
    store.RegisterForDownloadItemsUpdate = undefined;
    const { b } = button({ store });
    b.componentDidMount();
    expect(() => b.componentWillUnmount()).not.toThrow();
    const store2 = fakeStore();
    store2.RegisterForDownloadItemsUpdate = () => ({});
    const { b: b2 } = button({ store: store2 });
    b2.componentDidMount();
    expect(() => b2.componentWillUnmount()).not.toThrow();
  });

  it("swallows errors from a failing redraw", () => {
    const { b, store } = button();
    b.componentDidMount();
    b.forceUpdate = () => { throw new Error("x"); };
    expect(() => store.notify()).not.toThrow();
    expect(() => vi.advanceTimersByTime(N.REFRESH_MS)).not.toThrow();
    b.componentWillUnmount();
  });
});

// ---- hooking the section ------------------------------------------------------------------

describe("hookSection", () => {
  const parts = () => {
    const out = { $$typeof: ELEMENT, type: "section", key: null, props: {} };
    const W = { $$typeof: FORWARD_REF, render: vi.fn(() => out) };
    return { W, out, parts: { wrapper: W, sample: SAMPLE } };
  };
  class ButtonClass {}

  it("puts the button above Up Next only", () => {
    const { W, out, parts: p } = parts();
    const original = W.render;
    N.hookSection(p, ButtonClass);
    expect(W.render).not.toBe(original);
    const up = W.render({ eSection: 1 }, "ref");
    expect(original).toHaveBeenCalledWith({ eSection: 1 }, "ref");
    expect(up.type).toBe(FRAGMENT);
    expect(up.props.children[0].type).toBe(ButtonClass);
    expect(up.props.children[0].key).toBe("hk-update-all");
    expect(up.props.children[1]).toBe(out);
    expect(W.render({ eSection: 4 }, null)).toBe(out);
    expect(W.render(undefined, null)).toBe(out);
    expect(N.UP_NEXT_SECTION).toBe(1);
  });

  it("falls back to Steam's own output if adding the button fails", () => {
    const { W, out, parts: p } = parts();
    N.hookSection(p, ButtonClass);
    const trap = { get eSection() { throw new Error("x"); } };
    expect(W.render(trap, null)).toBe(out);
  });

  it("undoes itself, unless someone else hooked on top", () => {
    const { W, parts: p } = parts();
    const original = W.render;
    const undo = N.hookSection(p, ButtonClass);
    undo();
    expect(W.render).toBe(original);
    const undo2 = N.hookSection(p, ButtonClass);
    const theirs = () => "theirs";
    W.render = theirs;
    undo2();
    expect(W.render).toBe(theirs);
  });
});

// ---- redrawing after hooking ---------------------------------------------------------------

/**
 * A section fiber with Steam-like parents: the wrapper, then class components (`owners`) with
 * plain components between them; `drawsAt` is the owner whose redraw shows our row.
 */
function redrawScene({ gamepad = true, owners = 3, drawsAt = 1, store = fakeStore(waiting(7)) } = {}) {
  const { doc } = downloadsPage();
  const instances = [];
  let top = { memoizedProps: { bInGamepadUI: gamepad }, return: null };
  for (let i = owners - 1; i >= 0; i -= 1) {
    const inst = new FakeComponent();
    inst.forceUpdate = vi.fn(() => {
      if (i === drawsAt) {
        const row = doc.createElement("div");
        row.className = N.ROW_CLASS;
        doc.body.appendChild(row);
      }
    });
    instances.unshift(inst);
    top = { memoizedProps: {}, stateNode: null, return: { memoizedProps: {}, stateNode: inst, return: top } };
  }
  const wrapperFiber = { memoizedProps: { eSection: 1 }, stateNode: null, return: top };
  const section = { memoizedProps: { eSection: 1 }, stateNode: new Section(), return: wrapperFiber };
  vi.useFakeTimers();
  const { win } = sharedContext({ store });
  return { api: N.steamApi(win), parts: { section, doc }, instances, doc };
}

describe("redrawing after hooking", () => {
  it("lists the class components above a fiber, nearest first, up to a limit", () => {
    const a = new FakeComponent();
    const b = new FakeComponent();
    const c = new FakeComponent();
    const chain = {
      return: { stateNode: a, return: { stateNode: { forceUpdate: "no" }, return: { stateNode: null, return: { stateNode: b, return: { stateNode: c, return: null } } } } },
    };
    expect(N.classAncestors(chain, 5)).toEqual([a, b, c]);
    expect(N.classAncestors(chain, 2)).toEqual([a, b]);
    expect(N.classAncestors({ stateNode: a, return: null }, 5)).toEqual([]); // not itself
    expect(N.classAncestors(null, 5)).toEqual([]);
    expect(N.MAX_REDRAWS).toBe(4);
    expect(N.REDRAW_CHECK_MS).toBe(250);
  });

  it("redraws one component at a time until the button is on screen", () => {
    const { api, parts, instances } = redrawScene({ owners: 4, drawsAt: 1 });
    expect(N.redrawUntilShown(api, parts)).toBe(4);
    expect(instances[0].forceUpdate).toHaveBeenCalledTimes(1);
    expect(instances[1].forceUpdate).not.toHaveBeenCalled();
    vi.advanceTimersByTime(N.REDRAW_CHECK_MS - 1);
    expect(instances[1].forceUpdate).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(instances[1].forceUpdate).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(10 * N.REDRAW_CHECK_MS);
    expect(instances[2].forceUpdate).not.toHaveBeenCalled();
    expect(instances[3].forceUpdate).not.toHaveBeenCalled();
    expect(vi.getTimerCount()).toBe(0);
  });

  it("does nothing when the button is already on screen", () => {
    const { api, parts, instances, doc } = redrawScene();
    const row = doc.createElement("div");
    row.className = N.ROW_CLASS;
    doc.body.appendChild(row);
    N.redrawUntilShown(api, parts);
    expect(instances[0].forceUpdate).not.toHaveBeenCalled();
  });

  it("stops after the last component it may ask", () => {
    const { api, parts, instances } = redrawScene({ owners: 6, drawsAt: 99 });
    expect(N.redrawUntilShown(api, parts)).toBe(N.MAX_REDRAWS);
    vi.advanceTimersByTime(20 * N.REDRAW_CHECK_MS);
    for (let i = 0; i < N.MAX_REDRAWS; i += 1) expect(instances[i].forceUpdate).toHaveBeenCalledTimes(1);
    expect(instances[4].forceUpdate).not.toHaveBeenCalled();
    expect(vi.getTimerCount()).toBe(0);
  });

  it("leaves the desktop and an empty list alone", () => {
    for (const scene of [redrawScene({ gamepad: false }), redrawScene({ store: fakeStore([]) })]) {
      expect(N.redrawUntilShown(scene.api, scene.parts)).toBe(0);
      vi.advanceTimersByTime(10 * N.REDRAW_CHECK_MS);
      for (const inst of scene.instances) expect(inst.forceUpdate).not.toHaveBeenCalled();
    }
  });

  it("never lets a failing redraw escape into Steam", () => {
    const { api, parts, instances } = redrawScene();
    instances[0].forceUpdate = () => { throw new Error("x"); };
    expect(() => N.redrawUntilShown(api, parts)).not.toThrow();
    expect(vi.getTimerCount()).toBe(0);
  });
});

// ---- install ----------------------------------------------------------------------------

describe("install", () => {
  it("needs Steam's download controls, store and window list", () => {
    const ok = sharedContext().win;
    expect(N.steamApi(ok)).not.toBeNull();
    const without = (mutate) => {
      const w = sharedContext().win;
      mutate(w);
      return N.install(w, "v1");
    };
    expect(without((w) => delete w.SteamClient)).toBe("no-api");
    expect(without((w) => (w.SteamClient = {}))).toBe("no-api");
    expect(without((w) => (w.SteamClient.Downloads = {}))).toBe("no-api");
    expect(without((w) => delete w.downloadsStore)).toBe("no-api");
    expect(without((w) => (w.downloadsStore = {}))).toBe("no-api");
    expect(without((w) => delete w.g_PopupManager)).toBe("no-api");
    expect(without((w) => (w.g_PopupManager = {}))).toBe("no-api");
  });

  it("hooks Steam's Downloads page as soon as one is open", () => {
    const page = downloadsPage();
    const original = page.W.render;
    const { win } = sharedContext({ pages: [null, page] });
    expect(N.install(win, "v1")).toBe("injected");
    expect(win.__hkUpdateAllNative.v).toBe("v1");
    expect(win.__hkUpdateAllNative.hooked).toBe(true);
    expect(page.W.render).not.toBe(original);
    win.__hkUpdateAllNative.cleanup();
    expect(page.W.render).toBe(original);
    expect(win.__hkUpdateAllNative.hooked).toBe(false);
  });

  it("keeps looking every second until a Downloads page opens, then stops", () => {
    vi.useFakeTimers();
    const pages = [];
    const { win } = sharedContext({ pages });
    win.setInterval = setInterval;
    win.clearInterval = clearInterval;
    N.install(win, "v1");
    expect(win.__hkUpdateAllNative.hooked).toBe(false);
    const page = downloadsPage();
    pages.push(page);
    vi.advanceTimersByTime(N.SEARCH_MS - 1);
    expect(win.__hkUpdateAllNative.hooked).toBe(false);
    vi.advanceTimersByTime(1);
    expect(win.__hkUpdateAllNative.hooked).toBe(true);
    expect(vi.getTimerCount()).toBe(0);
    vi.advanceTimersByTime(5 * N.SEARCH_MS);
    const drawn = page.W.render({ eSection: 1 }, null);
    expect(drawn.props.children[1].type).toBe("section"); // wrapped once, not twice
    expect(N.SEARCH_MS).toBe(1000);
  });

  it("stops looking when removed before any Downloads page opened", () => {
    vi.useFakeTimers();
    const pages = [];
    const { win } = sharedContext({ pages });
    win.setInterval = setInterval;
    win.clearInterval = clearInterval;
    N.install(win, "v1");
    win.__hkUpdateAllNative.cleanup();
    expect(vi.getTimerCount()).toBe(0);
    const page = downloadsPage();
    const original = page.W.render;
    pages.push(page);
    vi.advanceTimersByTime(5 * N.SEARCH_MS);
    expect(page.W.render).toBe(original);
  });

  it("redraws the open Downloads page right after hooking, so the button shows at once", () => {
    const page = downloadsPage();
    const owner = new FakeComponent();
    page.sectionFiber.return.return = { memoizedProps: { bInGamepadUI: true }, stateNode: owner, return: null };
    const { win } = sharedContext({ pages: [page], store: fakeStore(waiting(3)) });
    N.install(win, "v1");
    expect(owner.updates).toBe(1);
    win.__hkUpdateAllNative.cleanup();
  });

  it("finds a translated heading", () => {
    const page = downloadsPage({ heading: "À suivre" });
    const { win } = sharedContext({ pages: [page], localize: () => "À suivre" });
    N.install(win, "v1");
    expect(win.__hkUpdateAllNative.hooked).toBe(true);
  });

  it("is a no-op for the same version and replaces an older one cleanly", () => {
    const page = downloadsPage();
    const original = page.W.render;
    const { win } = sharedContext({ pages: [page] });
    N.install(win, "v1");
    const first = win.__hkUpdateAllNative;
    expect(N.install(win, "v1")).toBe("already");
    expect(win.__hkUpdateAllNative).toBe(first);
    expect(N.install(win, "v2")).toBe("injected");
    expect(win.__hkUpdateAllNative.v).toBe("v2");
    win.__hkUpdateAllNative.cleanup();
    expect(page.W.render).toBe(original);
  });

  it("survives an older copy whose cleanup fails or is missing", () => {
    for (const old of [{ v: "old", cleanup: () => { throw new Error(); } }, { v: "old" }]) {
      const { win } = sharedContext({ pages: [downloadsPage()] });
      win.__hkUpdateAllNative = old;
      expect(N.install(win, "v2")).toBe("injected");
    }
  });

  it("searches the open windows, skipping ones without a page", () => {
    const page = downloadsPage();
    const { win } = sharedContext({ pages: [null, downloadsPage({ heading: "Other" }), page] });
    const api = N.steamApi(win);
    expect(N.searchWindows(api, "Up Next").wrapper).toBe(page.W);
    expect(N.searchWindows(N.steamApi(sharedContext({ pages: [null] }).win), "Up Next")).toBeNull();
  });

  it("a search that fails is retried, not thrown", () => {
    vi.useFakeTimers();
    const { win } = sharedContext();
    win.g_PopupManager.GetPopups = () => { throw new Error("x"); };
    expect(N.install(win, "v1")).toBe("injected");
    expect(() => vi.advanceTimersByTime(N.SEARCH_MS)).not.toThrow();
    expect(win.__hkUpdateAllNative.hooked).toBe(false);
    win.__hkUpdateAllNative.cleanup();
  });
});
