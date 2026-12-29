<p align="center"><img src="docs/images/icon.png" width="112" alt="The mark of Sheer: a light, half of it behind a pane of frosted glass"></p>
<h1 align="center">Sheer</h1>
<p align="center">A bar of glass in place of the Windows 11 taskbar. Your music, your mails, your phone and your windows are one click away.</p>
<p align="center"><a href="https://github.com/daimhub/sheer/releases/latest"><b>Download</b></a> · <a href="docs/GUIDE.md">Guide</a> · <a href="CHANGELOG.md">What is new</a></p>

![Dark theme: the home panel, Start and the quick settings above the bar](docs/images/dark.webp)

Sheer takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one file, written in Rust and
drawn by the compositor that Windows itself uses. There is no browser engine in it, no background service and no account.

It is a modified copy of [Smooth](https://github.com/fursonek/smooth) 0.6.0 by fursonek and others, changed since December 2026,
and could not exist without it. The people behind Smooth have nothing to do with Sheer, so please bring questions and
problems with Sheer [here](https://github.com/daimhub/sheer/issues).

## Getting it

1. Download `sheer.exe` from the [latest release](https://github.com/daimhub/sheer/releases/latest).
2. Open it. Three short questions, and the bar is there.

The file is not signed, so Windows may say that it protected your PC: *More info*, then *Run anyway*. The release says what
the SHA-256 of the file should be, and that it was built by GitHub from the code you see here.

| | |
|---|---|
| `sheer.exe` | start it, or open its settings if it runs |
| `sheer.exe --try` | only have a look: it stands beside the taskbar of Windows and takes no keys |
| `sheer.exe --install` | copy it to your programs, with a shortcut |
| `sheer.exe --quit` | end it. This is also in the menu of a right click on the bar |
| `sheer.exe --restore` | bring the taskbar and the mouse pointers of Windows back, whatever happened |
| `sheer.exe --uninstall` | remove it, with everything it added elsewhere |

It needs Windows 11 on x64. When there is a new version the bar says so, and nothing is installed without your click.

## What it does

**The bar** has an island for each thing: your apps, the date with whatever goes on, the weather, the processor, the memory, the
disks, the network. Everything can be dragged to another place, and it hides by itself if you like. Panels grow out of
the island you click, on the screen where you click it.

**A status bar** along the top of the screen, if you want one: the app in front at the left, the signs and the time at the
right, with a glass of its own and islands behind the signs or none.

**Start and search** open with the Windows key, or with any keys you choose: apps, files, settings, sums, units, a timer, a
to-do, and the web.

![Windows side by side, the one in front with an outline](docs/images/windows.webp)

**Windows share the screen.** Switched on for a screen, they lie side by side, new ones find their place, and all of them glide
there. Five ways to share, with the space between them and the outline set to the pixel. *Spaces* open a whole set of
windows at once, and after a restart Sheer offers to bring back what was open.

![Mails and the phone](docs/images/mail.webp)

**Mails** from any mailbox with IMAP, such as Gmail, iCloud and Yahoo: read, answer, archive. A login code in a letter is offered
ready to be copied. **The phone**, by way of the free app [KDE Connect](https://kdeconnect.kde.org/download.html): its notifications,
its text messages, its battery, and files in both directions.

![Claude waiting for an answer, and the notes](docs/images/claude.webp)

**Claude Code** tells when it waits for an answer, and one click goes to that session. What is left of your limits is on the
bar. **Calls in Discord** have an island with the microphone, the sound and the way out, without anything to set up.
**Notes** are plain text files. **To-dos** understand “pay the rent on the 5th at 9:00 every month” and speak up when it is time.

![Light theme: the calendar, the weather and what was copied](docs/images/light.webp)

**What you copied** is kept in a list, and words in pictures are found and copied too. A screenshot can be drawn on, or
stay on the screen above everything. **The glass** is frosted or see-through, for the bar, the panels and the status bar each as
you like it, in a dark and in a light theme. **Mouse pointers** come in three sets, and those of Windows are one click away.

There is more in the [guide](docs/GUIDE.md). The pictures are drawn by the program itself, with made-up people, files and letters, and show
several panels at once. The windows in the second one are only drawings.

**Languages:** English, Čeština, Deutsch, Español, Français, Italiano, Magyar, Polski, Português, Tiếng Việt, Türkçe, Русский, 日本語,
简体中文, 繁體中文 and 한국어. It follows the language of Windows, or the one you choose under *Settings → General*.

## Your taskbar always comes back

- What the taskbar was like is written down **before** it is hidden.
- A second, tiny process waits for the first. When Sheer quits, crashes or is killed, it puts the taskbar and your mouse
  pointers back.
- No system file is touched, nothing is injected into other programs, and no administrator rights are needed.
- As long as another program has taken the place of the taskbar, Sheer only stands beside it.
- If all else fails: `sheer.exe --restore`.

## Privacy

There is no account and no tracking. Settings, notes, to-dos and what you copied live in `%LOCALAPPDATA%\Sheer` and nowhere else.
Passwords are in the vault of Windows. One thing asks the internet from the start, and can be switched off under *Settings → About
and privacy*: a few times a day Sheer asks GitHub for a new version. Everything else only once you switch it on:

| | |
|---|---|
| Weather | the town you typed, then its coordinates, to [Open-Meteo](https://open-meteo.com) |
| Calendars | the `.ics` addresses you add |
| Mails | your mail server, encrypted, and no other. Pictures in letters are not loaded |
| Phone | the phone itself, encrypted, in your own network |
| Discord | the Discord on this PC. Its own server only if you register an application of your own there |
| GitHub activity | your public page, once you enter a user name |
| Limits of AI plans | the `https://` addresses you add, if any |

## Known limits

- It is young, and has not been tried on many computers yet.
- Windows shows a warning for the file, because it is not signed.
- Virtual desktops and Win+Tab stay with Windows. Night light and casting open the page Windows has for them.
- While a program that runs as administrator is in front, the Windows key and Alt+Tab behave as usual.
- Outlook and Hotmail take no passwords from other programs, so these mailboxes cannot be added. On an iPhone, KDE Connect passes on
  neither notifications nor messages.
- Not tried: touch screens, input method editors, ARM64.

## Building it

[Rust](https://rustup.rs) and the Visual Studio C++ build tools are all that is needed. `cargo build --release -p smooth-shell` makes
`target\release\sheer.exe`. The crates have kept the names they have in Smooth.
[docs/DESIGN.md](docs/DESIGN.md) says how it works and why, [docs/PARTS.md](docs/PARTS.md) how each part does its work, and
[CONTRIBUTING.md](CONTRIBUTING.md) how to change it.

## Licence

Sheer is free software under the [GNU GPL, version 3](LICENSE): use it, change it, pass it on, under the same licence. The crates
`motion`, `shapes` and `compose` come from Smooth and can be used in anything, under MIT or Apache 2.0. The text is set in
[Inter](https://rsms.me/inter/), under the SIL Open Font Licence. All licences are in [THIRD-PARTY.md](THIRD-PARTY.md). Weather data by
[Open-Meteo](https://open-meteo.com), CC BY 4.0.

Sheer is an independent project, not connected with Microsoft, Anthropic, Discord, Google, KDE or any other maker named here. Their
names belong to them.
