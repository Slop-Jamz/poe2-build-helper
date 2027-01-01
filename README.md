# PoE 2 Build Helper

A small window over Path of Exile 2 where you ask Claude about your own character: what to do next, what to buy with your currency, what to farm, and which of these items is best. It also keeps your guides open in game, with steps you can tick off.

## Setting it up

1. Run `poe2-build-helper.exe` (Windows 10 or 11) and put the game in Windowed Fullscreen.
2. The chat uses [Claude Code](https://code.claude.com/docs/en/setup) with your own Claude plan, so there is no API key. If it isn't installed, **Setup** shows how.
3. In **Setup**, paste the address of your character's page on poe.ninja, and write any notes Claude should always know.
4. Under **Setup, Build guide**, paste the web page of the build you follow. Guides that show one version at a time need each version copied in: choose it, press Ctrl+A and Ctrl+C, then press **Add copied page**.

## Using it

| Key | What it does |
|---|---|
| F7 | Opens your poe.ninja page. Refresh there, copy the Path of Building code, and press F7 again |
| F8 | Shows or hides the window |
| F9 | Adds the screenshot you copied with Win+Shift+S to your question |

- **Ask:** type a question or press one of the quick ones. Claude is told your gear, skills, totals and what changed since the last read, passives, currency, notes and guide progress. It can search the web and nothing else on your computer.
- **Characters:** the list beside the title switches between characters or adds one. Each has its own chat, link, notes, build guide and build. Currency, keys and guide ticks are shared, since the stash and Atlas are too.
- **Guides:** the endgame trees come with it. Press **Update** or **Add a section** there and tell Claude what to change, such as another tree to farm. It looks up the nodes, and a button under the answer puts them in the guide. Ticks carry over, and **Undo last change** brings the old version back. You can also save any answer or paste a guide of your own.
- **Pages used:** under each answer, what Claude read for it. **This is wrong** makes it check those pages again, and any rule it learns can be added to your notes. Setup has the whole log.
- **Rates:** what each currency is worth, from [poe2scout.com](https://poe2scout.com), and a converter. Fetched at most once an hour while you use the program.
- **Build:** optional. Load a build from a Path of Building code, a `.build` file, or a Maxroll, pobb.in or pob.codes link to see what separates your character from it.

The keys can be changed in **Setup**.

## What it does and doesn't touch

It reads the clipboard once for each press of a key or button. It never reads or changes the game, sends it input, or refreshes poe.ninja for you. Your settings, chat and guides are in `%APPDATA%\poe2-build-helper`. Your questions and screenshots go to Claude.

## Building it

`cargo build --release` on Windows, or add `--target x86_64-pc-windows-gnu` with MinGW elsewhere. Tests: `cargo test`.

After a game patch, update the passives and gems from a [Path of Building 2](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2) checkout: `python data/make_data.py <checkout> 1_0`.

This product isn't affiliated with or endorsed by Grinding Gear Games in any way. Game data is (c) Grinding Gear Games, taken from Path of Building 2 (see `data/LICENSE-path-of-building.txt`).
