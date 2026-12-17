# engine

nisli runs on its own chromium build (cef 156 branch 8078, `proprietary_codecs=true ffmpeg_branding=Chrome`) so h.264, aac and hevc play. the prebuilt cef from spotify's cdn has none of those, so `tools/cef.ps1` is only for quick shell work.

## build

1. get the cef sources with `automate-git.py` (branch 8078, `--no-chromium-history`), windows sdk 10.0.28000 or newer, visual studio 2022.
2. gn args: `is_official_build=false proprietary_codecs=true ffmpeg_branding="Chrome" is_debug=false symbol_level=0 use_thin_lto=false chrome_pgo_phase=0`
3. apply `patches/*.patch` (paths in the diffs are relative to the chromium `src` folder, the third one is inside `src/cef`).
4. `autoninja -C out\Release_GN_x64 cef` (hours the first time, minutes for a patch change: `libcef.dll` only).
5. `python cef\tools\make_distrib.py --output-dir <dir> --distrib-subdir nisli_cef --minimal --x64-build --ninja-build --no-archive --allow-partial --no-docs --no-symbols`
6. `tools\engine.ps1 -Distrib <dir>\nisli_cef_minimal` flattens it into the layout the `cef` crate wants, then build nisli with `CEF_PATH` pointing at the output.

## patches

- `0001` extension windows report type "normal" (cef tabs are chrome popups, extensions like dark reader refuse those).
- `0002` `Extensions.triggerAction` works without a toolbar and from a tab session. nisli uses it for click-only extension buttons and the activeTab grant.
- `0003` the browser that gets focus becomes the last active one, so `lastFocusedWindow` follows the tab you are on.
- `0004` web store installs are accepted without the confirmation window.

## traps

- non-official chromium applies its field trial testing config and that kills sandboxed children (`error 1114` loading nisli.dll). nisli passes `disable-field-trial-config`.
- never send a devtools message from inside a devtools observer callback, chromium crashes. post a task instead.
