# Changelog of the Rust rebuild

Kept apart from the root `CHANGELOG.md`: the C# release workflow uses that whole file as its release text, and nothing of the Rust version has been released.

## 1.3.0 — 2026-12-18, pre-release

From a review of the ways a person takes through the program: setup, Auto to its end, a crash and the way back.

### Added

- **One button sets everything up.** At the first start the window shows what is missing (the PawnIO driver, Prime95, y-cruncher) and fetches all of it with *Set everything up*. Once the driver is there the window opens the processor by itself. Until now it said that administrator rights were missing, with an error of the driver and no way on.
- **The other cores are at 0 while one is searched,** so an error or a crash can only be its own; they get their values back however the run ends. In the proof all values hold together. For a test of one's own it is a choice (`--isolate`).
- **A stronger proof.** A test of a few minutes gets through a few sizes of Prime95's work list, and it was the same few every time. Now each load takes another part of the range and every round the next one; there is a fifth load in the rhythm of a game; and y-cruncher takes turns between its program for the processor and its plain one, which keeps the clock higher. After six rounds every part has been there with every instruction set. Step 3 takes a quarter longer.
- **Go on proving,** from the result page or chosen before (*At the end*): round after round until it is stopped or a core fails. The result says how many rounds held.
- **Crashes in daily use:** when Windows has logged one that names cores with an undervolt, the window says so, with the values they held, and offers to remember them as unstable. Auto then takes those cores back up.
- **At the end of Auto:** nothing, go on proving, or switch the computer off, with two minutes to stop that. A message to a Discord webhook of one's own, if an address is entered.
- **The last proven result is kept** and can be set again after a restart (*BIOS list*, *Last result*), or saved as a page. With *On every Windows start* turned on, the proven values take the place of the old ones.
- **A clock for the whole run** that counts down the longest it can still take, for Auto over all its steps, and which test of how many is running.
- **A second window says that another PboStudio is testing.** It used to show the test values as if they were yours, with a start button.
- **A restore point of Windows** before values are changed, at most one a day; it can be turned off.
- **Memory and BIOS:** memory that runs below its rating (EXPO/XMP off) and a BIOS older than a year are shown.
- *Advanced* has the pause between two cores, and the other cores at 0.
- **An agent can use PboStudio** (`pbo mcp`, Model Context Protocol). It can always read: values, readings, what was learned, the log, the hardware errors Windows logged, how far a run is. With the switch **AGENT** at the top right of the window turned on it can do everything a person can do there: start and stop tests and the whole of Auto, set values, change settings, install the test programs. The switch is turned by hand in the window and by nothing else, and is off at every start. ([ADR-0017](adr/0017-steuerung-durch-agenten.md))
- **What the temperature limit costs, and what to do about it:** when the processor has been at its own limit for 30 seconds, the log names the core and how many MHz it lost, and the window says during the run and with the result that better cooling gives more performance. The run goes on. The limit cannot be read on Zen 4 and 5 so far.
- **The core rows follow the run:** each shows the value it holds at this moment and where it started, for example "0 → -20", and a core that is done shows what it was locked at.
- **`pbo licenses`:** the licence of the program and of everything built into it.
- **A warning about the logon task** when pbo.exe lies in a folder where other programs could replace it: the task starts that file with full rights.

### Changed

- **After a crash Auto goes on only once Windows has been up for three minutes.** Two crashes soon after the start send Windows into its automatic repair.
- **A crash during a test is held against the core Windows names,** when that one held an undervolt and the core under test is not named.
- **Auto in the window goes through its three steps by itself.** It used to stop after each one and wait for two clicks, so a run over night stood still after the first. At the end it says whether every core passed the proof, or that it ended early and why.

### Fixed

- **No temperature, power or voltage on most Zen 4 processors** ([#11](https://github.com/BrightRaider/PboStudio/issues/11)). The program knew one version of the table these readings come from, and Zen 4 firmware publishes others. The temperature now comes from the processor's temperature register, which every Zen generation has and which needs no table, as in the library the program builds on. Power, current and core voltage come from the table for the Raphael versions whose first entries the library shows unchanged. The head of the log names the table version and whether the register answers, so a missing reading has its reason in the log. Not yet seen on a Zen 4 processor.
- **When the window cannot open, it says why** ([#9](https://github.com/BrightRaider/PboStudio/issues/9)). It is drawn with OpenGL from the graphics driver; with a damaged driver the program ended without a word, after the driver's own message. Now a message names the error, says that reinstalling the driver helps, and that the command line works without the window. Not seen with a damaged driver here.
- **Turning off *On every Windows start*** also stopped Auto from carrying on after a crash, and values kept earlier could still be set by the logon task.
- **Auto could still end before its last step.** 1.2.2 fixed one cause; this was another. A search in steps of 5 (the one chosen beforehand) knows the edge of a core to within 5 counts, but the campaign looked one count below the failure, took the core for unfinished, searched it again, found the same and gave up; the window repeated the second step. It depends on where a core fails: one that holds down to the limit was not affected. The window, `pbo auto` and a simulation that plays over 20,000 campaigns to their end now run the same code.
- **After a crash a core could be put back deeper than anything it had held** (with steps of 5: to -26, when -25 had held and -30 had crashed). It is now always the value that held, plus the headroom.
- **After a crash at the first value of a core** the search went on one count above the failure; it goes on a whole step above, as it does without a crash.
- **A core that fails without any undervolt** (memory, cooling) ended the search with a fault in the program, and the window showed a run that never ended. The search now ends at 0, and a run that breaks off for whatever reason is shown as over.
- **"Start at" had no effect in Auto** for a core at 0: the first step proves the 0, and the search then began there.
- **Auto needs y-cruncher as well as Prime95** and says so before it starts; with Prime95 alone it ended without a word. Why a run could not start is now shown in the window.
- **A test program that cannot start** (a missing library, no access) no longer counts as a failure of the core.
- **Windows restarting in the middle of a test** (an update over night) counted as a crash of the core under test. Windows logs an orderly shutdown; with one on record nothing is held against the core.
- **What was learned is tied to the processor as well as to the BIOS.** With a new processor on the same board, or the folder copied to another machine, the old values would have been written to it after a crash.
- **"Keep these values for logon"** on the result page saved the values but did not make the logon task, so nothing ever set them. It does both now, and turning on *On every Windows start* no longer switches off carrying on after a crash.
- **One run at a time:** a second window, a command or the logon task could change the values under a running test.
- Under a run, Ctrl+S, *Test the write path*, the choice of cores and *Load* for a plan could still change values or the next step.
- The core order *Pairs* searched every core many times over, and went on testing a core that had already failed in the same round.
- Closing the console the window was started from ended a run without putting the value back.
- An empty answer of the processor was read as "holds 0".
- A step of one's own is no longer shown as *Fine*.
- A depth the board does not accept is remembered, so it is not asked for again. A write that has no effect ends the search of that core instead of being tested.
- `pbo auto` returns an error code when it ends without its proof, and names the options it does not use.
- **With Prime95 30.8, SSE and AVX were not what ran.** That version takes the instruction sets from `local.txt`, which the program did not write, so every choice ran as FMA3, and the proof at the end of Auto was the same load three times. The program now writes both files; an existing 30.8 can stay. Measured on a 5800X3D with 30.8 and 30.19. 1.2.1 and later install 30.19, which was not affected.

## 1.2.2 — 2026-12-16

### Fixed

- **Auto never reached its last step on processors that rank their cores** and repeated the second one instead. The search locks the two best cores with two more steps of headroom than the others, but the campaign judged them without it, so it counted them as unfinished for ever. Search, campaign, estimate and the way back after a crash now ask for a core's headroom in one place, also through the helper. A new test runs the whole of Auto on simulated cores at every depth and step size. ([#9](https://github.com/BrightRaider/PboStudio/issues/9))
- When installing a test program or the driver from the window fails, *Drivers & Engines* now says why (the text can be copied) and keeps it there until the next attempt. Before, the window pointed to a log that did not hold the reason.
- The window no longer says "Set up failed" when the proven values could not be put back, or leaves it open what failed when the logon task could not be changed.

## 1.2.1 — 2026-12-16

### Fixed

- **Prime95 could not be installed from the program** (`pbo setup prime95`, `pbo setup all`, and the window's Drivers & Engines): 1.2.0 carried the checksum of Prime95 30.19 build 20, the build it was developed with, and the address of 30.8 build 17, so the check refused every download. The address is now that of 30.19 build 20. A test fetches every address and compares it with its checksum before a release. ([#6](https://github.com/BrightRaider/PboStudio/issues/6))
- The guide shows where the test programs belong when they are put there by hand.

## 1.2.0 — 2026-11-06

The first release of the Rust version. It contains everything of 1.2.0-beta.1 (below) and what has been added since.

### Added

- **Auto without a window and after a crash:** `pbo auto` runs the campaign of the window's Auto on the command line. After a crash, `pbo resume --continue` (the logon task made with `pbo autostart on --continue`, or the window's Fine-tuning, *After a crash: Carry on*) puts the proven values back and carries Auto on after a countdown of a minute that `pbo resume --cancel` stops, at most three times in a row. Off by default. The **PboStudio window** opens at once (in the same program; no console stays), counts the minute down in the window, where *Do not carry on* stops it, and then runs Auto in view, step after step to the end of the campaign, until *Stop* is pressed; without a desktop it carries on in the console as `pbo auto`. A click into that console can no longer freeze the countdown (quick edit mode is switched off for `resume` and `auto`).
- **Load change "game"** (`--transient game`; the window: Advanced, Run, Load changes, Game): the rhythm of a game such as League of Legends or Teamfight Tactics, for crashes in play that a steady test does not find: spikes of 2 to 8 ms of load about a hundred times a second, irregular, and quiet stretches with a single spike every 40 to 250 ms. With a light load (Prime95 SSE, smallest FFTs) the core stays at peak boost and keeps jumping to it out of idle. The check that the test program used its core now measures against the share of the time the load really ran (for bursts too). Seen on a real process; not yet against a core that failed with it.
- **Smaller things:** `--pause N` between two cores, y-cruncher's tests of one's own (`--yc-tests`) and its memory (`--yc-memory`), and `pbo report`, one file to attach to an issue.
- **`pbo update` looks at the releases of this program only** (tags `rust-v...`); the C# program's own releases are not offered.
- **Known: Windows Defender may flag the program** (`Behavior:Win32/Execution.A!ml`, a behaviour detection of the unsigned program that needs administrator rights, a driver and a logon task). During development it ended the logon task's run, removed the task and quarantined the file once. See the guide for what to do.
- **Auto was run through all three phases on three cores of a 5800X3D** (about an hour, no error, no machine check, the time shown beforehand was the time it took), see `docs/rust/evidence`.
- **The way back after a crash was seen on the 5800X3D**: a forced restart (`shutdown /r /f`) in the middle of Auto, and at logon the crash was noticed and held against core 4, the value backed off, and after the countdown of a minute Auto went on with the arguments it had been started with. A first attempt of this test found a real bug (the file that says how Auto was started was not written on a machine where the folder `runs` did not exist yet); it is fixed and tested. Evidence: `docs/rust/evidence/e6-5800x3d-forced-restart-and-way-back.txt`. This was seen with the logon task after a real forced restart (the window opened without a console, counted down and started Auto by itself); that the window takes the next step by itself and ends the campaign, the countdown in the window and stopping it were seen without a reboot.

### Fixed in the review before the release

The first three were each seen on the 5800X3D: the console closed while core 4 was under test at -30 (it was put back to -28 before the program ended), `pbo auto` closed during its first test (stopped, nothing left behind), and `pbo resume` after a crash with no test programs next to it (core 4 put back to -24).

- **Putting the proven values back after a crash no longer needs a test program:** `pbo resume` (and the window's button) failed when Prime95 was not where it had been, and then wrote nothing back.
- **`pbo auto` stops cleanly on Ctrl+C**, and **closing the console in the middle of a test** waits the second or two it takes to stop the test program and put the value back (before, Windows ended the program at once and the core kept the value under test until the next logon).
- **After a BIOS update** what was learned is set aside (kept as `runs\core_knowledge.bios-*.json`) and the cores are measured again; before, values proven under the old BIOS were written back and skipped under the new one.
- **The best cores are known on processors that do not report a ranking themselves** (a 5800X3D reads 0 in both CPPC registers): the program now takes the ranking Windows uses, from the same firmware values. The window marks the best core with a gold star and the second best with a silver one (with what it means on hover), and Auto keeps its two extra steps of safety on them, as intended. Seen on the 5800X3D: core 0 gold, core 1 silver.
- At the smallest window size the button that runs a plan of one's own (Advanced, Run) is no longer cut off: the command line above it makes way when there is no room.
- A run that was stopped says so in the log ("run ended: cancelled"), not "all cores passed".
- **What a test of the held values learned is kept after each core**, not only at the end of the run (a crash late in a long run took it all).
- The window writes the file that says how Auto was started the same way as `pbo auto` (the folder is made first), and the window and `pbo auto` build the steps of the campaign in one place.
- The window: during the countdown after a crash it shows only the countdown and one button (nothing scrolls, also at the smallest size); the start button goes on at once; the hint under it no longer promises that Auto carries on after a crash when that is switched off; the cores are called "Kern" in German; a run shows how far it is ("2 von 3 Kernen").

### Not verified

This is a release, and these are its limits:

- Carrying Auto on after a crash that cuts the power or hangs the machine: what was tested is a forced restart in the middle of a run, which leaves the same traces for the program (a run that did not end, a boot time that changed).
- Everything under "Not verified" of 1.2.0-beta.1 that is not named above: a real core failure, Zen 4 and Zen 5, a run over all eight cores.

## 1.2.0-beta.1 — released as a prerelease

The Rust rebuild (`docs/rust`, `rust/`). One `pbo.exe` is the window and the command line; it takes over what a 1.x
install kept (`pbo import`). The first prerelease.

### Added

- **The window:** the cores with a stepper and a depth bar each, Auto in three levels of thoroughness (the worst-case
  time is shown before the start, and it goes both ways: a core held at a value that failed is searched back up), ready-made
  test lists, and a plan builder (Advanced: what to test, and how to run it) that shows the same thing as a command line.
- **Tests:** Prime95 and y-cruncher on one core, in a job object, with the engine's load measured; load changes (a pause of a
  second every half minute, or sub-second bursts) so that the core has to boost back up; the order of the cores (in turn,
  alternating, random, pairs); rounds; what to do on an error (carry on, leave the core out, stop); a sound at an error and at
  the end; a time of "auto" (until the engine has been through its work list once); an FFT range of one's own; two sets of
  y-cruncher algorithms.
- **After a crash:** the run resumes where it stopped and the crash is held against the value that was running. The report
  names every fatal machine check Windows wrote for that crash, with the core each names. `pbo whea [--days N]` lists the
  machine checks Windows has logged, by crash and by core, with the unexpected shutdowns next to them and a note when the System
  log has been cleared.
- **A helper process with the rights** over a pipe, so that a window without them can drive a run, and an example guest that
  embeds the program's core (`rust/examples/embed`).
- Language-neutral test vectors (`spec/vectors`) that the C# and the Rust program both have to pass.

- **Auto is chosen beforehand, out of sight:** Start is all there is to do; the level of thoroughness, how far each step goes (1 to 5 counts, `--step N` on the command line), how much safety is kept at the end (1 to 5) and where the search of a core that holds nothing begins (-10, -15 or -20, `--start N`). The selection is what the program judges efficient for the processor (quick, step 5, safety 3, start -20 on an X3D and -15 on the others); a button, Fine-tuning, opens them (and goes away; Back, at the top right, closes them again) for whoever wants to change one; the times shown follow them. The BIOS list says how to enter the values in the UEFI and shows sign and magnitude for each core, and a finished run offers it.
- **A window that is a preview writes nothing**: a scripted click in `pbo gui-preview` no longer creates the logon task, saves a profile, forgets the memory, installs a program or writes a value.

### Found while rebuilding

- **Prime95 was started so that it read none of its settings** (a quoted work folder it takes literally, and no `NumCores`), used
  every core of the machine and reported nothing for minutes. The 1.x program starts it that way too and is not changed here.
- **y-cruncher's stress verb cannot say which processors to use**, so it ran 16 threads on the one processor it was confined to.
  It is now started from a settings file that names the logical processors.
- **Zen 4 and Zen 5 read the Curve Optimizer with message 0xD5**, not the 0x7C of Zen 3.
- **The first value of a search depends on the processor:** -20 on an X3D, -15 on the others (1.x: -10 on an X3D, with no reason on record). A core that holds nothing yet is not searched from 0.

### Not verified

- **A real engine error and a real WHEA event.** The detection is tested with the real Prime95 and a line it would write, and
  with an entry in a log of its own; no core of the one machine it was run on (a 5800X3D) has been made to fail.
- **Zen 4 and Zen 5** have not been measured; they are marked as unchecked.
- **A full run over all eight cores**, and a person using the window with a mouse.
- There is **no code signature**; `pbo version` and `pbo hash` give the checksum.

