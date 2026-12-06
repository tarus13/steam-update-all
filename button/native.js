/*
 * Steam Update All: the Big Picture button (Steam-native, so keyboard and controller work).
 *
 * Injected by the helper into Steam's background context (SharedJSContext), where Steam's
 * interface code runs. It adds a real Steam DialogButton above "Up Next" by wrapping the
 * Downloads section's render function, so Steam's own keyboard/controller navigation can
 * reach it. It only shows in Big Picture; the desktop keeps its own button (update-all.js).
 * If Steam's insides change and the parts can't be found, nothing is changed.
 *
 * Safety rule (enforced by tests/js/steam-api-allowlist.test.js): this file may only use
 *   downloadsStore.AllTransfers / CurrentViewingRemoteClientID / RegisterForDownloadItemsUpdate
 *   SteamClient.Downloads.ResumeAppUpdate
 *   LocalizationManager.LocalizeString
 *   g_PopupManager.GetPopups                       (find Steam's windows)
 * plus reading Steam's interface structure. Nothing that touches the account, store, friends,
 * settings or the network.
 */
const HKNative = (() => {
  const ROW_CLASS = "hk-update-all-native";
  const LOCAL_CLIENT = "0";
  const UP_NEXT_SECTION = 1; // Steam's section number for "Up Next"
  const UP_NEXT_TOKEN = "#Downloads_Section_Current";
  const FALLBACK_HEADING = "Up Next";
  const STARTED_MS = 2500;
  const REFRESH_MS = 2000;
  const SEARCH_MS = 1000;
  const REDRAW_CHECK_MS = 250;
  const MAX_REDRAWS = 4;
  const FORWARD_REF = Symbol.for("react.forward_ref");
  const FRAGMENT = Symbol.for("react.fragment");
  // Classes every DialogButton has; anything else on a heading button is its size/look.
  const COMMON_CLASSES = ["DialogButton", "_DialogLayout", "Secondary", "Primary", "Focusable", "Disabled", "gpfocus", "gpfocuswithin"];

  // ---- the download list (same rules as update-all.js) --------------------------------

  function waitingAppIds(transfers) {
    if (!Array.isArray(transfers)) return [];
    return transfers.filter((d) => d && !d.completed && !d.active).map((d) => d.appid);
  }

  function readStore(store) {
    try {
      const client = store.CurrentViewingRemoteClientID;
      return {
        ids: waitingAppIds(store.AllTransfers),
        client: client === undefined || client === null ? LOCAL_CLIENT : String(client),
      };
    } catch (_) {
      return { ids: [], client: LOCAL_CLIENT };
    }
  }

  function startAll(downloads, ids, client) {
    for (const id of ids) downloads.ResumeAppUpdate(id, client);
    return ids.length;
  }

  function plural(n) {
    return n === 1 ? "" : "s";
  }

  function label(n) {
    return n > 0 ? `Update All (${n})` : "Update All";
  }

  function startedLabel(n) {
    return `Started ${n} update${plural(n)}`;
  }

  function upNextHeading(localization) {
    try {
      const text = localization && localization.LocalizeString(UP_NEXT_TOKEN);
      if (typeof text === "string" && text && text !== UP_NEXT_TOKEN) return text;
    } catch (_) {
      // fall through to English
    }
    return FALLBACK_HEADING;
  }

  /** Never let an error escape into Steam's own code. */
  function guarded(fn, fallback) {
    return function (...args) {
      try {
        return fn.apply(this, args);
      } catch (_) {
        return typeof fallback === "function" ? fallback.apply(this, args) : undefined;
      }
    };
  }

  // ---- reading Steam's interface structure --------------------------------------------

  /** The React fiber behind a DOM node, or null. */
  function fiberOf(node) {
    if (!node) return null;
    const key = Object.keys(node).find((k) => k.startsWith("__reactFiber"));
    return key ? node[key] : null;
  }

  function isHost(fiber) {
    return typeof fiber.type === "string";
  }

  /** The Downloads section component above `fiber` (it has an `eSection` prop). */
  function sectionFiber(fiber) {
    let f = fiber;
    for (let i = 0; f && i < 40; i += 1, f = f.return) {
      const props = f.memoizedProps;
      if (props && typeof props === "object" && "eSection" in props && f.stateNode) return f;
    }
    return null;
  }

  /** Steam's DialogButton: the outermost component between a <button> and the next element. */
  function buttonTypeFrom(buttonNode) {
    let f = fiberOf(buttonNode);
    if (!f) return null;
    let found = null;
    for (f = f.return; f && !isHost(f); f = f.return) {
      if (f.type && typeof f.type === "object") found = f.type;
    }
    return found;
  }

  /** The most common DialogButton type among `buttons` (guards against odd wrappers). */
  function commonButtonType(buttons) {
    const counts = new Map();
    for (const b of buttons) {
      const t = buttonTypeFrom(b);
      if (t) counts.set(t, (counts.get(t) || 0) + 1);
    }
    let best = null;
    let bestCount = 0;
    for (const [t, c] of counts) {
      if (c > bestCount) {
        best = t;
        bestCount = c;
      }
    }
    return best;
  }

  /** Any existing React element below `fiber`, to copy the element format from. */
  function sampleElement(fiber) {
    let f = fiber;
    for (let i = 0; f && i < 40; i += 1, f = f.child) {
      const kids = f.memoizedProps && f.memoizedProps.children;
      // Stryker disable next-line ArrayDeclaration: equivalent; an extra string is skipped below.
      for (const k of [].concat(kids)) {
        if (k && typeof k === "object" && k.$$typeof) return k;
      }
    }
    return null;
  }

  /**
   * Everything needed from Steam's Downloads page in `doc`, or null:
   * the section wrapper to hook, Steam's button type, React's Component class and an
   * element to copy the format from.
   */
  function findParts(doc, heading) {
    const wanted = heading.trim().toLowerCase();
    const h3 = [...doc.querySelectorAll("h3")].find((h) => {
      const span = h.querySelector("span");
      return span && span.textContent.trim().toLowerCase().startsWith(wanted);
    });
    const section = sectionFiber(fiberOf(h3));
    if (!section) return null;
    const wrapper = section.return;
    if (!wrapper || !wrapper.type || wrapper.type.$$typeof !== FORWARD_REF) return null;
    if (typeof wrapper.type.render !== "function") return null;
    const Component = Object.getPrototypeOf(section.type);
    if (!Component || !Component.prototype || typeof Component.prototype.forceUpdate !== "function") {
      return null;
    }
    const Button = commonButtonType(doc.querySelectorAll("button.DialogButton"));
    const sample = sampleElement(section);
    if (!Button || !sample) return null;
    return { wrapper: wrapper.type, Button, Component, sample, headerClass: headerButtonClass(doc), section, doc };
  }

  /**
   * The extra class Steam gives buttons inside section headings (like "Clear All"), so ours
   * gets the same size and look. Null if no such button is on screen.
   */
  function headerButtonClass(doc) {
    const inHeading = doc.querySelector("h3 button.DialogButton");
    const own = inHeading && [...inHeading.classList].find((c) => !COMMON_CLASSES.includes(c));
    return own || null;
  }

  /** Makes React elements in the same format as Steam's own. */
  function elementMaker(sample) {
    return (type, props, key) => ({ ...sample, type, key: key === undefined ? null : key, ref: null, props });
  }

  /** True when `instance` is drawn inside Big Picture (Steam passes bInGamepadUI down). */
  function inGamepadUI(instance) {
    let f = instance && instance._reactInternals;
    for (let i = 0; f && i < 60; i += 1, f = f.return) {
      const props = f.memoizedProps;
      if (props && typeof props.bInGamepadUI === "boolean") {
        return props.bInGamepadUI;
      }
    }
    return false;
  }

  /** Big Picture look: exactly Steam's own button, lined up with "Clear All". */
  const ROW_STYLE = { display: "flex", justifyContent: "flex-end", padding: "16px 16px 0 24px" };
  const BUTTON_STYLE = { width: "auto", flex: "0 0 auto" };

  /** The button component, built on Steam's own Component class and DialogButton. */
  function makeButtonClass(api, parts) {
    const el = elementMaker(parts.sample);
    return class UpdateAllButton extends parts.Component {
      componentDidMount() {
        // Stryker disable next-line ArrayDeclaration: equivalent; clearing a bogus timer id is harmless.
        this.hkTimers = [];
        const refresh = guarded(() => this.forceUpdate());
        this.hkSub =
          typeof api.store.RegisterForDownloadItemsUpdate === "function"
            ? api.store.RegisterForDownloadItemsUpdate(refresh)
            : null;
        this.hkTimer = api.win.setInterval(refresh, REFRESH_MS);
      }

      componentWillUnmount() {
        api.win.clearInterval(this.hkTimer);
        for (const t of this.hkTimers) api.win.clearTimeout(t);
        if (this.hkSub && typeof this.hkSub.Unregister === "function") this.hkSub.Unregister();
      }

      hkClick() {
        const { ids, client } = readStore(api.store);
        if (ids.length === 0) return;
        this.hkBusy = startedLabel(startAll(api.downloads, ids, client));
        this.forceUpdate();
        this.hkTimers.push(
          api.win.setTimeout(
            guarded(() => {
              this.hkBusy = null;
              this.forceUpdate();
            }),
            STARTED_MS,
          ),
        );
      }

      render() {
        // Big Picture only: the desktop keeps its own button (update-all.js).
        if (!inGamepadUI(this)) return null;
        const n = readStore(api.store).ids.length;
        // Like "Clear All": only there when there is something to do (or just done).
        if (n === 0 && !this.hkBusy) return null;
        const props = {
          onClick: guarded(() => this.hkClick()),
          disabled: false,
          style: BUTTON_STYLE,
          children: this.hkBusy || label(n),
        };
        // Borrow Clear All's look; if no Clear All was on screen when hooking, look again now.
        if (!parts.headerClass) parts.headerClass = findHeaderClass(api);
        if (parts.headerClass) props.className = parts.headerClass;
        const button = el(parts.Button, props, "button");
        return el("div", { className: ROW_CLASS, style: ROW_STYLE, children: [button] }, null);
      }
    };
  }

  /** Hooks the section wrapper so "Up Next" gets the button above it. Returns an undo. */
  function hookSection(parts, ButtonClass) {
    const wrapper = parts.wrapper;
    const original = wrapper.render;
    const el = elementMaker(parts.sample);
    const hooked = function (props, ref) {
      const out = original.call(this, props, ref);
      return guarded(
        () => {
          if (!props || props.eSection !== UP_NEXT_SECTION) return out;
          return el(FRAGMENT, { children: [el(ButtonClass, {}, "hk-update-all"), out] }, null);
        },
        () => out,
      )();
    };
    wrapper.render = hooked;
    return () => {
      if (wrapper.render === hooked) wrapper.render = original;
    };
  }

  /** Steam's class components above `fiber`, nearest first, at most `max`. */
  function classAncestors(fiber, max) {
    const found = [];
    for (let f = fiber && fiber.return; f && found.length < max; f = f.return) {
      if (f.stateNode && typeof f.stateNode.forceUpdate === "function") found.push(f.stateNode);
    }
    return found;
  }

  /**
   * The hook is placed while the Downloads page is already on screen, and the wrapper only
   * runs when Steam next redraws it. So ask the class components above the section to redraw,
   * nearest first and one at a time, until our row is drawn (the nearest ones may just pass
   * their children through unchanged). Only in Big Picture and only when there is something
   * to show; otherwise the row would never appear and the redraws would be wasted.
   * Returns how many components may be asked.
   */
  function redrawUntilShown(api, parts) {
    if (!inGamepadUI({ _reactInternals: parts.section })) return 0;
    if (readStore(api.store).ids.length === 0) return 0;
    const owners = classAncestors(parts.section, MAX_REDRAWS);
    const step = guarded((i) => {
      // Stryker disable next-line ConditionalExpression,EqualityOperator: equivalent; past the
      // end owners[i] is undefined, so the guarded call fails and stops just the same.
      if (i >= owners.length || parts.doc.querySelector(`.${ROW_CLASS}`)) return;
      owners[i].forceUpdate();
      api.win.setTimeout(() => step(i + 1), REDRAW_CHECK_MS);
    });
    step(0);
    return owners.length;
  }

  /** Clear All's extra class from any open Steam window, or null. */
  function findHeaderClass(api) {
    for (const popup of Array.from(api.popups.GetPopups())) {
      const doc = popup && popup.window && popup.window.document;
      const found = doc ? headerButtonClass(doc) : null;
      if (found) return found;
    }
    return null;
  }

  /** Steam's objects in the background context, or null if something is missing. */
  function steamApi(win) {
    const downloads = win.SteamClient && win.SteamClient.Downloads;
    const store = win.downloadsStore;
    const popups = win.g_PopupManager;
    if (!downloads || typeof downloads.ResumeAppUpdate !== "function") return null;
    if (!store || !("AllTransfers" in store)) return null;
    if (!popups || typeof popups.GetPopups !== "function") return null;
    return { win, downloads, store, popups, localization: win.LocalizationManager };
  }

  /** Looks through Steam's open windows for the Downloads page parts. */
  function searchWindows(api, heading) {
    for (const popup of Array.from(api.popups.GetPopups())) {
      const doc = popup && popup.window && popup.window.document;
      if (!doc) continue;
      const parts = findParts(doc, heading);
      if (parts) return parts;
    }
    return null;
  }

  /**
   * Install into Steam's background context `win`. Same `version` again is a no-op; a
   * different one replaces the old code cleanly. Returns "already", "no-api" or "injected".
   */
  function install(win, version) {
    const old = win.__hkUpdateAllNative;
    if (old && old.v === version) return "already";
    // Stryker disable next-line ConditionalExpression: equivalent mutants; a missing cleanup
    // would throw inside the try below and be ignored, which is the same outcome.
    if (old && typeof old.cleanup === "function") {
      try {
        old.cleanup();
      } catch (_) {
        // an older copy failing to clean up must not block the new one
      }
    }
    const api = steamApi(win);
    if (!api) return "no-api";
    const heading = upNextHeading(api.localization);
    const me = { v: version, hooked: false };
    win.__hkUpdateAllNative = me;
    let undo = null;
    const search = guarded(() => {
      const parts = searchWindows(api, heading);
      // Stryker disable next-line ConditionalExpression: equivalent; without parts the hook
      // below throws inside this guarded function and nothing changes either way.
      if (!parts) return;
      undo = hookSection(parts, makeButtonClass(api, parts));
      me.hooked = true;
      win.clearInterval(timer);
      redrawUntilShown(api, parts);
    });
    const timer = win.setInterval(search, SEARCH_MS);
    me.cleanup = () => {
      win.clearInterval(timer);
      if (undo) undo();
      me.hooked = false;
    };
    search();
    return "injected";
  }

  return {
    ROW_CLASS,
    UP_NEXT_SECTION,
    REFRESH_MS,
    SEARCH_MS,
    REDRAW_CHECK_MS,
    MAX_REDRAWS,
    waitingAppIds,
    readStore,
    startAll,
    label,
    startedLabel,
    upNextHeading,
    guarded,
    fiberOf,
    sectionFiber,
    buttonTypeFrom,
    commonButtonType,
    sampleElement,
    findParts,
    headerButtonClass,
    findHeaderClass,
    elementMaker,
    inGamepadUI,
    ROW_STYLE,
    BUTTON_STYLE,
    makeButtonClass,
    hookSection,
    classAncestors,
    redrawUntilShown,
    steamApi,
    searchWindows,
    install,
  };
})();

if (typeof module !== "undefined" && module.exports) module.exports = HKNative;
