# UC-rust

Unknown's Collection in Rust. It continues the C# mod [UnknownsCollection](https://github.com/DaUnknown-0/UnknownsCollection), which gets no new versions any more.

## Playing it

* **You have our C# mods:** update them in the Mod Manager of TOR - Forgotten Fixes. The last C# versions (Forgotten Fixes 1.10.1, [Useful-TOR-stuff](https://github.com/DaUnknown-0/Useful-TOR-stuff/releases/latest), and its siblings)
  fetch the Rust versions by themselves and ask for a restart. All our mods that are installed change over together, the settings stay. If a start does not reach the main menu, the C# mods come back by themselves.
* **New installation:** install The Other Roles 4.8.0 from [its release page](https://github.com/TheOtherRolesAU/TheOtherRoles/releases), then unpack `tor-mods-rust-setup.zip` from the newest release of
  [FF-rust](https://github.com/DaUnknown-0/FF-rust/releases/latest) into the folder of the game.

The Other Roles is switched when every mod that builds on it is in Rust, its pictures and sounds come from the copy of the player. Please do not unpack the other files by hand.

Every mod has its own releases and its own version: three numbers for a full version, a fourth for the test versions after it, which the Mod Manager only offers with "Test Versions" on. It shows and
installs the updates one by one. Players need the same version of each mod they both have, and a mod in Rust only fits the same mod in Rust; the Mod-Sync in the lobby fetches the version of the host.
The Rust versions exist for the 32-bit game (Steam, itch.io). In the 64-bit game (Epic Games, Microsoft Store) the last C# versions stay.

## Building it

```
git clone https://github.com/DaUnknown-0/UC-rust
cd UC-rust
bash build.sh
```

Needed are Rust (1.99.0) with the target `i686-pc-windows-msvc`, the MSVC build tools, the .NET SDK 8, Python 3 and Git Bash. The Other Roles 4.8.0, which the
loader is built against, is downloaded from its release page. The result is `out/mods/UnknownsCollection-rust.zip`. The files of a release are built by GitHub Actions from this
source (`.github/workflows/release.yml`).

* `mods/uc`: the mod, one crate per area.
* `mods/uc_res`: its texts and small files.
* `crates`: what all our Rust mods use, a copy for this repository (Il2Cpp runtime and hooks, bindings for the game and for The Other Roles, windows, messages, zip, HTTP, JSON).
* `loader`: the small .NET part that BepInEx needs, and the switch between C# and Rust.

## License and origin

GPL-3.0-or-later, see `LICENSE`. Copyright (C) 2026 DaUnknown-0. A port of Unknown's Collection, an add-on for [The Other Roles](https://github.com/TheOtherRolesAU/TheOtherRoles) (GPL-3.0) that is built after its code. Not affiliated with Among Us or Innersloth LLC.
