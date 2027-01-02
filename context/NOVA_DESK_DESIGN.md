# Nova Desk design brief

Decisions by the owner unless marked otherwise. They win over the general `design` skill.

## The notch

- It sits at the top edge of the chosen display and opens into pages. Shape is a setting: **Dock** (attached to the edge), **Island** (floats below it) or **Both** (docked at rest, an island when hovered or opened). The gap above an island still counts as the notch, so hovering can't flicker.
- At rest it shows the time and one icon. The icon is the **Jarvis tile only while Jarvis is running on this PC**, and the Nova Desk icon otherwise. The Jarvis tile is always the full original and never takes a theme colour. It is larger than the call faces.
- In a call it also shows the callers' faces, and a crossed-out microphone or headphones while muted or deafened.
- Each face carries a small red circle while that person is muted or deafened. Other people's screen sharing and cameras are left out on purpose: seeing those needs a Discord bot, and Nova Desk must work without one.
- In the small notch the faces are 26 px and stacked, the first on top, with a dark edge that turns green while that person speaks. They keep their order, so nothing jumps when people talk over each other. The mark hides during a call and comes back after it (owner).
- It works over every app, including fullscreen games. While someone is playing, the mouse never hovers or clicks it and the game never pauses. In a game's menu, where the cursor is visible, it can be clicked.
- "Stay open for" runs from 0.25 to 30 seconds. Small size 80 to 150%, open size 60 to 150%, both previewed live.
- Escape or a click outside makes the open notch small. Escape is only taken from other apps while the notch or a widget's card is open, and never in a game.

## Controls

- Jarvis has no page. It is an optional box on the dashboard (owner), four or two wide, with its answer above the text field. Without Jarvis it is greyed out and says "Install Jarvis to use this", in the app's list too.
- Switches are **green when on and red when off** in every theme, with the colours Jarvis uses.
- Buttons press to 0.96 in 100 ms and spring back in 320 ms with a slight overshoot. Colours fade over 200 ms. The highlight behind tabs slides over 380 ms.
- A label that changes blends in place inside a fixed slot. Text never jumps, moves or vanishes.
- Call controls are small round icon buttons: mute and deafen on the left with space between, red leave alone on the right.
- Mute and deafen follow Discord: deafen also mutes, unmuting while deafened also undeafens, and undeafening leaves you muted only if you were muted before.
- Right-clicking an item in the notch swaps it for its choices, in place. Files stay until they are removed. Apps shows pinned and recent ones, never the whole list.
- The PC page is a small Task Manager: a box each for processor, memory, graphics card and video memory, with a filled line graph. It never lists programs.
- Music follows Spotify: artwork on the left, bare icons around one filled round play button, and the seek bar underneath. An active shuffle or repeat takes the accent colour and a dot. While Spotify plays, the cover's two main colours flow out of it behind the page and the home page's box. The cover itself stays as it is (owner).
- Volume bars show the sound live: a green part that moves inside the filled one.

## The app window

- Every panel is made of cards: related rows share one rounded box with thin lines between them. Shortcuts are drawn as separate keys, and looks and themes as small pictures.
- The notch has a gear at its far right that opens this window. Opening the notch is a click by default, or resting the mouse on it with "Open on hover".
- A sidebar with Notch, Alerts, Keybinds, Themes, Connections, General and Updates. It must stay simple.
- The bottom of the sidebar says "Built by NordStack Labs" on every page. The name is blue in every theme with a small arrow beside it, so it reads as a link, and opens nordstacklabs.com.
- It has its own header with minimise, square and X on the right, drawn in the theme, and rounded corners (8 px, the same as Windows 11 uses) that go square when maximised. Dragging the header moves the window and double-clicking it maximises.
- While it restarts, soft shapes stand in for the page and the page fades in when it is ready. Never add a wait to show them longer.
- Keybinds work like in Jarvis: press the keys in a dialog, taken keys are refused, each one has its own Reset. Each also has an on/off switch and keeps its keys while it is off.
- Display choice shows this PC's real displays as a small map drawn to scale, any number of them.
- Connections shows the real Discord and Steam logos.
- Spotify keeps our look (owner, January 2): our own icon in the app's style, rounded covers, and lyrics stay. Spotify's design rules and developer policy want it otherwise, and the owner knows that Spotify could switch the connection off for it.
- The Music tab shows the Spotify icon while Spotify's app plays. What only Spotify has hides behind its two buttons until it is asked for (owner: lists that are always there are bloat). Long song names slide to their end under the mouse, and buttons the player doesn't allow are faded.
- The pages of other apps sit together right after Home, at most two of them, picked by the person. ChatGPT and Claude show the icon of the installed app, never a logo drawn by us.
- A message shows the round picture of who wrote it, 56 px, with the chat app's mark in its corner. A switch that belongs to the one above it, such as Discord's Messages, has no line between. Other notifications keep the app's own icon.
- Glass has a real blur wherever there is text to read. The small notch stays clear.
- Eight themes with Jarvis's names, each a slight gradient, and two of our own, see-through with a bright rim that follows the notch's outline: **Liquid Glass**, clear all over, and **Partial Glass**, solid at the top and fading to glass at the bottom (owner). Neither is tinted. Dialogs and the welcome screen stay solid in it so they can be read.

## Quick pop-ups

- Volume, mute, microphone, Caps Lock, Num Lock, devices and charging take the small notch's place for a second and a half: what it is on the left, how it stands on the right. Each has its own switch, and off means it isn't listened for at all. They never open the notch and never show over an open page.
- The notch grows out of the time into the pop-up. Both keep their own width and fade and scale past each other, so no text jumps or vanishes (owner).

- **Devices:** the icon of what it is, inside a ring that is its battery (green, yellow, red), and its name. The ring is left out when the device doesn't say, and grey when it disconnects.

## Windows notifications

- Icons are the sending app's own, in colour, never a grey stand-in, because colour gives it life (owner). Nova Desk's own notes carry its icon. Without any icon, the first letter stands on a colour.

- They grow out of the notch: the app's icon, its name, the title and up to two lines. A click opens the app. An x shows while the mouse is on it. The next one blends in where the last one was, without the notch closing in between.
- Windows' own pop-up is kept off the screen only for the apps the notch shows. Windows keeps its sound, its list and its Do Not Disturb. Nothing in Windows is changed, so everything is back to normal when Nova Desk closes.
- They wait while a page is open, for up to a minute.

## Home page

A dashboard the person arranges (`src/board.rs`, `ui/board.slint`). The notch opens on it, and its tab shows the app icon, not a house.

- **Grid:** 4 columns of boxes of 1x1, 2x1, 2x2 and a few other sizes. Each kind lists the sizes it can take, and shows more when it is larger instead of only stretching. Empty rows close up. Up to 600 px tall, then it scrolls.
- **Moving:** drag any box at any time, no edit mode. The box lifts and follows the mouse, the others make room, and an outline shows where it lands. A curved handle in the corner resizes. Right click gives Customize and Remove.
- **In the app window:** the Dashboard section has the same grid as a small plan, and a switch for each kind. When a switch makes the plan taller, the page scrolls with it so the switch stays under the mouse.
- **Clock page:** a click on the clock opens it: a large clock, and cities found by city or country. Each city shows a small clock face, yellow by day and blue by night, and how far ahead or behind it is.
- Boxes that need readings (processor, drives, batteries, Steam) are only read while they can be seen.

## Taskbar widgets

- The owner wants the app to be more than a notch. Small capsules lie over the free part of the main taskbar, each switched on by choice in the Widgets panel. None are on at first. They are in beta and wait for the "Beta builds" switch, which the Widgets panel repeats at its top.
- Each has a colour of its own, because the owner doesn't want everything black and white. Batteries are green, yellow or red by charge, compact or with the device's name. A device that can't say is left out, never shown as empty or guessed.
- They can be dragged along the taskbar and then locked in the app window. A widget never covers a button: it moves to the nearest free place. If there is none, the widgets close up, and one that still doesn't fit hides and the notch says so.
- While one is dragged, an outline shows where it lands and the others already stand where they will be. Letting go never moves anything else.
- They are a window of our own, never part of Explorer, so auto-hide, Windhawk and other taskbar apps keep working. They rise and sink together with the taskbar and never float or fade in on their own (owner), and every click beside a widget reaches the taskbar. Their places stay still while the taskbar's icons slide.
- A click opens a card above the widget, a right click opens the Widgets panel. Escape or a click outside closes the card, and a taskbar that hides itself stays up until then. Devices that are off come last in the batteries card, grey, with their last level.

## Scrolling

- Anything that scrolls has a thin bar that grows under the mouse and can be dragged. Holding the middle button, or clicking it once, scrolls faster the further the mouse moves from a small mark.

## Dropping files

- A file held over the notch gets three big targets and nothing else: Keep, Copy and Convert. Convert dims when that kind of file can't be converted, and only offers formats Windows can make by itself.
- The original never changes. A conversion carries on when the notch closes, and its result waits on the shelf.

## Moving the notch

- A small handle at the top of the open notch drags it along the top edge. It snaps to the centre and to both corners, and the small notch then rests where the open one was left.
- In a corner, a dock has no curve into the top on the side that touches the display's edge, and curves into that side edge below instead. An island keeps its round corners and a gap on both sides.

## Lyrics

- A button on the Music page, off at first because it needs the internet. While a song plays, the small notch shows its cover and the line being sung: the part that is over is bright, and a long line slides along. The Music page shows the line and the next one.
- Words come from LRCLIB, which is free, needs no key and is only told the song and artist. Nothing is saved.
- A running focus timer is also shown in the small notch.

## Screen recorder

- Works like Windows' own, with our look: pick an area, a window or a display on the darkened screen, three seconds, then it records. The small notch then shows a red dot, the time, pause and stop. Nothing else may take its place, so the stop button is always there. Throw away is only on the page, so it can't be hit by accident.
- The dot doesn't blink, because every redraw costs a game something.

## Quick buttons

- One page with Screenshot, Record, Mute mic, Show desktop, Next theme and Lock PC. The owner chose not to give each page a colour glow, because it fights the themes.

## Installer

- Its own window in the same style, never a silent install: what is on this PC, what is newest, then each step with a tick. It always says what went wrong and offers to try again.

## Windows look

- A section of the app window, never a page in the notch. The first card is **Custom**, the person's own Windhawk settings, and it is the one chosen until Nova Desk has changed something. It is called **Original** if they had none. Translucent is set up the way the owner has it, sizes and colours included. They can pick one look (Translucent, Liquid Glass, Mac Glass or Tinted Glass), sees in plain words what each part does, and presses Apply. They never see a mod's settings.
- It works through Windhawk. Nova Desk installs it and every mod itself, because normal people won't visit websites or copy mod names (owner). The button then says "Install and apply", and the Windows permission prompt is the only question. Nothing changes until Apply, Windows asks for permission once, and picking **Custom** again restores every mod to how it was. A theme that isn't one of ours is always kept as their own, also if they changed it later.

## Settings icon

Settings is always a toothed cog. A circle with thin rays reads as a sun (the owner has corrected this in several apps). Look at it at its real size.

## Icon

- "Notch N": an ice-blue tile with near-black notches. The tray uses a blue tile too, drawn for each size the tray uses. Sources are in `assets/`.
