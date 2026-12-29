# The guide

What there is in Sheer, and where to set it. Nearly everything has a switch; a field at the top of the settings finds it by its name.

**First steps.** A right click on an empty place of the bar opens its menu, with the settings in it. The Windows key opens Start. Whoever
has used Smooth before finds the same settings here; they are copied, so neither program changes those of the other. Opening another version
of `sheer.exe` while one runs is enough: it takes the place of the one that runs, and that one stays next to it under its number, such as
`sheer-1.0.0.exe`.

**Beside other programs.** As long as another program has taken the place of the taskbar, that one keeps the taskbar and the keys, and
Sheer only stands beside it, also when the other one is started later. Its bar is at the top of the screen then, out of the way. It
leaves while a window reaches it, and the middle of the edge brings it back; *Settings → Place and apps* can send it to the bottom. Sheer
never ends the other program. Once that has ended by itself, the menu of the bar and *Settings → General* offer to take the taskbar and
the keys.

**The look.** The glass is nearly black and has no colour, what lies on it is grey and
round, and what is chosen is white. Bright colours are for small signs alone, one for each subject: violet for Discord
and the windows, yellow for notes, green for the phone and what is to be done. Under *Settings → Appearance* the glass
is frosted or see-through, made of the wallpaper or solid. How much shines through goes from nothing to nearly
everything, once for the bar and once for the panels. See-through panels stop at a quarter, so that what is on them can be read
in front of any window. The glass comes in six colours, and the bright colours can be
one for everything too. Nothing casts a shadow: glass ends at a thin line of light. All of this is there in the light
theme too.

The text is set in [Inter](https://rsms.me/inter/), which comes along in five weights under the SIL Open Font Licence
(`crates/shell/res/inter/OFL.txt`). The typeface of Windows is a click away.

**Settings in sections.** The pages are in groups, every page has titled sections, and a field
finds a setting by its name. The window stays open beside the bar, the panels and Start, so that a change can be tried
at once. It is taken anywhere by its head, to another screen too, and opens there the next time; a double click on the head
puts it back in the middle. Switches, choices, sliders, ticks and rows that come and go move to where they belong, and one page fades
into the next.

**The date tells what goes on.** On its island the music, a timer, a download or a message comes in front of
the time. *Home* is a small house on it that is always there, or a bell with the number of new notifications. The part with the
sound opens the sound, with a switch to mute it.

**Start.** The line to write in has nothing around it. Below are the pinned apps and the last four
files, with when they were open and where they are, and at the foot all apps, a way to tick those that should be
pinned, the settings of Windows, lock, sleep and the way out.

**Words in pictures.** What is written in a screenshot or a copied picture is read by Windows itself, on this
PC. The list under Win+V finds a screenshot by its words and shows the line, and a button on the picture copies the text.
*Settings → Clipboard, notes, files* switches it off, and what was read is forgotten then.

**Numbers on the apps.** Holding the Windows key for a third of a second shows on each app of the main
screen the number that opens it together with that key. A hidden bar comes out for it. Letting go does nothing else, and a
quick press opens Start as always. The switch is under *Settings → Place and apps*.

**The sign of the Start button.** *Settings → Place and apps* has eleven of them: the mark of Sheer, four drops, dots, a ring, a
square, two lines and others that are as plain. They have their own colour, that of the text or a bright one, on the bar and on the status
bar. A picture of one's own can take their place.

**A picture that stays.** A screenshot or a copied picture can be kept on the screen, above everything: with the
round button in its corner, or from its menu. It is moved with the mouse, the wheel makes it larger or smaller around the
pointer, Ctrl and the wheel let more or less through, and a double click or its button closes it. It never takes the keyboard.
The switch for it is next to the one for the words.

**Messages where one likes them.** *Settings → Notifications* has a small picture of the screen to
choose a place on: with the date, or at one of six places along the edges. There is one for when the bar is to be seen
and one for when it hides, and a button that shows a message to try. One the pointer rests on stays. Its time only runs while it can be seen: when
two come at once the second waits for its turn. A screenshot goes first and stays for twelve seconds, or as long as chosen,
not counting the time somebody looks at it, drags it or has its panel open, nor the time Windows needs to read it. Once that is
done, a button beside it copies its text.

**A status bar.** Off at first, and switched on under *Settings → Place and apps*. It lies along
the top of each screen, with the app in front and the title of its window at the left, and the signs, the weather and
the time at the right. What is opened from it hangs down below it. The bar with the apps has no date then, until
something goes on. Windows are kept off it, and it leaves for what is full screen. It has a glass like that of the bar, or one
of its own: which kind, which colour, and how much shines through, up to nothing but the signs. Those can have islands behind
them, one for what belongs together, one for each side or one for each sign, which are as see-through as one likes. A sign
that is dragged takes its island along.

**Mouse pointers.** Under *Settings → Appearance* one can keep those chosen in Windows (*Unchanged*, which may
be those of another program), take those Windows brings along, or one of three sets of our own: dark glass, white, and all in the
bright colour. Each of ours has the 17 pointers Windows knows, two of them moving, with round tips and without a shadow, in the
colours of everything else and in three sizes that follow the one set in Windows, made anew for every screen. The files are in `pointers` in the folder above.
What Windows used before is written down in `pointers.json` and comes back when Sheer ends, also after a crash;
`sheer.exe --restore` does it by hand.

**The windows of the last session come back.** What is open and where is written down while Windows
runs, in `desk.json` in the folder above and nowhere else. After a restart the island of the date asks whether to pick up where you
left off. Nothing opens by itself. Windows of private browsing, installers and programs that run as administrator are
left out, and so are games after a restart.

**Spaces.** A space is a set of windows with their places, opened together. There are up to nine, in
`spaces.json`. What is open already only moves to its place.

| | |
|---|---|
| <kbd>Win</kbd>+<kbd>Alt</kbd>+<kbd>0</kbd> | look at the last session; once more to open it |
| <kbd>Win</kbd>+<kbd>Alt</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | open this space, or keep what is open as a new one |

Both are also in the menu of the bar (a right click), in the search and under *Settings → Windows and spaces*, where all
of it can be switched off.

**Windows share the screen.** Switched on for a screen, its windows lie side by side instead of on
each other, and new ones find their place by themselves. Switched off, they go back to where they were. There are five
ways to share. At first a new window halves the place of the one in front, as in Hyprland; the others are one big
window with the rest beside it, the big one in the middle, columns and a grid. Windows glide to their places, and the
one in front has a coloured outline, on Windows 11. *Settings → Arrange windows* has a switch for each screen, the way
to share, the space between windows and that at the edges of the screen, both to the pixel, the colour, opacity and thickness
of the outline, and the gliding. The panel, *Arrange windows* in the menu of the bar,
has the same for the screen it is on, and which apps stay out of it. A bar that never hides keeps its place. One that
hides by itself leaves the whole screen to the windows, and is back at a touch of the edge.

| | |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>G</kbd> | arrange the windows of this screen, or stop it |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>G</kbd> | share it in another way |
| <kbd>Win</kbd>+arrow | go to the window beside the one in front, also on the next screen |
| <kbd>Win</kbd>+<kbd>Alt</kbd>+arrow | swap the window in front with the one beside it, also on the next screen |
| <kbd>Win</kbd>+<kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>←</kbd> <kbd>→</kbd> | make the window in front smaller or bigger |

With the mouse a window is dragged onto the place it should have, and pulled at its edge to share the room in another
way. Where nothing is arranged, <kbd>Win</kbd> and an arrow do what they do in Windows.

**What is to be done speaks up.** A to-do can have a day, a time and a way to come again, simply by
writing them down: *rent on the 5th at 9:00 every month*, *poubelles un mardi sur deux*, *drink water every 2 hours from 9 to 18:00*, *remind me to call Sam in 20
minutes*. French and English are understood in full, the other languages a day and a time. While you type,
the end of the field shows how it is understood. When it is time the island of the date says so, with *Done* and *Later* next to it,
and it stays there until it is answered. A right click on a to-do puts it off, repeats or changes it. It works from the
search too, and to-dos with a day are in the calendar.

**Calculations are remembered.** What was worked out in the search is kept, up to a hundred of them,
in `sums.json`. An equals sign alone lists them, *=33* finds those with these digits. `*2` goes on with the last answer,
`80+20%` is 96, and `3 x 4`, `5²` and `15% de 80` are understood. Where decimals are written with a comma the answer has
one too. *Settings → Start and search* switches it off and forgets them.

**Notes.** A panel with a list on one side and the note on the other. They are plain text files in
`Notes` in the folder above, or in any other folder, and the folders in it are notebooks, so every other program can
read and change them. `[]` and a space at the beginning of a line make a box to tick, `-` a list, `#` a heading; the
first line is the title and the name of the file. Everything is saved by itself. What is thrown away goes to the recycle
bin. Notes are also in *Home*, where a new one takes a line and Enter, and in the search, which finds them by every word
in them and writes one with *note: …*.

**Downloads.** A file that comes from the internet is in the island of the date: what it is called, how far it is
and how long it takes. While music plays or a timer runs it is a small ring next to it, and in *Home* it is a line of its
own. When it has come, the island of the date says so for a moment, with *Open* and *Folder*, and the file can be dragged out of the
pill to where it is needed. The panel has those on their way and the last files of the folder; a right click copies one
or puts it into the recycle bin. There is nothing to install in the browser. It was tried with Chromium and Firefox; Chrome,
Edge, Brave, Vivaldi and Opera are made of Chromium and keep their downloads the same way. It only looks: to pause or
stop a download is up to the browser. *Settings → Home* switches it off or takes another folder.

**Mails.** The bar shows who has written, and how many letters nobody has read; the island of the date says who has just
written and what about, with *Open* and *Archive*. The panel has the list on one side and the letter on the other, from one
mailbox or from several. What is read, archived or thrown away here is so everywhere else. When a letter brings a login code,
the island of the date offers the code itself, ready to be copied. An answer is written in the program or on the page Windows opens for that.

Any mailbox that can be read with IMAP is added under *Settings → Mails* with its address and a password. Gmail, iCloud and Yahoo
want one that is made for this program alone, and there is a button to the page where they make it; Google makes one once sign-in
in two steps is switched on, and it ends when the password of the account changes. Outlook and Hotmail take no passwords from other
programs any more, so they cannot be added yet. The password is in the vault of Windows and in no file. The pictures of a letter
are not loaded, so whoever has sent it does not find out that it was opened.

**The phone.** With the free app [KDE Connect](https://kdeconnect.kde.org/download.html) on an Android
phone in the same network, the phone has a place on the bar: a ring for its battery, and the apps on it that have something to
say. The island of the date shows its notifications, to be answered or put away on both sides, and who is calling, with a button that stops
the ringing. A login code that comes by text message is offered by itself, ready to be copied. The panel has the
notifications and the text messages on one side and what is open on the other. Messages can be written to everybody in its
address book. Files go both ways, with their progress; those from the phone are among the downloads. What was copied, a link
or a file goes to the phone with a right click, and whatever is shared with this computer there comes to the island of the date. It can be
made to ring when it is lost.

A phone is linked under *Settings → Phone*, by comparing a code on both screens. Until that is switched on nothing listens in
the network, and Windows asks once whether it may. The two talk to each other directly and encrypted, without the internet or
an account. KDE Connect 1.33 or newer is needed. On an iPhone the app passes on neither notifications nor messages.

Android does not let an app read notifications before you have said so, and some updates of KDE Connect have made it forget. If
none come, the panel says what to do: in KDE Connect open this computer, tap the line about notifications and allow the access.

**Calls in Discord.** As long as you talk with somebody in Discord there is an island for it on the bar: the
microphone, red when it is off, the sound of the others, the name of the room and the way out, each of them one click away. The
microphone can be switched from the keyboard, also in a game that fills the screen. A button brings Discord to the front. Without
a call nothing of it is on the bar. Nothing has to be set up for this: Sheer presses the buttons in the window of Discord, which
may be minimised or lie behind others and stays there. As long as nothing of it can be seen, what is changed in Discord itself
shows up here only later, and the panel says so.

There is more for whoever wants it: who is in the call and who is speaking, how loud you and the others are, and which microphone
and which headphones Discord takes. Discord tells this only to a program it has approved of, or to one that belongs to the user.
So you register an application of your own there, once and for free: *Settings → Discord* has the five steps. Discord then asks
you whether you agree. What is changed from here lasts as long as the two are connected, and after that Discord goes back to its
own settings. Who is calling is said by Discord itself, and the call is taken there.

**Claude says when it needs you.** The island *Claude* has what is left of its limits, and
lights up as long as a session of Claude Code waits for an answer: a permission, a question or a plan to look at. The island of the date says so
once, with the name of the folder. A click on either goes to the window of that session, and the panel has all of them with what
they are up to. Nothing is said about the session one is looking at. *Settings → Claude* can have it speak up when one has
finished too, or never. It works for the terminal, the editors and the app on this computer, after one click on *Connect*, which
adds hooks to the settings of Claude Code; *Disconnect* takes them out again. What runs elsewhere, a chat in the app or a session
in the cloud, is known only by the notifications of the app, so there they have to be switched on.

**Every shortcut can be changed.** *Settings → Shortcuts* has all of them. A click on the keys of one waits for
the new ones, <kbd>Esc</kbd> leaves it as it was, <kbd>Backspace</kbd> takes the keys away, and an arrow brings the usual ones back.
Keys that something else here has already, or that no program can have, are refused, and the page says why. The Windows key on its
own opens the Start of Windows, that of Sheer, or nothing: with <kbd>Alt</kbd>+<kbd>Space</kbd> for Start it is free again.
Another program that wants the same keys, a launcher for instance, does not get them as long as Sheer runs; the page says so when
Windows knows of one. In `config.toml` they are under `[keys.own]`, as in `start = "alt+space"`.

**Panels open where they are asked for.** Every panel grows out of what was clicked, on the screen where it
was clicked: an island turns into it, and out of the menu of a right click it opens where that menu was. Asked for from the
keyboard, a panel has a place of its own. With the setting for floating panels they stand beside the bar at the same spot.
Whatever is open hangs on the button it came from: when the bar moves, for another panel or a notification, the panel, the menu
or the bubble goes along.

**Everything opens the same way.** A panel grows out of its island, the rest of the bar makes room, and it goes
back into the island when it closes. Start grows out of the apps, which stay in a row at its foot and can be used as before. What
belongs to a single app, the menus and the bubbles unfold from beside their button. The settings and Alt+Tab, which belong to no
button, come up in the middle of the screen. Windows can switch all of this off (*Accessibility → Visual effects*).

**The clock opens the calendar.** It has a panel of its own, with the month, what is planned on a day and a line to add to it. *Home* keeps
the timer, the stash, what is to be done, the notes and the notifications, with more room for the lists. An
appointment that comes up opens the calendar too.

**Passwords stay out of the stash.** What a password manager or a browser marks as private was never kept. Now
a password made for one program, as Google, Yahoo and Apple make them, a private key and the key of a service are left out as
well, those of before are removed at the next start, and whatever is pasted into a field for passwords here is forgotten.

**One app louder or quieter.** With the pointer on an app in the bar, the mouse wheel changes the
volume of that app alone, and the island of the date shows how loud it is. Meanwhile the app stays where it is, and the rest of the bar
makes room on the other side. Down to nothing is the same as muted. Over the date the wheel is for everything, as before.
*Settings → Place and apps* switches it off.

**Alt+Tab in three ways.** Besides the pictures of all windows it can show one icon for each of them,
with the name of the chosen one below, or a list of the names next to one large picture of the chosen one. A click on that
picture goes to the window, and the button above it closes it. Typing, the numbers, the arrows and Delete are the same in
all three; in the list the up and down arrows go on at the other end. *Settings → Shortcuts* has the choice, right under
Alt+Tab.

| | |
|---|---|
| <kbd>Win</kbd>+<kbd>Alt</kbd>+<kbd>D</kbd> | what is to be done, ready to write down the next thing |
| <kbd>Win</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd> | calculations, those of before and a new one |
| <kbd>Win</kbd>+<kbd>Alt</kbd>+<kbd>N</kbd> | notes, where you left off |
| <kbd>Win</kbd>+<kbd>Alt</kbd>+<kbd>J</kbd> | downloads |
| <kbd>Win</kbd>+<kbd>Alt</kbd>+<kbd>E</kbd> | mails |
| <kbd>↑</kbd> <kbd>↓</kbd>, <kbd>E</kbd>, <kbd>Del</kbd> | in the mails: another one, archive, into the bin |
| <kbd>U</kbd>, <kbd>R</kbd>, <kbd>F5</kbd> | in the mails: mark as unread, answer, look for new ones |
| <kbd>Win</kbd>+<kbd>Alt</kbd>+<kbd>P</kbd> | the phone |
| <kbd>↑</kbd> <kbd>↓</kbd>, <kbd>Enter</kbd>, <kbd>Del</kbd> | in the phone: another one, answer, put a notification away |
| <kbd>Win</kbd>+<kbd>Alt</kbd>+<kbd>V</kbd> | the call in Discord |
| <kbd>Win</kbd>+<kbd>Alt</kbd>+<kbd>K</kbd> | during such a call: the microphone on or off |
| <kbd>Ctrl</kbd>+<kbd>N</kbd>, <kbd>Ctrl</kbd>+<kbd>F</kbd> | in the notes: a new one, search |
| <kbd>Ctrl</kbd>+<kbd>Enter</kbd> | tick this line, or make a box of it |
| <kbd>Tab</kbd>, <kbd>Shift</kbd>+<kbd>Tab</kbd> | this line of a list one step in or out |
| <kbd>Ctrl</kbd>+<kbd>Page Up</kbd> <kbd>Page Down</kbd> | the note before this one or after it |
