## 0.2.1 - toolbar and rail
- the third-row layout now has pinned extensions, extensions, downloads, memory and settings next to the address bar, and the row is only workspaces and bookmarks.
- extensions menu shows the real extension icons and has a pin button for each one.
- installing an extension from the web store no longer pops up a confirmation window.
- the rail scrolls when you have more bookmarks than room, and you can drag its inner edge to resize it.
- a bookmark with no name shows only its icon.
- downloads button on the rail, a gauge icon for the memory and cpu limiter.
- rewind is on by default.
- fixed the settings page highlighting the wrong button after scrolling.

## 0.2.0 - your own engine
- nisli now runs on a chromium 156 that was built on this pc with video codecs in it. h.264, aac and hevc play, so sites that showed "something went wrong" in their video player work now.
- extension popups that look for a normal window (dark reader) find the page you are on, and click-only extension buttons work from the extensions menu, including the activeTab grant.
- auto update: nisli checks for new versions on its own, downloads them in the background and asks you to restart. the first launch after an update opens this page.
- installer: themed setup, per-user install, default browser registration, silent mode with /S.
- rewind: searchable page history. screenshot command saves to pictures\nisli.
- history import from chromium browsers and firefox.
- startup setting to reopen your tabs or start on a fresh new tab.
- lots of devtools fixes in elements, console, sources, network and storage.

## 0.1.0 - first alpha
- tabs, command bar, workspaces, split view, vault, ad blocker, tab sleeping, own devtools.
