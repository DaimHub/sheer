<p align="center"><img src="docs/images/icon.png" width="112" alt="The mark of Sheer: a light, half of it behind a pane of frosted glass"></p>
<h1 align="center">Sheer</h1>
<p align="center">A bar of glass in place of the Windows 11 taskbar. Your music, your mails, your phone and your windows are one click away.</p>
<p align="center"><a href="https://github.com/daimhub/sheer/releases/latest"><b>Download</b></a> · <a href="docs/GUIDE.md">Guide</a> · <a href="CHANGELOG.md">What is new</a></p>

![Dark theme: the home panel, Start and the quick settings above the bar](docs/images/dark.webp)

Sheer takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one file, written in Rust and
drawn by the compositor that Windows itself uses. There is no browser engine in it, no background service and no account.

It is a modified copy of [Smooth](https://github.com/fursonek/smooth) by fursonek and others, changed since December 2026 and joined with its version 0.7.1,
and could not exist without it. The people behind Smooth have nothing to do with Sheer, so please bring questions and
problems with Sheer [here](https://github.com/daimhub/sheer/issues).

## Getting it

1. Download `sheer.exe` from the [latest release](https://github.com/daimhub/sheer/releases/latest), or `sheer-arm64.exe` for a PC with an ARM processor.
2. Open it. Three short questions, and the bar is there.

The file is not signed and few people have it yet, so you may be asked twice whether you want it. The browser may hold the
download back: in Microsoft Edge, the three dots beside it, then *Keep*, *Show more* and *Keep anyway*. Then Windows may say
that it protected your PC: *More info*, then *Run anyway*. The release says what the SHA-256 of the file should be, and that
it was built by GitHub from the code you see here. The guide says
[what to do](docs/GUIDE.md#if-microsoft-defender-calls-it-a-trojan) if Microsoft Defender takes it for something else.

| | |
|---|---|
| `sheer.exe` | start it, or open its settings if it runs |
| `sheer.exe --try` | only have a look: it stands beside the taskbar of Windows and takes no keys |
| `sheer.exe --install` | copy it to your programs, with a shortcut |
| `sheer.exe --quit` | end it. This is also in the menu of a right click on the bar |
| `sheer.exe --restore` | bring the taskbar and the mouse pointers of Windows back, whatever happened |
| `sheer.exe --uninstall` | remove it, with everything it added elsewhere |

It needs Windows 11, on x64 or ARM64. When there is a new version the bar says so, and nothing is installed without your click.

## What it does

**The bar** has an island for each thing: your apps, the date with whatever goes on, the weather, the processor, the memory, the
graphics card, the disks, the network, your virtual desktops. It is at the bottom, at the top or upright at a side, and everything on it can be dragged to another place, in the middle or
at one of its ends. It hides by itself if you like. Panels grow out of the island you click, on the screen where you click it. Apps show their badges, take
files that are dropped on them, and can have an icon for every window. What stands beside the clock, in which order and how it looks is up to you, with buttons for
whatever you use most.

**A status bar** along the top of the screen, if you want one: the app in front at the left, the signs and the time at the
right, with a glass of its own and islands behind the signs or none.

**Start and search** open with the Windows key, or with any keys you choose: apps in folders of your own or in a list with letters, files, settings, the tools of
Windows, sums, units, a timer, a to-do, and the web. A slip of the fingers does no harm.

**Music** has its keys and its words on the bar, line by line if you like. **The quick settings** have the tiles you choose, in your order, the batteries
of your devices and a way to eject a stick. **Time** has a stopwatch, timers that ring, reminders before appointments and a second calendar below the first.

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

**What you copied** is kept in a list, encrypted for your account, and words in pictures are found and copied too. A link becomes a QR code for your phone. A screenshot can be drawn on, or
stay on the screen above everything. **The glass** is frosted or see-through, for the bar, the panels and the status bar each as
you like it, in a dark and in a light theme, and one slider rounds the corners of everything or makes them square. **Mouse pointers** come in three sets, and those of Windows are one click away.

It works with a finger, with the keyboard and with a screen reader, follows the contrast themes of Windows, and is calmer while Windows saves energy.

There is more in the [guide](docs/GUIDE.md). The pictures are drawn by the program itself, with made-up people, files and letters, and show
several panels at once. The windows in the second one are only drawings.

**Languages:** Bahasa Indonesia, Català, Čeština, Dansk, Deutsch, Eesti, English, Español, Français, Hrvatski, Italiano, Latviešu, Lietuvių, Magyar, Nederlands,
Norsk bokmål, Polski, Português, Română, Slovenčina, Slovenščina, Srpski, Suomi, Svenska, Tiếng Việt, Türkçe, Ελληνικά, Български, Қазақша, Русский, Українська,
العربية, فارسی, हिन्दी, বাংলা, ไทย, 日本語, 简体中文, 繁體中文 and 한국어. It follows the language of Windows, or the one you choose under *Settings → General*. Arabic and
Persian are laid out from right to left. A sentence that sounds odd to you is [one line to correct](CONTRIBUTING.md#languages).

## Your taskbar always comes back

- What the taskbar was like is written down **before** it is hidden.
- A second, tiny process waits for the first. When Sheer quits, crashes or is killed, it puts the taskbar and your mouse
  pointers back.
- No system file is touched, nothing is injected into other programs, and no administrator rights are needed.
- As long as another program has taken the place of the taskbar, Sheer only stands beside it.
- If all else fails: `sheer.exe --restore`.

## Privacy

There is no account and no tracking. Settings, notes, to-dos and what you copied live in `%LOCALAPPDATA%\Sheer` and nowhere else, what you copied encrypted for
your Windows account. Passwords are in the vault of Windows. One thing asks the internet from the start, and can be switched off under *Settings → About
and privacy*: a few times a day Sheer asks GitHub for a new version. Everything else only once you switch it on:

| | |
|---|---|
| Weather, and the air if you ask for it | the town you typed, then its coordinates (or those of where you are, to about a kilometre, if you choose that), to [Open-Meteo](https://open-meteo.com) |
| Calendars | the `.ics` addresses you add |
| Mails | your mail server, encrypted, and no other. Pictures in letters are not loaded |
| Phone | the phone itself, encrypted, in your own network |
| Discord | the Discord on this PC. Its own server only if you register an application of your own there |
| GitHub activity | your public page, once you enter a user name |
| Words of songs | title and artist of each song you play, once, to [LRCLIB](https://lrclib.net) |
| Limits of AI plans | the `https://` addresses you add, if any. Claude Code and Codex ask their own makers when you let Sheer start them |

A program in the place of the taskbar sees more than most. None of this leaves your computer:

- **Keys.** To answer <kbd>Win</kbd>, <kbd>Alt</kbd>+<kbd>Tab</kbd> and the volume keys before Windows does, every key passes through
  [a hook](crates/platform/src/keys.rs), which some virus scanners warn about. It picks out its shortcuts and lets the rest through. Only while the window
  switcher is open does it take what you type there.
- **Sound.** While the wave of the music is on the screen, Sheer measures what the speakers play. Nothing is kept but the height of five bars. It never
  records a microphone or a camera, and only asks Windows which programs do.
- **Screen.** Windows draws the previews of windows itself, without giving Sheer the pictures. Only the colour picker looks at the screen, at the one point under
  the pointer.
- **Files of others.** The list of notifications of Windows, the recent files, what browsers note about downloads, the lists of games of Steam, and what T3 Code, the
  Claude app, Codex, Copilot, OpenCode and Orca keep about limits and sessions. The settings of Claude Code are changed when you connect it, with a copy of the old
  file beside them.

## Known limits

- It is young, and has not been tried on many computers yet.
- Windows shows a warning for the file, because it is not signed.
- Virtual desktops and Win+Tab stay with Windows. The island for them presses its shortcuts. Casting opens the page Windows has for it.
- While a program that runs as administrator is in front, Windows keeps its keys from other programs, and some games do the same. The Start menu of Windows may be
  seen there for a moment before that of Sheer takes its place, and Alt+Tab is the one of Windows.
- Outlook and Hotmail take no passwords from other programs, so these mailboxes cannot be added. On an iPhone, KDE Connect passes on
  neither notifications nor messages.
- Not tried by us: touch screens, input method editors, PCs with an ARM processor.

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
