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
- [x] Check every entry against the game's own lines. Done on 2026-12-30 by fact checkers who hadn't written them. They read all 227 entries, and more than half needed a fix. Most told something a little too early, and 15 were plainly wrong.
- [x] A second, fresh check of all 245 entries. The 25 that needed it were corrected on 2026-12-30.
- [x] Open background from the first game at the start: 13 cards. The rest stay closed until the story reaches them.
- [ ] Find a second source for the details that have only one. The wiki pages saved on 2026-12-30 gave one for 10 of 213, and most of the rest are things only one character says. They are listed in `dist/lore-one-source.md`, on your computer only. The second list there is for later, because it has spoilers.
- [x] Acts 1 and 2 first, then Acts 3 to 6. Written on 2026-12-30: 138 cards for all six acts.
- [x] 48 more cards from the texts you can read in the game, on 2026-12-31. A separate checker read them all, and its findings are fixed. That makes 186.
- [x] Changes to 10 older cards that those texts suggest, on 2026-12-31. Checked too, and the findings are fixed.
- [x] An ending card, on 2026-12-31. It opens when the game's log shows the area after the last fight, and only for a character that has been in the last area. Checked by a separate agent. Not tried in the real game.
- [x] 9 more cards for gaps in Acts 1 and 2, more detail on 3 older cards, and the Empire's years on the timeline, on 2026-12-31. Checked by a separate agent.
- [ ] Try the cards while playing, and note below what reads badly or opens at the wrong time.
- [ ] The very end of the story has no area of its own, so no card tells it yet.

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

Built on 2026-12-30.

After the review of that day:

- [x] The lock also catches names in small letters, in the plural, split over two lines or in bold. Everyday words such as "way" no longer count as names.
- [x] The list of places in Setup names only areas you have been in, and leaves out those you passed by.
- [x] A damaged file of yours is kept under another name, and the window says so. One that can't be opened is never written over.
- [x] The log is looked for again every few seconds if it is missing.
- [x] Only one copy of the program at a time, because two would write over each other's chats, settings and progress. Opening it again brings up the window that is already there, also when it is hidden or minimized. Built on 2026-12-31.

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

- [x] **Unlimited mode** under Lore in Setup, for people who have finished the story and want to explore all of it. Asked for and built on 2026-12-30.
  - Off by default, and it asks first, because it spoils everything. The first page of the Lore tab offers it too.
  - Every card is open at its last entry, and the loremaster may talk about all of them. He still answers only from the cards.
  - Progress is kept, and the game's log still adds to it. Turning it off closes the rest again and starts a new loremaster chat.

### Lore to add or fix

- [ ] Amnaah rests on one line for a quest that may have been cut from the game. If you never meet that quest, should the card go?
- [ ]

### How he talks

- [ ]

### The journal's look

- [ ]

### Suggested by Claude, not decided

- [x] Your own notes on a card. Built on 2026-12-30. They are saved as you type, kept through a reset, and never sent to Claude.
- [x] A search box in the journal. Built on 2026-12-30. It looks in names, entries and your notes, and a locked name finds as little as a made-up one.
- [x] A timeline that fills in as you play. Explained in section 9. Built on 2026-12-31.
- [ ] A family tree, later. Explained in section 9.
- Shelved on 2026-12-31: small drawings for people and places. The first three samples were not liked. The idea stays in section 10.

## 7. Hiding the window

- [x] The **Hide (F8)** button at the top does the same as pressing F8. Asked for on 2026-12-30. It was already there, and was checked again that day by clicking it. F8 brings the window back.
- [x] A small widget stays on the screen while the window is hidden. **Widget** in Setup, under Look, chooses a medallion, an old tome or none, and none is the default. Click it to open the window, or drag it anywhere. It remembers its place, and never takes the keyboard from the game. Asked for and built on 2026-12-31.
- [x] **Widget size** under the list, from 50% to 300%. It shows while a widget is chosen, and the widget is on the screen while you point at the slider. It doesn't change with Interface scale. Asked for and built on 2026-12-31.
- [ ] Try the widget over the running game.

## 8. Setup

- [x] **Interface scale** in Setup's Look section, in case the window's text and buttons are too big or too small. Asked for on 2026-12-30.
  - A slider from 70% to 160% in steps of 5, with 100% as it is now, and a button to go back to 100%.
  - It scales everything together: text, buttons, frame, journal and cards. The mouse pointer keeps its own size slider.
  - It takes effect when the slider is let go, so it doesn't move away under the mouse. The window grows or shrinks to match, but never past the edge of the screen.
  - Tested on 2026-12-30 at 70%, 100% and 160% in every tab, in every skin, after a restart, at the screen's corner, and where the screen is too low.
  - Two small changes came with it: the window can't be made shorter than 500 points (it was 260), because text overlapped there, and Ctrl with + or - no longer zooms, because that wasn't remembered.
- [x] **Claude usage** in Setup's Claude section: questions and tokens since the program was opened, for Ask and the loremaster, and how much of the plan's limits is used. Asked for and built on 2026-12-30.
  - Since 2026-12-31 it adds both up, and counts what searching the web takes and questions that were stopped.

## 9. The timeline

Built on 2026-12-31, but for the family tree. Tried on a copy of your progress with the real log, not over the running game.

**As built.** 87 events, each resting on a journal card, checked twice by a separate agent. Oldest at the top, your own journey at the bottom, with the day you first reached each area. A test makes sure that nothing shows early, at every point of the story. Two things differ from the plan below:
- A few old tales have no date and no certain place. They stand at the very top under "Long ago", which says so, instead of staying off the timeline.
- Every area of your journey has its date beside it. An area set by hand has none, because only the log knows the day.

**The plan as it was:**

**What you see.** A third button in the Lore tab, next to Loremaster and Journal. It opens a long strip of the same paper, which you scroll from the oldest events at the top to your own journey at the bottom. A line of ink runs down the left side. Each event is a dot on it, with a few words, and a date where the game gives one. With what you have found so far it would look about like this:

```
   LONG AGO
   o  Orbala makes the Horn of the Vastiri
   |
   o  Balbala leads foreign warriors into the Halani Gates
   |
   THE ETERNAL EMPIRE
   o  The last battle against the Empire, in the Red Vale. The clans of Ogham win their freedom
   |
   TWENTY YEARS AGO
   o  Kitava is slain
   |
   BEFORE YOUR JOURNEY
   o  Count Geonor goes into the Grelwood at night
   |
   YOUR JOURNEY
   o  The hanging at Ogham
   o  Clearfell takes you in
```

**How it fills in.** Every event belongs to an area, like the cards do, and shows only once you have been there. Something you learn late can belong near the top, so the strip fills in from the middle as well as at the end. New events get the red dot that new cards have, and write themselves in the first time you look.

**No hints.** Nothing shows where an event is missing: no gaps, no question marks and no count. A heading like "Long ago" appears with its first event.

**Clicking.** An event opens its journal entry. An entry that is on the timeline gets a small "On the timeline" button that goes the other way.

**Dates.** The game rarely gives a year. So each event has one of three kinds of date, and the strip never pretends to know more:
- Said in the game, such as "twenty years ago".
- Only known to be before or after something else. It stands in the right place, without a date.
- Not known. It stays off the timeline, and is only in the journal.

**The family tree.** People who belong together, joined by lines: married, parent, ruler of, sworn enemy. It works best as a button on a person's entry ("Who belongs to whom") that shows only that person and those next to them, because one big tree for everyone would not fit a small window. A line shows only when you know both people and what joins them.

**What it needs.**
1. A list of events with their area, place in time, kind of date and source. About 40 for the whole story.
2. A run of the fact checker over it, since the order of events is easy to get wrong.
3. The drawing of the strip, then scrolling, clicking and the red dots.
4. A test that no event or line shows before its area, at every point of the story.
5. The family tree, after you have tried the timeline.

**To decide together**
- [x] Oldest at the top, or your own journey at the top? Oldest at the top.
- [x] Should your own journey list every area with the date you reached it? The game's log has those dates. Yes, with dates.
- [x] Is the family tree wanted at all, or is the timeline enough? Not for now.

## 10. The drawings (shelved)

Not built. This explains how it would work, so that you can change it first.

**What you see.** A small ink drawing at the top right of a journal entry, about as wide as a third of the page, in the same brown ink as the lines on the paper. The name stands beside it and the text runs below. The card that opens from a blue word shows it too, smaller. The names on the left of the journal stay as they are, because drawings would make that list too long.

**How they appear.** The first time you open an entry the drawing is inked in from top to bottom in about a second. After that it is just there. A closed card has no drawing and no empty frame, so nothing hints at it.

**What is drawn.** Not everything needs a portrait:
- People: a head or a figure with one thing you would know them by, such as a hood with two bright eyes, or a smith's hammer.
- Places: a small view, such as a gate, a tree or a tower.
- Things and events: a single object, such as a sword, a horn or a noose.
- A card that grows can get a second drawing, if the person has changed.

**How they are made.** Three ways, and the first is what I suggest:
1. I draw them as lines, the way the frames and the font were made. They are original, match each other, and can be published with the app. Faces will be simple, closer to woodcuts than to portraits.
2. An image generator. Richer pictures, but it needs an account that may cost money, and keeping over a hundred of them in one style is hard.
3. Pictures from the game. They look right at once, but they belong to its makers, so they could only stay on your computer.

**Size.** One color each, about 20 KB, so roughly 3 MB more for the whole app.

**What it needs.**
1. Three samples in the journal: one person, one place, one thing. You choose or change the style before anything else is drawn.
2. The rest of Acts 1 and 2, in batches that you look at.
3. The later acts. I check those myself and show you none, so that they spoil nothing.
4. A test that a closed card never shows a drawing.

**To decide together**
- [ ] Which of the three ways?
- [ ] Brown ink only, or a little red as well?
- [ ] People only at first, or all kinds?
- [ ] Which three cards for the samples?

## 11. A journal for each character

Built on 2026-12-31, and not tried with a real new character yet. Asked for on 2026-12-31: choose which character you are playing, so that the lore follows that character.

**Changed by the merge on 2026-12-31.** Version 0.5.0 already has the menu, beside the title, with adding, naming and removing a character. Each has its own chat, link, notes and build. The lore uses that menu instead of a second one.

**Steps**
1. [x] Separate journal, card notes, unlimited mode and loremaster chat for each character. Built and tested on 2026-12-31.
2. [x] "Reset lore" skips the parts of the log that another character played. Built and tested on 2026-12-31.
3. [x] Noticing a new character, and asking. Built and tested on 2026-12-31 with a made-up log.

**What you see.** The menu beside the title. Pick another character and the journal and the loremaster change to that character at once.

**Choosing a character**
- [x] The menu lists your characters. Point at one to see its furthest area. The last one you picked is still picked when the app starts again.
- [x] "New character" in the menu starts at The Riverbank, with everything after it locked.
- [x] Rename a character, or remove one. Removing asks first, and the last one can't be removed. A removed one only leaves the list: its journal, notes and chat stay on this computer. Decided on 2026-12-31.
- [x] What you have now becomes your first character, with nothing lost.

**Following the character**
- [x] Areas you enter count only for the character that is picked.
- [x] Each character has its own progress, red dots and loremaster chat, so he can't tell a new character what an old one saw.
- [x] The app reads the game's log on from where it was. A new character never takes in areas from the older part.
- [x] Each character has its own notes on cards. A new character starts with none, and the notes you have now stay with your first character. Decided on 2026-12-31.
- [x] Unlimited mode belongs to the picked character only. A new character starts with it off. Decided on 2026-12-31.
- [x] "Reset lore" still leaves the notes alone.
- [x] "Reset lore" clears only the character that is picked. It must not read the whole log again for one that started later, or the old character's areas would come back. It reads only the parts from when that character was picked. The first character also gets everything from before the app was there, since nobody can say who that was.

**Noticing a new character**
- [x] The log shows The Riverbank as a level 1 area when a character starts. The app then asks "A new character?" on every tab, with "New character" and "Keep". It never switches by itself, and it doesn't ask while the picked character is still in the first area.
- [x] Coming back to The Riverbank with the same character shouldn't ask again. In the log, what looks like the same character had the same map number ("seed") both times, so the app skips a number it has seen. If the number belongs to another character in the list, it offers to switch to that one.
- [ ] Check the numbers with a real new character. The user will do this later and asked to be reminded.
- [x] Areas entered before you answer wait, and go to the character you choose.

**What it can't do.** Tell when you go back to an older character. The lines about areas don't name the character. Names appear when someone levels up, but that seems to include other players. So you pick the character in the menu when you switch. If you forget, the areas go to the one that is picked, and setting "You are in" back in Setup closes them again.

**Tests**
- [x] Two characters in a test copy: areas, chat, notes and red dots stay apart, also after a restart.
- [x] A new character with an old log opens only what comes after its start, also after a reset.
- [x] Progress saved by today's version opens as the first character, unchanged.

## Cards for Acts 3 to 6

Planned and done on 2026-12-31. 5 new cards, and new or better text on 8 older ones. Act 6 needed none. The names are left out here so that they spoil nothing. They are in a file that stays on this computer.

**The aim.** A card only where the game tells something and the journal doesn't have it yet. How many cards an act has is not a reason to add one.

**A card is added only if all of these are true**
- The game itself says something about it that the player can meet in the story. A name on the map or a boss's name isn't enough.
- It helps the player understand the story, a person or a place.
- It isn't on another card already. If it belongs to an older card, that card gets a new part instead.
- At least three separate facts can be shown in the sources.
- It is known where the player learns it, so that it can't open too early.

**What the first look found.** Half of the new cards on this list fell away under the rules.

| Act | New cards to consider | Older cards that may get a new part |
|---|---|---|
| 3 | 2 | 3 |
| 4 | 4 | 3 |
| 5 | 3 | 4 |
| 6 | 1 | 3 |

Each one still has to pass the rules above, so there may be fewer. Step 1 may also turn up one that isn't counted here. Most ruins, caves, streets and estates have too little to tell.

**Steps**
- [x] 1. Collect every line about each candidate: talk, notes found in the world, item texts and the saved wiki pages. Leave out lines the game marks as unused, and texts from parts of the game that these acts replaced.
- [x] 2. Hold each one against the rules. Write down why it stays or goes.
- [x] 3. Write one act at a time, in our own words, with the source of every fact.
- [x] 4. A separate agent checks every fact and when each card opens. It gets the sources, not the reasons for the choices.
- [x] 5. Fix what it finds, and have the changed cards checked again.
- [x] 6. Look for later names on earlier cards, then test with made-up progress: nothing opens early, and the loremaster can't talk about it before.
- [x] 7. Look at the cards in a test copy, then save. Push only when asked.

What happens after the story, in the endgame, is not part of this.
