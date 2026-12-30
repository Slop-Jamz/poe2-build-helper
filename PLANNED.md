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
