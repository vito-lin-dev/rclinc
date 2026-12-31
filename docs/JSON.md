# JSON output

`rclinc status`, `peers`, `history`, `events`, `doctor`, `check-update` and `service status` accept
`--json`. They then print one JSON object on a single line instead of the text for people.

```bash
rclinc status --json
```

- `schema` is the version of this format, now 1. It goes up when a field is removed or
  renamed or changes its meaning. **New fields can appear at any time without that**, so
  ignore those you do not know.
- Every field is always there, unless its description says otherwise. What does not
  apply is `null`.
- Times and durations are whole milliseconds. Points in time count from 1970 in UTC.
- Device ids are the 64 digits that `rclinc id` shows.
- If a command fails, it prints nothing on standard output, a message for people on
  standard error, and ends with an exit code other than 0. `history` and `events` need a
  running daemon, `status` and `peers` do not.

## `rclinc status --json`

| Field | Type | Meaning |
| --- | --- | --- |
| `schema` | number | Version of the format |
| `id` | string | Id of this device |
| `name` | string | Its name |
| `daemon_running` | boolean | Whether a daemon answered. If not, the values come from the files, and all counters are 0 |
| `group` | string | `none`, `joining`, `member` or `revoked` |
| `joining_through` | string or null | Id of the member we are joining through, only while `joining` |
| `members` | number | Members of the group including this device |
| `online` | number | Other members this device is synchronised with now |
| `peers` | array | The other members, see below |
| `clipboard` | object or null | The clipboard backend; `null` without a daemon |
| `notifications` | object or null | Notifications on the desktop; `null` without a daemon |
| `direction` | string | `both`, `send-only` or `receive-only`, from `config.toml` |
| `paused` | boolean | Whether synchronisation is paused, whatever `direction` says |
| `paused_until_ms` | number or null | When the pause ends; `null` if there is none or it has no end |
| `history_length` | number | Entries in the history |
| `dropped_sensitive` | number | Copied texts and images not synchronised because they were marked as sensitive |
| `dropped_too_large` | number | The same because they were larger than 1 MiB, or for images 16 MiB, 50 million pixels or 16384 pixels on one side |
| `dropped_clock_exhausted` | number | The same because the logical clock is used up |
| `ignored` | number | Clipboard changes ignored while paused or `receive-only` |
| `unknown_sensitivity` | number | Texts and images synchronised although the backend could not tell whether they are sensitive |
| `images` | boolean | Whether images are synchronised as well: `sync.images` in `config.toml` is on, and the clipboard backend can do it. **Missing without a daemon.** New in 0.2.0 |

All counters start at 0 with the daemon.

The object `clipboard`:

| Field | Type | Meaning |
| --- | --- | --- |
| `backend` | string | Name of the backend |
| `problem` | string or null | Why it works only partially, for people |

The object `notifications`:

| Field | Type | Meaning |
| --- | --- | --- |
| `state` | string | `on`, `off`, `unsupported` on this system, or `degraded` if the last one failed |
| `problem` | string or null | Why the last one failed, for people |

## `rclinc peers --json`

An object with `schema` and `peers`. Here the array includes this device, in `status` it
does not. Each member:

| Field | Type | Meaning |
| --- | --- | --- |
| `id` | string | Its id |
| `name` | string | Its name |
| `introducer` | string | Id of the member that added it; its own id if it founded the group |
| `introducer_revoked` | boolean | Whether that member has been revoked since |
| `this_device` | boolean | Whether it is this device |
| `online` | boolean or null | Whether we are synchronised with it now; `null` for this device |
| `path` | string or null | `direct` or `relay`; `null` while offline or not known yet |
| `path_address` | string or null | Where that path leads: address and port of the member, or the host name of the relay |
| `rtt_ms` | number or null | Time to the member and back, rounded down, so it can be 0 |
| `address` | string or null | The address set by hand, `<ip>:<port>` or `[<ip>]:<port>` |
| `other_version` | string or null | Set if we cannot be synchronised with it because it uses another version of rclinc: `newer` if it says so itself, `unknown` if it only refuses the protocols of this version. `null` again as soon as it works. New in 0.1.1 |
| `about` | object | What the member says about itself, see below. **Missing for this device and for members that are not connected.** New in 0.2.0 |

The object `about`:

| Field | Type | Meaning |
| --- | --- | --- |
| `protocol` | number | Version of the synchronisation protocol in use with it. With 1, only texts are synchronised |
| `version` | string or null | Version of its rclinc; `null` with protocol 1, which does not tell |
| `receives_images` | boolean | Whether it wants to have images |

## `rclinc history --json`

An object with `schema` and:

| Field | Type | Meaning |
| --- | --- | --- |
| `entries` | array | The history, newest first |

Each entry:

| Field | Type | Meaning |
| --- | --- | --- |
| `number` | number | Its position, for `rclinc copy` |
| `counter` | number | Logical time at which it was copied. Not a clock time; up to 2^64 - 1 |
| `device` | string | Id of the device it was copied on. Together with `counter`, this is its unique timestamp |
| `origin` | string | Name of that device, or the first digits of its id if the name is not known |
| `length` | number | Length of the text in bytes of UTF-8, or of the PNG file of an image |
| `hash` | string | First 8 digits of the SHA-256 hash of the text or the PNG file, for `rclinc copy --hash` |
| `text` | string | The text. **Only there with `--show`, and never for an image** |
| `image` | object | What is known about an image, see below. **Missing for texts.** New in 0.2.0 |

The object `image`. The image itself is never printed:

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | string | Always `png` |
| `width` | number | Width in pixels |
| `height` | number | Height in pixels |
| `state` | string | `here` if it is on this device, `fetching` while it is on its way, `available` if a connected device should have it, `unavailable` if none has |
| `percent` | number or null | How much of it has arrived; `null` unless it is `fetching` |

## `rclinc events --json`

An object with `schema` and:

| Field | Type | Meaning |
| --- | --- | --- |
| `events` | array | Up to 200 events since the daemon started, oldest first |

Each event:

| Field | Type | Meaning |
| --- | --- | --- |
| `time_ms` | number | When it happened, exact to the second |
| `severity` | string | `info` or `warning` |
| `text` | string | What happened, for people; the wording can change |

## `rclinc doctor --json`

An object with `schema` and `checks`, an array. **It is also printed if a check fails**;
the command then ends with exit code 1. Each check:

| Field | Type | Meaning |
| --- | --- | --- |
| `checks` | array | All results. Without a daemon, those that need one are missing |
| `check` | string | `version`, `daemon`, `key`, `control`, `settings`, `clipboard`, `extension`, `sync`, `network`, `dns`, `members`, `firewall` or `clock`. There is one `members` for each other member |
| `level` | string | `ok`, `warn` or `fail` |
| `text` | string | What was found, for people |
| `advice` | string or null | What to do about it, for people; `null` if it is `ok` |

## `rclinc service status --json`

| Field | Type | Meaning |
| --- | --- | --- |
| `installed` | boolean | Whether there is a service for this data directory |
| `running` | boolean | Whether a daemon answers, no matter how it was started |
| `starts` | string | The program that the service starts. Missing if there is no service, or if somebody wrote its settings by hand in a way that rclinc cannot read |
| `starts_this_program` | boolean | Whether that is the program you have just run, and not another copy. Missing together with `starts` |

## `rclinc check-update --json`

| Field | Type | Meaning |
| --- | --- | --- |
| `current` | string | The version of this program, or the one given with `--as-version` |
| `latest` | string or null | The newest release; `null` if it has no version number such as `0.1.1` |
| `update_available` | boolean | Whether `latest` is newer than `current` |
| `download` | string | Where to get it. Always the same address |

If GitHub does not answer, the command fails and says why.

## Redacted reports

With `rclinc doctor --redact`, ids, names, addresses, relays and your home directory are replaced by
`<device-1>`, `<name-1>`, `<address-1>`, `<relay-1>` and `<home>`. Within one report, the
same number always means the same thing.
