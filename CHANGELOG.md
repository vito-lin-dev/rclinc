# Changelog

## About versions

rclinc follows [semantic versioning](https://semver.org/). Before `1.0`, the protocols and
the format of the `state` file may change with the second number, for example from `0.1`
to `0.2`, but not with the third.

- Devices can only talk to each other if they share the protocols, which
  `rclinc --version` shows.
- A newer version converts the `state` file of any older one and keeps the old file as
  `state.format-<number>.backup` next to it. An older version refuses to start with a
  newer file and leaves it as it is.

## 0.1.0 (not released yet)

The first version with a number.

- Share the text clipboard between Linux, macOS and Windows, directly and end-to-end
  encrypted, with a common history of the last 10 texts in memory.
- Skip what password managers mark as sensitive.
- Pair devices with a one-time code or by their ids; revoke them for good.
- Find devices on the local network, through iroh's public services, through relays of
  your own, or at addresses given by hand.
- `doctor` finds out what keeps it from working, also for bug reports (`--redact`).
- `copy` texts from the history again, `pause`, one-way synchronisation, `--json`.

For those who built rclinc from source before:

- The `state` file is converted when the program starts, instead of with the next change,
  and the old file is kept. To go back to an older build, see `docs/INSTALL.md`.
- `rclinc --version` also shows the versions of both protocols.
