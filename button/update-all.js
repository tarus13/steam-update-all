/*
 * Steam Update All: the button.
 *
 * Injected into Steam's main window by the helper. Adds an "Update All" button above the
 * "Up Next" section of the Downloads page. Clicking it starts every waiting update, exactly
 * like pressing each game's own download button.
 *
 * It reads Steam's own downloads store (the data the Downloads page itself is drawn from),
 * so it always counts what the page shows, for whichever device the page is showing.
 *
 * Safety rule (enforced by tests/steam-api-allowlist.test.js): this file may only use
 *   downloadsStore.AllTransfers                    (read the download list)
 *   downloadsStore.CurrentViewingRemoteClientID    (which device the page shows)
 *   downloadsStore.RegisterForDownloadItemsUpdate  (be told when the list changes)
 *   SteamClient.Downloads.ResumeAppUpdate          (start one update)
 *   LocalizationManager.LocalizeString             (find "Up Next" in the user's language)
 * Nothing that touches the account, store, friends, settings or the network.
 */
const HKUpdateAll = (() => {
  const ROW_ID = "hk-update-all-row";
  const LOCAL_CLIENT = "0";
  const UP_NEXT_TOKEN = "#Downloads_Section_Current";
  const FALLBACK_HEADING = "Up Next";
  const BLUE = "linear-gradient(to right, #47bfff 5%, #1a44c2 60%)";
  const STARTED_MS = 2500;
  const REFRESH_MS = 2000;

  /** App ids that are waiting: not finished and not already downloading. */
  function waitingAppIds(transfers) {
    if (!Array.isArray(transfers)) return [];
    return transfers.filter((d) => d && !d.completed && !d.active).map((d) => d.appid);
  }

  /** What the Downloads page currently shows: the waiting updates and the device's id. */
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

  /** The "Up Next" heading text in the user's Steam language. */
  function upNextHeading(localization) {
    try {
      const text = localization && localization.LocalizeString(UP_NEXT_TOKEN);
      if (typeof text === "string" && text && text !== UP_NEXT_TOKEN) return text;
    } catch (_) {
      // fall through to English
    }
    return FALLBACK_HEADING;
  }

  /** The Downloads-page panel whose heading starts with `heading`, or null. */
  function findUpNextPanel(doc, heading) {
    const wanted = heading.trim().toLowerCase();
    for (const h3 of doc.querySelectorAll("h3")) {
      const first = h3.querySelector("span");
      if (first && first.textContent.trim().toLowerCase().startsWith(wanted)) {
        return h3.closest(".Panel");
      }
    }
    return null;
  }

  function plural(n) {
    return n === 1 ? "" : "s";
  }

  function label(n) {
    return n > 0 ? `Update All (${n})` : "Update All";
  }

  function tooltip(n) {
    return n > 0 ? `Start all ${n} waiting update${plural(n)} now` : "No updates are waiting";
  }

  function startedLabel(n) {
    return `Started ${n} update${plural(n)}`;
  }

  /**
   * Show `n` waiting updates on the button (blue and enabled when n > 0).
   * Only touches the text when it changes: rewriting it is a page change, and page changes
   * make the button check the page again.
   */
  function renderState(btn, n) {
    if (btn.dataset.busy) return;
    const text = label(n);
    if (btn.textContent !== text) btn.textContent = text;
    btn.title = tooltip(n);
    btn.disabled = n === 0;
    btn.style.opacity = n > 0 ? "1" : "0.5";
    if (n > 0) {
      btn.style.setProperty("background", BLUE, "important");
      btn.style.setProperty("color", "#ffffff", "important");
    } else {
      btn.style.removeProperty("background");
      btn.style.removeProperty("color");
    }
  }

  /** Ask Steam to start each update on device `client`. Returns how many were started. */
  function startAll(downloads, ids, client) {
    for (const id of ids) downloads.ResumeAppUpdate(id, client);
    return ids.length;
  }

  function createRow(doc, onClick) {
    const row = doc.createElement("div");
    row.id = ROW_ID;
    row.style.cssText = "display:flex;justify-content:flex-end;padding:20px 50px 0 24px;";
    const btn = doc.createElement("button");
    btn.type = "button";
    btn.className = "DialogButton _DialogLayout Secondary Focusable";
    // Sized like Steam's "This Device" box: 14px text, 18px line, 6px/12px padding (30px tall).
    btn.style.cssText =
      "width:auto;min-width:0;height:auto;min-height:0;padding:6px 12px;line-height:18px;font-size:14px;";
    btn.addEventListener("click", () => onClick(btn));
    row.appendChild(btn);
    return row;
  }

  function refresh(state) {
    const btn = state.doc.querySelector(`#${ROW_ID} button`);
    // Stryker disable next-line ConditionalExpression: equivalent mutant; off the Downloads
    // page every caller is guarded, so the error from a missing button is ignored either way.
    if (btn) renderState(btn, readStore(state.store).ids.length);
  }

  /**
   * Make sure the button sits directly above the Up Next panel and shows the current count.
   * Returns "absent" (not on the Downloads page), "present" or "added".
   */
  function ensureButton(state) {
    const panel = findUpNextPanel(state.doc, state.heading);
    if (!panel) return "absent";
    const existing = state.doc.getElementById(ROW_ID);
    if (existing && existing.nextElementSibling === panel) {
      refresh(state);
      return "present";
    }
    if (existing) existing.remove();
    const row = createRow(state.doc, (btn) => onClick(state, btn));
    panel.parentElement.insertBefore(row, panel);
    refresh(state);
    return "added";
  }

  function onClick(state, btn) {
    const { ids, client } = readStore(state.store);
    if (ids.length === 0) return;
    const started = startAll(state.downloads, ids, client);
    btn.dataset.busy = "1";
    btn.textContent = startedLabel(started);
    btn.disabled = true;
    state.win.setTimeout(() => {
      delete btn.dataset.busy;
      refresh(state);
    }, STARTED_MS);
  }

  /** Steam's downloads store and the call that starts an update, or null if missing. */
  function steamApi(win) {
    const host = win.opener && win.opener.SteamClient ? win.opener : win;
    const downloads = host.SteamClient && host.SteamClient.Downloads;
    const store = host.downloadsStore;
    if (!downloads || typeof downloads.ResumeAppUpdate !== "function") return null;
    if (!store || !("AllTransfers" in store)) return null;
    return { downloads, store, localization: host.LocalizationManager };
  }

  /** Never let an error escape into Steam: it would stop Steam's own listeners being told. */
  function guarded(fn) {
    return () => {
      try {
        fn();
      } catch (_) {
        // ignore: the next refresh will try again
      }
    };
  }

  /**
   * Install the button into Steam's main window `win`. Safe to call repeatedly:
   * the same `version` is a no-op, a different one replaces the old code cleanly.
   * Returns "already", "no-api" or "injected".
   */
  function install(win, version) {
    const old = win.__hkUpdateAll;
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
    const stale = win.document.getElementById(ROW_ID);
    if (stale) stale.remove();

    const api = steamApi(win);
    if (!api) return "no-api";

    const state = {
      win,
      doc: win.document,
      downloads: api.downloads,
      store: api.store,
      heading: upNextHeading(api.localization),
    };
    const me = { v: version };
    win.__hkUpdateAll = me;

    const update = guarded(() => refresh(state));
    const subscription =
      typeof api.store.RegisterForDownloadItemsUpdate === "function"
        ? api.store.RegisterForDownloadItemsUpdate(update)
        : null;
    const timer = win.setInterval(update, REFRESH_MS);

    let queued = false;
    const observer = new win.MutationObserver((mutations) => {
      // Changes inside the button itself (its label) are not a reason to look again.
      const row = win.document.getElementById(ROW_ID);
      if (row && mutations.every((m) => row.contains(m.target))) return;
      if (queued) return;
      queued = true;
      win.requestAnimationFrame(
        guarded(() => {
          queued = false;
          ensureButton(state);
        }),
      );
    });
    observer.observe(win.document.body, { childList: true, subtree: true });

    me.cleanup = () => {
      observer.disconnect();
      win.clearInterval(timer);
      if (subscription && typeof subscription.Unregister === "function") subscription.Unregister();
      const row = win.document.getElementById(ROW_ID);
      if (row) row.remove();
    };
    win.addEventListener("unload", me.cleanup);

    ensureButton(state);
    return "injected";
  }

  return {
    ROW_ID,
    REFRESH_MS,
    waitingAppIds,
    readStore,
    upNextHeading,
    findUpNextPanel,
    label,
    tooltip,
    startedLabel,
    renderState,
    startAll,
    guarded,
    ensureButton,
    install,
  };
})();

if (typeof module !== "undefined" && module.exports) module.exports = HKUpdateAll;
