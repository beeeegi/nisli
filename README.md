<p align="center">
  <img src="brand/nisli-icon-128.png" width="96" alt="">
</p>

<h1 align="center">nisli</h1>

<p align="center">
  a browser for people who live in it.<br>
  quiet, light, and a dream for programmers.
</p>

<p align="center">
  <img src="brand/readme/ram.svg" width="640" alt="memory use, nisli vs opera gx">
</p>

---

nisli means mist in georgian. it's chromium underneath (so sites just work) with everything else rebuilt in rust: the window, the tabs, the command bar, the devtools. no electron, no webview.

## why

i used opera gx for years. it's great until you look at task manager. so i built the browser i actually wanted:

<img src="brand/readme/compare.svg" width="100%" alt="feature comparison: nisli, opera gx and chrome">

## ctrl+k

press ctrl+k and type. a url, a search, or any of the ~50 commands. no menus to dig through.

<img src="brand/readme/g1-bar.gif" width="100%" alt="searching github and switching theme from the command bar">

```
gh tokio runtime       search github
yt lofi                search youtube
w rust lang            wikipedia
split                  two pages side by side
sleep                  put every other tab to sleep
theme moss             change colours
```

every shortcut can be rebound from the bar too.

## rewind

type a few words you remember from any page you read and the address bar finds it, even if you forgot the site. nisli saves the text of pages as you read them, only on your computer, in one file you can delete. it's off until you turn it on (ctrl+k, type rewind), and it skips private windows, password pages, mail and banks.

## devtools

f12 opens nisli's own devtools, not chrome's. all the usual stuff is there (elements, console, sources, network, storage) plus the things i always wanted when poking at a site:

- `forge` catches requests before they leave, lets you edit them or fake the reply
- `x-ray` grades headers, cookies, csp and tls in one look
- `secrets` scans scripts and responses for leaked keys
- `sinks` flags `innerHTML`, `document.write` and friends as they run
- `jars` saves logins and replays one request as every saved user
- `proxy` sends just one tab through burp or tor

right click anything, inspect. ctrl+shift+c picks. styles update live while you nudge them with the arrow keys.

<img src="brand/readme/g4-inspect.gif" width="100%" alt="picking an element and growing its font size live">

and forge, catching a request and answering it with a fake reply:

<img src="brand/readme/g5-forge.gif" width="100%" alt="forge catching an api call and faking an admin response">

## tabs that get out of the way

anything you haven't touched in a while goes to sleep and gives its memory back. one command puts everything else to sleep right now.

<img src="brand/readme/g3-sleep.gif" width="100%" alt="putting tabs to sleep from the command bar">

split view puts two pages side by side, and workspaces keep work and everything else apart.

<img src="brand/readme/g2-split.gif" width="100%" alt="split view, then a new workspace">

## the rest

- bring everything over from opera, chrome, edge, brave, vivaldi or firefox: bookmarks, history, extensions and passwords
- password vault behind a pin
- session restore, history, downloads
- updates itself
- chrome web store extensions
- screenshot any page from the command bar
- 7 themes, all of them dark

not yet: sites that need h.264 video (netflix-style streaming), mac and linux. the h.264 part needs a self-built chromium, that's what i'm working on now.

## build

windows only for now. you need rust, plus cmake and ninja on your path (both ship with the visual studio build tools). `tools\cef.ps1` fetches the cef binaries that match the crate.

```
powershell -ExecutionPolicy Bypass -File tools\cef.ps1
set CEF_PATH=%LOCALAPPDATA%\cef
cargo build --release
target\release\nisli.exe
```

`tools\pack.ps1` makes a zip for releases.

## installer

grab `nisli-setup` from the [releases page](https://github.com/beeeegi/nisli/releases) and run it. one exe, no admin, themed like the browser. it unpacks nisli into your user folder, adds start menu and desktop shortcuts, bundles the visual c++ runtime so a fresh windows needs nothing else, registers nisli so you can pick it as your default browser (settings > apps > default apps), and uninstalls cleanly from settings > apps.

to build it yourself:

```
tools\pack.ps1
tools\installer.ps1
dist\nisli-setup-0.1.0.exe
```

`/S` installs silently. your history, bookmarks and logins stay put on uninstall unless you say yes when it asks about deleting data.

## contributing

i really want people to jump in. this started as my own thing but it only becomes something meaningful if more people build it with me. bugs, ideas, a fix for one typo, a whole new devtools panel, all of it is welcome. open an issue or just send a pr.

and if you like where this is going, a star means a lot ⭐

## license

GPL-3.0. use it, fork it, change it, but keep it open.
