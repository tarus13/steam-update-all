Adds an **Update All** button to Steam's Downloads page, in the desktop window, in Big
Picture and in Steam Deck Game Mode (works with a controller; shown only when updates are waiting).

- **Windows:** download `steam-update-all-{{version}}-windows.exe`, run it and click **Yes**.
  Uninstall from **Settings > Apps > Installed apps**.
- **Linux:** download `steam-update-all-{{version}}-linux`, then run
  `chmod +x steam-update-all-{{version}}-linux && ./steam-update-all-{{version}}-linux install`
- **Steam Deck:** in Desktop Mode, install the Linux file as above (in Konsole). The button
  then also shows in Game Mode.
- **Bazzite and other Homebrew users:** `brew install tarus13/tap/steam-update-all`, then
  `steam-update-all install`

**New in 1.3:** works in Steam Deck Game Mode (tested on a Steam Deck). In Big Picture and Game Mode the button now shows on your first visit to Downloads, instead of only after leaving and coming back, and it is ready within seconds even when Steam is slow to start.

**1.2:** the button appears right away when Steam starts or you leave Big Picture, and after a package or Homebrew upgrade the new version takes over by itself.

**1.1:** Homebrew support (tested on Bazzite); `brew upgrade` keeps it current.

After installing, fully quit Steam (**Steam menu > Exit**) and open it again. See the README for the safety notes.

The Windows program is not code-signed yet; check it against `SHA256SUMS.txt`. [Code signing policy](https://github.com/tarus13/steam-update-all/blob/main/CODE_SIGNING_POLICY.md)
