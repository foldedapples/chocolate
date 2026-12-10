# Kestrel

A fork of [CNF Larp](https://github.com/larpcity/larp) (itself a modified version of [VIctory](https://github.com/Marvisak/VIctory), a
compatibility layer) that runs an Xbox Series title natively on Windows from
files the user supplies.

**This repository contains no game files, code or assets.** You need your own
copy of the game. It is not affiliated with or endorsed by the game's
developer or publisher.

## Credits

- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and its
  contributors is the base of everything here. Licensed GPL-3.0-or-later; so
  is this fork.
- **[XCL](https://github.com/ivall/xcl)** by ivall and its contributors
  (GPL-2.0-only) was used as a reference for how the same title behaves under
  another layer. Fixes inspired by it were written anew in VIctory's code.

## Building

Requirements: Windows 10/11 x64, Rust (pinned in `rust-toolchain.toml`), a
C++17 compiler, and `dxc` (the one `DXC` names, else the newest of the Windows
Kits, else `dxc` on the path).

```powershell
cargo build --release -p kestrel
target\release\kestrel.exe run <game dir>\<the title's exe> --execute
```

## Fork identity

- Executable: `kestrel.exe`. Window class: `kestrel`.
- Cache and data: `%LOCALAPPDATA%\kestrel\cache` and `\data` (override
  with `LARP_CACHE_DIR` / `LARP_DATA_DIR`), separate from stock larp's
  `%LOCALAPPDATA%\larp`.
- `LARP_*` environment variables are kept for launcher compatibility.
- See [NOTICE.md](NOTICE.md) for upstream attribution and pinned commits.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
