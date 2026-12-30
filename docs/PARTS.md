# How each part works

The [guide](GUIDE.md) says what there is, [DESIGN.md](DESIGN.md) which rules hold for all of it. This is for whoever wants to change a part.

## How the glass is made

`crates/shapes/src/color.rs` mixes the colours, `crates/compose/src/glass.rs` lays them over what is behind.
`crates/shell/src/views/mod.rs` knows which colour each subject has for those who want one for each panel (`own_hue`), and `crates/shell/src/ui.rs` has the
corners.

- Frosted glass takes light away from what it blurs, and the less colour is in the glass, the more. So white text can be read
  in front of a white page at any setting.
- Nothing can be taken from what is behind see-through glass. So a panel of it always keeps three quarters of its colour
  (`Look::CLEAR_LEAST`), and has no shadow. On the bars its text and signs get a thin one below seven tenths, which is stronger
  the more shines through. That is the only shadow there is.
- There is one accent, for words, signs and surfaces alike (`Palette::accent`), and none at all is the start: then it is as bright as
  the text. In the light theme it is made darker until it can be read on white, and what lies on it is white.
- In `config.toml` the section `look` has `glass` (`live`, `clear`, `wallpaper` or `solid`), `tint` (how much colour the glass
  of the bar has, from 0 to 1), `panels` (the same for everything that opens), `glass_colour` (`#rrggbb`, `accent`, or empty
  for none) and `accent` (`neutral`, `panels` for one each, `windows`, `#rrggbb`, or empty for the colour of the wallpaper).

## How the windows come back

`crates/core/src/desk.rs` decides what comes next and touches nothing itself: it is told the time and which windows
there are, and answers with the next steps. `crates/platform/src/desk.rs` reads and sets the places of windows.
`crates/shell/src/desk.rs` brings the two together, `crates/shell/src/views/desk.rs` draws the panel.

- A window is recognised by its app, then by its title, then by its place.
- Three apps start at the same time, from the back to the front. One that takes longer than four seconds no longer
  holds up the others, and after twenty seconds nobody waits for it.
- Many apps bring back all their windows by themselves, so the second window of an app is only asked for when it has not
  come after a moment.
- A browser is started once, and those on the base of Chromium are asked for the pages they had.
- A folder comes back as that folder. A document comes back if its name is in the title and Windows knows it as a
  recent file.
- Screens are known by their monitor. When one is gone, its windows go to the same part of the one that takes its place.

## How windows share a screen

`crates/core/src/tiles.rs` works out the places from the size of the screen and of what the windows need, and remembers
who sits where. `crates/platform/src/tiles.rs` asks windows how small they can be and moves them.
`crates/shell/src/tiles.rs` decides who takes part and sees to it that everybody gets there,
`crates/shell/src/views/tiles.rs` draws the panel. What is remembered about each screen is in `tiles.json`.

- Whoever is minimised keeps their seat. One that was made to fill the screen by hand stays so, and the others stay
  where they are below it.
- Windows of a fixed size, those that are to stay in front of everything and programs that run as administrator are left
  alone. So are the screens where a video or a game is full screen.
- A window is told where it belongs up to three times. If it stays bigger than its place, it is taken to need that much
  from then on.
- Nobody gets less than 320 × 200. When there is no room for more, the rest lie on top of each other in the last place.
- Only the window in front is watched while it moves, so all of this costs nothing while nothing happens.
- With halves every window has its place in a tree. A window that leaves gives its place to the one it was cut from.
- A window that is dragged takes the place nearest to where it is let go of, in every direction and on every screen
  (`crates/core/src/aim.rs`). Over another one of the same screen the two change places. With halves, near the end of the other
  one, it takes that half instead. On another screen it comes before or after somebody, whichever is nearer.
- On the way to its place the window itself is moved, in small steps with every picture on the screen
  (`crates/platform/src/glide.rs`). A program that is slow to follow gets fewer of them, and one that hangs arrives at once.
- The line around the window in front is that of Windows, as long as it is one pixel wide and nothing shines through. Any other
  one is ours (`crates/shell/src/ring.rs`): a window over all screens that lets every click through and lies right above the one in
  front. It is there only while there is a line to see, and follows every step that Windows tells of. `config.toml` has it as
  `outline`, `outline_part` and `outline_width`, and the space as `gap` and `edge`, under `[tiles]`.
- Beside another program that has taken the place of the taskbar nothing is arranged until it is asked for in the panel.

## How it knows when

`crates/core/src/quickadd/when.rs` finds the day, the time and the repetition in a sentence and leaves the rest as the
title. What it looks for is in `crates/core/src/lang/ours/`, in the lines that begin with `@add_`. English and French have all
of them; elsewhere only a few are needed. How often something comes is understood in every language in the words in which the
program says it (`every {} days` and so on): `build.rs` copies these texts to lines that begin with `@again`, so what the menu
of a to-do shows can be typed as well.
`crates/core/src/every.rs` counts the days of what comes again, `crates/core/src/store.rs` decides when a to-do speaks
up, and `crates/shell/src/todos.rs` lets the island of the date say it.

- What has a day and no time is told at 9:00.
- From one time or day to another ("de 14h à 15h30", "du 12 au 14 janvier") is told at the beginning, and the title keeps both.
- A time that is over means tomorrow, or the next day of what comes again.
- What comes again and was ticked off comes back on its next day. If nobody ticked it off, the next one takes its place,
  so there is never more than one of it in the list.
- The 31st of every month is the last day of the shorter ones.
- While *Do not disturb* or a focus timer is on, nothing is said. It is made up for afterwards.
- Words that only look like a time stay in the title: *Réserver une table pour 4*, *Lire 20 pages*, *Faire 2h de vélo*.

## How notes are kept

`crates/core/src/pad.rs` is the text that is being written, with its caret, its marks and what can be undone.
`crates/core/src/memo.rs` reads and writes the files. `crates/shell/src/views/memos.rs` lays the text out and draws the
panel, `crates/shell/src/memos.rs` brings the keyboard, the mouse and the files together. In the code they are called
memos, because notes are what other programs have to say there.

- A note is written down a second after a letter, by way of a second file, so that a power cut leaves the old one or the
  new one and never half of it.
- If another program has changed a file in the meantime, theirs stays as it is, and what was written here goes into a
  new file next to it.
- The file is called what the note begins with, and is renamed when the note is left. One that had a name of its own
  keeps it.
- When a folder cannot be written to, the panel says so and does not let go of the note. If the program ends before it
  could be written, it is in `Notes` next to the settings.
- `.txt` and `.md` files up to 400 kB count as notes. Line ends and the encoding are read as they are; what is written is
  UTF-8 with the line ends the file had.

## How downloads are followed

`crates/platform/src/downloads.rs` watches the folder and reads what the browsers write down, `crates/core/src/downloads.rs`
understands it and works out the speed. `crates/shell/src/downloads.rs` says when one has come,
`crates/shell/src/views/downloads.rs` draws the panel, the card and the ring.

- The folder shows that a file grows: `Unconfirmed 515283.crdownload`, `film.aB3dE6gH.mp4.part`. What it will be called
  and how large it gets is known to the browser alone.
- Those made of Chromium keep the downloads that are not over in `shared_proto_db`, next to other things of their own.
  The log of it is read to its end once and then only what is new, and everything in it that is not a download is
  skipped. Firefox has `downloads.json`. The history of a browser is never opened: a download is in there only when it
  is over.
- All of that stays on this computer, and nothing of it is kept. Which site a file came from is in the note Windows has
  with the file, for its own warnings.
- A file that has not grown for five seconds is waiting. One that was lying there before is not on its way until it
  grows.
- If nobody says how large a file gets, the island of the date says how much of it is there and how fast it comes.

## How mails are read

`crates/core/src/imap.rs` speaks with the server, `crates/core/src/mime.rs` turns what it sends into letters and signs,
`crates/core/src/reading.rs` makes lines and links out of a web page, and `crates/core/src/mail.rs` knows what a letter is made of
and who runs which mailbox. None of them touches anything. `crates/platform/src/mail.rs` has the connection,
`crates/platform/src/vault.rs` the password. `crates/shell/src/mails.rs` brings it all together,
`crates/shell/src/views/mail.rs` draws the panel.

- The connection is encrypted by Windows, by way of the library [schannel](https://crates.io/crates/schannel), which is under the
  MIT licence. A server that cannot show who it is, with a certificate Windows trusts, does not get to see the password.
- One connection for each mailbox stays open, and the server says by itself when something has come. One that cannot do that is
  asked every two minutes.
- The latest 50 letters of the inbox are in the list. The text of a letter is fetched when it is opened, up to 192 kB of it;
  for more there is the page of the mailbox. Files that come with a letter are named, but cannot be saved from here yet.
- Nothing of it is written to the disk. The settings have the address and the name of the server.
- Without a connection what was there stays in the list, and whatever is read, archived or thrown away meanwhile is done as soon
  as there is one again.
- A password that is refused is not tried again until it has been typed in once more, so that the mailbox does not get locked.
- For a code in the text of a letter its subject has to speak of one. Then only its first 40 lines are looked at.

It was tried with a server of its own (Dovecot), with good and bad certificates, broken letters and a line that is cut. A mailbox of
Gmail has been added with it as well, but no other large one yet.

## How a phone is linked

`crates/core/src/phone.rs` is our own reading of the language of KDE Connect, `crates/core/src/texts.rs` sorts text messages
into conversations and finds the names behind the numbers. `crates/phone` has the network: it finds phones, makes sure who
they are and moves files. `crates/shell/src/phones.rs` keeps what they have told, `crates/shell/src/views/phone.rs` draws the
panel. Nothing in it is taken from the original, which is under the GPL as well.

- Devices call out on UDP port 1716 and connect on a TCP port from 1716 to 1764; files take one from 1739 on. All of them are
  only open while phones are switched on.
- Whoever is not linked is let in only as long as *Settings → Phone* is open, and even then nothing they say is heard but the
  wish to be linked. A link that nobody has confirmed on the other side ends after 30 seconds.
- Each side has a certificate of its own. Once two are linked, only the one with the same certificate gets in. Before version 8
  of the language somebody in between could pass for the phone, so an older app is only told of, not spoken to.
- The connection is made by [rustls](https://crates.io/crates/rustls) and [ring](https://crates.io/crates/ring). The key is in
  the vault of Windows. Which phones are linked is in `phones.json`, with their names and certificates.
- Notifications, messages and the address book are asked for anew each time and are never written to the disk. Messages are
  asked for when somebody looks at them for the first time.
- What was copied goes to the phone only when it is sent there by hand.
- A file is called `….incoming` until it is whole, takes no name that is there already, and no path from the phone.
- As long as no linked phone is here they are called after 2, 5, 10, 30 and 60 seconds and then every two minutes, also at the
  addresses they had. Once one is here nothing more is said into the network.

It was tried with KDE Connect 25.12 on Linux and with a stand-in for a phone, together with lines that are cut, and not yet
with a real phone.

## How Discord is spoken to

Without an application its window is all there is to go by. `crates/platform/src/calls.rs` looks into it the way a screen reader
does (UI Automation), and `crates/core/src/call.rs` knows how far that can be believed.

- It is looked at only while Discord has the microphone, which Windows tells. Whether that is a call is seen by the button that
  ends one.
- Of all that is in there four things are looked for, by the marks Discord 2.0 has given them: `user-panel-mute`,
  `user-panel-deafen`, `rtc-disconnect` and `rtc-channel`, the name of the room. Before 2.0 there were no such marks, and the buttons
  are found by what they are called in English and French.
- During a call they are asked how they stand twice a second, which takes Discord less than a millisecond, and once a second it is
  made sure that there still is a call.
- They are pressed without giving Discord the focus. Otherwise it would come to the front with every press.
- A window that is out of sight goes on telling what was before. So what was done from here counts until it tells something new, or
  has been in sight for a second and a half.
- Nothing of it is written down.

With an application Discord speaks for itself. `crates/core/src/discord.rs` knows its language and keeps what it has said,
`crates/platform/src/discord.rs` has the line and the key. All of it goes by what
[Discord has written down](https://docs.discord.com/developers/topics/rpc). `crates/shell/src/discord.rs` carries out what is
clicked, `crates/shell/src/views/discord.rs` draws the panel, for both of them.

- At the other end is the program of Discord on this computer, at a pipe that never leaves it, `discord-ipc-0` to
  `discord-ipc-9`. While it is not running it is looked for every five seconds, and it is never called more than twice a minute.
- Once you have agreed, the server of Discord hands out a key, and only to the program that has asked for it (RFC 7636), so
  the application needs no secret. The key is in the vault of Windows and holds for a week. Then it is changed for a new one
  by itself, if the application is a *Public Client*; otherwise Discord is asked once more, without a window.
- Removing it under *Settings → Discord* throws the key away and tells Discord so.
- It is asked about calls and about the voice, and never about messages.
- The pictures of those in a call come from the server of Discord, only while the panel is open, and are not kept.
- Only one program at a time may change the voice in Discord. If it refuses something, its own words are shown.
- While a slider is pulled, Discord is told twelve times a second at most.

The buttons were tried by hand in Discord 2.0.102170 on Windows 11, and all the rest with stand-ins: a window that is minimised,
covered or closed, buttons that do nothing, keys that are too old, a line that is cut and a user who refuses. Discord before 2.0
was not tried.

## How Claude is heard

Claude Code calls a program of one's choice when something happens in it, which it calls
[hooks](https://code.claude.com/docs/en/hooks). `crates/shell/src/install.rs` writes them into `~/.claude/settings.json`, next to
those that are there, after a copy of the file has been put beside it (`settings.json.before-sheer`).
`crates/core/src/claude.rs` understands what comes, `crates/shell/src/claude.rs` keeps it and finds the window.

- A hook starts `sheer.exe --claude-hook`, which writes down one small file for the session in `claude` in the folder above and
  ends. It runs in the background and answers nothing, so it can neither hold Claude Code up nor decide anything there.
- Kept are the number of the session, its folder, how it stands and since when, where its own record is and which programs it was
  started from. What is said in it is not.
- By those programs its window is found. When one of them is gone the session is over, also without a word.
- An answer given in the program comes with no hook. The record of the session goes on growing then, and by its time that is seen.
  It is not opened.
- Claude Code asks for a permission about six seconds before it says so, and a question right away.
- When the file it calls is gone, because a newer one has come under another name, the next start puts the new name into these
  lines, and changes nothing else.
- The notifications of the app do not say whether Claude asks something or has finished. They are taken for what they are: something
  to look at.

It was tried with a stand-in that calls the hooks the way they are described, and not yet with Claude Code itself.

## Whose sound it is

`crates/platform/src/audio.rs` asks every output for what is playing there and goes by the program it comes from. Some
apps are a web page in a window, and their sound comes from a program they have started: if nothing plays under the name
of the app, whatever was started by it counts, unless that has a window of another app. A browser plays the sound of all
its pages in one place, so it can only be turned up or down as a whole.

## Pictures without Windows

`sheer --render home out.png fr` draws *Home* into a file, with `light` in the light theme and with `scale=1.5` larger.
`glass=clear`, `tint=0.5`, `panels=0.5`, `glass_colour=#2c1d4a` and `accent=#ffb04a` are what they are in the settings,
and `wall=picture.png` is what lies behind. Without a name it is the whole bar; `bar-calm`,
`bar-status` and `bar-both` are the bar with the status bar, or that alone, and `toast` is a message away from it. `start-choose`
is the other side of `start`, `settings-found` is the search in the settings, and `settings-hidden` has a bar that hides. For the last session there is `desk`; `desk-new`, `desk-space`, `desk-delete`, `desk-run`,
`desk-none`, `home-desk`, `pill-desk` and `pill-offer` are the other states, and for shared screens `tiles`, `tiles-on`,
`tiles-wide`, `tiles-none` and `pill-tiles`. For what is to be done there are `home-todo`, `todo-write`, `todo-day`,
`todo-find`, `menu-todo`, `menu-repeat`, `pill-due`, `pill-dues` and `pill-todo`. For notes: `memos`, `memos-new`,
`memos-find`, `memos-name`, `memos-empty`, `memos-start`, `memos-ask`, `home-memos`, `menu-books`, `menu-memo` and
`menu-memo-to`. For downloads: `downloads`, `downloads-over`, `downloads-empty`, `home-downloads`, `menu-download`,
`pill-download`, `pill-downloads`, `pill-download-music`, `pill-download-timer`, `pill-came` and `pill-cames`. For the
volume of an app: `pill-volume-app` and `pill-volume-none`. For mails: `mail`, `mail-one`, `mail-list`, `mail-wait`,
`mail-trouble`, `mail-empty`, `mail-shut`, `mail-none`, `bar-mail`, `bar-mail-read`, `pill-mail`, `pill-mails`, `menu-mail`,
`menu-mailboxes`, `settings-mail`, `settings-mail-new` and `settings-mail-refused`. For the phone: `phone`,
`phone-note`, `phone-text`, `phone-group`, `phone-new`, `phone-wait`, `phone-late`, `phone-away`, `phone-none`, `phone-silent`,
`phone-apple`, `bar-phone`,
`bar-phone-quiet`, `bar-phone-charges`, `pill-phone`, `pill-link`, `pill-missed`, `pill-call`, `pill-hushed`, `menu-phone`, `menu-phones`,
`settings-phone`, `settings-phone-off`, `settings-phone-new`, `settings-phone-silent` and `settings-phone-pair`. For Discord: `discord`,
`discord-muted`, `discord-many`, `discord-friends`, `discord-refused`, `discord-none`, `discord-away`, `discord-asks`,
`discord-off`, `discord-mic`, `discord-ears`, `discord-window`, `discord-window-muted`, `discord-window-old`, `discord-window-lost`,
`discord-window-none`, `bar-discord`, `bar-discord-muted`, `bar-discord-alone`, `bar-discord-window`, `settings-discord`,
`settings-discord-new` and `settings-discord-secret`. For Claude: `claude`, `claude-done`, `claude-quiet`, `bar-claude`,
`bar-claude-done`, `bar-claude-quiet`, `bar-claude-rings`, `pill-claude` and `settings-ai`.
