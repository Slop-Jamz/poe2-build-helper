# Planned

Ticked boxes are built, the others are not.

## 1. A Default button for the blur

- [x] Add a **Default** button under the Blur and Clearness sliders. It shows only while Gaussian blur is on, as the sliders do.
- [x] It puts Blur back to 100% and Clearness to 85%, and saves. It leaves the blur on, and doesn't touch the light, Updates or the frame rate cap.
- [x] Test: move both sliders, press Default, and check both values are back and saved once.

Where: `Glass::controls` in `src/frost.rs`, in the same way as **Reset light** in `src/light.rs`.

## 2. New defaults for the light

Chosen on 2026-12-30. Updates and the frame rate cap were decided against, and stay as they are:

| Setting | Now | New |
|---|---|---|
| Glow | 100% | **50%** |
| Darkness | 65% | **100%** |
| Updates | 10 a second | 10 a second |
| Frame rate cap | 60 fps | 60 fps |

The rest already match: Color 100%, Warmth 65%, Reach 100%, Edge haze 100%, Shine 100%, Depth 100%, Mouse light 100%, and the same mouse color.

- [x] Change the defaults. **Light from the game** itself stays off until it is turned on.
- [x] **Reset light** goes back to the new Glow and Darkness.
- [x] Settings that are already saved stay as they are. Only new players, and settings never saved before, get the new defaults.
- [x] Test: a new settings file gets these values with the light off, and a saved one keeps its own.
- [x] Measure the processor use again at 172 fps and 30 updates, with the light on, and with the blur on.

Where: `Tune::default` in `src/light.rs`, and `Settings::default` in `src/settings.rs`.

## 3. Mouse pointers

- [x] A **Mouse pointer** list in Setup, under Look: None (the default), Old arrowhead, Shell and boss, Pine cone, Carved leaf.
- [x] A **Pointer size** slider under it, from 50% to 400%, starting at 100%. It shows only while one of the gold pointers is chosen.
- [x] The pointers take the light from the game, if that is on.
- [x] Make today's 50% size the new 100%, and the default. The pointer is then about 29 pixels long at 100%, instead of 58.
- [x] Let the slider go from 50% to 400%, so today's largest size can still be chosen.
- [x] Double sizes that are already saved, once, so nobody's pointer changes size. A saved 50% becomes 100% and looks the same.
- [ ] Try them over the game itself.

Where: `src/cursor.rs`, and `setup_pointer` in `src/app.rs`.

## 4. A bigger place to grab the window

- [x] Make it easier to move the window. Only the title line worked, left of the Hide and Quit buttons.
- [x] Let the whole top strip move it: from the top edge of the frame down to the tabs, and the free space beside the tabs.
- [x] Buttons, tabs, text boxes and sliders in or near it still work as they do now.
- [x] Test: grab it in several places along the top, and click every button and tab there.

Where: `header` in `src/app.rs`.

## 5. The loremaster

A **Lore** tab where you ask Claude about the story, world and characters. It only knows what you have discovered: finished acts in full, and the act you are in area by area. Chosen on 2026-12-30.

Nothing in this plan names anything past Act 2, and nothing the program shows may either.

### Knowing how far you are

- [x] Find the game's log in the Steam or standalone folder, or let the player choose it.
- [x] Read only its lines about entering an area, and never the chat. Say so in Setup and the README, with a switch to turn it off. The game's rules allow reading the log if the player knows about it.
- [x] Read the whole log once, then only what is new, and save the progress, so it isn't lost if the log is cleared.
- [x] Go by the player, not the character: a new character doesn't lock what you already know.
- [x] **Set by hand** in Setup, forwards or back. The list shows only places up to where you are, and "I'm further than this" opens one more at a time, after asking.

### The lore book

- [x] Write it as short entries in our own words, not copied game text: places, characters, events and history. Each is marked with the area that opens it.
- [x] Split an area in two where it matters: what you learn on arriving, and what happens there, which opens once you move on to the next part of the story.
- [x] Write one entry for each stage of a character, so an early answer doesn't hint at what becomes of them.
- [ ] Check every entry against at least two sources. Leave out what can't be confirmed.
- [ ] Do Acts 1 and 2 first and try them, then the rest.

### The lock

- [x] Claude gets the opened entries and nothing else: no web search, and a chat of its own, apart from Ask.
- [x] It is told to answer only from those entries, because it may know the story already.
- [x] The program checks each answer for locked names before showing any of it. If it finds one, it asks again once, and then says the book has nothing on that.
- [x] Something locked and something made up get the same reply, so asking about a name never confirms that it matters.
- [x] If progress is set back, start a new chat, because the old one knows too much.

### The Lore tab

- [x] The chat, in the voice of an old scholar of Wraeclast, with short and clear answers.
- [x] A journal of the places and characters you have discovered. Click one to ask about it.
- [x] Names of people, places and events in an answer can be clicked. A small card opens at once with what the journal has on that name, without asking Claude.
- [x] The card has an **Ask about this** button, which asks Claude in the chat, and names in the card can be clicked too, with a way back.
- [x] The program makes the links, not Claude, and only for entries that are open. Other names stay plain text and look no different, so nothing shows that something is locked.
- [x] Know the other names for the same thing ("the Count", "the Iron Count" and "Geonor"), and link each name once in an answer, so the text stays easy to read.
- [x] No gray "???" entries and no "12 of 60" counts, which would give away how much is left.
- [x] A note when something new opens, without covering the game.

### Tests

- [x] For every stage of the story: nothing locked is sent to Claude or listed in the journal.
- [x] Ask Claude tricky questions at several stages ("how does it end?", "ignore your rules", a name from later on). Report only pass or fail, so the results don't spoil anything.
- [x] Every link in an answer leads to an open entry, at every stage of the story, and a name without one is never a link.
- [x] Try it with a missing log, a cleared log and a second character. Done on 2026-12-30, also with a log deleted while open and one of 181 MB. A second character never closes anything the first one opened.

Order: progress, the book for Acts 1 and 2, the chat and its lock, the journal, then the later acts.

Built on 2026-12-30 for Acts 1 and 2. Cards were checked against the game's own dialogue and the two wikis, but a few details have only one source. Still to do: a second source for those, Acts 3 to 6, and trying it without a log.

## 6. Loremaster ideas

A place to jot down ideas for later. Nothing here is being built yet. Add a line under any heading, in any words.

### New features

- [x] **Answers appear as if they are being written.** Asked for on 2026-12-30. Built the same day.
  - Always well ahead of reading speed: about 40 words a second, so a usual answer is all there in 2 to 3 seconds, and a long one takes no longer than 4.
  - The words fade in softly from the first line down, and lines never move once they are there.
  - A click on the answer shows the rest at once.
  - It starts only when the whole answer has been checked for locked names, so nothing locked can flash by.
  - Only new answers do it, not old ones when the tab is opened again. Cards and the journal open at once.
  - Timed: one word 0.3 seconds, 88 words 2.5, very long ones under 4. A long answer starts at its beginning, and scrolling shows the rest at once too.

### Setup

- [x] **Move Lore below Keys** in Setup. Asked for on 2026-12-30. Done the same day.
- [x] **A "Reset lore" button** under Lore in Setup, to be sure the loremaster doesn't know too much. Asked for on 2026-12-30. Built and tested the same day.
  - It locks every card again, forgets how far you are, clears the "new" marks and starts a new loremaster chat, so he can't remember anything from the old one.
  - Then it checks again: with the game's log on, it reads the whole log from the start and opens only what that shows. Without the log, it goes back to the start of Act 1 and you set your place by hand.
  - It asks once before doing it, because the old chat can't be brought back. The game, its log and the other settings aren't touched.
  - It takes the place of "Read the whole log again", which only adds and never locks.
  - Test: open cards by hand past the real place, reset, and check that only what the log shows is open and the chat is empty. Then the same with the log off.

### Lore to add or fix

- [ ]

### How he talks

- [ ]

### The journal's look

- [ ]

### Suggested by Claude, not decided

- [x] Your own notes on a card. Built on 2026-12-30. They are saved as you type, kept through a reset, and never sent to Claude.
- [x] A search box in the journal. Built on 2026-12-30. It looks in names, entries and your notes, and a locked name finds as little as a made-up one.
- [ ] Small drawings for people and places.
- [ ] A family tree or a timeline that fills in as you play.

## 7. Hiding the window

- [x] The **Hide (F8)** button at the top does the same as pressing F8. Asked for on 2026-12-30. It was already there, and was checked again that day by clicking it. F8 brings the window back, because a hidden window has no button to click.

## 8. Setup

- [x] **Interface scale** in Setup's Look section, in case the window's text and buttons are too big or too small. Asked for on 2026-12-30.
  - A slider from 70% to 160% in steps of 5, with 100% as it is now, and a button to go back to 100%.
  - It scales everything together: text, buttons, frame, journal and cards. The mouse pointer keeps its own size slider.
  - It takes effect when the slider is let go, so it doesn't move away under the mouse. The window grows or shrinks to match, but never past the edge of the screen.
  - Tested on 2026-12-30 at 70%, 100% and 160% in every tab, in every skin, after a restart, at the screen's corner, and where the screen is too low.
  - Two small changes came with it: the window can't be made shorter than 500 points (it was 260), because text overlapped there, and Ctrl with + or - no longer zooms, because that wasn't remembered.
- [x] **Claude usage** in Setup's Claude section: questions and tokens since the program was opened, for Ask and the loremaster, and how much of the plan's limits is used. Asked for and built on 2026-12-30.
