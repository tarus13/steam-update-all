An **Update All** button on Steam's Downloads page, just above "Up Next". One click starts
every update Steam is holding back, the same as clicking each game's own download button.

**Download**
- **Windows:** `steam-update-all.exe`. Double-click it and answer **Yes**. Double-click it
  again later to uninstall.
- **Linux:** `steam-update-all` (any x86_64 Linux: native, `~/.steam` or Flatpak Steam).
  Run `chmod +x steam-update-all && ./steam-update-all install`.
- Restart Steam once after the first install. `SHA256SUMS.txt` lets you check the downloads.

**Safety**
- Your Steam account is never touched. The button can only read the download list, start
  waiting updates, and look up the "Up Next" heading in your Steam language. A test fails
  the build if that ever changes.
- The program talks only to Steam on your own computer. It uses Steam's local debug port,
  the same one Decky Loader and Millennium use. Read "The trade-off you should know about"
  in the README before installing.
- Valve sets its own rules: this changes how Steam's interface looks, not any game, but
  this project can't promise how Valve will treat that.

macOS isn't supported yet.
