# Progress

**The application ID on Android is `io.github.vito_lin_dev.rclinc`.** It can never change once an app with it
has been released (D90). Tauri makes it from the identifier `io.github.vito-lin-dev.rclinc` by turning `-`
into `_`, see `src/mobile/mod.rs` of `tauri-cli` 2.13.1.

One entry per finished milestone.

## M0

- Finished: 2026-12-25, tag `m0-skeleton`
- Tests: none yet
- Open items: none

## M1

- Finished: 2026-12-25 02:17 +0800
- Last commit: `d1ea7e8`
- Tests: 23 passed, 0 ignored
- Open items: none

## M2

- Finished: 2026-12-25 02:18 +0800
- Last commit: `3d88f62`
- Tests: 32 passed, 0 ignored
- Open items: none

## M3

- Finished: 2026-12-25 02:18 +0800
- Last commit: `59159d8`
- Tests: 45 passed, 0 ignored
- Open items: none

## M4

- Finished: 2026-12-25 02:25 +0800
- Last commit: `7267229`
- Tests: 70 passed, 0 ignored
- Open items: none

## M5

- Finished: 2026-12-25 02:29 +0800
- Last commit: `af95783`
- Tests: 80 passed, 0 ignored
- Open items: none

## M6

- Finished: 2026-12-25 02:35 +0800
- Last commit: `7a459e4`
- Tests: 101 passed, 0 ignored
- Open items: none

## M7

- Finished: 2026-12-25 02:41 +0800
- Last commit: `11c1a9e`
- Tests: 112 passed, 1 ignored
- Open items: none; cross checks for Linux and Windows pass, no backend was executed

## M8

- Finished: 2026-12-25 02:42 +0800
- Last commit: `c14c357`
- Tests: 116 passed, 2 ignored
- Open items: discovery through multicast is implemented but its test is ignored and was not run

## M9

- Finished: 2026-12-25 02:55 +0800
- Last commit: `8ad9a2a`
- Tests: 144 passed, 2 ignored
- Open items: none; cross checks for Linux and Windows pass; the search over mDNS was only tested with simulated announcements

## M10

- Finished: 2026-12-25 03:01 +0800
- Last commit: `d26f791`
- Tests: 152 passed, 2 ignored
- Open items: the extension was never loaded into GNOME Shell and the backend never ran on a real session bus; syntax check and 11 unit tests in Node.js pass; cross checks for Linux and Windows pass

## M11

- Finished: 2026-12-25 03:14 +0800
- Last commit: `18bf39a`
- Tests: 152 passed, 3 ignored
- Open items: real clipboard backends, the GNOME extension and connections between two machines were never run; see REPORT.md

## P0

- Finished: 2026-12-25 08:03 +0800
- Last commit: `aabca75`
- Tests: 152 passed, 3 ignored
- Open items: none

## P1

- Finished: 2026-12-25 08:06 +0800
- Last commit: `47dbb8b`
- Tests: 152 passed, 3 ignored
- Open items: findings are fixed in P2 to P5

## P2

- Finished: 2026-12-25 08:12 +0800
- Last commit: `5008870`
- Tests: 162 passed, 3 ignored
- Open items: none

## P3

- Finished: 2026-12-25 08:19 +0800
- Last commit: `a544206`
- Tests: 176 passed, 3 ignored
- Open items: none

## P4

- Finished: 2026-12-25 08:24 +0800
- Last commit: `974b4ac`
- Tests: 178 passed, 3 ignored
- Open items: none

## P5

- Finished: 2026-12-25 08:42 +0800
- Last commit: `096bcf9`
- Tests: 183 passed, 3 ignored
- Open items: none

Ten runs of `cargo test --workspace` in a row, on a copy of that commit:

| Run | Passed | Failed | Ignored | Seconds |
| --- | --- | --- | --- | --- |
| 1 | 183 | 0 | 3 | 61 |
| 2 | 183 | 0 | 3 | 45 |
| 3 | 183 | 0 | 3 | 46 |
| 4 | 183 | 0 | 3 | 46 |
| 5 | 183 | 0 | 3 | 45 |
| 6 | 183 | 0 | 3 | 52 |
| 7 | 183 | 0 | 3 | 47 |
| 8 | 183 | 0 | 3 | 47 |
| 9 | 183 | 0 | 3 | 45 |
| 10 | 183 | 0 | 3 | 46 |

## P6

- Finished: 2026-12-25 08:43 +0800
- Last commit: `03c0c81`
- Tests: 187 passed, 4 ignored
- Open items: none

## P7

- Finished: 2026-12-25 08:48 +0800
- Last commit: `d553663`
- Tests: 187 passed, 4 ignored
- Open items: launchd agent, systemd unit, CI workflow and firewall notes have not been tried

## P8

- Finished: 2026-12-25 09:19 +0800
- Last commit: `0087187`
- Tests: 187 passed, 4 ignored
- Open items: everything in section 9 of `docs/REPORT-phase2.md`

Ten runs in a row on `30819cc`, the final code, because P6 changed how connections are
handled:

| Run | Passed | Failed | Ignored | Seconds |
| --- | --- | --- | --- | --- |
| 1 | 187 | 0 | 4 | 62 |
| 2 | 187 | 0 | 4 | 49 |
| 3 | 187 | 0 | 4 | 48 |
| 4 | 187 | 0 | 4 | 48 |
| 5 | 187 | 0 | 4 | 48 |
| 6 | 187 | 0 | 4 | 49 |
| 7 | 187 | 0 | 4 | 49 |
| 8 | 187 | 0 | 4 | 50 |
| 9 | 187 | 0 | 4 | 49 |
| 10 | 187 | 0 | 4 | 49 |

## CI on Windows: root cause of the two failures

- Tests: `invariant_s1_no_clipboard_text_on_disk` and
  `invariant_s2_no_clipboard_text_in_logs`, both while reading the files in the data
  directory. Neither got as far as checking anything.
- Error: `Os { code: 33, message: "The process cannot access the file because another
  process has locked a portion of the file." }`, which is `ERROR_LOCK_VIOLATION`.
- File: `lock`, 0 bytes long, and no other one. The first logs did not name it, so
  run 51733369462 (`ef308a2`) printed all files that could not be read.
- Holder: the daemon under test. `DataDir::open` keeps the file locked with
  `File::try_lock` as long as the daemon runs, so that no second one uses the
  directory. It runs inside the test process; "another process" in the message is
  how Windows words it, what counts is the other file handle. The test read the
  directory while both daemons were running.
- Why only on Windows: the standard library locks with `LockFileEx` there, which
  also keeps other handles from reading. On Linux and macOS it uses `flock`, which
  only affects others that ask for the lock and never prevents reading.
- The product is right to lock the file: nobody has a reason to read it, and it never
  has any content.

# Phase 3

## T0 Branch and baseline

- Branch `phase-3` starts at `e7d802b`, the latest commit of `main`. The working
  directory was clean, `scripts/check.sh` passed, and
  `invariant_s2_no_setting_makes_libraries_dump_their_data` exists.
- Baseline: 187 tests pass on Linux, 189 on macOS and 171 on Windows, with 4
  ignored on each (run 51736899542 on `c4fd478`; only documents changed since).

## T1 Log limit for dependencies

- `logging.rs` has a layer around the filter for `RCLINC_LOG`: messages whose target
  does not start with `rclinc` pass up to `INFO`, or up to `DEBUG` with
  `RCLINC_LOG_DEPENDENCIES=debug`. Every message has to pass both.
- The test for S2 now runs with the most detailed setting a user can choose, and checks
  that `DEBUG` messages of iroh are among what it searches. 10 runs in a row passed.
- A search through the `debug!` statements of the network libraries found none that
  prints decrypted contents. iroh can print a datagram it had to drop, but that one is
  encrypted.

## T2 Windows: control channel and private key

- The pipe and the files the daemon writes name the current user as owner and as the
  only one with access, from the moment they are created.
- `invariant_s11_control_pipe_is_private` and
  `invariant_s8_key_file_is_private_on_windows` read the lists back with
  `GetSecurityInfo`. The second one works below a directory all users can read, and
  first shows that an ordinary file in it can be read by them.
- Both can only run on Windows; the CI is the evidence. Here they were only compiled.

## T3 The real clipboard on the CI

- Every platform of the CI now runs its backend against the real clipboard: writing and
  reading back, a text with the mark of password managers, one without, and on X11 one
  whose formats stay hidden.
- The 11 tests of the GNOME extension run on Linux.
- Nothing of this ran on the development machine, where the tests were only compiled
  and skipped themselves.
- The first run (51744988874) passed on macOS and Windows. On Linux three of four tests
  passed and one found no X server, because the server was just starting over. It now
  runs with `-noreset`; the tests did not change.

## T4 Addresses given by hand

- Devices can find each other with mDNS, DNS and relays off. `program.rs` proves it with
  three real processes: joining by hand, joining with a code, an address added later, a
  restart and a revocation. Unlike the test with mDNS, it always runs.
- The address never counts as proof: a test puts another device there and sees a warning
  and no connection.
- That test showed that a wrong address, once used, kept the right device from being
  found, because iroh remembers it. The device now waits until iroh has forgotten. Both
  tests about this passed here (65 seconds); they are ignored by default.
- A review found two gaps, now closed with tests: another program at the address was not
  noticed, only another iroh device; and IPv6 addresses lost their interface silently.

## T5 Copying from the history

- `rclinc copy` takes a number or the beginning of a hash. An older text becomes a new
  entry on all devices and its old entry disappears; the newest one is only written to
  the local clipboard.
- The report of the clipboard about that write is recognised like every other own write.
- The first run of T5 (51750282943) failed on macOS in a test from T4: it set the address
  of a new member on a device that had not heard of that member yet. The program was
  right to refuse. The test now waits for the news. On the development machine the old
  test failed in 1 of 72 runs under load, the new one in 0 of 144.

## T6 Pause and direction

- `sync.direction` in `config.toml`, `rclinc pause [--for <time>]` and `rclinc resume`.
  A pause survives restarts.
- `direction.rs` in `rclinc-core` goes through every combination of direction and pause,
  for local changes, received items, `push` and `copy`.
- S16: a story of additions, revocations and clearing must lead to exactly the same
  messages of all devices, whatever the mode of the one in the middle is.
- S17: texts copied while nothing is sent appear in no history and no message, not even
  after the pause, a reconnection or a change of the direction. A test with whole daemons
  covers a text whose report is still under way when the pause ends.
- T2 was pushed too early: the macOS job of T1's run (51740975532) had been cancelled
  after 15 minutes without getting a machine, and I took that run for a success. No step
  of it had run. The run of T2 contains T1; T3 waited for it to pass everywhere.
- A review found ways around S17 at the moment a pause ends: X11 as the second choice did
  not take part at all, a program that is slow to hand out its text could be late, and a
  second copy while the first was being read. All are closed and have tests, except that
  the data-control backend itself has never run; its logic is tested without Wayland.
- A text that GNOME did not accept is given up when a pause begins. It could have
  appeared during the pause after unlocking the screen.
- The first run of T6 (51753145836) failed on Windows: a daemon that was started right
  after the previous one had stopped could not create its pipe, `Access is denied`. The
  name of a pipe stays in use until the last connection is closed on both sides. The
  daemon now tries again for up to two seconds. macOS had no machine for this run.

## T7 Self-hosted relays

- `relay.mode = "custom"` existed since the first version but was of little use without
  DNS: nothing told the devices to look for each other at the relay. Now they do, for
  synchronising and for pairing with a code.
- Tests run a relay in the same process on loopback, with direct connections, mDNS and
  DNS off. Each device knows only the id of the other and the relay.
- Addresses without `https`, malformed ones and an empty list keep the daemon from
  starting and are named in the message.

## T8 JSON output

- `status`, `peers`, `history` and `events` accept `--json`; `docs/JSON.md` describes the
  fields.
- The tests that run the program read JSON now instead of the text for people. The text
  itself is still tested in `cli.rs`.
- The marker text of the tests does not appear in `history --json` without `--show`.

## T9 Documents and report

- `docs/PROTOCOL.md` describes both protocols as they are and lists the differences from
  the specifications. It was written from the code, not from the specifications.
- `docs/VERIFY.md` has three new parts: addresses only, pause and direction, copying from
  the history. Their commands were run with two daemons on loopback that had no clipboard.
- README, `docs/TEST-COVERAGE.md` and `docs/REPORT-phase3.md` follow the last CI run.
- GitHub had no macOS machine for the run of T8 twice. The owner decided not to wait for
  macOS for now. The same code passes all checks on the development machine, which is a Mac.

# Phase 4

## R0 Branch and baseline

- `phase-4` starts at `cdf7c3c`, the head of `main`, which contains phase 3.
- An earlier attempt to start stopped at the condition that `main` contains phase 3. It
  left nothing behind but a local note, which was never pushed.
- Baseline, in the step "Tests" of run 51762018480: Linux 233 passed and 9 ignored,
  Windows 217 passed and 8 ignored. macOS had no machine yet; the development machine, a
  Mac, has 235 passed and 8 ignored.
- The owner decided not to wait for macOS for now.

## R1 Version and state

- `state` already carried a format number, 1 to 3. Files in an older format are now copied
  before they are converted, and newer ones are refused without a change.
- The fixtures were written by the programs of phase 1, 2 and 3, and by one from the
  middle of phase 3 for format 2. Each was built from its commit in a directory of its
  own: with a shared one, cargo took the second and third for the first, which the sizes
  of the programs gave away.
- Phase 1 and 2 share format 1.
- `CHANGELOG.md` is new, `rclinc --version` shows both protocols.

## R2 Service

- `rclinc service install`, `uninstall` and `status`, all with `--dry-run`. The plans for
  all three systems are tested on every system.
- The templates in `packaging/` are now written by the same code.
- Installing, replacing and removing a real service only happens on the CI. On the
  development machine there was only a dry run, which found the service set up by hand
  there and changed nothing.
- R1 failed on Windows in a helper of a test: it read all files of a data directory,
  and Windows does not let anybody read a locked one. Fixed at the start of this milestone.

## R3 Menu

- `rclinc pick`. The state of the menu and the lines it shows are plain functions; the part
  that touches the terminal is small.
- The real menu was worked in a pseudo terminal on the development machine, with a daemon
  without clipboard and network: choosing, searching, Esc, Ctrl-C and SIGTERM. The terminal
  is restored every time.
- `history --show` and all other output now replaces control characters on a terminal (S19).
- `docs/LAUNCHERS.md` describes launchers. Only the filter for `jq` in it has been run.

## R4 Notifications

- Notifications for new and removed devices, for being removed, and for failed pairing;
  `notify.enabled`, `rclinc doctor --notify`, and a line in `rclinc status`.
- All tests that run a real daemon turn them off, and all others use a stand-in. Nothing
  was shown on the development machine. There, `osacompile` accepted the script without
  running it, and a test lets AppleScript return its arguments instead of showing them.
- The CI has a step in which a test takes the place of the desktop on a message bus.

## R5 Doctor

- `rclinc doctor` with `--json` and `--redact`. One function judges the facts, and its tests
  cover `ok`, `warn` and `fail` wherever a check has them; others run the program
  against real daemons, and without one.
- The daemon now sees whether the GNOME extension fits. This was only tested with a
  stand-in on a message bus and with the source of the extension, not in GNOME Shell.
- On the development machine, `doctor` only ran with data directories of its own: in tests,
  and once by hand with a daemon without clipboard and network.
- R2 passed on all three systems in run 51766336362, including the real service on macOS.
- The first push failed on macOS and Windows and passed on Linux: a test took the second
  member for the other device, but they are sorted by id, which is random.
- A review by a second agent of everything since R1 found nine problems. Eight of them were
  corrected here: among others, `--redact` showed addresses and names from mistakes in the
  settings, and a failed `service install` could leave a unit that nothing removed.

## R6 Installing and releasing

- `docs/INSTALL.md`, a Homebrew formula, a workflow that publishes a release when the owner
  pushes a tag, and scripts for both with tests.
- The CI now builds the programs of all three systems, for macOS on Apple silicon and on
  Intel, runs `rclinc --version` in each and keeps the archives.
- `cargo install --path` into a directory inside the project worked, and the program there
  said `0.1.0`.
- Run 51771589287 passed all tests on the three systems and built the programs for Linux and
  Windows. GitHub had no machine for the two builds on macOS and cancelled them. The same
  script built and ran both on the development machine, the one for Intel with Rosetta.
  In run 51773877225, for the first push of R7, all four builds passed.
- Never run by then: the formula, and the workflow for releases.
- The ninth problem of the review was here: with the line ends of Windows, the script found
  no version. It was corrected before the first push.

## R7 Documents and report

- `docs/VERIFY.md` has five new parts: ways to install, `service install`, the menu,
  notifications, and updating with a backup and the way back. Nobody has gone through them.
- `docs/RELEASING.md` leads the owner through the first release.
- README, `docs/TEST-COVERAGE.md` and `docs/REPORT-phase4.md` follow the last CI run.

## F0 Baseline of the corrections before the release

- Branch `fix/pre-release`, made from `aea7850`, the head of `main`.
- `scripts/check.sh` passes there on the development machine: 302 tests passed, 9 ignored.
- CI: 302 passed and 9 ignored on macOS, 299 and 11 on Linux, 282 and 9 on Windows, in run
  51775851131 of the same commit on `phase-4`. In run 51959429667 on `main`, the job with the
  tests on macOS was cancelled before its first step; everything else passed.

## F1 Messages and search of pairing

- The search tells apart: no other device found, found but not reachable, reached but not
  open. It connects to all at once and tries again every three seconds.
- `pair start` shows a second command for other networks, counts down on a terminal, and
  says that the code has expired.
- The tests cover the three results with their numbers, a window that opens five seconds
  after the search began, and that no second attempt follows once the code was sent.
- The countdown was tried in a pseudo terminal on macOS. The search was not run with mDNS on
  the development machine, because it would find the daemon in use there.

## F2 A name when joining

- `rclinc pair join <code> --name <name>`. Without it, the program tells which name the
  others see.
- One test follows a name full of special characters through the program, the network, both
  member lists and the notification of the other device, and across a restart.

## F3 Starting over, and files that do not belong together

- The daemon refuses a state without its key, a state of another device, and a key whose
  state exists only as a backup. It changes nothing then (S23). Before, the first case left
  a new key next to the old state.
- `rclinc reset` stops the daemon, deletes the identity and starts the service again.
- `doctor` reports such files, too.
- The real service is reset once in the CI on each system, never on the development machine.

## F4 The size of the log

- `daemon.log` starts over at 5 MiB, and `daemon.log.1` keeps what was in it.
- A message of a library from the same line of code is written five times a minute; one line
  then tells how many more there were.
- `service status` and `doctor` mention the limit.
- A test with the real program lets a log become full while texts pass through, once opened
  for appending and once not (S2). The real service on each system starts with a full log.

## F5 Diagnosis and addresses

- `status`, `peers` and `doctor` show the address of the path in use, in JSON as
  `path_address`. `doctor --redact` hides it.
- The new check `dns` of `doctor` warns if this device cannot register with the public DNS
  service, and says what to do. `status` then points to `doctor`.
- Neither contacts anything: they repeat what the daemon has learned from iroh.

## F6 Documents

- `docs/VERIFY.md` has the results of 2026-12-26 next to those of the day before, a new part
  15 for these corrections, and a warning about clipboard sharing of virtual machines.
  Part 13 no longer founds a group on the device that is about to join.
- `README.md` tells what real devices have confirmed since, and warns about computers that
  a company manages.
- Commands and messages quoted in part 15 were run with two isolated daemons, except those
  marked there, which need a second device or a network without internet access.

## Review after F6

A review of the whole change by a second pair of eyes found five smaller mistakes. All are
corrected, each with a test that failed before:

- A log of any size, as versions without a limit leave it, was copied completely.
- `reset` left a state behind that the daemon saved while the user was being asked.
- `reset` in the default directory could stop a service by hand that names another one.
- `reset` on Windows could start a daemon that had not been running.
- After a pairing that broke off at the end, the next one told a name the group does not know,
  and a device that founded a group in the meantime could change its name.

The first push of these failed on Linux and Windows: the test of the real service, which only
runs on the CI, still expected the complete log.

## F7 Report

- `docs/REPORT-fixes.md` and the numbers in `docs/TEST-COVERAGE.md`.

## Windows, after F7

- A daemon on Windows no longer keeps other programs from copying. It waits until they are
  done instead of opening the clipboard in between.
- Line breaks are converted in the backend for Windows, and only there. The conversion is in
  a module without anything of Windows, so its tests run on every system.
- `scripts/windows/clipboard-contention.ps1` shows whether a build disturbs other programs.
  The script that tested the correction before it was committed is not kept: the tests in
  `real_clipboard.rs` do the same on every push.
- Tested with the release build in a virtual machine: Windows 11 for ARM64, which emulates
  x64. No physical Windows computer has been used. `docs/VERIFY.md` has the results.

# Phase 5: the graphical interface

## G0 Branch and baseline

- Branch `phase-5` starts at `daad26f`, the newest commit of `main`, which has the
  corrections before the release. `scripts/check.sh` passes on it.
- Tests on the CI (run 52040598517), as passed and ignored: macOS 340 and 9, Linux 337 and 11,
  Windows 320 and 12.

## G1 Subscriptions and `rclinc-client`

- `rclinc-client` has the types of the control channel, a function for each request, and
  `Client::subscribe`. The command line uses it.
- Both sides exchange the version of the control channel when they connect.
- The daemon tells subscribers which kind of thing has changed: history, devices, sync state,
  clipboard, events or pairing. Subscribers that do not read are cut off.
- `tests/subscription.rs` checks every kind, the bytes that are sent, the limit, and that
  neither other subscribers nor the synchronisation notice one that is stuck.

## G2 Skeleton of the graphical interface

- `crates/rclinc-gui` with Tauri 2.13: a window, a page without any build step, and two
  commands. No plugins and no permissions of Tauri itself.
- `--self-test` shows made-up screens in the real window. The page reports what can be read
  on it, and the program compares. With `innerHTML` instead of `textContent`, both the
  static check and the self-test fail.
- `scripts/check-gui.sh` runs format, lints, tests and the self-test. The CI does so on all
  three systems, in jobs of their own; the jobs of the command line install nothing new.

## G3 What the interface shows, in two languages

- `rclinc-ui-model` has the state of the interface, every page, the menu of the icon and all
  text in English and Traditional Chinese. It has no window, no network and no clock.
- `samples.rs` has every page in every state with made-up content. The tests go through all
  of them in both languages; the self-test will show the same ones in the real window.
- The steps of the first setup and the decisions about the background service are in here as
  well, with their tests. G4 connects them to the system.
- The daemon tells programs why joining failed, what kind of event has happened, and where its
  program is.

## G4 First setup and the background service

- `driver.rs` carries out what the model wants and tells it the result. `keeper.rs` runs the
  background service: through the system if it is set up, otherwise as a child.
- The page draws every kind of block, and the self-test shows all 166 states of all pages in
  the real window, among them every step of the first setup in both languages.
- `tests/driver.rs` goes through the first setup, a change that needs a restart, a check and
  starting over with a real background service in a temporary directory. On the CI, it also
  turns the switch for starting at login on and off for real.
- The CI had failed once on Windows because a client that never reads kept other connections
  open. That was a mistake in the daemon and is corrected, with a test.

## G5 Main window, icon and notifications

- The icon has a menu with seven entries. `tests/driver.rs` sends each one through the function
  that Tauri calls and checks which request reaches the background service.
- A client that shows notifications says so when it subscribes. The daemon tests check that each
  event is told once: by the daemon without such a client, by the client otherwise, and by
  the daemon again after the last one has left or could not show one.
- Closing the window hides it and is explained once. A lost connection is shown and comes back
  by itself.
- The text of notifications has no clipboard text, although the window shows it (S18).

## G6 Installers and the release workflow

- `scripts/package-gui.sh <target>` builds a disk image, a Windows installer, or a Debian
  package and an AppImage. Each contains `rclinc` from the same source.
- `scripts/test-package-gui.sh <target>` installs them on the CI, runs `rclinc --version` and the
  self-test of the interface from there, and removes them again. On Windows it also installs
  over a running background service.
- The release workflow adds the five files and their checksums. It signs if there are
  certificates, which has never been tried.

## G7 Tests, documents and the report

- An independent review of the whole branch found twelve problems. All are corrected, each with
  a test where one was possible.
- The interface was tried in the virtual machine with Windows, from the installer on. That found
  four more, also corrected: the firewall asked before the explanation, two about updating, and
  the uninstaller kept data that it offers to delete.
- On 2026-12-27 the owner decided that the window is always light.
- [REPORT-phase5.md](REPORT-phase5.md) says what works, what differs from the specification and
  what nobody has tried. Everything that needs a person is in parts 16 to 18 of
  [VERIFY.md](VERIFY.md).
- On 2026-12-27 the owner tried the installers of `4bd71d7` on macOS and Ubuntu, and merged the
  branch into `main`. Nobody has tried a physical computer with Windows.

## Last corrections before the release

- If an old background service comes from another copy, the interface offers to use its own
  version instead of telling people to restart the computer. Tests cover each case; the CI
  really replaces a service.
- `rclinc --version`, `doctor` and the settings show the commit.
- The texts about public servers, the firewall of Windows and being found from other networks
  say what is really the case. The words for Windows were compared with its question in the
  virtual machine.
- Tags like `v0.1.0-rc.1` pass the check and become pre-releases. The workflow had not run by then.

## Release 0.1.0

- The owner published the candidate `v0.1.0-rc.1` from `b04dcd7` on 2026-12-27, and used it on macOS
  and Ubuntu. The first run of the workflow did not finish; it did after the failed jobs had run
  again.
- "Devices" can connect a computer in use to other devices. It gets a new identity and joins
  with the code; nothing changes until the code is there. Tests move a device between two
  groups of real background services and check that texts travel both ways.
- The guides start from the Releases page, show the warning of macOS and call Windows
  experimental. The page of a release says which file is for which system.
- The CI no longer runs for tags. [REPORT-release.md](REPORT-release.md) has the results.

# Phase 6: updates and working together

## H0 Branch and baseline

- `phase-6` starts at `2f4fd2eb2a592e94f3a3ef1ef0957b4db7c3d88b`, the newest commit of `main` and
  the one behind `v0.1.0-rc.2`. The checks before the start passed. There was no tag `v0.1.0`.
- Baseline of the tests of that commit, run 52306583586: macOS 454 passed and 9 ignored, Linux
  451 and 11, Windows 434 and 12. In addition 27 passed and 9 ignored for the graphical
  interface on each of them.
- The version is `0.1.1`.

## H1 Tests between versions

- `scripts/interop.sh <tag> [old|new]` builds a released version next to this one and lets two
  real daemons pair, exchange texts, clear and revoke. Without the second word, each version
  founds a group once. A job of the CI runs it on Linux.
- Against `v0.1.0-rc.2`, both roles passed. After `ItemPush` and `ClearHistory` had changed places
  in the messages of the new version, the script failed; with the right order it passed again.
- It leaves no process, no directory and no change of the repository behind.

## H2 Devices with another version

- A device that speaks none of our protocols, or greets with a newer version, is named as such in
  `peers`, `status`, `doctor`, their JSON, and in the interface under "Devices" and "Check". What
  is sent and how the connection ends has not changed.
- Tests let a program with the key of a real device offer another protocol, or greet with version
  2. The mark appears, there is one event and one notification, and the mark disappears when the
  real device connects again. Then texts arrive as before.
- Attempts to connect to such a device are 60 seconds apart.
- Two tests expected the old behaviour and were changed, because the specification changes it:
  `protocol_violations_end_the_connection` used version 2 as an example of a violation, and
  `another_program_at_the_address_is_noticed` expected `WrongDevice`.

## H3 New versions

- The interface asks GitHub once a day for the newest release, after the setup and while the
  background service is connected. It shows a new version above the recent copies and in the
  settings, and tells it once by a notification. There is a switch, a button for asking at once,
  and "Not this version".
- `rclinc check-update` does the same once, also with `--json`.
- The tests use a server of their own: newer, same, older, a pre-release, 403, 429, 404, 500, no
  connection, no answer, wrong formats, a huge answer, and redirections. They compare the whole
  request that was sent.
- One request went to the real GitHub, with `rclinc check-update --as-version 0.0.9`. The answer was
  404, because there are only candidates so far, and the program said so.
- A daemon of 0.1.0 (from `v0.1.0-rc.2`) does not start with `check_updates = false`, and does start
  after the switch was turned back on in the interface.

## H4 The interface

- Two interfaces tell each other their version. The same one only shows its window. Any other one is
  asked to end, and the new one goes on. If the old one does not end, the new one says so and
  leaves it alone. Tested with two real programs, also with a first one that tells no version and
  one that does not answer.
- Whoever opens rclinc from the disk image or from where macOS runs a downloaded app sees a note
  above the welcome and above the recent copies.
- "Clear all" clears the recent copies of all devices, after a second yes. Tested with three real
  devices, one of them off, while this one was paused.
- `the_doctor_looks_at_a_real_daemon` failed when a commit and a build came in between. That was
  shown in a temporary copy with the old test, and the new one passes there.
- The self-test of the window sometimes did not end on macOS. The page said that it was hidden:
  macOS had stopped it because other windows covered it. With the page kept awake, 567 runs in a
  row ended well. Before, 5 of about 520 did not.

## H5 Homebrew and the site

- A workflow of its own installs, tests and audits the formula on a Mac, but only if the formula or
  its scripts have changed, or when it is started by hand. Without a tag `v<version>`, the part with
  the released version is skipped and says why. A second part tries the formula with the source
  code of the commit.
- `site/` has a page in English and one in Traditional Chinese with the same structure, plain HTML
  and CSS. `scripts/check-site.py` checks the elements, all links and that nothing comes from
  elsewhere; `scripts/test-scripts.sh` damages a copy in eleven ways, and each is found. The parser
  `html5ever`, used once, found no mistake either.
- At 360 and 1280 pixels, both pages are exactly as wide as the window.
- `pages.yml` publishes `site/` from `main`. It has never run.
- One test of the interface hung on Windows in three of four runs until they were stopped. A first
  correction, `d4a3cdb`, did not help. The test ends right after it has started, while both ends of
  the control channel are in one process. On Windows, a thread then waits for the other end to
  read, and `#[tokio::test]` waits for that thread forever. These tests now end without waiting.
- The formula: Homebrew 7.0 on macOS built rclinc in less than three minutes, `brew test` and
  `brew audit --strict` passed. The first run still failed, because the script compared all four
  lines of `rclinc --version` instead of the first one. After the correction, all of it passed.

## H6 Documents and report

- README, GUI.md, INSTALL.md, PROTOCOL.md, RELEASING.md, VERIFY.md (part 20), TEST-COVERAGE.md and
  the changelog describe what is new. All links between the documents were checked and exist.
- The test with the older version failed once on CI. If both sides connected at the same moment, an
  answer for the first connection could go to the one that replaced it, before the `Hello`. 0.1.0
  has the same mistake. A unit test that failed before shows that it is corrected here.
- `docs/REPORT-phase6.md` has the results, what was not verified, and what the owner has to do.

## I0 Branch, version and baseline

- `phase-7` starts at `3fbb67ffaa8d94bc4534073ad536cf985519c678`, the newest commit of `main` and
  the one behind `v0.1.1`. The checks before the start passed.
- Baseline of the tests of that commit, run 52640758723: macOS 499 passed and 9 ignored, Linux 496
  and 11, Windows 479 and 12. In addition 38 passed and 13 ignored for the graphical interface on
  each of them.
- Baseline of the memory: an idle daemon of 0.1.1, optimised, alone in its group on macOS, without
  a clipboard, holds 13.8 MiB (resident; the system counts 3.8 MB as its footprint).
- The version is `0.2.0`. The test between versions uses `v0.1.1`.

## I1 The second version in the core

- `rclinc_core::v2` has the messages, items and the introduction of a device; the types and the
  encoding of the first version were not touched. The engine works with the new types only, and
  converts messages of the first version at its edge.
- Every message has a test for the round trip and for input that does not fit. The property tests
  play groups of four, all new or mixed, with copies, clears, cuts, restarts and a revocation
  (S31). All tests of the first version pass with the same assertions.
- `Engine::set_images` is off until the daemon can do something with an image. Until then, it does
  not ask for images, and creates none.

## I2 Two versions side by side

- Offering both at once needs the order of the accepting side: iroh lets that side choose, so its
  list has the second version first. The specification expected the order of the dialing side to
  matter.
- Tests: the four combinations of new and old; two new devices and an old one with texts, images, a
  clear and a revocation; the greeting on a connection of the first version, byte for byte. A longer
  story was played once with the source code of 0.1.1, and the digest of its 53 messages is the
  reference for S30.
- `rclinc --version` still only names `rclinc/sync/1`. An existing test fixes these lines.

## I3 The contents of images

- New crate `rclinc-image`, without `unsafe`: checks, fingerprints and conversions, all row by row.
  The engine keeps up to 64 MiB of images and decides what to fetch, `rclinc-net` carries each on a
  stream of its own, and the daemon checks what arrives. Real daemons do not use any of it yet
  (`DaemonSetup::images` is off, until I6).
- S27 is tested twice: the answers a device can give (other lengths, broken off, silent), and the
  files a member can send (another hash, no PNG, truncated, a header of 60000 by 60000 pixels, only a
  header, another size). Each one leads to an event and nothing in the clipboard.
- 16 MiB between two devices in the same process took 0.7 seconds without optimisation. Meanwhile, 20
  messages went back and forth, the slowest in 60 ms.
- Memory of a daemon in a test, without optimisation, on macOS: 25.3 MiB before, and at most 90.4 MiB
  with 63.8 MiB of images and while an image of 50 million pixels was checked. The limit is 100 MiB
  more than before.
- Known: `rclinc copy` says "copied" for an image that is still on its way. That belongs to I6.

## I4 Images on the clipboards of macOS and Windows

- Backends report and take images next to texts, if `BackendOptions::images` asks for it. macOS reads
  PNG and TIFF and writes PNG; Windows reads `PNG`, `CF_DIBV5` and `CF_DIB`, and writes the first two.
  With a text beside it, the text counts, and files are never read. Linux only knows texts so far.
- Four tests use the real clipboard, together with the scripting languages of the systems
  (`osascript`, PowerShell). Run 52755121195, commit `db51ecc`: all four passed on Windows and on macOS
  with an Intel processor. They cover S28: an image written three times is never reported, and the same
  image copied by another program is, each time with the same fingerprint.
- Tests of that run: Linux 574 passed and 12 ignored, Windows 556 and 16, and 38 and 13 for the
  graphical interface on both. macOS on the development machine: 579 and 14. Nothing failed.
- `macos-latest` (Apple silicon) had no machine for that run, but for the next one, 52756616360, commit
  `cb07bbd`, which only changes documents: 579 passed and 14 ignored, the four tests with the real
  clipboard passed, and 38 and 13 for the graphical interface. "build / binary (macos-latest)" only
  got a machine when it was run again; all jobs of that run have passed now.
- The earlier runs of this phase were cancelled because a newer commit replaced them. Their jobs that
  had not ended do not count as passed.
- Unconfirmed: which types a screenshot has on macOS, and whether common programs can paste what
  rclinc writes. The tests only know the two scripting languages.

## I5 Images on Linux and GNOME

- X11, the protocol for data control of other Wayland desktops, and the extension for GNOME, whose
  interface now has version 2. An older extension goes on with texts, and the state says what to do.
- All of them run on the CI with a real clipboard, also those for Wayland: Sway without a screen, and
  GNOME Shell 46.0 without a screen, in a workflow of their own (`desktops.yml`). Another program copies
  and reads there. `scripts/check-extension.sh` has 26 tests.
- Run 52957970201, commit `5488f3f`: both jobs passed. The four runs before failed on GNOME.
- What they found: after a program has ended, GNOME offers what it kept of its text, and the extension
  reported that as a new copy. 0.1.1 has that mistake, too. It took three attempts to correct it.
- The last failure was caused by the tests: they ended a program while the next one was copying, and
  GNOME put the old content back.

## I6 The daemon, the command line and the control channel

- Images are on by default now. `sync.images = false` turns them off. The history, `copy`, `pick`,
  `status` and `peers` know them, and the control channel has version 3.
- `rclinc copy` waits until an image from another device is there, or says that nobody has it.
- Tests: pausing, only sending, only receiving, and images turned off; thumbnails; fetching on demand;
  S26 along every path, with the image, the thumbnail and the fingerprint.
- Corrected on the way: other devices were told an empty version, because the text with the commit does
  not fit into a greeting.

## I7 The graphical interface

- Thumbnails, the states of an image, a switch, and explanations for older devices and an older
  extension, in both languages. The policy of the page did not change.
- The self-test shows 302 pages in a real window on the development machine, and reads the size and the
  colour of the thumbnails back from the page.

## I8 Versions and devices together

- `scripts/interop.sh` ends with a new test: two devices with this version and the released 0.1.1 in one
  group, founded by either. Images pass between the new ones, texts between all of them, and nobody
  complains.
- Three devices: one that was away gets the images of that time, also after the device that had copied
  them was switched off. Images copied at the same moment on two devices lead to one history everywhere.
- Twenty images of 16 MiB in a row, on macOS and without optimisation: 25.2 MiB before, at most
  103.2 MiB, which is 78.0 MiB more. The limit is 100 MiB. When this was measured with five images, it
  was 65 MiB more.
- The same test failed once on Linux with 113.6 MiB more (run 52963211200). The allocator there keeps
  gaps of freed images. Large images now use memory that goes straight back to the system,
  and run 52967288748 had 81.6 MiB more.

## I9 Documents and report

- `docs/REPORT-phase7.md` has the results, what was not verified, and what to do next.
- `docs/VERIFY.md`, part 21, leads through what only a person can try.
- Run 52967288748, commit `285852f`: all 16 jobs passed, `macos-latest` in the second attempt, because there
  was no machine at first. macOS 615 passed and 16 ignored, Linux 611 and 19, Windows 590 and 18, and
  39 and 13 for the graphical interface on each. Run 52967288786 with GNOME and Sway passed, too.

## Where phase 7 stands

I0 to I9 are done. Nothing was left out. The results are in `docs/REPORT-phase7.md`.

Known problems:

- The owner accepted the phase on 2026-12-31, with `memmap2` and with a candidate of `0.2.0`, but there
  are no notes about images copied and pasted by hand. It is unconfirmed which formats a screenshot on
  macOS has, and which common programs can paste what rclinc writes.
- `rclinc --version` only names `rclinc/sync/1`, because an existing test fixes these lines.
- If two images arrive one after the other and the user then copies the first one again, nothing
  happens the first time: it is taken for a late report of our own write.
- On GNOME, if a program ends in the same moment in which another one copies something, GNOME itself
  may put back what the first one had. rclinc then shares what is in the clipboard.

# Version 0.2.1

Corrections after the owner had used 0.2.0 on a Mac and on Ubuntu with GNOME 46. The report is
`docs/REPORT-0.2.1.md`.

- **GNOME extension:** the update to 0.2.0 did not help where an old copy in the home directory was used
  instead of the new one. The app, the first setup and `rclinc doctor` now tell the cases apart, and the
  app can remove that copy, turn the extension on and ask the system to log out.
- **Copying the first of two images again** had no effect the first time. Corrected: the clipboards now
  say when an image of ours is there.
- `rclinc --version` names `rclinc/sync/2` as well. The owner agreed to change the test of these lines.
- `rclinc copy` already waited for images in 0.2.0. It has tests now.
- The tests with older versions use 0.1.1 and 0.2.0.
- `scripts/on-desktop.sh gnome-logins` lets one made-up user log in six times to a real GNOME Shell 46.
  Run 53152036391, commit `9bb5f66`: both jobs passed in the first attempt.
  Run 53152036654 of the same commit: all 17 jobs passed in the first attempt. macOS 654 passed and 18
  ignored, Linux 650 and 27, Windows 610 and 20, and 38 and 13 for the graphical interface on each.

After that, a test with texts on GNOME failed in one run of `main` (53158040776) and passed in the next
one. Measurements in a real GNOME Shell on the CI found two causes, both right after a program had ended
(runs 53266613801 and 53267223941 before the correction, 53267924817 after it):

- GNOME puts back the text of the ended program, over a copy that another one makes at about that time. 8
  of 720 such copies were lost, and pasting gave the old text each time. If no program ended, none of
  1100 was lost. rclinc cannot change that. The tests now let the other programs run.
- **A mistake in the extension:** it also took a text that the daemon wrote in that moment for one that
  GNOME had put back, and did not report it. That were 33 of 1600 before the correction and 0 of
  1600 after it. The daemon then waited for the report, so a later copy of the same text by the user would
  not have been shared the first time.

On 2027-01-02, the owner tried the candidate `v0.2.1-rc.1` (`7c0a6e3`) on Ubuntu with GNOME 46: texts and
images went to the Mac and back, each image made only one entry under "Recent", and "Turn on" brought
copying back after the extension had been turned off. `v0.2.1` was then released from the same commit.

Known problems:

- Of the new buttons, only "Turn on" was used on a computer with a screen. The dialog of GNOME for
  logging out is unconfirmed, because the CI has no session that could end.
- It is unconfirmed how browsers, office programs, photos as JPEG, transparent and large images
  behave. See part 21 of `docs/VERIFY.md`.
- On GNOME, if another program offers an older image of ours again in the same moment in which a newer
  one arrives, that could be taken for a late report. This has not been seen.
- On GNOME, if a program ends at about the same time at which another one copies something, GNOME itself
  may put back what the first one had. The new copy is then lost for all programs, also for rclinc.

# Phase 8: Android

The branch is `phase-8`. The specification is not part of the repository.

## J0 Environment, branch and baseline

- `phase-8` starts at `e0d129f7af96d24dd1718ebbe56bb8bd824bc69b`, the newest commit of `main`. It has
  three commits on top of `v0.2.1`. One of them also changes a line of the CI, which adds `v0.2.1` to the
  older versions that are tested. The owner accepted this starting point on 2027-01-03. The other checks
  before the start passed.
- Baseline of the tests of that commit, run 53314610526: macOS 665 passed and 19 ignored, Linux 664 and
  28, Windows 623 and 20. In addition 40 passed and 13 ignored for the graphical interface on each of
  them. These are all tests of a job, including those that run in further steps.
- Tools for Android on the development computer, a Mac with Apple silicon and 8 GB of memory: platform
  37.0, build tools 36.0.0, NDK 30.0.16248370, emulator 37.3.10, JDK Temurin 17.0.20.1 and the 25.0.4.1 of
  Android Studio, `tauri-cli` 2.13.1.
- The version is `0.3.0`. The tests between versions use `v0.1.1`, `v0.2.0` and `v0.2.1`.
- CI of `be30e76`, run 53325300199: everything for Linux and Windows passed. In the run 53325300120 for
  desktops, `a_text_goes_before_an_image_and_files_are_neither` failed once on GNOME, and passed when it was
  run again. That commit changes nothing but the version, so this is not new. After a file had been copied,
  the text that the test copied next never got into the clipboard. Why is not known.

## J1 A node inside a process

- `crates/rclinc-node` is everything of the daemon that does not depend on the services of the system:
  driving the engine, the network, the settings, the files, the history and the answers to requests.
  `rclinc-daemon` is that with a control channel, a service and the commands.
- `Node::client()` gives a `rclinc_client::Client` that asks the node directly. The interface cannot tell the
  difference.
- No assertion of a test was changed. `reset.rs` passes the two things that `control::serve` needs as one.
- New tests: `crates/rclinc-node/tests/in_process.rs` creates a group, pairs, shares a text in both
  directions and an image, and subscribes, all in one process without a control channel.
  `crates/rclinc-daemon/tests/one_node.rs` starts a daemon next to a node with the same data directory, and
  the other way round. Both are refused with a reason.
- `scripts/check.sh`, `scripts/cross-check.sh`, `scripts/check-gui.sh` and `scripts/interop.sh` for `v0.1.1`,
  `v0.2.0` and `v0.2.1` passed on the Mac.
- The daemon on the Mac, eight starts each in turns, both built without optimisation: `v0.2.1` starts in
  47 ms (23 to 50) and has 23.4 MiB when idle, this version 46 ms (45 to 47) and 23.6 MiB.
- CI of `d9d4e2e`, run 53326833492: everything passed, on macOS as well.

## J2 The project for Android

- `crates/rclinc-mobile` is the app, with the project for Android in `gen/android`. `crates/rclinc-shell` has
  what both interfaces need and was a part of `rclinc-gui` before, and `rclinc-ui-model` has the texts and the
  choices that differ on a phone.
- The app shows the pages of the computers. The node starts inside its process once the user has read the
  first page. Before that, nothing is written.
- `scripts/check-android.sh` builds the APK for tests and runs the lints and the unit tests in Kotlin.
  `scripts/emulator.sh` runs a command with an emulator of its own, and `scripts/test-android.sh` starts the
  app there with its self-tests. See `docs/ANDROID.md`.
- S20 to S22 are checked for the configuration of Android in `crates/rclinc-mobile/tests/security.rs`.
- No assertion of a test was changed. Images and notifications do nothing on Android yet.
- The CI builds the artifact `rclinc-android-debug`, which is only for tests, and starts it in emulators with
  Android 14, 15 and 17.
- On the Mac, `scripts/check.sh` passed with 664 tests and 18 ignored. `scripts/cross-check.sh` and
  `scripts/check-android.sh aarch64` passed.

## J3 Key, network and permissions

- The key is encrypted with a key in the Keystore (S32). Backups and the transfer to a new phone leave
  everything out. The system takes no pictures of the window (S33).
- The node follows the network of the phone: names, mDNS and the pauses between attempts.
- The page "Check" says how things are with the system, the key, the network, the permission for the local
  network and the search for devices. The report has no names and no addresses.
- `scripts/test-android.sh` has new tests: pairing by address and a text in both directions, airplane mode,
  pictures of the screen, the page "Check", backups, a lost key and the question of Android 17. The other
  device is the program for computers, on the same machine as the emulator.
- On the Mac, `scripts/check.sh`, `scripts/cross-check.sh`, `scripts/check-gui.sh` and
  `scripts/check-android.sh aarch64` passed.

## J4 Pairing with a QR code

- Computers and phones show a QR code below the six digits. It has the ID, the code and at most three
  addresses, so pairing needs no search for devices. It goes away together with the code.
- The app for phones scans it, and always asks before it joins. An address that was scanned is used once and
  not stored (S36). Two real nodes that cannot find each other in any other way have shown that.
- The reader is written in Rust and is tested with turned, uneven and noisy pictures.
- The first run of the emulators on GitHub failed before any test: the two tools of Android looked for the
  emulator at different places. `scripts/emulator.sh` names the place now.
- On the Mac, all checks passed, including `scripts/check-android.sh aarch64`.

## J5 Receiving and staying connected

- In front, the newest text goes into the clipboard, like on a computer. In the background it does too if the
  user has turned on staying connected, and otherwise as soon as the app is opened again.
- `KeepService` keeps the process for that. It has the type `connectedDevice`, a notification that says to how
  many devices the phone is connected, and a button that ends it.
- The documents of Android do not say whether writing works in the background, so the app finds it out on each
  phone, and a notification with a button takes over where it does not. The page "Check" says what it has found.
- New tests in the emulator: receiving in front, staying connected with the time limit of Android 15 for other
  services set to three seconds, a system that ignores what is written, and a process that the system has ended.
- What the first run of the emulators has shown: the emulators of GitHub start in about half a minute, and the app
  ended at once, because Kotlin and Rust disagreed about the type of one parameter. That is corrected.
- A test of J3 read a file on Windows while it was locked. It gives the lock back before now.

## J6 Four ways to send

- The button on the first page, sharing, the menu of a selected text and the quick settings. The clipboard is
  only read after the user has pressed something, except if "Send when opening" is on, which is off at first.
- What another app has marked as private is not sent, and the reason is shown. A phone that has not been set up
  leads to the first setup, which says that the text has to be sent again afterwards.
- Other apps reach the main window, the small window for sharing and the tile, and nothing else (S35).
  `scripts/check-android.sh` reads that from the finished APK.
- Each way has a test in the emulator that ends with the text on the other device.

## J7 Images

- Images from computers go into the clipboard of the phone, and images are sent from the share menu, the clipboard
  and the tile. Files in the format PNG arrive unchanged. Others are converted, and a question comes up if the
  result is larger than 16 MB. The answer is remembered and can be changed in the settings.
- Nothing is written to the storage (S37). Another app only gets the image that it pastes (S35).
- In networks that may cost money, images wait until the user taps them. A setting turns that off.
- The engine has a new input for that, which computers do not use. The protocol and the file `state` have not
  changed.
- New tests in the emulator, with a second app that plays the others: the same file in both directions, a photo,
  the question with both answers, a network that costs money, and addresses that the system refuses. The computer
  has a screen of its own there, because its clipboard needs one.
- ASUS describes a switch of its own for what may run in the background. The page "Check" names it on phones from
  ASUS if they are to stay connected. Whether rclinc needs it on a Zenfone 9 is not confirmed.
- CI of J5 and J6: one test about the manifest failed on Windows, because Git had given the file the line ends of
  Windows. The test reads both now.

## First results of the emulator

CI run 53336313284 of `a25ad1b` (J5 and J6), on machines of GitHub with Linux. In the emulator:

| Android | Passed | Failed |
| --- | --- | --- |
| 17 | welcome, pair, reconnect, receive, stay, private, check, scan, camera, backup, key | screens, ignored, return, share, button, tile, secure, early, local_network |
| 15 | screens, welcome, pair, reconnect, receive, share, tile, private, secure, check, scan, camera, early, backup, key | stay, ignored, return, button |

Most of these were mistakes of the script: it took a crash of Google's services for one of the app, found its own
commands in the log of the system, and did not wait for the rest of an output. The app did not write its own
messages to the log of the system, so the script waited for them in vain; that was a mistake of the app. What was
wrong with `local_network` on Android 17 is still open. The script says more about it now.

## J8 Layout, languages and the notice about updates

- All screens are checked in six sizes: two phones and a tablet, each upright and on its side, the smaller phone
  with letters twice as large. Nothing may be wider than the window or than what is around it.
- On touch screens, buttons are at least 48 pixels high. In landscape, the row at the top moves with the page.
- The question about large images can be answered on a small phone on its side with the largest letters.
- Traditional Chinese, English, and English for all other languages. Pictures of these with made-up content are
  kept with the run as `pictures-android-<version>`.
- The list of devices says what is a phone or a tablet.
- The button for a newer version opens the same page as on computers, and no other page can be opened.
- Android 14 (job 165181999336 of the run above): screens, welcome, pair, check, camera, early and backup passed.
  After "reconnect" had switched the emulator to airplane mode, the app did not notice within two minutes that it was
  offline. The script left that mode on, so the tests after that could not reach the computer. Without a network, the
  first pages also took 85 seconds. Being looked into: there is a new test that starts without a network, and a test
  that waits in vain now says where each thread is.
- CI run 53338267555 of `c4001cf` (J7): in the job `gui`, pairing in a test failed once on Linux and once on
  Windows. The test had asked for a second code and sometimes read the picture of the first one. On the Mac, this
  failed once in 26 runs before the correction, and never in 140 runs after it.

## J9 Publishing

- `scripts/package-android.sh` builds the app as people get it and signs it with a key from the environment.
  Without one, it says so and builds nothing. `build.yml` has a job for it, which only `Release` gives the secrets.
- `scripts/check-apk.sh` refuses an APK without a signature, with the key for tests, for debugging, of another version
  or of another app. `scripts/publish.sh` uses it, and takes 10 packages with the app and 9 without.
- In the CI, a key that only exists during one step signs the app, and every emulator installs and opens the result.
- `scripts/release-notes.sh` describes the installation, the warnings and the registration of developers, only if the
  release has the app. `scripts/test-scripts.sh` covers both cases.
