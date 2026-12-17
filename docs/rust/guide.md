# Guide: PboStudio

For the person who uses the program. Every command with its options is in [`rust/README.md`](../../rust/README.md), what changed in
the [changelog](CHANGELOG.md). [Diese Anleitung auf Deutsch](anleitung.md).

## What it does

It finds, for each core of an AMD Ryzen processor, the deepest **Curve Optimizer** value that still calculates without an error
under load. It loads one core after the other with Prime95 or y-cruncher, writes a value, watches for a calculation error or a
machine check (WHEA), and goes on step by step. It is developed on a Ryzen 7 5800X3D (Zen 3). Zen 4 is in use by testers, Zen 5 has
not been seen yet; the program marks both as *not checked* and tests its own way of writing first.

**It can crash your computer, and that is part of the job:** a value that is too deep is found by failing. Save your work before you
start.

## Setting up (once)

1. **Administrator rights.** The processor can only be reached with them. The window asks once at the start. On the command line,
   open the terminal as administrator.
2. **The driver and the test programs.** At the first start the window shows what is missing and one button, **Set everything up**. The
   driver has an installer of its own in which you click *Install*; the rest goes by itself, and no restart of the program is needed.
   On the command line: `pbo setup pawnio` starts the installer of the PawnIO driver, `pbo setup all` fetches
   Prime95 and y-cruncher from their vendors into the folder `engines` next to the program. Everything is checked against a
   checksum. Without a network: `pbo setup prime95 --from ARCHIVE`. By hand, it has to look like this:

   ```text
   pbo.exe
   engines\prime95\prime95.exe
   engines\ycruncher\y-cruncher v0.8.7.9547b\Binaries\...
   ```
3. **Where to put it.** Any folder works. If you want values to be set at every logon, a folder under `C:\Program Files` is the safe
   place, because the logon task starts `pbo.exe` with full rights; the program warns you otherwise.

## The window

Open `pbo.exe`. At the top are the readings with their limits; on the left the cores with their value, how deep it is, what held and
what failed; on the right three tabs.

**Auto** is all most people need: press **Start**. It goes through three steps by itself and tells you at the end whether every core
passed, or why it had to stop early.

1. It checks what the present values hold.
2. It lowers each core until it gives, and settles on the deepest value that held plus some safety. A core that fails at the value it
   has is taken back up.
3. It proves the result under five kinds of load, one of them the rhythm of a game, with all values set together. Each time it takes
   other parts of the work, so that going on finds more.

While a core is searched, the others are at 0: an error or a crash can then only come from that core. They get their values back
afterwards, also when you stop or close the window.

You can stop at any time and go on later. While it runs, a clock counts down the longest it can still take, and each core shows where it started and where it is, for example `0 → -20`.

Above the button you choose how long each test is: *Fast*, *Balanced* or *Thorough*, each with the longest it can take.
*Fine-tuning* has the rest, chosen to fit your processor:

| Setting | Meaning | Chosen for you |
|---|---|---|
| Step | how far the value moves with each test | 5 (1 with *Thorough*) |
| Safety | counts kept between the deepest value that held and the one that is set; the two best cores keep 2 more | 3 |
| Start at | where the search of a core begins that holds no undervolt yet | -20 on X3D, otherwise -15 |
| Crash | wait for you after a crash, or carry on by itself | wait |
| At the end | nothing; *Go on* proves the values with other loads, round after round, until you stop it; or the computer is switched off | nothing |

**Tests** has fourteen ready-made lists, each with what it is for and how long it takes. **Advanced** is for a test of your own; it
also shows the same as a command line and saves it as a file.

**At the bottom:** *Apply live* writes the values you changed with the arrows. *All to the limit* and *Values from start* fill them in.
*BIOS list* shows them for entering in the UEFI. *On every Windows start* keeps the present values and sets them at each logon.

## How long Auto takes

The time shown is the longest it can take, for the cores you chose:

| Step | What | Minutes per test (Fast, Balanced, Thorough) |
|---|---|---|
| 1 | two tests for each core | 2, 3, 6 |
| 2 | one test for each step down, only for cores with room left | 3, 5, 6 |
| 3 | five tests for each core | 3, 6, 10 |

For eight cores on which nothing was ever set, *Fast* takes at most about 4.5 hours, of which 2.5 are steps 1 and 3. A core that fails
the proof is searched again, and the proof is repeated; that adds time.

A test shorter than two minutes does not find an unstable core reliably, so a faster setting than *Fast* is not offered.

## Afterwards

1. **Use the values for a while** before you make them permanent: a few days of what you really do. They are gone after a restart
   until you enter them in the BIOS or turn on *On every Windows start*. The last proven result is kept: *BIOS list*, *Last result* sets
   it again.
2. **Prove longer.** *Go on proving* on the result page, or *At the end: Go on*, runs further rounds, for example over night. After six
   rounds every size has been there with every instruction set.
3. **If it crashes in a game,** PboStudio says so when you open it: which cores Windows names, and what they held. *Remember as
   unstable* notes those values, and Auto takes the cores back up. `pbo whea` shows the whole list. To look for it yourself, choose the core and run *Micro-Bursts* on the *Tests* tab,
   or a test of your own with the load changes set to *Game*: light load that changes fast finds cores that hold under full load. If
   it fails, the value is noted, and *Continue* in Auto sets the core anew.
4. **Processor at its temperature limit?** The program tells you which cores that slowed down and by how many MHz. Better cooling gives
   that performance back: a faster fan curve, more air through the case, a cooler that sits tight with fresh thermal paste. (The limit
   cannot be read on Zen 4 and Zen 5 so far.)

## Entering the values in the BIOS

1. Restart into the UEFI (usually the Del key).
2. *Advanced*, *AMD Overclocking*, *Precision Boost Overdrive*, *Curve Optimizer*. The names differ between board makers.
3. Set *Curve Optimizer* to **Per Core**.
4. For each core: **Sign: Negative**, **Magnitude**: the number without the minus (-27 becomes 27).
5. Save, restart, open PboStudio and press *Values from start*: the same numbers have to be on the same cores. **Boards can count the
   cores differently.**

## Over night

- Set *Fine-tuning*, *Crash* to *Carry on*. After a crash the computer starts, you are signed in, the proven values are put back, the
  window opens, and Auto goes on once Windows has been up for three minutes (sooner, Windows could go into its automatic repair). It does that at most three times in a row.
- For this to work without you, Windows has to sign you in by itself and must not go to sleep. `pbo ready` checks that. Automatic
  sign-in is a security setting and yours to decide; the program does not touch it.
- *At the end: Switch off* turns the computer off afterwards, with two minutes to stop that. Under *System*, *Settings* you can enter the
  address of a Discord webhook of your own, which then gets a message; without one nothing is sent.
- `pbo auto` does the same without a window (`--keep-proving`, `--shutdown`, `--webhook`).

## Control by an agent (MCP)

An agent such as Claude can use PboStudio through the Model Context Protocol. In Claude Code, once, with your own path:

```powershell
claude mcp add pbostudio -- C:\path\to\pbo.exe mcp
```

Other programs take the same two things: the command `pbo.exe` and the argument `mcp`.

1. Open PboStudio as usual and confirm the question Windows asks. An agent cannot do that.
2. **Reading works at once:** values, readings, what was learned, the log, hardware errors, how far a run is.
3. **For everything else, turn on the switch AGENT at the top right.** Then the agent can do what you can do in the window: start and
   stop tests and the whole of Auto, set values, change settings, install the test programs. The window shows what it does, and you can
   press *Stop* at any time.

The switch is off at every start, and no program can turn it on. The range of the values, the read-back and "one run at a time" hold
for an agent as well.

## After a crash

A crash in the middle of a run is an expected result. At the next logon (with the logon task), at the next run or with `pbo resume` the
program notes the value that was under test as failed, puts the proven values back, and names the core Windows blames. A restart that
was not a crash, for example for a Windows update, is not held against a core.

## Files

Everything is in the folder `runs` next to the program: what was learned about each core, the saved values, and one log for each day.
Nothing is deleted by itself. After a BIOS update or with another processor, what was learned is set aside and the cores are measured
again. To report a problem, `pbo report` writes one file; look through it before you attach it.

## What you should know

- Before the first run that changes values the program makes a restore point of Windows, at most one a day. If system protection is off in
  Windows, it says so and goes on. Under *System*, *Settings* it can be turned off.
- A test that passes proves that the core held **in that test**. That is what the safety is for.
- A whole Auto over all cores of one processor has not been seen to its end yet, only over one and three cores and on simulated ones.
- The program changes only the Curve Optimizer values, reads each one back, and never sets one above 0.
- It is **not code-signed**, so Windows SmartScreen or Defender may warn, for example with `Behavior:Win32/Execution.A!ml`. The source
  is open, and the checksum tells the original from a copy: compare `pbo version` with the release page.
- Whether the PawnIO driver gets along with every anti-cheat has not been studied. On the author's computer games with Riot Vanguard and
  Easy Anti-Cheat installed ran with it.
