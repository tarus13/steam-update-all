Adds an **Update All** button to Steam's Downloads page.

**New in 1.2:** ready for Linux packages (an app-menu entry that turns it on or off with a
desktop dialog; a copy installed by a package is used as it is). The Arch User Repository
package `steam-update-all-bin` is coming.

**1.1:** the button works in Big Picture (controller and keyboard; shown only when updates
are waiting). On Windows it is listed in Installed apps. The helper puts Steam's debug-port
file back if a Steam update removes it.

- **Windows:** download `steam-update-all-{{version}}-windows.exe`, run it and click **Yes**.
- **Linux:** download `steam-update-all-{{version}}-linux`, then run
  `chmod +x steam-update-all-{{version}}-linux && ./steam-update-all-{{version}}-linux install`

After installing, fully quit Steam (**Steam menu > Exit**) and open it again. See the README for the safety notes.

The Windows program is not code-signed yet; check it against `SHA256SUMS.txt`. [Code signing policy](https://github.com/tarus13/steam-update-all/blob/main/CODE_SIGNING_POLICY.md)
