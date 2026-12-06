# Assets

Every non-code file in `companion-app/` and where it came from. Nothing here comes from Blizzard
or the game: no class icons, logos, screenshots, fonts or art of theirs. The repository and its
releases are public.

| File | Source | Licence |
|------|--------|---------|
| `app/icons/icon.svg` | Drawn by hand for this repository (the "look" pull request, 2026-12-06): a round wooden tavern sign with an aged-gold rim on a forged bracket, holding a foaming tankard engraved with an infinity sign. The owner chose it from three candidates (a heraldic shield, a campfire banner, this sign) after asking for "more of a wow theme". Genre shapes only, not derived from anyone's artwork; nothing of Blizzard's. The source of the sizes from 48 px up. | Original, made for this repository. Covered by the repository's licence once the owner chooses one. |
| `app/icons/tray.svg` | Drawn by hand in the same pull request: the sign without its bracket, rim and infinity heavier, for the tray and the 16 to 32 px icon sizes. | As above. |
| `app/icons/32x32.png` (also the tray icon, `src/tray.rs`), `128x128.png`, `128x128@2x.png`, `icon.png`, `icon.ico`, `icon.icns` | Generated from the two SVGs by `node app/tools/icons.js` (Playwright's Chromium draws them; the script writes the `.ico` and `.icns` containers itself). Rerun it after changing an SVG and commit the output. | As above. |
| Icons and illustrations inside `app/ui/index.html` (`i-*` and `art-*` symbols: friends, settings, folder, copy, check, alert; the tavern sign (a copy of `icon.svg`), the moon over an empty bench) | Drawn by hand for this repository in the same pull request, as inline SVG. | As above. |
| `../docs/screenshots/companion-app/*.png` | Pictures of the window with made-up friends, made by `node app/tools/screens.js`. | As above. |

The page (`app/ui/`) uses the system's fonts (Segoe UI Variable or Segoe UI on Windows; the
monospace code uses Cascadia Mono or Consolas) and no images, fonts or scripts from anywhere else.
