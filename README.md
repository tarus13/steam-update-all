# Steam Update All

Steam holds back updates for games you haven't played lately, and it has no button to start
them all. This adds one: an **Update All** button on Steam's Downloads page, just above
"Up Next".

- It turns blue with a count ("Update All (5)") when updates are waiting, and is greyed out
  when there's nothing to do.
- One click starts every waiting update. This is the same as clicking each game's own
  download button on that page.
- Steam's files are never changed, so Steam updates don't remove the button. It is added
  again each time Steam opens.

Works on **Linux** (native, `~/.steam` and Flatpak Steam) and **Windows**. macOS isn't
supported yet (no Mac to test on).

## Install

Downloads are on the [Releases](../../releases/latest) page.

**Windows:** download `steam-update-all.exe` and double-click it.
Answer **Yes**. Double-click it again later to uninstall.

**Linux:** download `steam-update-all` (it runs on any x86_64 Linux), then run:

```sh
chmod +x steam-update-all
./steam-update-all install
```

The first time only, **restart Steam** (Steam menu > Exit, then open Steam again). Then open
the Downloads page.

To remove it: `steam-update-all uninstall` (Linux), or double-click the program again
(Windows). Uninstall undoes exactly what install did, and nothing more.
`steam-update-all status` shows what is set up.

## What it does and doesn't touch

**Your Steam account is never touched.** The button may use only three things inside Steam:

| Used | Why |
|---|---|
| `SteamClient.Downloads.RegisterForDownloadItems` | read the download list |
| `SteamClient.Downloads.ResumeAppUpdate` | start one waiting update |
| `LocalizationManager.LocalizeString` | find the "Up Next" heading in your Steam language |

An automated test fails the build if the button code ever uses anything else: sign-in,
store, friends, settings, the network, or reloading pages.

The helper program only ever connects to `127.0.0.1`. It never contacts Valve or anyone
else, and it never reads or stores any login data.

### The trade-off you should know about

The button is added through Steam's **debug port**. This is a local-only port (8080) that
Steam opens when the file `.cef-enable-remote-debugging` exists in its folder. Install
creates that file if it's missing. Decky Loader and Millennium use the same mechanism.

While that port is open, **any program already running on your computer** could use it to
control the signed-in Steam app. Other computers can't reach it. If you already use Decky
Loader, the port is already open and nothing changes. If you don't, you're accepting a small
new local risk. Uninstall removes the file again, unless it was already there before (for
example, Decky's).

**Valve:** this changes how Steam's own interface looks, the same way Decky Loader and
Millennium do, and it doesn't touch games. Valve makes its own rules, though, and this
project can't promise how Valve will treat it. Use it at your own discretion.

## How it works

- `button/update-all.js` is the button. It finds the Downloads page, adds the button, keeps
  its count up to date from Steam's download list, and on click calls `ResumeAppUpdate` for
  each waiting update.
- `src/` is the helper, written in Rust. It runs in the background: a systemd user service
  on Linux, the per-user Run key on Windows. It watches for Steam's main window and adds the
  button through the debug port. The button code is fingerprinted, so a new version replaces
  the old one in an already-open Steam without a restart.

## Quality gates

Every push runs these on Linux and Windows (`.github/workflows/ci.yml`). Run them all
locally with `tools/check.sh`.

| Gate | Tool | Rule |
|---|---|---|
| Unit tests | Vitest (button), `cargo test` (helper) | all pass, against a fake Steam only |
| Coverage | V8 (button), cargo-llvm-cov (helper) | feeds the CRAP score |
| CRAP score | `tools/crap.py` (lizard + LCOV) | no function above 30 |
| Mutation tests | Stryker (button), cargo-mutants (helper) | button ≥ 85%; helper: no missed mutants |
| Safety | `tests/js/steam-api-allowlist.test.js` | button uses only the three allowed Steam calls |
| Style | rustfmt, clippy `-D warnings` | clean |

The tests never touch a real Steam. The helper's own tests use a fake debug-port server,
temporary folders and a fake `systemctl`. Tests that would write the Windows registry run
only on CI machines.

Locally, `tools/check.sh` runs the tests in a private, empty network where a real Steam's
debug port doesn't exist. Mutation testing deliberately breaks code, and a broken copy might
ignore the test port, so this matters. As a second guard, the tests that start the real
program refuse to run if they can see a Steam debug port at all.

Not covered by automated tests:
- The Windows Yes/No dialog boxes. They're checked by hand.
- The endless service loop. Its parts are tested individually.

## License

MIT
