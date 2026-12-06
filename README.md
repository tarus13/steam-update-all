# Steam Update All

Steam delays updates for games you haven't played recently and has no button to start them all.
This adds an **Update All** button to the Downloads page, above "Up Next", in the desktop
window, in Big Picture and in Steam Deck Game Mode (in the last two it works with a controller
and shows only when updates are waiting).

![The Update All button above "Up Next" on Steam's Downloads page](docs/update-all-button.png)

In Big Picture (works with a controller):

![The Update All button in Big Picture, lined up with Steam's own buttons](docs/update-all-big-picture.png)

Linux (including Steam Deck) and Windows. macOS is not supported yet.

## Install

Download from [Releases](../../releases/latest), then:

- **Windows:** download the file ending in `-windows.exe`, double-click it and click **Yes**. To uninstall, use
  **Settings > Apps > Installed apps** or double-click the program again.
- **Linux:** download the file ending in `-linux`, then run `chmod +x steam-update-all-*-linux`
  and `./steam-update-all-*-linux install` (`uninstall` and `status` also work).
- **Steam Deck:** switch to Desktop Mode and install the Linux file as above (in Konsole).
  The button then also shows in Game Mode.
- **Bazzite and other Homebrew users:** `brew install tarus13/tap/steam-update-all`, then
  `steam-update-all install`.

After the first install, fully quit Steam (**Steam menu > Exit**, not just closing the window) and open it again.
On a Steam Deck, returning to Game Mode restarts Steam for you.

**Antivirus warnings:** some antivirus programs flag the Windows program because it talks to
Steam's built-in browser, which looks unusual to them. These are false positives.

- **Norton** may remove it as `IDP.Generic`.
- **Bitdefender** checked it after a false-positive report and confirmed it is clean
  (case 01210718, December 2026).
- Check the current Windows download yourself on
  [VirusTotal](https://www.virustotal.com/gui/file/2b8609a66a75a099a81c13a63cf0dd6b9dcdbc22609d86a87db4cc992387470f)
  (results from about 70 antivirus programs).

## Safety

- **Your account is never touched.** The button only reads the download list, starts waiting
  updates, and looks up the "Up Next" label in your language. Every new version is checked
  automatically before it can be published, and it is blocked if its code uses any other part
  of Steam.
- **Local only.** The program talks to Steam on your computer through Steam's debug port (the
  one Decky Loader and Millennium use), and to nothing else. While that port is open, other
  programs on your computer could also control Steam. Uninstall closes the port unless it was
  already open before.
- **Valve's rules are Valve's.** This changes Steam's interface, not any game. Use at your own
  discretion.

## What install changes

- Copies the program to your user's app folder and starts it at login (Linux: a systemd user
  service; Windows: your user's Startup list).
- Creates Steam's debug-port file (`.cef-enable-remote-debugging`) in the Steam folder, unless
  it is already there.

Uninstall removes all of that. Nothing is changed for other users or outside these places.

## Code signing policy

The Windows program is not code-signed yet. Every release is built by GitHub Actions from this repository, and `SHA256SUMS.txt` lets you check the download. See the [Code signing policy](CODE_SIGNING_POLICY.md).

## Development

Run `tools/check.sh` to run all of the checks below. CI runs them on Linux and Windows, and
the release workflow runs them again before publishing.

| Check | Tool | Requirement |
|---|---|---|
| Unit tests | Vitest, `cargo test` | pass, against a fake Steam |
| CRAP score | `tools/crap.py` | ≤ 30 per function |
| Mutation tests | Stryker, cargo-mutants | ≥ 85% button, no missed mutants in the program |
| Lint | rustfmt, clippy | clean |

## License

MIT
