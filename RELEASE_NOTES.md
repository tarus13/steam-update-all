Adds an **Update All** button to Steam's Downloads page, in the desktop window and in Big
Picture (works with a controller; shown only when updates are waiting).

- **Windows:** download `steam-update-all-{{version}}-windows.exe`, run it and click **Yes**.
  Uninstall from **Settings > Apps > Installed apps**.
- **Linux:** download `steam-update-all-{{version}}-linux`, then run
  `chmod +x steam-update-all-{{version}}-linux && ./steam-update-all-{{version}}-linux install`

After installing, fully quit Steam (**Steam menu > Exit**) and open it again. See the README for the safety notes.

The Windows program is not code-signed yet; check it against `SHA256SUMS.txt`. [Code signing policy](https://github.com/tarus13/steam-update-all/blob/main/CODE_SIGNING_POLICY.md)
