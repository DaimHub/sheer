# How Sheer works

This is the map: what the parts are, which rules hold them together, and the reasons that cannot be read from the code. Sheer is a changed copy of
[Smooth](https://github.com/fursonek/smooth), begun from 0.6.0 and joined with 0.7.1 since. The parts have kept their names and their places, so what is new
there can still be taken over: `git fetch` it and merge the tag of a version. What both have changed is decided by hand, and `smooth_core::BASE` says how far we are.

## Rules

1. **The taskbar can always be brought back.** Everything that touches it is written so that the program may die on the next line.
2. **Nothing runs when nothing happens.** The program sleeps in `GetMessageW`. There are no frames, no polling for things that can
   announce themselves, and what must be polled (processor load, for example) is polled only while it is on screen.
3. **What moves is moved by the compositor.** The program says where things should end up; Windows' own compositor gets them
   there, on its own thread and at the refresh rate of each screen. A busy program does not make a movement stutter. What moves *within* a painted
   picture (a switch, a ring, a row that finds its place) is painted anew for each refresh, for as long as it takes and not a moment longer.
4. **What can be decided without Windows is decided in `core`** and has tests.
5. **No guest code in other programs.** No injection, no hooks inside other processes, no changed system files.

## Crates

```
motion   springs; no dependencies            ┐
shapes   colours, palettes, rectangles, damage├ MIT or Apache-2.0, usable on their own
compose  glass, text, small moving parts     ┘
core     settings, dates, search, parsers, which button belongs to which window
platform windows, keys, sound, media, network, mail, notifications, taskbar, tray
phone    the line to a phone with KDE Connect; sockets and TLS, no Windows
shell    state, views, input, and the loop that ties them together
```

`compose` knows nothing about the shell, `platform` draws nothing, and `core` has no Windows in it. `shapes` has `Between`, which keeps a value
between two bounds that were worked out: `clamp` ends the program when rounding has turned them round, so a test reads all sources and allows it only
for bounds that are written down as numbers.

## One screen

Each monitor has a pair of windows:

- the **showing** window has no redirection bitmap, holds the tree of visuals and lets every click through. It is as deep as the bar, and
  covers the screen only while something is open or moving, so that programs that let you pick a window find yours;
- the **input** window is invisible and has a region cut to the islands and panels, so clicks elsewhere reach whatever is below.

One pair per screen, however many islands there are, is what makes an island able to grow into a panel without its window changing size on the
way: it has the whole screen before the first frame and until the last. With *Floating panels* enabled, the same pair draws the panel
separately and leaves the islands in place.
Neither window ever takes part in Alt+Tab, Win+Tab or “show desktop”.

Where a panel opens follows one rule: it grows out of the island it was asked for on. Start grows out of the apps; single apps, menus and tips float beside
what they belong to; Settings, the welcome and Alt+Tab stand in the middle; what is asked for on the status bar hangs below it. While a panel is open the
row of islands makes room for it, and a panel that is open moves along when the row does.

The **status bar** (`views/top.rs`) is a second, narrow bar at the top. It is off at first. What stands on it is a list of signs (`core/signs.rs`), left, middle and right,
arranged by dragging or in the settings, and it hides by rules of its own (`Side` for the bar, `crowned` for this one).

Above the painted content come live window pictures from the window manager (`compose/thumbs.rs`).

What differs between screens is in `bar.screens`, by the path of the device (`util::monitor_names`), because the names and numbers of Windows
change with a restart. Only the difference is kept, so whatever is set for all of them still reaches every screen. A screen
on its own follows the settings for all, and when none of those connected should have a bar, the main one has it.

## Glass

A `Glass` is a backdrop, a tint, a rim and content. All of them are tied by expressions to **five numbers in one property
set**: x, y, width, height, corner radius. The springs run on those numbers. The parts cannot drift apart while the shape
changes, because none of them has a size of its own.

Four backdrops: *live* (blurred windows behind, from the host backdrop brush), *clear* (the same without the blur), *wallpaper* (a blurred picture painted once, the
cheapest that still looks like glass) and *solid* (also used when Windows is told to show no transparency). Before version 2004 of
Windows 10 there is no *live*, and the wallpaper stands in. From there to Windows 11 it needs a call without documentation
(`util::see_behind`).

While power is saved (`State::saving`, by default while Windows saves energy), the wallpaper takes the place of live glass, the springs are
the calm ones, and nothing moves without end: no sound wave, no title that scrolls by. Windows says when that begins and ends; nobody asks it.

In a contrast theme (`State::contrast`) every colour is one of the theme, the glass is solid, and `Palette::edge` is set:
`Ui::plate` and `Ui::chosen` draw an outline then, where a faint fill would not be seen.

Text has to stay readable whatever lies behind, also with glass that is nearly transparent. So between backdrop and tint lies a `Haze`: a curve that leaves what is
dark alone and holds back what is bright (the other way round in the light theme). It is worked out from how much of the tint is left. Where Windows does not know
that effect, exposure takes its place, and then only the saturation. Colours have names in `Palette` (`shapes/color.rs`), and views use no others.

The live backdrop shows what is behind the *window*, never the glass below in the same window. So a menu, which opens over panels, has a second
blur between backdrop and tint that takes care of those (`Glass::over`).

Windows draws a live backdrop again only where something in front of it changes. After a panel has closed, the islands could stay grey until the
pointer passed over them, so they get a veil too faint to see for a moment (`Glass::freshen`).

## Movement

`motion` describes springs by angular frequency and damping, and keeps an exact model of each one that runs. When a movement is
interrupted, the model supplies the position and the velocity at that moment and the next spring starts from there. This avoids asking
the compositor, whose answer would be a frame old.

A folder in Start has its own sheet. It grows from the icon's position in the scrolled grid with the panel spring and
returns to it with the retreat spring. The sheet stops taking clicks as soon as it starts to close. Reopening the same
folder during that movement reuses the sheet and reverses the springs and fades.

Measured, because the documentation says otherwise: what the Windows spring animation calls `Period` is `1/ω`, not the time of one
oscillation.

Glass stops where it should. What is on a panel hangs on the point that stays while the panel grows, and at the bar that is its lower edge. When
panels still swung, going too far by a fiftieth, everything on them went up with the glass and came back down. At the status bar the same swing moved
nothing but the lower edge, so the one seemed to bounce and the other did not. All springs for glass are critically damped now (`panel`, `hurry`,
`retreat`, `emerge`, `sink`, `feedback`), and none is slower for it: they are at rest sooner than those that swung. What is small and has nothing on it
may swing: the icons, the rings, what hangs on the pointer. Two tests refuse the fault, one a spring for glass that goes too far, the other a function
that moves glass and knows one of the springs that swing.

Three things move on layers of their own, so that they never have to know about each other:

- An island sits in a *carrier* (`compose/play.rs`) that takes it over the edge of the screen and back. All islands set out from the pointer: the delay grows
  with the distance to it, and what is close starts smaller and is faster. That is why the bar looks fullest where the pointer is. A carrier that is
  called back halfway turns around where it is. The island for what goes on, where the date is not in the bar, comes the same way by itself. An island
  that is no longer wanted does not travel: it closes up where it is until nothing is left (`Surface::vanish`), on the spring on which the others close
  the gap and towards the point where they meet, so it fits between them all the time. That point is its middle, or its outer end in a row at an end of
  the screen. It closes up along the bar only: it stays as tall as it was, and what is on it stands still while the round ends close over it. The bar does
  not take it along either when it comes or goes at the same moment.
- An app icon is two visuals. The outer one glides along the bar and grows under the pointer, by an expression; the inner one is squashed by a click
  and hops.
- The light on a button is squeezed by a click, and another one, round and clipped to the button, spreads from there. It is thrown away afterwards.

What lights up under the pointer is one light for each part of a page (`compose/light.rs`). A view only says how round it is on a spot, and `Page::hover` is
the one place that sends it anywhere, so no button can have a way of its own. It glides to a spot that lies beside the one it is on, whatever the two are
like, and takes on its size and its corners on the way; `Rect::beside` knows what counts as beside. To anywhere else it does not travel: it goes out while
another one comes up, also from a row to a button that lies on it. All of this runs on `motion.feedback()`, how much of it shows as well, so there is
nothing about it that could jump, and nothing is painted for it. When a page gets another size or is built anew under the pointer, the light goes along
(`Light::spread`, `Light::take_over`).

White light is lost on white, and with the neutral accent much is white: a tile that is on, the button to choose, today. So a spot knows which light can be
seen on it, `glow` or `dusk`. No view has to say it: the painter remembers the plain shapes that hide what lies behind them (`Painter::under`), and
`Palette::glow_on` chooses. A click lights up in the same colour. From one light to the other it does not glide, one goes out while the other comes up.
Tests walk about on every kind of page and refuse a jump, a spot that does something but has no light, and one on which the light cannot be seen.

Whatever makes the whole of a glass smaller or larger does so around a point that is counted from its resting point (`Glass::hold`), so the point goes
wherever the glass goes. Left out, it would be a corner of the screen, and the glass would fly there.

To put a moving value somewhere *at once*, start an animation of a millisecond (`glass::put`). Stopping the old one and setting the value looks right
and is wrong now and then: the compositor skips a value it believes to be there already, and does not know where an animation has left it.
For the same reason a spring from a value to the same value is not started at all.

If Windows is set to show no animations, or `look.animations` says so, values jump and only short fades remain.

The springs have names, by what they are for (`motion.panel()`, `retreat()`, `follow()`, `glide()`, `feedback()`), so the same gesture feels the same everywhere. Views ask for
movement by name as well: `ui.ease`, `ui.turns`, `ui.within(row)` remember where something was under that name, and say where it is now. As long as one of them is
under way the page is painted once per refresh (`App::beat`). The first picture of a page never moves: there is nothing it could come from.

## Painting

A view is a function `fn(&mut Ui)`. It draws itself and, in the same pass, records what it is made of: clickable spots with their action and
accessible name, and things that must move (progress, wave, caret, running text). The record is then used for hit
testing, keyboard focus, hover frames and screen readers. There is no tree of widgets that could disagree with the picture.

Everything that changes has a topic (a bit). A message sets bits, and a surface looks again if it cares about one of them. Long lists are
painted in strips, only near what is visible. What does not fit ends in a way that can be seen: a wrapped text stops at its last whole line, a long menu goes on in a second
column, and the preview says `does not fit` or `not translated` for a text.

Looking again is not painting again. The view says what there is, and that is kept as a list (`compose/scene.rs`): this text, this shape, here. The new list is held
against the old one, and only where they differ (`shapes/damage.rs`) the layer is painted (`Layer::show`). A view that comes out the same costs a comparison, 0.1 to 0.9 ms, and no
picture at all. `--render same` paints views both ways and compares every point; run it after a change to `scene.rs`, `damage.rs` or `gfx.rs`. A new kind of `Draw` has to say how far
it reaches (`marks`), or something of it is left behind. A layer keeps the largest room it ever had, as a new surface means painting everything.

Where a view does not name a topic it depends on, it stays out of date until something else happens, and nobody notices while writing it. So a test
(`a_view_hears_of_all_that_it_shows`) takes all that `--render` has a picture of, changes the state part by part, and fails if a picture would be another one and
its view had not heard of it. A new field of `State` that is shown belongs into its list (`trades`).

The same goes for places: a page is looked at for many reasons, and few of them have to do with where its icons are. An icon sets out only for another place than
the one it was sent to (`Live::send`). A list that gets longer or shorter keeps the strips that are painted. What fades at its ends goes by its scroller, which the
strips hang on: a list that goes takes them down itself (`Drop for Body`), or both would stay in memory. `--measure grow` shows whether something does.

A panel that is closed is not thrown away. Its page goes on a shelf (`Surface::Pages`, at most 24 MB per screen, the oldest goes first) and is brought up to date when it is asked for
again. Three seconds after the start, or after a change of the look, the pages of the panels on the bar are painted ahead (`Tick::Rehearse`), one at a time and only while nobody
does anything. So a panel appears with the next picture of the screen. What a click means is worked out from the same pass, right after the picture is on its way.

Graphics and typefaces are made on threads of their own (`compose/early.rs`) while the main one makes its windows and reads the settings. What is left of the start is mostly Windows:
`--measure floor` shows what one word on the screen takes on the same computer.

Direct2D draws into composition surfaces. The device is WARP, Windows' software rasteriser: the pictures are small and
rarely change, and on the computer this was written on the driver of a hardware device alone took the program from 31 to 110 MB. The blur, the springs and the blending are done by
the compositor on the graphics card either way. The device can be lost at any time, so everything on it can be rebuilt.

Not everything that is painted asks how that went, so each layer that fails says so in one place (`Gfx::failed`), and the app then paints everything again on another
device. It gets one even if the old one is said to be well, a few times in a row: Direct2D can ask for another (`D2DERR_RECREATE_TARGET`) while the device has nothing to report.
Right after a logon there may be nothing to paint with yet. A version that has run here before tries again for a minute (`patiently`). One that is here for the first time ends
at once, so that the one before takes its place again.

Icons are taken straight from the files they are in. The usual way, `IShellItemImageFactory`, leaves every icon it has touched in a list of the shell's, at
256×256 and for as long as the process lives, which made 48 MB for some 230 apps.
A program with no icon in its file is asked for the one its window shows, and so is a shortcut to one.

The mark of the app (`core/mark.rs`) and the signs of the weather (`core/skies.rs`) are drawn point by point in code, for the size they are shown in, so
they are the same on every version of Windows. The icon of the program comes from the same place: `cargo run -p smooth-core --example icon` writes
`crates/shell/res/app.ico` again after a change, and a test sees to it that the two agree.

## The loop

```
wait → window procedures write events into a queue → events and messages from
threads change the state and set topics → repaint what cares → publish names
for screen readers → wait
```

A window procedure only writes down what happened. Nothing re-enters the program halfway through a change, which is what makes one
mutable `App` possible without locks.

Four things learned the hard way:

- wait in `GetMessageW` with a timer, not in `MsgWaitForMultipleObjects`: the compositor sends out changes from inside `GetMessageW`;
- `GetMessageW` handles *sent* messages without returning, so an event written down there is followed by a posted one;
- the dispatcher queue controller must live as long as its thread;
- do not touch the compositor in a tick that changes nothing, because every touch makes it draw a frame.

Slow work (files, network, icons, sound, media) lives on other threads and answers with messages. Those that are needed for as long as the program runs are started with
`util::always`: if something in one of them goes wrong it begins anew, and `crash.txt` has the reason. What the user keeps is written by
one thread, in order (`Writer` in `core/store.rs`), and the program waits for it only at its end.

At rest there is one wake-up a minute, for the clock, and what has to be looked at now and then waits for it (`App::with_the_minute`). Before adding a timer, look for somebody who can tell:
windows that appear (`wins::next_shown`), a file that changes, a process that ends (`guard::outlast`). `Tick::Look`, which catches what Windows does not tell, comes ever less often while nothing
happens, and after a minute not at all.

## Keys

The low-level keyboard hook has a thread to itself and only runs a small state machine (`platform/keys.rs`, tested key by key). If the hook did
not return within the time Windows allows, it would be removed without notice, so nothing else may happen there. The machine also compares
its idea of the held keys with the real one, since key releases disappear behind the lock screen and administrator prompts. And a release always
goes where its press went: if Windows saw Ctrl go down and not come up, it would stay down for every program. Since nobody can tell whether the hook is
still there, it is put there again whenever somebody comes back to the computer (`keys::renew`).

Which keys do what is in `core/keys.rs`, and the user can change it. The hook has a copy of the list, so it never waits for the rest of the program.

The key above Tab is known by its place, because what it types depends on the keyboard. With Alt it goes through the windows of the app in
front, but only when that is switched on: Japanese input methods and some editors use this shortcut.

Windows opens its own Start when Win is released and no other key came in between, so a key without a meaning is slipped in. While some games
run, even minimised, Windows takes no keys from other programs. That is tried out when Win goes down in a game, and outside of one once Windows
has refused a key, until it takes one again. Not at every press: other programs see that key too, and Telegram lost the next letter over it. If it
fails, Windows never hears that Win is down, and what it would have done with Win+E and the like is done by the shell (`Key::Native`). In a game only
Win on its own and Alt+Tab are taken, everything else stays with Windows. A Store app in full screen, or a small one kept on top, gives way to nobody but Windows,
so there Alt+Tab is left to it, too.

Some games without a border are above everything as long as they have the keyboard, let go of that when they notice that they have lost it, and land in
front of all ordinary windows with that. So our window takes the keyboard from whatever has the whole screen as soon as Alt+Tab goes down, not only when
there is a list to see; the chosen window comes to the front before ours is gone (`App::go_to`), as the game would have the keyboard back in between; and
for a second and a half it is looked after whether the game has come in front of it all the same (`wins::Chosen`). `wins::fullscreen` says how large a
window is, `wins::hides` what it hides: one that is wholly see-through or cut to a small shape is no reason for the bar to go.

While `keys::WATCH_WIN` is set, the hook tells when Win went down on its own and when that is over (`Key::Win`). Held for 350 ms, the apps on the
main screen show their numbers (`shell/keys.rs`), and a hidden bar comes out. Who lets go soon after still gets Start. After 400 ms more, letting
go opens nothing: the machine remembers that the key was held to look at something.

The hook hears nothing at all while a program that runs as administrator is in front, and some games have the same effect. There Windows opens its own
Start, whatever we do. But it also tells everybody which window comes to the front. When that is its Start, and the key is ours, theirs is closed with the
command its button has, and ours opens (`shell/start.rs`). While theirs is open, Windows gives the keyboard to nobody else, so it has to go first. If
ours was open already, the key was meant to close it, and it stays closed. Win+E and the like, and Alt+Tab, are left to Windows there.

Who wants the Start menu of Windows can have it. Then the hook leaves Win alone and Ctrl+Esc to Windows, nothing is closed any more, and our button
presses Ctrl+Esc: a hidden taskbar may not listen to its own command.

Not everything that changes the volume is a key. A gesture on the touchpad goes straight to Explorer, which shows its bubble. When that window
appears and the volume changes at the same moment, the window is hidden and the bar speaks instead (`core/bubble.rs`). One without the other is
somebody else's business, such as a program that sets the volume by itself.

The keys for the brightness never reach a program at all, and by the time Windows tells of a change its bubble has been seen. So
`platform/indicator.rs` keeps that window transparent for as long as the bar does the talking. When it opens and the brightness changes at the
same moment, it is closed and the bar speaks; otherwise it is about something else, such as flight mode, and can be seen 150 ms later. A
brightness that changes by itself has no window, and nothing is said. The guard and `--restore` make the window visible again.

## Fingers

A finger arrives as pointer messages and never becomes a mouse: a mouse would stay where the finger was lifted, light things up and open
previews there. What it wants is decided once, in `core/finger.rs`: a tap is a click, resting is the right button, sideways on the bar or on
a slider drags, up and down scrolls. A list that was pushed goes on with a spring whose stiffness follows from its speed and from how far it may
go, so it neither jerks when the finger lifts nor runs over the end. Pens still arrive as the mouse.

What would leave with the pointer, such as a bar called from the edge, stays four seconds after a finger was there.

Tapping a field calls the keyboard of Windows. Where it covers the bottom of a screen, that screen is that much lower until the field is left, so
the bar and its panels move above it. In other programs Windows shows that keyboard by itself, and has no public way to ask for it there.

## The language of the keyboard

Windows has one for every thread, so the label tells about the thread that is typed into (`platform/keyboard.rs`). That is not always the
one the window belongs to: an app from the Store sits in a frame of somebody else, and a console says it belongs to the program in it. For
the console, the window of its input method knows better.

No message tells other programs of a change. The hook gives a hint after the keys that may have made one, the shell hook of Windows sends
`HSHELL_LANGUAGE`, and another window in front is a reason too. Each time a thread of its own looks twice, 60 and 240 ms later. How an input
method writes (あ or A) has to be asked of the other window; that waits 100 ms at most, and only happens for languages that have such a thing.

## Batteries of devices

Windows keeps the battery of a headset, and of anything with the battery service of Bluetooth, as a property of a device that its driver has made.
Reading it asks nothing of the device itself. `core/bluetooth.rs` finds out which device that belongs to: both carry the same container number, and only
without one the names decide. It is read when the quick settings open. While there are rings on the bar, Windows also tells when a device comes or
goes, and the levels are read then and every ten minutes. Without the rings nothing listens. What makers send in their own way, mostly
to a receiver in a USB port, is not known to Windows and not shown.

## Sticks and disks

`platform/drives.rs` lists what can be pulled out: what Windows calls removable and has a medium in it, and fixed disks on USB or FireWire, but never the
one Windows runs from. It is read when a letter comes or goes and when the quick settings open; no rights are needed. Ejecting asks the device
manager of Windows for the whole device with all its letters. A card in a reader is locked and dismounted instead, or the reader would be gone with it.
Windows refuses while a file is open, and the bar passes that on.

## Music beside the date

Pointing at the music brings its keys, 140 ms later, so that a pointer passing by changes nothing. The island keeps the width it had (`state::Reach`)
until the pointer leaves, also when the next song has another title. Otherwise the keys and the neighbours would run away from the pointer.

The keys come because of what is under the pointer, so they must not change that, or they go at once and come back, over and over. They lie on the
part of the music, and whoever points at one of them points at the music (`Page::on_music`), whether it can do something or not: many a player has no
song before or after the one that plays.

The words of a song (`core/lyrics.rs`) are off until somebody wants them. Then lrclib.net is asked once for each song, a little after it has begun,
and what it says stays in memory. Only a recording of the same length is taken, or the words would come at the wrong time. A timer waits for the next
line, and only while it can be seen. All lines share one width on the bar.

## Handing on the keyboard

Start needs the keyboard, so its window is the one in front when something is launched from it. Windows lets a program we start take over from there,
but takes that right back at the next key, and the release of Enter is one. A browser that is running already never had it. The new window would then
lie on top without the keyboard. So whoever starts something says so (`App::expect`), and the first window that is new, or that flashes because it may
not come forward, is brought to the front by us. If the keyboard has moved on in the meantime, nothing happens. If no window comes, the keyboard
goes back to where it was before Start.

## What was copied

`core/stash.rs` keeps the list, `shell/clips.rs` does everything with it. Pictures are saved the way they were copied, each in a folder
of its own, so that the file can have a name that says something wherever it is dragged to. The folder is named after the
picture, so the same one is never there twice. There is room for 60 pictures and 150 other things, or for fewer or more if somebody wants that; what
is kept for good does not count. What is to be forgotten after some days goes with the minute of the clock, so nothing runs for it.

The list and its pictures are sealed with the key Windows keeps for the user (`platform/vault.rs`), so another account, or a disk in another
computer, shows nothing. It does not help against programs of the same user. What older versions wrote is read as it is. A picture that another
program is to see, because it is dragged out, opened, drawn on or shown in its folder, becomes an ordinary file before that and stays one: nobody
knows how long the other program comes back to it. A list that cannot be opened is put aside as `stash.bad`.

Text that looks like an access key, a token or a private key is not remembered (`core/secrets.rs`). The patterns are few and strict: a commit, an address
or a page about passwords has to stay. The text in a picture is read by Windows on this computer (`platform/ocr.rs`), and QR codes are made by
`core/qr.rs`, at the lowest level of correction and up to 858 bytes: more would be too fine for the camera of a phone.

What is written in a picture is read by Windows itself (`platform/written.rs`), on a thread that comes and goes with the picture, and kept next to
it, so that a search finds a screenshot by its words and its text can be copied. `core/written.rs` puts the lines together and leaves out one that
looks like a password. A new picture is read at once, except while a game runs or while its editor is still open; older ones a dozen at a time, whenever
the list is opened. Where Windows has no reader for the languages of the user nothing of it is offered.

A picture can be let out to float above everything (`platform/float.rs`). It has a small layered window and a thread of its own, apart from the bar: it
can lie across two screens and goes on while the bar is hidden. `core/float.rs` decides where it stands and how large it is, and puts the corners
and the button on it. While it moves the size is made in a hurry, once it rests with care, and then the thread sleeps until somebody touches it.

Pasting is a short wait rather than an action. The thing goes on the clipboard, the window from before gets the keyboard back, and Ctrl+V is only
pressed once that window has had it for a moment and *every key is up*. An Enter still held down would repeat in the other window, and in a chat that
sends the message. If the window does not come, or runs as administrator, it stays with copying, and the bar says so.

A browser drags a picture as names and contents of files that do not exist yet, next to its address as text; mail programs do the same with
attachments. Whatever has the name of a picture is read when it is let go (`shell/drop.rs`), up to 64 MB, because the other program takes it back right after.
It then is a picture like one that was copied. If it cannot be read, its address is kept.

A picture counts as a screenshot if it comes from a program that takes them, or right after the keys for one. It then flies from
the pointer to its place on the bar. While the editor of the Snipping Tool is in front, each stroke copies the picture again;
only the last version is worth keeping, so it replaces the one before.

A download is complete when a browser gives the file its real name, after one such as `.crdownload` or `.part`. While the switch for it is on, a
thread sleeps until a name in that folder changes (`platform/downloads.rs`); it never looks by itself. A click opens the file, but one that would
start something is only shown in its folder.

Windows runs a drag in a loop of its own until the button is let go. That loop has a thread for itself (`shell/take.rs`), which borrows the state of the
mouse from ours, or the bar would stand still for as long. Only copying is offered, so no program can take the file out of the list.
The picture on the pointer is ours: Windows draws one only over programs that ask for it, and none on the way there. It leans back from the way it
goes, and a screenshot that nobody took flies back to the bar.

## Taskbar

1. `hide` writes the current state of the taskbar to `taskbar.txt`, then sets it to hide itself and makes its windows entirely see-through, which
   lets the mouse through as well. While the file exists there is something to put back. To Windows they stay windows that are shown: without
   one, programs that change the keyboard layout stop working. Properties on each window say what was done, what it was like before and what the
   state was. So the taskbar comes back as well when somebody has deleted the folder with the file.
2. The guard process waits for the main one to end, for whatever reason, and puts it back. It is started by an intermediate process that ends at once,
   so it does not belong to the process tree of the main one and “End process tree” does not reach it.
   If Explorer is down at that moment, the guard keeps trying for ten minutes. The main process looks after the guard in turn: it waits for a mutex the guard
   holds, and starts another one if somebody ends it. The guard does not let itself be ended together with the main one, by their common name (`util::stays`):
   only the system and whoever runs as administrator can do that. It leaves by itself as soon as the taskbar is back. After a crash the guard starts the program
   again, but not after the third one in a row with less than an hour between them. Then the taskbar stays with Windows.
3. If both die at once all the same, the next start or `sheer --restore` puts it back.
4. If Explorer restarts, it broadcasts `TaskbarCreated`. The new taskbar is hidden again. It is told to hide itself only if it does not already:
   being told makes Explorer arrange its taskbars anew, and it may show one of them again over that.

Whoever asks Explorer for something waits for its answer. That is what the thread `taskbar` is for: the interface only ever leaves a
request there and goes on, even if Explorer never answers. On the way out it waits two seconds, and leaves the rest to the guard.

The bar reserves its strip as an ordinary app bar, so maximised windows end above it. How high that is depends on the distance from the
edge, which one can choose; the windows hear of a new one only when the slider is at rest. A bar that hides by itself reserves nothing.
Explorer does not always say so when it drops the strip, so the look every two seconds (see *Hiding*) compares the work area too, and asks for
a new strip up to five times in a row.

Windows takes what is maximised along to the new room, but not every time: we have seen it leave all of them where they were, with a gap at the
edge or under the bar. So once the room has changed, on the way out, too, and by the guard after a crash, whatever has not followed is moved by
as much as each side of the room has (`layout::follow_room`). Only a window that filled the old room exactly is touched, and none that is full
screen.

A bar can lie on one strip of glass from side to side, always or while a window fills the screen. The strip is exactly as high as what is
reserved, so no line of the desktop shows between it and a maximised window. The islands on it give up glass and rim of their own
(`Glass::bare`) and move to the middle of the strip; a panel that grows out of one has them back while it is open. Next to something full screen
there is no strip, and without the setting it is not even built.
When our tray host forwards an app bar message to Explorer, it re-allocates the shared `APPBARDATA` block for Explorer's process and
copies Explorer's updated rectangle back, so in-process, elevated, and third-party app bars work without spawning helper processes.

While another program of this kind runs (`guard::SAME_WORK`), Sheer stands beside it: at the top, without the taskbar, the tray and the keys. Two at once would pull at them from both sides.
Nothing here ever ends or changes such a program. When it is gone the taskbar is given back, and a button in the settings takes it.

Windows asks every shell hook where a window goes when it is minimised (`HSHELL_GETMINRECT`) and waits only a moment for the answer. The
main thread may be waiting for the next frame then, so the hook has a thread of its own (`win::listener`). It knows where the icons on the bar
rest and passes everything else on. The animation is still the one of Windows.

## The profiles of a browser

A window can have an app id of its own. Browsers give the windows of every profile but the first the id of the browser and something after a
dot, and next to it the name, the picture and the command of the profile (`RelaunchCommand` and its siblings among the properties of the
window). `wins::profile` reads those, and such a window goes to a button of its own. One that is pinned or hidden is kept in `bar.profiles`,
as nobody can be asked while it has no window. Screen time counts for the browser.

## Windows that are left out

A program can take its window off the taskbar with `ITaskbarList::DeleteTab`, which also puts the property `ITaskList_Deleted` on it. Explorer
goes by a list of its own that nobody can read, so the two may disagree. `wins.rs` says why a window should be left out, and `shown` in
`core/tasks.rs` decides: it stays out unless its app is in `always_show`. The same goes for windows that let clicks through. Tool windows and
windows that belong to another one are never offered.

## Hiding

What a screen shows of the bar is one of four things (`Side` in `shell/overlay.rs`): all of it, only the island with the date, only a panel in the middle
of the screen, or nothing. A pure function decides, from whether the bar is unwanted there (a full-screen window, the setting, a window that
reaches it), whether the pointer called it back, whether something of it is open, and whether there is something to say.

- The island of the date, when it comes out alone, takes the middle of the screen itself, or the end of the bar it is at, and slides to its place in the row if the
  rest of the bar follows.
- While the status bar has the date, its island is not in the row at all (`State::date_above`). It comes over the edge like one that comes out alone,
  once its neighbours have begun to make room, and a panel that grows out of it brings it back for as long as it is open.
- With nothing to show, the window is hidden too, so the system can hand the screen to a video or a game directly.
  The thin line that can be left in its place keeps the window there, though never next to something full screen.
- The input window keeps a thread of two pixels along the edge. Touching it lights up the place at once, and 30 ms later the bar comes out
  from there. It leaves once the pointer is 80 units away. At the top and at the right, the thread leaves out the corner with the buttons of a
  window.
- Where another screen lies beyond that edge, the pointer would be over there before it has touched the thread. So it is held there
  (`core/rim.rs`): the step that leaves the screen ends at the edge, for 250 or 500 ms from the first one on. Whoever still pushes then gets
  across after 40 units, and a pause of 120 ms begins anew. Only the part of the edge with the bar holds, at the status bar all of it.
  Never while a button is down or a program has locked the pointer. A hook for the mouse is what it takes (`platform/rim.rs`), and
  it is only there while there is such an edge and the bar may hide.
- If it is told to, it also comes out while a program wants the user (`State::alerts`, the same that turns the line amber), and stays until that is over.
  Not over something that is full screen, and not while nothing is to disturb.
- What is full screen has the edge to itself, without the thread. A video has buttons down there, and in many games the pointer wanders about
  unseen while the mouse turns the view. On the screens a game leaves free the bar still takes clicks.
- In Xbox mode every screen counts as covered by a game, and the bar reserves no space. Windows says when that mode begins and ends.
- Pointing at “Show desktop” shows the desktop by the same effect of Windows as the preview of a window, if peeking is on.
- “Show desktop” puts the desktop in front of a program in full screen without minimising it. What is behind the desktop covers nothing.
- The window of a screenshot tool lies over everything, the bar too, and the taskbar would not show it. The bar stays where it is below it, instead of
  leaving and coming back for every screenshot.
- The space between an island and the edge belongs to the island. The pointer that called the bar is right there, so it already points at something,
  and the edge is easy to hit.
- To notice windows that come close, Sheer listens to the end of every move, and to changes of place only from the thread of the window in
  front: listened to globally, they are reported for everything that moves, the pointer included. A look now and then catches the rest.

## Rows

The bar has three rows of islands: one in the middle of the screen, and one at each end (`bar.order`, `bar.left`, `bar.right`; an island is in
one of them at most). `core/layout.rs` places them.

- The middle row is centred, whatever is at the ends. It steps aside only when one of them needs the room, and they never lie on each other.
- When there is not enough room, the apps take fewer places first, down to four. Then islands go: those that are read before those that are clicked, and
  of these the one furthest from the date. The date and the apps always stay.
- A panel that grows out of an island at an end opens towards the middle, and moves only those it touches.
- A dragged island goes to the place that would be closest to where it is held (`drop_at`). That is worked out from the pointer alone, not from what the
  bar looks like in the meantime, or a wide island would jump to and fro.
- Out in a corner of the screen a click means the island next to it.

## What stands beside the clock

The island of the date has what goes on, and after a line what always stands there: a list of pieces (`Piece` in `core/config.rs`, `date.order`), each
a sign, the weather, the clock or a button that somebody has put there. `views/pieces.rs` draws them one after the other. The status bar has the signs among
them as one of its own, in the same order, but not their looks.

- One with nothing to tell, such as a microphone nobody listens to, is left out for as long as that lasts and keeps its place in the list. What the
  list of an older version does not have goes to where it is at first (`Status::repair`).
- Signs that open the quick settings share one click. A button between two of them parts them, and so does a panel of its own for each.
- What draws them measures them too, so nobody else has to know how wide one of them is. `bar::stands` writes down where they are for whoever wants to
  drag one, and it goes to the place its middle would be nearest to (`pieces::put`). While it is held it lies above the others and has nothing to do with the row.
- The buttons are the tiles of the quick settings (`quick::button`) and do the same. What a tile shows is looked up only while somebody can see it, which for one
  on the bar is always (`App::watch`). Windows tells by itself when the night light changes (`platform/night.rs`).
- With nothing changed it is drawn as it was before anything could be, to the pixel.

## An upright bar

At the left or the right edge the bar is as narrow as it is high elsewhere, and its rows stand below each other. There is one translator for this,
`Edge` with its `Seat` in `core/layout.rs`: a place is so far along the edge, so long, so far from it and so deep. Everything about the bar is said in
these words and turned into `x` and `y` at the end, so there is one bar and not four. Another edge begins all windows anew (`App::start_over`).

- Text is never turned. `Flow` in `views/bar.rs` puts the parts of an island next to each other or below each other, and where that is not enough
  the upright form stands next to the lying one. Meters are always compact there, and names next to icons are left out.
- The date has a short form in the column. When it has something to tell that lies down into the screen, in the form it has everywhere, over the
  windows (`State::beside`), and none of its neighbours moves. What lasts, such as music or a timer, has a sign at the head of the column. It lies
  next to that for 3.5 seconds when it is new, and while the pointer is on the sign or on what it tells. The other parts of the date have their
  bubbles, which give way to it. Where a panel is open, the short form has to do.
- The column cannot grow into a panel, so all panels open beside it. They unfold from their island and go back into it.

## From right to left

A language that is read from right to left (`@direction = rtl`) turns the whole layout around, and there is no switch for it. The views know
nothing of this. They count from the left as ever, and two places mirror what they do:

- The painter mirrors the place of everything it draws (`Painter::at`), and gives each text its direction: one with Arabic or Hebrew letters is
  read from right to left, any other from left to right, and names inside of it are the work of DirectWrite.
- `Ui::done` mirrors the record of the view once: what can be clicked, dragged, scrolled and typed into. From there on, everything is where it is
  seen, for the pointer, the focus, the animations and the readers of the screen.

What belongs to the layout goes with it: sliders fill up from the right, the scroll mark is on the left, a curve has its newest value on the
left, menus open to the left of the pointer, and the arrows that point back and on are changed for each other. What means the same everywhere stays:
pictures, rings, clock times, QR codes, the digits of a code, the keys of a player and how far a song is. A view keeps such a thing with `Ui::fixed`.

- The lying bar is mirrored like the taskbar of Windows: the first group begins at the right edge, the clock is at the left. The order that is kept is
  the same, so another language changes nothing in the settings, only the first group is called the right one there. `layout::mirrored` says so to the
  few places that think along the bar. An upright bar stays at the edge where the user has put it, and only what is in it is mirrored.
- Notes, letters and messages go by the first letter of each line, in every language; a line without letters goes on like the one before it. Such a line
  begins at its own edge, with its box, its dot or the mark of what is quoted beside it (`Painter::beside`). A `Para` counts from the left edge, as its
  letters are drawn, so whatever lies on them goes through `Painter::within`. The sheet of a note counts from there too, as the pointer does.
- The arrow keys follow the text in a field or in a line of a note, by its first letter, and the layout in a row. Win and an arrow, and going to the neighbour above or
  beside, mean the side of the screen.
- Digits are the ones of the region (`util::zero_digit`) as long as it speaks the language of the interface, or else those of the file (`@digits`). The
  painter puts them in when it draws, next to Arabic letters or alone, so everything behind it counts with `0` to `9`. What was typed or copied keeps
  its own.

## Moving windows

Pointing at a preview can show the window whole, if that is switched on. Windows has no public call for it, only `dwmapi` number 113
(`wins::peek`). It ends with whatever closes the previews, and the guard ends it for a program that is gone.

A preview dragged out of the bar becomes a card of its own (`Overlay::haul`). It follows the pointer without a spring, on every
screen it touches, so between two screens each shows its part. The outline is where the window will go; no outline means that
letting go changes nothing: over the bar, over the place the preview came from, or on the same screen for a maximised window.

`wins::landing` works that out from the window as it is now, and `wins::move_to` does it. An ordinary window keeps its size,
corrected for the scale of the other screen, and its invisible edges do not count. Where windows share the screen it takes a
place among them instead (`App::lands`), as one that is dragged by its title bar does. A maximised one has to be restored first:
Windows keeps it on its screen otherwise. Everything is posted, never sent, so a program that hangs cannot take the bar with it.

The live picture is moved, not registered again, or it would blink with every step of the mouse.

## Windows that share a screen

`core/tiles.rs` works out who gets which part of a screen, in five plans; `shell/tiles.rs` sees to it that everybody gets there, and `platform/glide.rs` moves them. They are really
moved, in small steps, one per picture of the screen: a program that is slow to follow gets fewer of them, and one that hangs arrives at once. Windows of programs that run as administrator
cannot be moved and stay out of it. Before a window is moved for the first time its place is remembered, and it goes back there when the screen is no longer shared.

`core/aim.rs` says where a window goes that is let go of. Without it the others close up, so the places one sees while it is dragged are not those there will be.
That is why each place it could have is worked out with the whole layout, as if it were there already, and the one that comes out nearest to the pointer counts. The outline
is therefore exactly what it gets. Its title bar is at the upper edge of a window, so a pointer that has hardly left the window's own place may have carried it a long way:
then the direction counts, and a fifth of its own size is enough.

`core/desk.rs` keeps which windows are open and where, and works out the steps to bring them back after a restart. It opens programs and documents again; it does not know what was in them.

## Mail, phone and Discord

- **Mail** is IMAP over TLS and nothing else (`core/imap.rs` reads, `platform/mail.rs` talks). It waits for the server to speak (`IDLE`), so nothing is asked in between. A server may tell of
  something new in the middle of any answer, and that is kept until the answer is over. The password is in the vault of Windows (`platform/vault.rs`), and is in no file and no message.
- **The phone** has the app KDE Connect. The crate `phone` speaks its protocol, over the local network only, with a certificate of our own from the vault. Whoever is not paired hears nothing but our name,
  and that only while the page in the settings is open. Its notifications can stand right next to those of Windows, so each of the two has a sign of its own: a bell for Windows,
  a buzzing phone for the phone (`views/phone.rs`, `sign` and `badge`).
- **Discord** is read by way of its window, as a screen reader does it (`platform/calls.rs`): the buttons for the microphone, for the sound and for leaving, and what the room is called. Whoever wants more can register
  an application of their own, and then `platform/discord.rs` talks to Discord itself. No key of the user's account is ever read.
- **Claude Code** calls `sheer --claude-hook` when something happens. The lines for that are only written into its settings when the user presses *Connect*.

## Virtual desktops

The public interface of Windows (`IVirtualDesktopManager`) only tells on which desktop a window is. Those that can do more are private and
change from version to version. So the island reads what Explorer writes into the registry (`platform/desks.rs`; the thread that waits for
changes there exists only while the island or the wheel needs it), and presses Win+Ctrl+→ and the like to change something. A notch of the
wheel is a step there, and so is a whole swipe on a touchpad (`core/wheel.rs`).

## Notification-area icons

Programs send their icons to the window of class `Shell_TrayWnd`. Sheer has one of the same name in front of Explorer's, reads each request, and
passes it on unchanged, so Explorer stays up to date and takes over without a gap when Sheer ends. The layout of those requests is
not documented by Microsoft; the notes of the [ManagedShell](https://github.com/cairoshell/ManagedShell) project (Apache-2.0) were the source.
The parser accepts any bytes without panicking.

What was running before Sheer has sent its icon to Explorer already. Sheer asks for it as Explorer does after a restart, with `TaskbarCreated`: everybody
at the start, then those without an icon after 3, 12 and 40 seconds, again whenever Explorer's window was in front of ours for a moment, and when somebody opens the
panel with the icons. No window is asked more than eight times, so all of this comes to an end. A change to an icon we never heard of, which Explorer accepts, brings the icon too if it says enough.

Some messengers let their icon blink when somebody writes, and do nothing else. No message says so, but the picture is blank every other
time. Twice within 2.5 seconds is blinking (`core/blink.rs`): the app turns amber on the bar like one whose window flashes, and a message names it if it does so for windows.
If the app has no window, a click on either is passed on to that icon, because starting some of these programs again gives a second one. When nothing
has come of it after a second, it is started after all. In general a click on an icon in the notification area may just as well open a menu, so for an app that
does not blink this is a line in its menu, off at first.

Menus of Windows stay on top by themselves, but what a program draws instead often does not. While such a window of a tray icon is in front, ours on
that screen go right below it. A window the taskbar would show does not have that effect, or the bar would be gone for as long as it is in front.

## Badges

`ITaskbarList3` in a program looks for the property `TaskbandHWND` on the taskbar and sends what it is told to the window in it, Explorer's list
of tasks. Ours carries a small window of our own there, `SheerTasks`, which looks at the badges and passes everything on, so Explorer has them too. Explorer's
taskbar gets the same property, since some versions of Windows keep it in front of ours. What was there is noted next to it and comes back when Sheer
ends, and with `taskbar::restore` after a crash; without the noted window nothing is touched. A program that asked before Sheer was there keeps
talking to Explorer until it is started again. How far a program is with something, such as Explorer with a copy, comes the same way.

The numbers of apps from the Store are not sent to any window. They are in the database that notifications are read from, and `badges.rs` waits for
changes there the same way.

## Search

`shell/search.rs` puts together what can be answered at once: sums (`core/calc.rs`), units (`core/convert.rs`), timers, reminders and notes (`core/quickadd.rs`), apps, commands, our own settings, windows.
Files come later from Windows' index. The rules for a list that changes under somebody's hands: until the files for the new letters are there, those that still fit stay; what was
chosen by hand stays chosen, wherever it is now.

Our settings are not listed anywhere for this. `settings::all` goes through the pages the way the search in the settings does and takes down what the rows are called, shortly after
Start has opened and only if something was set since the last time.

A unit is one line in `convert.rs`, with its names in the languages we have. Hours, minutes and seconds have the names that reminders know.

`core/search.rs` gives every name points for what was typed: the name itself, its beginning, the beginning of a word, first letters, letters
with gaps, and least of all one slip of the fingers. Accents do not count in any language. Commands that end a session and the titles of windows
only match what was typed right. `core/habits.rs` lifts what was chosen before for the same letters.

Pages of the settings and tools of Windows are one short table in `shell/search.rs`, with more words for each in every language. Windows keeps a
longer list for its own search, but it took 17 seconds to read the first time and is full of things this computer does not have.
Files come from the index of Windows. If wanted, they come from Everything instead while that program runs: it is asked with a message to its window and
answers with one (`platform/files/everything.rs`). We never start it, and when it does not answer, the index does.

Shortcuts on the desktop count as apps when they start a program and the Start menu does not have it. The names of files that programs keep for
themselves, such as `node_modules`, are left out.

## What Windows knows about apps

- The pins of its Start menu come from `Export-StartLayout`, once, when the user asks for them. Folders are not in there, only the apps in them. Windows
  keeps its own file encrypted, and we leave it alone.
- The folders of its menu are the folders the shortcuts are in (`apps::sort_into_folders`).
- What an app offers in its menu is in a file named after its id (`platform/jumps.rs`). Microsoft does not document what it looks like. So it is read only when
  that menu opens, and the first thing in it that is not a shortcut ends the reading. Many apps list no files there and leave them to Windows; those come from
  `IApplicationDocumentLists`, which is documented, and only the ones on a disk of this computer that are still there.

## Limits and faces

Plan limits are read, not asked for, unless the user wants it (below). `core/usage.rs` turns each source into the same accounts: the files T3 Code refreshes in
`~/.t3/caches` (only the limits; the rest of those files is left alone), the sessions Codex writes down, what Claude Code hands to its status
line, the history the Claude app keeps of its percentages (without when they start over; that is taken from another reading if one knows), the readings Orca keeps in `%APPDATA%\orca` (off at first; of each service only the account it read last), and files or addresses in a format of our own. A folder with such a file is watched, so that a change shows at once. The same account from two sources is one account, with the newer numbers. An
account T3 Code has not refreshed for a day longer than the others is a leftover and is not shown. When its `desktop-settings.json` says that it
works in WSL, `wsl.exe` reads the same files there, every five minutes at most and only while that distribution runs: looking must not start it. Numbers, bars and rings say what is left, unless the settings ask for what is used.

Who has several accounts of Claude gives each a folder with `CLAUDE_CONFIG_DIR`, and the status line of each writes a file of its own, named after that
folder. A session that waits keeps repeating the limits it heard last, so a reading only counts if it is not what the same session said before.

The symbols of services (`views/marks.rs`) are outlines of Simple Icons, which are in the public domain (CC0), as short lists of points and always in the
colour of the text. A service without one has its first letter. Where its program is installed, the panel shows the icon of that.

Claude Code and Codex can be asked for the numbers of right now (`shell/ask.rs`, two switches, both off at first). Codex is asked through the server it brings
for editors, `codex app-server`. Claude Code is asked `/usage`, which it answers by itself, with `--safe-mode` so that hooks and plugins stay out of it; if the
answer ever says that it cost something, it is not asked again until Sheer starts anew. Both only while somebody can see the numbers: at most every ten minutes while the panel is open, every
thirty while they are only on the bar, and not when a file has newer ones. `platform/ask.rs` starts them without a window and gives them thirty seconds. They
live in a job that ends them with everything they started. Neither the keys they sign in with nor the addresses they call are any business of Sheer: a service that has no such
command, or whose terms do not allow another program to start it, is left out.

The agents of T3 Code come from its database, `userdata/statev2.sqlite`. It is opened read-only and only for the length of one query (3 ms on a
database of 1.2 GB), because T3 Code replaces the file when it tidies up, and only after its write-ahead log has changed. The query asks for
titles and states, never for messages. `core/agents.rs` decides what they mean, by the rules T3 Code applies itself. A database this does not
understand is the same as none. One inside WSL is not read: SQLite cannot lock it from Windows, and without the lock it could be damaged.

The sessions of GitHub Copilot come from `~/.copilot/session-state` (or `COPILOT_HOME`), where each has a folder with a list of events that only
grows. `core/copilot.rs` follows it: a session is done when an answer ends that wants no tool, and it waits while a question or a request for
permission has no answer. It reads the kinds and numbers of events and skips the words. Lists can have hundreds of megabytes, so the first look is at
the end only, and later ones at what was added. The files of the last two days are looked at every two seconds, and new ones are searched for every 15.
A crash leaves no event, so a session goes on only as long as the process named in its `inuse.<number>.lock` lives. That process and those that
started it also lead to the window: the one of the app, or the terminal. Nothing is looked for while this is off.

OpenCode keeps its sessions in `~/.local/share/opencode/opencode.db`, which is read the way the database of T3 Code is. Since its version 2 a session
says itself how it goes; before that its last message tells. A run nobody has heard of for a while counts as over. What it needs permission for is only
in its memory, so its own notifications are not held back. OpenChamber lets OpenCode do the work, so its sessions are among them.

Windows gives other programs the words of a notification but not its picture. That is in the original text, which Windows keeps in
`wpndatabase.db`. Everything is read from there: it is opened read-only, with the SQLite that comes with Windows, and only when its size or time, or that
of its write-ahead log, has changed (`core/looks.rs`). Windows tells when something is written to that folder, so in between there is only one look a minute, for
those that run out. Asking Windows for the list has it write all of it anew, 280 MB each time with 30 notifications,
which a program that looks for changes takes for one. So that is only done when reading stops working, once a minute at most, and not again until something other than the
question itself has changed the file. Then the icon of the app is shown instead of the picture.

The same text can say where a click leads. An address that anybody can open is opened; what only the sender understands is not guessed at, and the app
comes forward instead. A message never puts a window away, as a click on the icon does.

New ones show on the island of the date or at one of six places along the edges (`Perch`), one after the other. Whether others see the
screen is only asked when there is something to tell (`platform/privacy.rs`): Windows knows about presentations, screens that show the same, and programs that
take the picture through it. Those that take it from the graphics card go unnoticed.

All banners of Windows share one window. To hide them, it is moved below the screens each time it shows (`platform/wins.rs`). Windows gives it a new
place for the next one, so there is nothing to undo, however Sheer ends. A banner with something to answer keeps its place, and so does one that no
new notification explains.

## Calendars

A `Date` is always a Gregorian one, in the files, in what is typed and in every sum. Another calendar is only a way to show it, chosen under
*Settings → General*: a second one for the small days below those of the month, or one by which months are laid out and days are named. Nothing of
this comes from tables of our own. Windows has it all in its ICU (`platform/calendars.rs`), which is loaded when such a calendar is first needed and
writes a day once: number, month, year, and the way a language puts them together. Where a month begins and ends follows from the numbers of its days
(`calendars::month`), so every calendar of months can be laid out by the same few lines. The lunar ones of East Asia are written as at home, also in
other languages, as Windows does it on its taskbar. Only the Vietnamese one is not in Windows, and is worked out from the moon and the sun
(`core/calendars.rs`).

A week begins with the day the region of Windows says, unless another one is chosen.

## Timers and events

A stopwatch is a timer that counts up, and a break after focus is an ordinary timer. So both are in the same place. Each change is written down at once,
so they also outlive an update and a restart. The sound at the end is the alarm of Windows, played once. Reminders go with the minute of the clock too,
and one that was slept through is still told while its event has not begun. Whatever shows a time sets `State::now`, so when the minute turned last is kept
apart from it (`State::next_minute`). An event only gets a button to join when its text holds an `https` address
of a service known for video calls (`core/ics.rs`): a calendar may come from a stranger.

## Meters

One thread measures the computer, and only while a meter or its panel can be seen: every two seconds for the bar, every second for a panel, every
five next to a game. Hidden, it holds nothing open.

The load of the processor is the number the Task Manager of the same Windows shows. Since Windows 11 24H2 that is the part of the time in which it was
at work. Before, it was how much it got done compared with its normal clock (`% Processor Utility`), which is more when it runs faster than that.

Windows counts for every engine of every graphics card how long it ran for which program (`GPU Engine`), whoever made the card. `platform/counters.rs`
asks for these counters directly. The library that is meant for it (PDH) gives the same numbers, but takes a third of a second and 6 MB to begin with; a
reading takes less than a millisecond either way. `core/gpu.rs` adds up the programs on each engine, and the busiest engine stands for the card. With
several cards the busiest one is shown, and it stays until another has clearly more to do, unless one was chosen by its name. The temperature comes from the
driver through Windows (`D3DKMT_ADAPTER_PERFDATA`), where it tells one, and is asked for only of the card that is shown: a card that sleeps in a laptop
would wake up for it. So one that was chosen does not show it either while it has nothing to do, if it is not the one with the main screen.

The traffic is that of one adapter, the one that leads to the internet or the one that was chosen: what goes through a VPN goes through the real one too
and would count twice. Neither an adapter nor a drive that was chosen is forgotten while it is away. The disk island shows the first drive in the meantime,
the network island nothing, as the numbers of another connection would only mislead.

The list of programs in a panel comes from one answer of Windows about all processes, also those that nobody may open, such as the virus scanner.
`core/stats.rs` counts each to the app it works for, going from parent to parent. A window of its own makes it an app, and so does being started by the
desktop, by a service or by Sheer. The number of a process that ended is given to a new one, so a parent has to be older than its child.

A click on one of them offers to end it, after a question. By then the list may be old, so a process is ended only if its number still belongs to the one
that was started at that moment, and never if Windows cannot go on without it. Neither the desktop nor Sheer can be ended there, nor what belongs to
Windows, unless it has a window.

## Uninstalling

Windows has a list of apps and a list of uninstallers, and nothing that ties one to the other. `core/removal.rs` does, by the name without its
version, the program the entry shows as its icon, and the folder. A folder that holds several entries proves nothing, and two entries that fit equally
well are none. Then, and for everything without an entry, the menu leads to *Installed apps* in the settings of Windows.

Packages are removed by Windows directly, games by Steam, and the rest by their own uninstaller. Quite a few of those ask nothing, so Sheer does, and
names what the entry says: “Git”, not the “Git Bash” that was clicked. As uninstallers copy themselves elsewhere and end at once, the end of the
process means nothing. An app counts as gone when its entry is, and only then do its pins go.

## Updating

`core/release.rs` names the repository whose releases are looked at, and reads what GitHub says about the newest one. It must never be that of
Smooth: a file that does not call itself Sheer is refused, and a test sees to that. `shell/update.rs` fetches the file once somebody has asked
for it, compares it with the sum GitHub keeps, and has it say its version before anything is replaced.

A release counts if it is neither a draft nor a preview, its number is higher, and it has a file `sheer.exe` in this repository with a
SHA-256 sum. A program built for ARM64 looks for `sheer-arm64.exe` instead, so neither takes the file of the other. The sum is the one GitHub works
out for every uploaded file, and nothing is run before it matches. It guards against a broken download, not against somebody who can publish releases
here; that would take a signature.

It can also come as a file. Whoever opens it while another version is running gets it, be it newer or older (`update::take_over`). Both ways go on like this:

1. The new file goes next to the running one as `sheer.new.exe`.
2. A running program cannot be overwritten, but it can be renamed. It becomes `sheer.old.exe`, and the new one `sheer.exe`.
3. `sheer.old.exe --handover` waits for the running copy to end, starts the new one and watches it for 20 seconds. If it ends badly or has no
   windows by then, the names are changed back, the old version starts, and says what happened.
   Whatever cannot be renamed, there is always a program under the name that Windows starts (`trade`).
4. Once that is over the old one gets its number, `sheer-1.0.0.exe`, and stays there for whoever wants it back. Where a third version follows
   before that, it waits for the 20 seconds and does the same first.

So two things have to stay as they are, because other versions rely on them: these names, and the answer to `--version` (`smooth_core::says`). The version is the one in `Cargo.toml`.

Until 1.0 the program had another name. `shell/heir.rs` is what lets whoever used it then go on where they were: the first start of Sheer
asks the other to end, waits until the taskbar is back, and copies its settings, its data and its passwords.

## Starting with Windows

Windows has a list of programs that start with it, `Run` in the registry, which is also what the Task Manager shows and switches off. It gets to it when Explorer has come to rest,
some ten seconds after signing in, and then takes one program after the other. Measured on a fast computer with a handful of them, Sheer came 22 seconds after the taskbar it
replaces. The Task Scheduler starts its own in the same second as Explorer, and everybody may give it a task for when they sign in themselves (`platform/signin.rs`). So there is
a task as well, `Sheer-` and the number of the account.

A task is nothing to rely on. A company may forbid it, somebody may switch it off, and now and then Windows leaves one out. So the entry in the list decides
(`install::schedule`): without it, or with it switched off, there is no task, and what the task has not started the list still does.

1. The task runs `sheer.exe --signed-in`. That waits until the taskbar of Windows can be seen and answers, for a minute at most, starts Sheer and ends. Sheer does not run inside of the task,
   or every program started from the bar would belong to it too.
2. When Windows gets to the list it starts `sheer.exe "" listed`. If Sheer is there already it only hears of that (`Call::Listed`), and no settings open. Versions up to 1.2.0 take the empty word for
   no option at all, so they start with that line too. If Sheer has been there since the user signed in and is gone (`desk::been_here`), somebody has ended it, and it stays away.
3. That is also when the programs before it in the list have been started. The question about the last session waits for it, and whoever asks for the last session before gets what is
   there already put in its place at once, and the rest when Windows is through (`Resume::hold`). Otherwise some would be started twice.
4. Whatever is not there yet so early is asked for once more 15 seconds later (`Tick::Ready`): the network, the wallpaper, the list of apps.

## Files

In `%LOCALAPPDATA%\Sheer` (or the folder in `SHEER_HOME`):

| | |
|---|---|
| `config.toml` | settings; read again when somebody else changes it; a wrong value falls back alone, an unreadable file is kept as `config.broken.toml` |
| `todos.json`, `events.json`, `stash.json`, `screen.json` | your data; `stash.json` is sealed |
| `habits.json` | what was chosen in the search for which letters: the last 400, only apps, tools and pages of the settings |
| `stash` | the pictures that were copied |
| `phones.json`, `tiles.json`, `desk.json`, `spaces.json`, `sums.json` | phones that are trusted, how screens are shared, the windows that were open, spaces, calculations |
| `Notes` | your notes, one Markdown file each, unless you have chosen another folder |
| `taskbar.txt`, `pointers.json` | there only while the taskbar is hidden, or our mouse pointers are in use: what there was before |
| `timer.json` | there only while a timer runs, which goes on after any restart |
| `update.json` | which version ran last, and which one you have been told about |
| `claude.json`, `claude-….json` | the last plan limits Claude Code reported, one file for each account |
| `crash.txt` | the last panic, if there was one; it is not sent anywhere |

Every file is written next to the old one and then swapped in, so a power cut leaves either the old or the new version.

## Trying things

- `sheer --try` starts beside the taskbar and takes no keys.
- `sheer --render <view> out.png [light] [contrast] [pl|ru] [scale=1.5] [scroll=300] [set=date.seconds=true] [wall=picture.jpg]` paints one view with made-up data and no window: `bar`, `home`,
  `month`, `calendar`, `notes`, `notes-many`, `start`, `start-folders`, `start-folder`, `search`, `clips`, `clips-pictures`, `clips-large`, `shot`, `quick`, `wifi`, `sound`, `weather`, `switcher`, `settings-look`, `widget-ai`, `pill-timer`, `pill-music-lyrics`, `lyrics`, `update`, `updating`…
- `sheer --render layers <folder> <view>…` takes views apart: the content without the glass, icons on their own, and `layers.json` with where it all goes.
  Views can have a value there, such as `pill-volume:0.4` or `search:timer 10`.
- `sheer --render whole out.png wall=dark.png icons=folder at=bar-both at=home@400,-96` puts several views on one screen. The pictures in the README are
  made this way, with the wallpapers and the icons that `tools/pictures/art.py` draws; `tools/pictures/README.md` has the lines.
- `sheer --measure <part> <file> [n]` takes the times that `tools/measure` compares. The part `storm` clicks, types, drags and changes data by lot, looks after every step whether
  everything has a place, and in the end whether all comes to rest. The same number after it gives the same steps again.
- `SHEER_HOME` is the data folder. Two copies with different folders can run at once.
- `SHEER_SCREEN=1` uses that monitor only, counted from 0; `1,2` uses both. `SHEER_TEST=1` is for automatic checks: the program takes neither the focus nor the clipboard.
- `cargo run -p smooth-platform --example probe -- <part>` prints what the platform layer sees.

## Left out on purpose

- An assistant to chat with. It needs keys, a renderer for answers, and a good reason to be in a shell.
- Updates that install themselves: a shell should not restart in the middle of something.
- Replacing Win+Tab and virtual desktops: Windows has no public interface for them, so the island uses the shortcuts of Windows.
