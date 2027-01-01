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
| F8 | Shows or hides the window. For a button to click instead, choose a **Widget** in Setup: a medallion or an old tome stays on the screen while the window is hidden, and you can drag it where you want it |
| F9 | Adds the screenshot you copied with Win+Shift+S to your question |

- **Ask:** type a question or press one of the quick ones. Claude is told your gear, skills, totals and what changed since the last read, passives, currency, notes and guide progress. It can search the web and nothing else on your computer.
- **Characters:** the list beside the title switches between characters or adds one. Each has its own chat, link, notes, build guide and build, and its own journal and loremaster in the Lore tab. When the game's log shows that another character started, the app asks who you are playing. Currency, keys and guide ticks are shared, since the stash and Atlas are too.
- **Guides:** the endgame trees come with it. Press **Update** or **Add a section** there and tell Claude what to change, such as another tree to farm. It looks up the nodes, and a button under the answer puts them in the guide. Ticks carry over, and **Undo last change** brings the old version back. You can also save any answer or paste a guide of your own.
- **Pages used:** under each answer, what Claude read for it. **This is wrong** makes it check those pages again, and any rule it learns can be added to your notes. Setup has the whole log.
- **Rates:** what each currency is worth, from [poe2scout.com](https://poe2scout.com), and a converter. Fetched at most once an hour while you use the program.
- **Rates, Stash value:** what your stash is worth, and a graph of how that changes. On that page, F9 takes a picture of the stash tab that is open in the game, also while the window is hidden. Press it once for each tab. Tabs with a fixed place for every item (currency, essence, runes, soul cores, idols, augments, breach, delirium, ritual, expedition, abyss and fragments) are counted at once from where things are, without Claude. Press it again on such a tab to replace its count. Claude counts the other tabs when you press **Count**, and names what is in the currency tab's free slots. A question mark marks an amount that was hard to read. Check the list, then save the total. For an exact amount of one item, point at it in game, press Ctrl+C, then **Add copied**. It prices currency and other things that stack, and you add your own estimate for gear. Your tabs can stay private: the game offers no way for tools to read Path of Exile 2 stashes.
- **Lore:** the loremaster, who is Claude, answers questions about the story, and the journal keeps a card for each person, place and event. Both know only what you have discovered: finished acts, and the act you are in area by area. Click a blue word for its card. The timeline puts what you know in order, from the oldest events down to your own journey, with the day you first reached each area. The journal has a search box, and room for your own notes on each card, which stay on your computer. **Reset lore** in Setup locks everything and checks again what you have discovered. **Unlimited mode**, also in Setup, opens the whole story for those who have finished it, and keeps your progress for when you turn it off. The cards cover the six acts of the story. `data/lore.json` holds all of them and `data/timeline.json` the events, so both have spoilers.
- **Build:** optional. Load a build from a Path of Building code, a `.build` file, or a Maxroll, pobb.in or pob.codes link to see what separates your character from it.

The keys can be changed in **Setup**. So can the look: **Skin** switches between worn bronze, unearthed gold and the original, **Mouse pointer** has four arrowheads of old gold to use over the window in place of the usual pointer, **Font** has Thornwrought, a worn gothic font made for this program, and lists any `.ttf` or `.otf` file you put in the fonts folder, **Interface scale** makes everything bigger or smaller, **Drop shadow** turns the shadow around the window on or off, and **Light from the game** (off unless you turn it on) lights the metal and stone with the colors on the screen around the window, as they change, and with your mouse. While it is on, sliders under it set the glow, colors, darkness, reach and more. **Gaussian blur** (also off unless you turn it on, in either skin) makes the window like frosted glass, with a blurred view of the game behind it. In worn bronze and unearthed gold only the frame stays worn then, and all inside it is flat. While it is on, Windows leaves this window out of screenshots, recordings and screen sharing. **Frame rate cap** limits how often the window draws.

## What it does and doesn't touch

It reads the clipboard once for each press of a key or button. On the **Stash value** page, F9 instead reads the left half of the game's window once for each press. Pictures of tabs that it can't count by itself go to Claude when you press Count. None are saved. With **Light from the game** or **Gaussian blur** on, it also looks at the screen around and behind the window ten times a second, or as often as you set with **Updates**, while the window shows. It keeps only average colors for the light, and a small blurred picture for the blur, and never saves or sends them. The [game's policy for tools](https://www.pathofexile.com/developer/docs#policy) says a tool may read the screen once per key press, so turn them on at your own risk. If you let it, for **Lore**, it reads the game's log file as you play, and uses only the lines that name an area you entered. It never reads or changes the game itself, sends it input, or refreshes poe.ninja for you. Your settings, chat and guides are in `%APPDATA%\poe2-build-helper`. Your questions and screenshots go to Claude.

## Building it

`cargo build --release` on Windows, or add `--target x86_64-pc-windows-gnu` with MinGW elsewhere. Tests: `cargo test`.

The Thornwrought font is drawn by `fonts/make_font.py`: run `python fonts/make_font.py fonts/thornwrought.ttf` (needs numpy) after changing it.

After a game patch, update the passives and gems from a [Path of Building 2](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2) checkout: `python data/make_data.py <checkout> 1_0`.

This product isn't affiliated with or endorsed by Grinding Gear Games in any way. Game data is (c) Grinding Gear Games, taken from Path of Building 2 (see `data/LICENSE-path-of-building.txt`). The lore cards are written in our own words from the game's story, with help from the [Path of Exile 2 Wiki](https://www.poe2wiki.net), the [PoE Wiki](https://www.poewiki.net) and [PoE2DB](https://poe2db.tw).
