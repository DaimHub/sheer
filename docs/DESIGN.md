# How Sheer works

This is the map: what the parts are, which rules hold them together, and the reasons that cannot be read from the code. Sheer is a changed copy of
[Smooth](https://github.com/fursonek/smooth) 0.6.0. The parts have kept their names and their places, so corrections from there can still be taken over:
`git fetch` it, look at what is new, and take over one commit at a time.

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

Each monitor has a pair of windows covering all of it:

- the **showing** window has no redirection bitmap, holds the tree of visuals and lets every click through;
- the **input** window is invisible and has a region cut to the islands and panels, so clicks elsewhere reach whatever is below.

One pair per screen, however many islands there are, is what makes an island able to grow into a panel without any window being
resized. With *Floating panels* enabled, the same pair draws the panel separately and leaves the islands in place.
Neither window ever takes part in Alt+Tab, Win+Tab or “show desktop”.

Where a panel opens follows one rule: it grows out of the island it was asked for on. Start grows out of the apps; single apps, menus and tips float beside
what they belong to; Settings, the welcome and Alt+Tab stand in the middle; what is asked for on the status bar hangs below it. While a panel is open the
row of islands makes room for it, and a panel that is open moves along when the row does.

The **status bar** (`views/top.rs`) is a second, narrow bar at the top. It is off at first. What stands on it is a list of signs (`core/signs.rs`), left, middle and right,
arranged by dragging or in the settings, and it hides by rules of its own (`Side` for the bar, `crowned` for this one).

Above the painted content come live window pictures from the window manager (`compose/thumbs.rs`).

## Glass

A `Glass` is a backdrop, a tint, a rim and content. All of them are tied by expressions to **five numbers in one property
set**: x, y, width, height, corner radius. The springs run on those numbers. The parts cannot drift apart while the shape
changes, because none of them has a size of its own.

Four backdrops: *live* (blurred windows behind, from the host backdrop brush), *clear* (the same without the blur), *wallpaper* (a blurred picture painted once, the
cheapest that still looks like glass) and *solid* (also used when Windows is told to show no transparency).

Text has to stay readable whatever lies behind, also with glass that is nearly transparent. So between backdrop and tint lies a `Haze`: a curve that leaves what is
dark alone and holds back what is bright (the other way round in the light theme). It is worked out from how much of the tint is left. Where Windows does not know
that effect, exposure takes its place, and then only the saturation. Colours have names in `Palette` (`shapes/color.rs`), and views use no others.

The live backdrop shows what is behind the *window*, never the glass below in the same window. So a menu, which opens over panels, has a second
blur between backdrop and tint that takes care of those (`Glass::over`).

## Movement

`motion` describes springs by angular frequency and damping, and keeps an exact model of each one that runs. When a movement is
interrupted, the model supplies the position and the velocity at that moment and the next spring starts from there. This avoids asking
the compositor, whose answer would be a frame old.

Measured, because the documentation says otherwise: what the Windows spring animation calls `Period` is `1/ω`, not the time of one
oscillation.

Three things move on layers of their own, so that they never have to know about each other:

- An island sits in a *carrier* (`compose/play.rs`) that takes it over the edge of the screen and back. All islands set out from the pointer: the delay grows
  with the distance to it, and what is close starts smaller and is damped less, so it swings further. That is why the bar looks fullest where the
  pointer is. A carrier that is called back halfway turns around where it is.
- An app icon is two visuals. The outer one glides along the bar and grows under the pointer, by an expression; the inner one is squashed by a click
  and hops.
- The highlight of a button is squeezed, and a round light clipped to the button spreads from the click. It is thrown away afterwards.

To put a moving value somewhere *at once*, start an animation of a millisecond (`glass::put`). Stopping the old one and setting the value looks right
and is wrong now and then: the compositor skips a value it believes to be there already, and does not know where an animation has left it.
For the same reason a spring from a value to the same value is not started at all.

If Windows is set to show no animations, values jump and only short fades remain.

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

A panel that is closed is not thrown away. Its page goes on a shelf (`Surface::Pages`, at most 24 MB per screen, the oldest goes first) and is brought up to date when it is asked for
again. Three seconds after the start, or after a change of the look, the pages of the panels on the bar are painted ahead (`Tick::Rehearse`), one at a time and only while nobody
does anything. So a panel appears with the next picture of the screen. What a click means is worked out from the same pass, right after the picture is on its way.

Graphics and typefaces are made on threads of their own (`compose/early.rs`) while the main one makes its windows and reads the settings. What is left of the start is mostly Windows:
`--measure floor` shows what one word on the screen takes on the same computer.

Direct2D draws into composition surfaces. The device is WARP, Windows' software rasteriser: the pictures are small and
rarely change, and on the computer this was written on the driver of a hardware device alone took the program from 31 to 110 MB. The blur, the springs and the blending are done by
the compositor on the graphics card either way. The device can be lost at any time, so everything on it can be rebuilt.

Icons are taken straight from the files they are in. The usual way, `IShellItemImageFactory`, leaves every icon it has touched in a list of the shell's, at
256×256 and for as long as the process lives, which made 48 MB for some 230 apps.
A program with no icon in its file is asked for the one its window shows.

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
`util::always`: if something in one of them goes wrong it begins anew, and `crash.txt` has the reason.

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

Windows opens its own Start when Win is released and no other key came in between, so a key without a meaning is slipped in. While some games
run, even minimised, Windows takes no keys from other programs. That is tried out when Win goes down in a game, and outside of one once Windows
has refused a key, until it takes one again. Not at every press: other programs see that key too, and Telegram lost the next letter over it. If it
fails, Windows never hears that Win is down, and what it would have done with Win+E and the like is done by the shell (`Key::Native`). In a game only Win on its own and Alt+Tab
are taken, everything else stays with Windows.

While `keys::WATCH_WIN` is set, the hook tells when Win went down on its own and when that is over (`Key::Win`). Held for 350 ms, the apps on the
main screen show their numbers (`shell/keys.rs`), and a hidden bar comes out. Who lets go soon after still gets Start. After 400 ms more, letting
go opens nothing: the machine remembers that the key was held to look at something.

Not everything that changes the volume is a key. A gesture on the touchpad goes straight to Explorer, which shows its bubble. When that window
appears and the volume changes at the same moment, the window is hidden and the bar speaks instead (`core/bubble.rs`). One without the other is
somebody else's business: a program that sets the volume by itself, or the brightness, which has the same window.

## Handing on the keyboard

Start needs the keyboard, so its window is the one in front when something is launched from it. Windows lets a program we start take over from there,
but takes that right back at the next key, and the release of Enter is one. A browser that is running already never had it. The new window would then
lie on top without the keyboard. So whoever starts something says so (`App::expect`), and the first window that is new, or that flashes because it may
not come forward, is brought to the front by us. If the keyboard has moved on in the meantime, nothing happens. If no window comes, the keyboard
goes back to where it was before Start.

## What was copied

`core/stash.rs` keeps the list, `shell/clips.rs` does everything with it. Pictures are saved the way they were copied, each in a folder
of its own, so that the file can have a name that says something wherever it is dragged to. The folder is named after the
picture, so the same one is never there twice. There is room for 60 pictures and 150 other things; what is kept for good does not count.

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

A picture counts as a screenshot if it comes from a program that takes them, or right after the keys for one. It then flies from
the pointer to its place on the bar. While the editor of the Snipping Tool is in front, each stroke copies the picture again;
only the last version is worth keeping, so it replaces the one before.

Windows runs a drag in a loop of its own until the button is let go. That loop has a thread for itself (`shell/take.rs`), which borrows the state of the
mouse from ours, or the bar would stand still for as long. Only copying is offered, so no program can take the file out of the list.
The picture on the pointer is ours: Windows draws one only over programs that ask for it, and none on the way there. It leans back from the way it
goes, and a screenshot that nobody took flies back to the bar.

## Taskbar

1. `hide` writes the current state of the taskbar to `taskbar.txt`, then sets it to hide itself and hides its windows. While the file
   exists there is something to put back. The windows are made see-through as well, because Explorer shows them again now and then, and
   they would flash before they are hidden again. Properties on each window say so, what it was like before and what the state was. So the taskbar comes
   back as well when somebody has deleted the folder with the file.
2. The guard process waits for the main one to end, for whatever reason, and puts it back. It is started by an intermediate process that ends at once,
   so it does not belong to the process tree of the main one and “End process tree” does not reach it.
   If Explorer is down at that moment, the guard keeps trying for ten minutes. The main process looks after the guard in turn: it waits for a mutex the guard
   holds, and starts another one if somebody ends it. The guard does not let itself be ended together with the main one, by their common name (`util::stays`):
   only the system and whoever runs as administrator can do that. It leaves by itself as soon as the taskbar is back. After a crash the guard starts the program again, up to three times in a row.
3. If both die at once all the same, the next start or `sheer --restore` puts it back.
4. If Explorer restarts, it broadcasts `TaskbarCreated`. The new taskbar is hidden again. It is told to hide itself only if it does not already:
   being told makes Explorer arrange its taskbars anew, and it may show one of them again over that.

Whoever asks Explorer for something waits for its answer. That is what the thread `taskbar` is for: the interface only ever leaves a
request there and goes on, even if Explorer never answers. On the way out it waits two seconds, and leaves the rest to the guard.

The bar reserves its strip as an ordinary app bar, so maximised windows end above it. A bar that hides by itself reserves nothing.
When our tray host forwards an app bar message to Explorer, it re-allocates the shared `APPBARDATA` block for Explorer's process and
copies Explorer's updated rectangle back, so in-process, elevated, and third-party app bars work without spawning helper processes.

While another program of this kind runs (`guard::SAME_WORK`), Sheer stands beside it: at the top, without the taskbar, the tray and the keys. Two at once would pull at them from both sides.
Nothing here ever ends or changes such a program. When it is gone the taskbar is given back, and a button in the settings takes it.

## Hiding

What a screen shows of the bar is one of four things (`Side` in `shell/overlay.rs`): all of it, only the island with the date, only a panel in the middle
of the screen, or nothing. A pure function decides, from whether the bar is unwanted there (a full-screen window, the setting, a window that
reaches it), whether the pointer called it back, whether something of it is open, and whether there is something to say.

- The islands are one row in the middle of the screen. An island that comes out alone takes the middle itself, and slides to its place in the row
  if the rest of the bar follows.
- With nothing to show, the window is hidden too, so the system can hand the screen to a video or a game directly.
- The input window keeps a thread of two pixels along the edge. Touching it lights up the place at once, and 30 ms later the bar comes out
  from there. It leaves once the pointer is 80 units away.
- Where another screen lies beyond that edge, the pointer would be over there before it has touched the thread. So it is held there
  (`core/rim.rs`): the step that leaves the screen ends at the edge, for 250 or 500 ms from the first one on. Whoever still pushes then gets
  across after 40 units, and a pause of 120 ms begins anew. Only the part of the edge with the bar holds, at the status bar all of it.
  Never while a button is down or a program has locked the pointer. A hook for the mouse is what it takes (`platform/rim.rs`), and
  it is only there while there is such an edge and the bar may hide.
- What is full screen has the edge to itself, without the thread. A video has buttons down there, and in many games the pointer wanders about
  unseen while the mouse turns the view.
- The space between an island and the edge belongs to the island. The pointer that called the bar is right there, so it already points at something,
  and the edge is easy to hit.
- To notice windows that come close, Sheer listens to the end of every move, and to changes of place only from the thread of the window in
  front: listened to globally, they are reported for everything that moves, the pointer included. A look now and then catches the rest.

## Moving windows

A preview dragged out of the bar becomes a card of its own (`Overlay::haul`). It follows the pointer without a spring, on every
screen it touches, so between two screens each shows its part. The outline is where the window will go; no outline means that
letting go changes nothing: over the bar, over the place the preview came from, or on the same screen for a maximised window.

`wins::landing` works that out from the window as it is now, and `wins::move_to` does it. An ordinary window keeps its size,
corrected for the scale of the other screen, and its invisible edges do not count. A maximised one has to be restored first:
Windows keeps it on its screen otherwise. Everything is posted, never sent, so a program that hangs cannot take the bar with it.

The live picture is moved, not registered again, or it would blink with every step of the mouse.

## Windows that share a screen

`core/tiles.rs` works out who gets which part of a screen, in three plans; `shell/tiles.rs` sees to it that everybody gets there, and `platform/glide.rs` moves them. They are really
moved, in small steps, one per picture of the screen: a program that is slow to follow gets fewer of them, and one that hangs arrives at once. Windows of programs that run as administrator
cannot be moved and stay out of it. Before a window is moved for the first time its place is remembered, and it goes back there when the screen is no longer shared.

`core/desk.rs` keeps which windows are open and where, and works out the steps to bring them back after a restart. It opens programs and documents again; it does not know what was in them.

## Mail, phone and Discord

- **Mail** is IMAP over TLS and nothing else (`core/imap.rs` reads, `platform/mail.rs` talks). It waits for the server to speak (`IDLE`), so nothing is asked in between. A server may tell of
  something new in the middle of any answer, and that is kept until the answer is over. The password is in the vault of Windows (`platform/vault.rs`), and is in no file and no message.
- **The phone** has the app KDE Connect. The crate `phone` speaks its protocol, over the local network only, with a certificate of our own from the vault. Whoever is not paired hears nothing but our name,
  and that only while the page in the settings is open.
- **Discord** is read by way of its window, as a screen reader does it (`platform/calls.rs`): the buttons for the microphone, for the sound and for leaving, and what the room is called. Whoever wants more can register
  an application of their own, and then `platform/discord.rs` talks to Discord itself. No key of the user's account is ever read.
- **Claude Code** calls `sheer --claude-hook` when something happens. The lines for that are only written into its settings when the user presses *Connect*.

## Notification-area icons

Programs send their icons to the window of class `Shell_TrayWnd`. Sheer has one of the same name in front of Explorer's, reads each request, and
passes it on unchanged, so Explorer stays up to date and takes over without a gap when Sheer ends. The layout of those requests is
not documented by Microsoft; the notes of the [ManagedShell](https://github.com/cairoshell/ManagedShell) project (Apache-2.0) were the source.
The parser accepts any bytes without panicking.

## Search

`shell/search.rs` puts together what can be answered at once: sums (`core/calc.rs`), units (`core/convert.rs`), timers, reminders and notes (`core/quickadd.rs`), apps, commands, our own settings, windows.
Files come later from Windows' index. The rules for a list that changes under somebody's hands: until the files for the new letters are there, those that still fit stay; what was
chosen by hand stays chosen, wherever it is now.

Our settings are not listed anywhere for this. `settings::all` goes through the pages the way the search in the settings does and takes down what the rows are called, shortly after
Start has opened and only if something was set since the last time.

A unit is one line in `convert.rs`, with its names in the languages we have. Hours, minutes and seconds have the names that reminders know.

## Limits and faces

Plan limits are read, never asked for. `core/usage.rs` turns each source into the same accounts: the files T3 Code refreshes in
`~/.t3/caches` (only the limits; the rest of those files is left alone), the sessions Codex writes down, what Claude Code hands to its status
line, the history the Claude app keeps of its percentages (without when they start over; that is taken from another reading if one knows), and files or addresses in a format of our own. The same account from two sources is one account, with the newer numbers. An
account T3 Code has not refreshed for a day longer than the others is a leftover and is not shown. Numbers, bars and rings say what is left, unless the settings ask for what is used.

The agents of T3 Code come from its database, `userdata/statev2.sqlite`. It is opened read-only and only for the length of one query (3 ms on a
database of 1.2 GB), because T3 Code replaces the file when it tidies up, and only after its write-ahead log has changed. The query asks for
titles and states, never for messages. `core/agents.rs` decides what they mean, by the rules T3 Code applies itself. A database this does not
understand is the same as none.

Windows gives other programs the words of a notification but not its picture. That is in the original text, which Windows keeps in
`wpndatabase.db`. Everything is read from there: it is opened read-only, with the SQLite that comes with Windows, and only when its size or time, or that
of its write-ahead log, has changed (`core/looks.rs`). Windows tells when something is written to that folder, so in between there is only one look a minute, for
those that run out. Asking Windows for the list has it write all of it anew, 280 MB each time with 30 notifications,
which a program that looks for changes takes for one. So that is only done when reading stops working, once a minute at most, and not again until something other than the
question itself has changed the file. Then the icon of the app is shown instead of the picture.

The same text can say where a click leads. An address that anybody can open is opened; what only the sender understands is not guessed at, and the app
comes forward instead. A message never puts a window away, as a click on the icon does.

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

It can also come as a file. Whoever opens it while another version is running gets it, be it newer or older (`update::take_over`). Both ways go on like this:

1. The new file goes next to the running one as `sheer.new.exe`.
2. A running program cannot be overwritten, but it can be renamed. It becomes `sheer.old.exe`, and the new one `sheer.exe`.
3. `sheer.old.exe --handover` waits for the running copy to end, starts the new one and watches it for 20 seconds. If it ends badly or has no
   windows by then, the names are changed back, the old version starts, and says what happened.
4. Once that is over the old one gets its number, `sheer-1.0.0.exe`, and stays there for whoever wants it back. Where a third version follows
   before that, it waits for the 20 seconds and does the same first.

So two things have to stay as they are, because other versions rely on them: these names, and the answer to `--version` (`smooth_core::says`). The version is the one in `Cargo.toml`.

Until 1.0 the program had another name. `shell/heir.rs` is what lets whoever used it then go on where they were: the first start of Sheer
asks the other to end, waits until the taskbar is back, and copies its settings, its data and its passwords.

## Files

In `%LOCALAPPDATA%\Sheer` (or the folder in `SHEER_HOME`):

| | |
|---|---|
| `config.toml` | settings; a wrong value falls back alone, an unreadable file is kept as `config.broken.toml` |
| `todos.json`, `events.json`, `stash.json`, `screen.json` | your data |
| `stash` | the pictures that were copied |
| `phones.json`, `tiles.json`, `desk.json`, `spaces.json`, `sums.json` | phones that are trusted, how screens are shared, the windows that were open, spaces, calculations |
| `Notes` | your notes, one Markdown file each, unless you have chosen another folder |
| `taskbar.txt`, `pointers.json` | there only while the taskbar is hidden, or our mouse pointers are in use: what there was before |
| `timer.json` | there only while a timer runs, which goes on after any restart |
| `update.json` | which version ran last, and which one you have been told about |
| `claude.json` | the last plan limits Claude Code reported |
| `crash.txt` | the last panic, if there was one; it is not sent anywhere |

Every file is written next to the old one and then swapped in, so a power cut leaves either the old or the new version.

## Trying things

- `sheer --try` starts beside the taskbar and takes no keys.
- `sheer --render <view> out.png [light] [pl|ru] [scale=1.5] [wall=picture.jpg]` paints one view with made-up data and no window: `bar`, `home`,
  `month`, `notes`, `start`, `search`, `clips`, `clips-pictures`, `shot`, `quick`, `wifi`, `sound`, `weather`, `switcher`, `settings-look`, `widget-ai`, `pill-timer`, `update`, `updating`…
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
- Replacing Win+Tab and virtual desktops: Windows has no public interface for them.
