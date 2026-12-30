# PoE 2 Build Helper

A small window over Path of Exile 2 that compares your character with a build you follow and shows what to do next: passives, gems and gear.

## Using it

1. Run `poe2-build-helper.exe` (Windows 10 or 11) and put the game in Windowed Fullscreen.
2. In **Setup**, load a build: a Path of Building code, a Build Planner (`.build`) file, or a Maxroll, pobb.in or pob.codes link. On other sites, copy the Path of Building code.
3. Paste the address of your character's page on poe.ninja.
4. Press **F7** to open that page. Refresh your character there, copy its Path of Building code, and press **F7** again.

**F8** shows and hides the window. Both keys can be changed.

## What it does and doesn't touch

It reads the clipboard once for each press of the refresh key. It never reads or changes the game, sends it input, or refreshes poe.ninja for you. Settings are in `%APPDATA%\poe2-build-helper`.

## Building it

`cargo build --release` on Windows, or add `--target x86_64-pc-windows-gnu` with MinGW elsewhere. Tests: `cargo test`.

After a game patch, update the passives and gems from a [Path of Building 2](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2) checkout: `python data/make_data.py <checkout> 1_0`.

This product isn't affiliated with or endorsed by Grinding Gear Games in any way. Game data is (c) Grinding Gear Games, taken from Path of Building 2 (see `data/LICENSE-path-of-building.txt`).
