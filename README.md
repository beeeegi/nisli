# nisli

my own browser for windows. rust on top of chromium (cef).

nisli means mist in georgian.

## what's in it

- vertical tabs, ctrl+k does everything
- tabs go to sleep when you're not using them
- adblock built in
- split view
- password vault
- devtools on f12, with a few extra panels for poking at sites (request catching, a decoder, per-tab proxy)
- no telemetry

## build

needs rust, the cef 156 binaries and ninja.

```
set CEF_PATH=C:\path\to\cef
cargo build --release
```

the exe ends up in `target\release`. `tools\pack.ps1` zips it up.

## license

GPL-3.0
