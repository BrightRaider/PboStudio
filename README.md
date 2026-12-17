# PboStudio

**Finds the best Curve Optimizer value for every core of your AMD Ryzen processor, and proves that it holds.**

Press Start. PboStudio loads one core after the other with Prime95 and y-cruncher, lowers its voltage curve step by step until it
gives, settles on what held, and tests the result under five kinds of load. No restart for every attempt, no list of numbers on paper.

One file, `pbo.exe`, about 6 MB. Nothing to install except the driver it talks to the processor with.

## Download

Get `pbo.exe` from the [latest release](../../releases/latest), put it into a folder of its own and open it. It asks for administrator
rights, because the processor can only be reached with them. What is missing (the PawnIO driver, Prime95, y-cruncher) it fetches from
the vendors at the press of a button and checks it against a checksum.

Then: **[Guide](docs/rust/guide.md)** · [Anleitung auf Deutsch](docs/rust/anleitung.md) · [What changed](docs/rust/CHANGELOG.md)

> **This can crash your computer.** Finding a limit means going past it once. Save your work first. Values are gone after a restart
> until you enter them in the BIOS or have them set at every logon. An unstable system can damage data: do not tune a machine that
> is doing work you care about.

## What it does

- **One button sets it up,** one button starts it.
- **Auto:** checks what your values hold, searches each core in both directions, proves the result. It shows the longest it can take
  before it starts, and goes on where it was after a stop or a crash.
- **Blames the right core:** while one is searched the others are at 0. Calculation errors, machine checks from the Windows log and crashes
  count against the core they belong to, also a crash in a game last night. A value that failed is not offered again.
- **Proves as long as you like:** each round takes other loads, for example over night, and the result says how many rounds held.
- **Knows your best cores:** the two that boost highest keep more safety, because they also carry most of the everyday load.
- **Tests like a game:** besides steady load there are pauses, bursts and the rhythm of a game, for crashes that full load never shows.
- **Tells you what holds you back:** if the processor runs into its temperature limit, it names the cores and the MHz they lost.
- **Fourteen ready-made tests,** a page for your own, and everything on the command line too.
- **Works with an agent:** `pbo mcp` lets Claude and others read everything; with a switch you turn by hand they can do everything.
- **German and English,** dark and light.

## What you need

- Windows 10 or 11, 64 bit
- A Ryzen with Curve Optimizer: Zen 3, Zen 4 or Zen 5, including X3D

| Family | State |
|---|---|
| Zen 3 desktop (Ryzen 5000) | developed and checked on a Ryzen 7 5800X3D |
| Zen 4 | in use by testers; found and recovered from real failures on a Ryzen 9 7950X3D |
| Zen 5 | should work, not checked |

On a family that is not checked the program first writes each core's own value back and reads it, before it changes anything.

## Good to know

- **Not code-signed.** Windows SmartScreen or Defender may warn. Every release lists its checksum; `pbo version` shows the one you have.
- **The driver** is [PawnIO](https://pawnio.eu/), signed and open source. It is loaded when it is needed and stays until the next restart.
  Whether every anti-cheat accepts it has not been studied.
- **What is checked and what is not** is written down: [safety and compatibility](rust/README.md).

## Building it

```bash
git clone https://github.com/BrightRaider/PboStudio
cd PboStudio/rust
cargo build --release
```

The crates, the commands and the release check are described in [`rust/README.md`](rust/README.md), the decisions behind the program in
[`docs/rust/adr`](docs/rust/adr/README.md) (German).

Reports help, most of all from Zen 4 and Zen 5: run `pbo report` and attach the file to an [issue](../../issues).

## The C# version

PboStudio began as a .NET program. **1.1.3 is its last release** and gets no more fixes. `pbo import` takes over what it has learned.
Its [manual](docs/USER_MANUAL.md), [Handbuch](docs/BENUTZER_HANDBUCH.md) and [changelog](CHANGELOG.md) stay here, its source is in `src/`.

## License

GPL-3.0. PboStudio builds on register addresses and message numbers from
[ZenStates-Core](https://github.com/irusanov/ZenStates-Core) (GPL-3.0) and contains two unchanged modules of
[PawnIO](https://github.com/namazso/PawnIO.Modules) (LGPL-2.1). The licences of everything built in are in
[`rust/THIRD-PARTY.txt`](rust/THIRD-PARTY.txt) and in the program itself (`pbo licenses`).

[Prime95](https://www.mersenne.org/) and [y-cruncher](http://www.numberworld.org/y-cruncher/) belong to their authors and are not part of
PboStudio; they are fetched from their own sites.
