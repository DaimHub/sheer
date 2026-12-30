# How long Sheer takes

`sheer.exe --measure part file [n]` tries one part of it with made up data (`home/`), beside the taskbar, without sending or starting anything. It works in the folder that `SHEER_HOME` names, and not at all without one: some parts change the settings that are there. Each line of the file says what was measured, the unit, how many times, the middle one and the worst.

| Part | What it measures |
| --- | --- |
| `start` | One start, from the process to the first picture. The file grows by one try each time. |
| `floor` | What Windows alone needs to put one word on the screen, and the memory for it. Whatever `start` takes beyond that is ours. |
| `views` | From the click to the first picture of every panel, and back; each key in the search; the same state painted again, and how much of that was for nothing; one minute, one switch, one step of the volume. |
| `search` | Only the keys in the search, some seconds. The one that begins it changes the whole page. |
| `change` | Only what changes while nothing else happens, such as the minute, the second, the meters, the switch and the volume. |
| `cold` | Like `views`, but opened before any panel could be painted ahead. |
| `views`, `cold`, `change` and a name | Only this one: `--measure views file 40 switcher`, or `bar`, and `--measure change file 40 "a second"`. |
| `rest` | `n` seconds in which nothing happens: how much of the processor, and how often it woke up. |
| `grow` | What is still held after each panel was opened and closed again and again, and the same for words that are looked for, all pages of the settings, other colours and other screens. |
| `storm` | Not a time: settings drawn by lot, then `n` clicks, keys, wheels and drags, on every panel and every page of the settings, while what there is to show changes under them. It leaves the computer and other programs alone (`storm::outside`), but it does take the settings through everything there is, so it is for a computer that nobody works at. It fails if something falls over, has no place, or does not come to rest. The last lines say what was due while it should have rested, what was left to paint, and how often it needed another device, which is never as long as the display is well. One more number is the seed: `--measure storm file 900 7`. |

On Windows, all of it for two copies, some minutes: `.\run.ps1 old.exe new.exe`, then `python compare.py old new`. Where something stands in for the compositor of Windows, `bench.sh name program.exe` does the same under Wine, with `PARTS="start views rest"`. Its times can only be compared with each other.

With `--features count` a build also counts what the program itself keeps in memory, without what Windows takes to paint (`… memory of our own`).

Where the time goes: a build with `--features samples` that keeps its names (`CARGO_PROFILE_RELEASE_STRIP=none CARGO_PROFILE_RELEASE_DEBUG=1`) looks some thousand times a second what the main thread is doing, and writes it to the file that `SHEER_SAMPLES` names. `samples.py` puts names to it: `python samples.py samples.txt sheer.exe --under App::settle --not measure::calm --tree`. That can be done with a file from another computer too.
