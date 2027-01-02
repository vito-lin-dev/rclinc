# Decisions

Choices the specification left open, differences from it, and dependency
versions. Newest entries are at the end of each section.

## Dependencies

Exact versions are pinned by `Cargo.lock`. APIs were read from the published
source of the locked version, which is what docs.rs renders.

| Crate | Version | Used for | API used | License | Docs |
| --- | --- | --- | --- | --- | --- |
| ed25519-dalek | 3.0.0 | signing membership records in the core; the version iroh uses | `SigningKey::from_bytes`, `sign`, `VerifyingKey::verify_strict` | BSD-3-Clause | <https://docs.rs/ed25519-dalek/3.0.0> |
| postcard | 1.2.0 | wire and state encoding; 2.0 is still a release candidate | `serialized_size`, `to_slice`, `take_from_bytes` | MIT OR Apache-2.0 | <https://docs.rs/postcard/1.2.0> |
| serde | 1.0.230 | derive for the types above | `Serialize`, `Deserialize` | MIT OR Apache-2.0 | <https://docs.rs/serde/1.0.230> |
| serde_json | 1.0.154 | `--json` | `json!`, `Value`, `from_str` in tests | MIT OR Apache-2.0 | <https://docs.rs/serde_json/1.0.154> |
| sha2 | 0.11.3 | content hash and membership digest | `Sha256::digest` | MIT OR Apache-2.0 | <https://docs.rs/sha2/0.11.3> |
| thiserror | 2.0.24 | named error types | `derive(Error)` | MIT OR Apache-2.0 | <https://docs.rs/thiserror/2.0.24> |
| zeroize | 1.9.2 | wiping text and key bytes | `Zeroizing` | MIT OR Apache-2.0 | <https://docs.rs/zeroize/1.9.2> |
| proptest | 1.12.0 | property tests (dev only) | `proptest!`, strategies | MIT OR Apache-2.0 | <https://docs.rs/proptest/1.12.0> |
| iroh | 1.7.0 | transport; the specification mentions 1.6.0, 1.7.0 is the current release | see "iroh API" below | MIT OR Apache-2.0 | <https://docs.rs/iroh/1.7.0> |
| tokio | 1.55.0 | async runtime | `sync::{mpsc, watch}`, `time::timeout`, `spawn` | MIT | <https://docs.rs/tokio/1.55.0> |
| tracing | 0.1.45 | logging facade | `warn!`, `debug!` | MIT | <https://docs.rs/tracing/0.1.45> |
| anyhow | 1.0.105 | errors of the executable | `Context`, `bail!` | MIT OR Apache-2.0 | <https://docs.rs/anyhow/1.0.105> |
| crossterm | 0.29.0 | the menu of `pick`: keys, other screen of the terminal | `event::{poll, read}`, `EnterAlternateScreen`, `enable_raw_mode` | MIT | <https://docs.rs/crossterm/0.29.0> |
| unicode-width | 0.2.3 | how many columns a character takes in the terminal | `UnicodeWidthChar::width` | MIT OR Apache-2.0 | <https://docs.rs/unicode-width/0.2.3> |
| clap | 4.6.10 | command line | derive API | MIT OR Apache-2.0 | <https://docs.rs/clap/4.6.10> |
| directories | 6.0.0 | default data directory, places for services | `ProjectDirs::data_local_dir`, `BaseDirs` | MIT OR Apache-2.0 | <https://docs.rs/directories/6.0.0> |
| interprocess | 2.4.11 | named pipe on Windows only | `ListenerOptions`, `SecurityDescriptor::deserialize`, `AsSecurityDescriptor` | MIT OR Apache-2.0 | <https://docs.rs/interprocess/2.4.11> |
| widestring | 1.2 | argument type of `SecurityDescriptor::deserialize`, Windows only | `U16CString::from_str` | MIT OR Apache-2.0 | <https://docs.rs/widestring> |
| tempfile | 3.27.0 | atomic, private file creation; temporary directories in tests | `NamedTempFile::new_in`, `persist` | MIT OR Apache-2.0 | <https://docs.rs/tempfile/3.27.0> |
| toml | 1.2.3 | settings file | `from_str` | MIT OR Apache-2.0 | <https://docs.rs/toml/1.2.3> |
| tracing-subscriber | 0.3.24 | log output | `fmt`, `EnvFilter` | MIT | <https://docs.rs/tracing-subscriber/0.3.24> |
| arboard | 3.7.0 | reading and writing on Linux; keeps serving the written text | `Clipboard::{new, get_text, set_text}` | MIT OR Apache-2.0 | <https://docs.rs/arboard/3.7.0> |
| wl-clipboard-rs | 0.9.5 | change events and formats on Wayland; already used by arboard | `watch::Watcher` | MIT OR Apache-2.0 | <https://docs.rs/wl-clipboard-rs/0.9.5> |
| x11rb | 0.13.2 | change events and formats on X11; the version arboard uses | `xfixes_select_selection_input`, `convert_selection` | MIT OR Apache-2.0 | <https://docs.rs/x11rb/0.13.2> |
| objc2, objc2-app-kit, objc2-foundation | 0.6, 0.3.2, 0.3.2 | `NSPasteboard` on macOS, and TIFF to PNG | `changeCount`, `types`, `accessBehavior`, `stringForType`, `setString_forType`, `dataForType`, `setData_forType`, `NSBitmapImageRep` | MIT (objc2), Zlib OR Apache-2.0 OR MIT | <https://docs.rs/objc2-app-kit/0.3.2> |
| windows-sys | 0.101.0 | Win32 clipboard and access lists | functions named in `windows.rs` and `platform/windows/access.rs` | MIT OR Apache-2.0 | <https://docs.rs/windows-sys/0.101.0> |
| iroh-mdns-address-lookup | 0.6.1 | finding devices on the local network; iroh 1.x moved this out of the main crate | `MdnsAddressLookup::builder`, `subscribe` | MIT OR Apache-2.0 | <https://docs.rs/iroh-mdns-address-lookup/0.6.1> |
| spake2 | 0.4.0 | password authenticated key exchange for pairing; **not independently audited** | `Spake2::<Ed25519Group>::{start_a_with_rng, start_b_with_rng, finish}` | MIT OR Apache-2.0 | <https://docs.rs/spake2/0.4.0> |
| hmac | 0.13.0 | key confirmation in pairing | `Hmac<Sha256>`, `verify_slice` | MIT OR Apache-2.0 | <https://docs.rs/hmac/0.13.0> |
| rand_core | 0.6.4 | random numbers for pairing; the version spake2 uses | `CryptoRngCore`, `OsRng` | MIT OR Apache-2.0 | <https://docs.rs/rand_core/0.6.4> |
| zbus | 6.8.0 | D-Bus for the GNOME backend | `interface`, `proxy`, `connection::Builder`, `fdo::DBusProxy` | MIT | <https://docs.rs/zbus/6.8.0> |
| png | 0.18.1 | reading and writing images; itself without `unsafe`, unlike `crc32fast`, `simd-adler32` and `flate2`, which it uses | `Decoder::new_with_limits`, `Reader::next_row`, `Writer::stream_writer` | MIT OR Apache-2.0 | <https://docs.rs/png/0.18.1> |
| bytes | 1.12.2 | sending an image without a copy that nobody would wipe; the version iroh uses | `Bytes::from_owner` | MIT | <https://docs.rs/bytes/1.12.2> |
| memmap2 | 0.9.12 | memory for large images that the system gets back at once, see phase 7; only for memory without a file, whose functions are safe to call | `MmapMut::map_anon` | MIT OR Apache-2.0 | <https://docs.rs/memmap2/0.9.12> |
| tokio-stream | 0.1 | iterating over the event streams of zbus and mDNS | `StreamExt::next` | MIT | <https://docs.rs/tokio-stream> |

### Clipboard APIs

- arboard 3.7.0 can neither list formats nor detect changes on any platform.
- On macOS `NSPasteboard` is therefore used directly. Its calls are safe
  functions in `objc2-app-kit`; only a test needs `unsafe`.
- On X11 a second connection receives XFixes events and asks the clipboard owner
  for its formats. On Wayland the compositor announces changes with formats. The
  specification permitted polling there, but it is not needed.
- `accessBehavior`: Apple documents that the default for the general pasteboard
  is to *ask* when a program reads it on its own initiative. The user can choose
  to always allow or deny it in System Settings. What the development machine
  really does was not tried, because that means reading the real clipboard.

### iroh API

Answers to the points the specification wanted confirmed, from iroh 1.7.0:

- `Endpoint::builder(preset)` takes the preset; `bind()` takes no argument.
- `presets::Minimal` only sets the crypto provider. Relays are disabled and no
  address lookup is active, so tests use it with `MemoryLookup` addresses.
- `SecretKey` can sign and `PublicKey` can verify, both ed25519. The core must
  not depend on iroh, so it uses `ed25519-dalek` with the same key bytes.
- `EndpointHooks::after_handshake` exists as described and runs for outgoing
  connections too; the gate tells them apart by `Connection::side()`.
- `Connection::close` discards data the peer has not read yet. A goodbye is
  therefore followed by waiting for the peer to close, for two seconds at most.
- `Connection::paths()` returns a snapshot that borrows the connection. At most one
  path is selected, and there may be none for a moment, for example while the
  selected one is being replaced. `status` then shows just `online`.

## Design

- **Specification file stays out of the repository.** It carries the owner's
  name and is excluded through `.git/info/exclude`.
- **The rule for duplicate connections only settles simultaneous dials.** The
  specification keeps the connection dialed by the smaller id. Taken literally,
  a device that crashed and came back was refused for up to 30 seconds, until the
  other side gave up the dead connection, and longer because its pauses kept
  growing; tests with real processes showed more than 35 seconds. A device only
  dials while it has no connection. If the existing one is older than an attempt
  can last (15 seconds), the dial therefore proves that it is lost, and the new
  one wins. Before that, the refused device tries again every second.
  Shortening the idle timeout would have been the alternative, but iroh keeps it
  long on purpose, to survive reconnects to a relay.
- **Autostart templates.** The launchd agent is limited to the `Aqua` session,
  the graphical one. That is also the default according to Apple's Technical Note
  TN2083; the manual page names the key but not its values. The systemd unit
  belongs to `graphical-session.target` and starts after
  `graphical-session-pre.target`, which systemd documents for services that need
  the environment of the session. Both start the daemon again only after a
  failure.
- **CI repeats the commands of `scripts/check.sh`** instead of calling it, so that
  the three steps show up separately and Windows needs no bash. Action versions
  and runner names follow the examples on docs.github.com of 2026-12-25.
- **Tests that need multicast are left out by default**, also the ones that run
  the compiled program with several devices: with DNS and relays off, mDNS is
  the only way for separate processes to find each other.
  `scripts/check-multicast.sh` runs them.
- **The relay test is a unit test of `rclinc-net`.** Its endpoints must have no
  direct connections and trust the self-made certificate of the test relay.
  Offering that as a setting would put a way to skip a check into the program, so
  the test sits inside the crate, next to a private function. The relay comes
  from the feature `test-utils` of iroh, a dev-dependency: `cargo tree -e normal`
  shows that `axum` and the rest of the server are not part of the program.
- **Counters go up to `u64::MAX` and every received value is accepted** (D29). The
  first version refused values above 2^62, which protected nobody: a member could
  still use up the clock by sending exactly that value. At the end of the clock a
  device can neither copy, clear, add nor revoke; the README says how to recover.
- **Membership records advance the clock** like every other timestamp, also those
  loaded at start. The first version only looked at the other messages.
- **The data directory is flushed after a rename** where the system can do that.
  Otherwise the old state file could be back after a power failure, together with
  a counter that was already used.
- **Items sort by `(ts, hash)`.** `ts` is unique for honest devices. The hash
  makes the order total even if a faulty device reuses a timestamp.
- **Device names must not contain control characters.** They come from other
  devices and are printed on terminals.
- **Missing history is sent in several `HistoryItems` messages if needed.** The
  specification allows ten items of 1 MiB in a message but limits a message to
  2 MiB, so a full history of large texts cannot fit into one.
- **Signed bytes are laid out by hand** instead of reusing the wire encoding.
  Signatures stay valid if the wire encoding ever changes, and signing cannot
  fail.
- **The record's timestamp must belong to its signer**, otherwise the record is
  treated like one with a bad signature.
- **Signed records with an unknown introducer are kept, not dropped.** They
  grant nothing until the missing link arrives. Dropping them would make the
  member list depend on delivery order.
- **The earliest valid join describes a device** if several members added it.
  Name and introducer are then the same everywhere.
- **`--cascade` spares the device issuing it and everything it introduced.**
  Otherwise revoking the founder with `--cascade` would always revoke the whole
  group, including the device giving the order.
- **New items, clears and records are passed on to other connected members.**
  The specification of the first version only broadcasts items created locally,
  which leaves two devices apart until a reconnect if they are connected only
  through a third. The rules:
  1. A message is passed on only if merging it changed the local state: an item if
     it is now in the history and was not before, a clear if the clear mark rose,
     records if the set grew.
  2. It never goes back over the connection it came from.
  3. The rules are the same for `ItemPush` and `HistoryItems`.
  4. Records go out before anything that depends on them, so nobody receives an
     item from a member it has not heard of.

  Forwarding ends by itself, because the same message changes nothing the second
  time. With N members all connected to each other, one copy causes at most
  (N - 1)^2 `ItemPush` messages: N - 1 from the source, and at most N - 2 from each
  of the N - 1 others.
- **After a revocation, members compare their histories again** (D27). Dropping the
  items of the revoked device is not enough to agree: they may have pushed older
  items out of the history of some members and not of others. A property test
  found such cases as soon as only the dropping was in place. A device that
  applied a revocation therefore repeats its `Hello` on all open connections, and
  the others send what it does not list. No new message type is needed. The first
  version answers a repeated `Hello` by closing the connection, and catches up when
  it reconnects.
- **Items that nobody has any more stay gone.** If the items of a revoked device
  pushed an older one out of every history, no member can bring it back.
- **Only a text newer than everything that was ever on top is written to the
  clipboard** (D28). This covers the revocation itself and older items that return
  because of it.
- **Echo detection remembers pending writes** in addition to comparing with the
  newest entry. When two remote items arrive in quick succession, the change
  report for the first comes in while the second is already the newest, and
  would otherwise be broadcast again as a local copy.
- **The clock is saved whenever it changes**, not only on local events. After a
  restart a copied text must be newer than everything seen before.
- **`push` before the device belongs to a group is an error**, and clipboard
  changes are ignored until then.
- **A redial by the same device replaces the older connection.** The rule about
  the smaller id only decides between connections dialed by different devices.
- **A connection that falls 64 messages behind is closed.** It catches up through
  the opening exchange. The alternative is unbounded memory use.
- **Reconnect pauses only reset after a connection lasted five seconds**, so that
  two devices refusing each other do not reconnect every second.
- **Control channel and termination signals live in `rclinc-clipboard::platform`.**
  The specification keeps platform-specific code in that crate, where the cross
  checks reach it without a C cross compiler.
- **The Unix control socket sits in a directory with mode 0700.** `interprocess`
  cannot set the mode of a socket on macOS. A private directory leaves no
  moment in which another user could connect, and the socket gets 0600 as well.
- **`identity.key` is created through `tempfile`**, which uses mode 0600 from the
  start on Unix and needs no conditional compilation. Only the test that checks
  the mode is compiled for Unix alone.
- **A `lock` file guards the data directory.** Two endpoints with one key would
  disturb each other, and commands without a daemon must not race with one.
- **A join in progress is part of the stored state**, so `rclinc join` works
  without a daemon and survives a restart.
- **Events are kept in memory**, the latest 200, and written to the log. The list
  of files on disk in the specification has no place for them.
- **Failing to save the state stops the daemon.** Going on could reuse Lamport
  timestamps after a restart.
- **The default device name is derived from the id**, not from the host name,
  which may contain personal data. `rclinc init --name` sets another one.
- **After a refused read, the macOS backend stops reading** until the setting says
  "allow". The specification forbids retrying, and every retry could bring up
  another question.
- **Content is discarded if the clipboard changed while it was read** (macOS and
  X11). Its text might otherwise be judged by the markers of another copy.
- **Backends report their own writes as changes.** The engine expects a report for
  every write; macOS and Windows recognise theirs without reading the clipboard.
- **Windows permission formats that cannot be read count as "no".**
- **A forced `x11` backend may still use Wayland for reading and writing**, because
  arboard prefers data-control when the compositor offers it. The automatic
  choice uses X11 only where data-control is missing.
- **A failing mDNS start is a warning, not an error.** A machine without a usable
  interface can still be reached through DNS and relays later.
- **`relay.urls` without `relay.mode = "custom"` is an error**, so that nobody
  believes their relay is in use when it is not.
- **The multicast tests are ignored by default**, as the test strategy asks for, and
  enabled with `RCLINC_MULTICAST=1`. Their connections stay on loopback.
- **The sponsor gives its code away when it answers the first message.** From then on
  the code is void, also if the connection breaks before a proof arrives. Otherwise
  hanging up in time would buy an attacker another guess.
- **The sponsor proves itself first**, together with its SPAKE2 message. This saves a
  round trip and lets the newcomer check the sponsor before it reveals its name.
  Either order gives the other side exactly one guess.
- **A connection that never starts the exchange does not void the code**, but it has
  the window for itself until it ends. Strangers can get in the way of pairing,
  not into the group.
- **The five minutes are measured with the monotonic clock**, which stands still on
  some systems while the computer sleeps.
- **The GNOME extension is found by introspection.** Asking the shell for the
  interfaces at the extension's path needs no extra method in the extension.
- **The daemon interface has a second method, `ExtensionReady`.** GNOME unloads
  extensions while the screen is locked, so a text arriving then cannot be
  written. The extension reports when it is back, and the daemon writes the last
  missed text. The method neither takes nor returns data.
- **D-Bus calls are handled strictly in order**, so that an older text cannot
  overtake a newer one. The address of GNOME Shell is therefore tracked in the
  background instead of being asked for during a call.
- **The daemon looks for the extension only at start.** Switching backends later
  would mean two clipboard owners for a while. Restarting the daemon is enough.
- **The unit tests of the extension run in Node.js** with stand-ins for GNOME's
  libraries. They are not part of `scripts/check.sh`, because Node.js is not a
  requirement for building rclinc.
- **The extension's UUID is `rclinc@localhost`.** The part after the @ should be a
  domain of the author, and the project has none.
- **`network.bind` is a setting the specification does not have.** The firewall of
  macOS drops UDP packets to any address but loopback for programs the user has not
  approved. Without this setting, trying two daemons on one Mac depends on that
  approval. It also allows a fixed port for other firewalls.
- **A refused connection from the member we are joining through is not an event.**
  It dials as soon as it has added us, a moment before we have a group.
- **`invariants.rs` in `rclinc-daemon` checks file permissions under `#[cfg(unix)]`.**
  The specification forbids platform conditions in this crate. They are only in this
  one test, because Windows has no such permissions and the API does not exist there.
  Its counterpart `invariant_s8_key_file_is_private_on_windows` is `#[cfg(windows)]`.
- **`cli.rs` in `rclinc-daemon` tests Ctrl-C under `#[cfg(unix)]`,** the second
  exception. The test sends `SIGINT` with the `kill` program. Windows has no such
  signal, and the `kill` that comes with Git for Windows does not know the process
  ids of ordinary programs. Ctrl-C in `pair start` is therefore untested on Windows.
- **Other libraries cannot log at the level `TRACE`, whatever `RCLINC_LOG` says.**
  `noq_proto` 1.7.0 writes frames that arrive while a connection closes with all their
  data ("processing frame in closed state"), and that data can be clipboard text. The
  rule covers all libraries and not only this one, because their messages can change
  with every update.
- **Their `DEBUG` messages need `RCLINC_LOG_DEPENDENCIES=debug` as well (D33).** The
  limit is a layer of its own around the filter for `RCLINC_LOG`, and a message has to
  pass both, so no rule can get around it. Any other value is an error for every
  command and not only for the daemon, because all of them read the same settings. The
  warning goes to standard error directly and to the log, where it passes even if
  `RCLINC_LOG` hides our own warnings.
- **On Windows, pipe and files name the user and not "the owner" (D34, D35).** The
  earlier text `D:P(A;;GA;;;OW)` gave access to whoever owns the pipe. The owner of
  what an elevated process creates can be the group of all administrators. Now it is
  `O:<user>D:P(A;;FA;;;<user>)` with the identifier from the process token. `P`
  (`SE_DACL_PROTECTED`) blocks inherited entries, a file ignores the descriptor if it
  exists already, so it is created with `CREATE_NEW`
  ([format](https://learn.microsoft.com/en-us/windows/win32/secauthz/security-descriptor-string-format),
  [CreateFileW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew)).
- **All files written by the daemon are private on Windows, not only the key.** Key and
  state go through the same function. A key that an older version created keeps its
  inherited list; nobody has used rclinc on Windows so far.
- **The CI uses the real clipboard of its machines (D36).** `real_clipboard.rs` needs
  `RCLINC_REAL_CLIPBOARD=1`, which only `ci.yml` sets. On Linux it runs below `xvfb-run`,
  so it tests X11 and not Wayland. The test insists on the expected backend with health
  `Good`; a machine without a clipboard makes it fail instead of pass.
- **The virtual X server runs with `-noreset`.** An X server starts over when its last
  client leaves ([Xserver(1)](https://xorg.freedesktop.org/archive/current/doc/man/man1/Xserver.1.xhtml)).
  Here that happened after every test, and in the first run the next test, 0.3 ms later,
  could not connect. On a desktop there is always some client.
- **`rclinc_clipboard::testing` is the other program that copies.** It puts texts on the
  clipboard the way password managers and ordinary programs do. It is a public module
  because integration tests cannot reach private ones, and it has to live in the only
  crate that may use `unsafe`. The daemon does not use it.
- **On X11 a text whose formats cannot be read is tested as well**: the other program
  refuses to list its formats, and the text must arrive as "unknown". macOS and Windows
  always list them.
- **Addresses given by hand are part of the state (D37).** This changes the file format:
  it starts with `rclinc-state-2` and has a map from device to address at the end. Files
  of format 1 are still read and are replaced when something changes. An older rclinc
  refuses a file of format 2.
- **An address belongs to a member, or to the device we are joining through.** It goes
  away together with the membership, and with a join that fails.
- **Addresses need an IP.** A name would have to be looked up, which tells a DNS server
  about it, and which address was meant could change unnoticed. Link-local IPv6
  addresses are refused: they need the number of a network interface as well, which can
  change with every start.
- **`<DeviceId>@<IP>:<port>` works wherever a device can be named to connect to it**:
  `join`, `peers add` and `pair join --peer`. `peers set-addr` takes both separately.
- **After an answer from the wrong device, that member is left alone for 65 seconds.**
  iroh sends to every address it knows for a device and takes the first answer, so a
  wrong device nearby would win every time against the right one further away. It
  forgets addresses 60 seconds after the last use (`ACTOR_MAX_IDLE_TIMEOUT` in iroh
  1.7.0) and has no way to do so earlier. Every other attempt then leaves the address
  out. The member can still connect to us at any time.
- **Any failure of TLS counts as an answer from the wrong device**, because with the right
  one it cannot fail: another key, or a program that does not know our protocol. A plain
  refusal can also come from the right device while it shuts down, so only the third
  failure in a row counts, and there is no event about it.
- **The event about a wrong device comes once per address and start.** With discovery
  on, iroh does not tell which of several addresses the wrong answer came from.
- **`id --addr` prints what iroh considers the addresses of this device**, and the one
  given in `network.bind`. Without a running daemon there is no port and so no answer.
- **Two tests take more than a minute and are ignored by default**:
  `a_wrong_address_does_not_keep_a_device_from_being_found` and
  `a_wrong_address_can_be_corrected`, because they wait for iroh to forget.
- **`rclinc history` numbers its entries**, because `rclinc copy` (D38) takes a number.
- **`copy` needs a running daemon**, since the history is only in memory. If the text has
  just moved because another device copied something, the number means another entry;
  the hash does not have this problem.
- **The pause is part of the state, the direction is a setting (D39).** This adds an
  optional value to the state file, which now starts with `rclinc-state-3`. Formats 1 and
  2 are still read.
- **The end of a pause is a time of the system clock** that `rclinc pause --for` computes
  and the daemon passes to the engine. The daemon looks at the clock every 5 seconds, so
  after sleep or a change of the clock the pause ends at most that much late.
- **When a pause begins or ends, the backend settles what is under way**
  (`ClipboardBackend::settle`). What was copied before has then been reported, or never
  will be. Otherwise a text copied just before `resume` could pass for a new one: macOS and
  X11 look only twice a second, and on Wayland and GNOME the program that owns the
  clipboard decides how long it takes to hand out its text. The method has no default
  implementation: at first it had one, and the backend that is only the second choice
  did nothing because of it.
- **On GNOME this needs a new version of the extension**, which announces a change before it
  reads the text (`ClipboardChanging`). The daemon still works with the old one; then a
  text the extension is reading at the moment of `resume` can count as copied after it.
- **On Wayland, every copied text is read in a thread of its own.** A newer copy overtakes
  one that is still being read, as on all other platforms. A program that never hands
  out its text no longer blocks everything after it.
- **The first text a daemon gets from its peers after a start goes to the clipboard**, as
  it always did. This is also so if the pause ran out while the daemon was not running.
- **`ignored` counts changes and does not look at them**, so it includes sensitive ones.
- **`copy` while nothing is sent only writes the clipboard**, also for an older entry; the
  order of the history stays.
- **Dialing with nothing but an id and a relay works** in iroh 1.7.0: the relay passes the
  packets on to whoever is connected to it with that id. So with self-hosted relays (D40)
  every member is dialed with all relays from the settings, and pairing with `--peer`
  as well. This is not done with the public relays, where DNS tells which one a device
  uses.
- **A relay address must start with `https://`.** iroh would accept `http` too, but then
  everybody on the way sees which devices use the relay.
- **`serde_json` 1.0.154 is a direct dependency now (D41).** It was in `Cargo.lock`
  already, but only for the tests, which start a relay. Now the program contains it.
- **The JSON fields are written out in `json.rs`** instead of deriving them from the types
  of the control channel. Those change with the program, and the format must not. A test
  compares the names of all fields with the tables in `docs/JSON.md`.
- **`paused` and `direction` are separate fields**, because a pause leaves the direction as
  it is.
- **Errors are not JSON.** They go to standard error as before, with exit code 1.
- **State files are converted when they are opened (D45)**, no longer with the next change,
  and by every command that works on the files. The files already had a format number.
- **The old file is kept as `state.format-<number>.backup`.** An existing copy with other
  content is never replaced; the next one gets a number. That happens if somebody goes
  back to an old version and upgrades again.
- **A newer format is refused before anything in the directory is touched**, even the lock.
  It is checked once more under the lock.
- **`rclinc --version` prints three lines**, the version first. This needs the feature
  `string` of clap.
- **`rclinc service` separates the plan from doing it (D44).** `rclinc_clipboard::service`
  describes the steps for all three systems on every system, `service.rs` in the daemon
  crate carries them out. The templates in `packaging/` are written by the plan, too.
- **Windows: the key `Run` of the current user.** Microsoft documents that such programs
  start whenever the user logs on. The task scheduler was the alternative, but one of its
  pages says that only administrators can schedule tasks, and tasks that run in the session
  of the user show the window of a console program.
- **`rclinc-background.exe` starts the daemon on Windows.** A console program started by
  the key `Run` gets a window. This program is not a console program, starts the daemon
  with `CREATE_NO_WINDOW`, and starts it again after a failure, as launchd and systemd do
  on their systems. The other systems get the program as well, but do not use it.
- **`Stop` is a new request of the control channel**, used to remove the service on
  Windows, where nothing else knows the daemon. The protocols are not affected.
- **The path of the program:** the one it was started with. In a `Cellar` of Homebrew,
  whose directories change with every version, it is replaced by the lasting one below
  `opt`.
- **`install` waits until the daemon answers**, and takes everything back if a step fails.
  An old service that `--replace` has removed does not come back, so whatever can be
  checked is checked before that, and the error says so.
- **There is one service for each user, and it belongs to one data directory.** The commands
  refuse to change it for another one. A definition written by hand that does not say
  clearly which one it is for counts as fitting.
- **The launcher on Windows looks every second during its pause** whether the service still
  exists and no other daemon is running, because nothing can send it a signal. A daemon
  started by hand during that time therefore ends it until the next login.
- **On Linux the log is now a file, too**, instead of the journal, as the specification asks.
- **`pick` hands the hash to `copy` (D46)**, not the number, which may have changed while
  the menu was open. The search looks at the whole text, the list shows its first line that
  is not empty.
- **Everything printed to a terminal passes through one filter (S19).** It replaces control
  characters except line breaks and tabs by symbols, and also those that reverse the order
  of a line (U+202A to U+202E, U+2066 to U+2069): they are no control characters, but can
  make a name look like another one. Output to files and pipes stays as it is.
- **Cancelling `pick` ends with exit code 1**, so a script notices.
- **Notifications on macOS go through `osascript` (D47).** A program without an app bundle
  has no other documented way. The script never changes; the texts are its arguments (D48).
  macOS shows them as coming from the Script Editor.
- **On Linux, markup is escaped only if the desktop says that it understands markup.**
  Otherwise the user would see the escapes.
- **The title of a notification is always one of a few fixed texts.** Names, which other
  devices choose, only appear in the body, together with the beginning of the id.
- **No notification about joining oneself**, because whoever is told has just done it.
- **The limit counts any 60 seconds**, not calendar minutes, and the summary counts, too.
- **A thread delivers the notifications**, so a slow desktop does not hold up anything. If
  the last one failed, `rclinc status` says why.
- **`doctor --notify` does not ask the daemon**, so it works without one. It does not show
  whether a daemon that was started in another way can reach the desktop; `status` does.
- **`doctor` never opens the data directory**, because that could create or convert files.
  It reads the settings and permissions and asks the daemon for the rest.
- **`Diagnose` is a new request at the end of the list.** A daemon from before does not
  understand it and `doctor` then says that the versions differ.
- **The extension tells its version in an annotation of its D-Bus interface.** The daemon
  reads the description of the interface anyway to see whether the extension is there, so
  there is no new method and no property (S10). It is the version of the interface, not of
  rclinc: an extension without it is older.
- **The firewall check does not guess.** macOS documents read-only queries in
  `man socketfilterfw`, but not what they mean for a program without a signature. So
  `doctor` only says "off" if macOS says so, "lets all members through" if all are
  connected directly, and otherwise repeats what macOS says. No simple query was found
  for Linux and Windows, where it only points to the README.
- **An offline member is a warning, not a failure**: computers are turned off all the time.
- **The clock warns from half of its range on**, which no use of rclinc reaches.
- **With `--redact`, a mistake in the settings is only shown with its position.** The errors
  of the parser quote the file.
- **On Windows, `doctor` accepts access for the system and for administrators.** Windows
  gives it to all files of a user, for example after restoring a copy. What rclinc writes
  itself is stricter.
- **`--redact` keeps ports**, which show whether `network.bind` works, and hides relays,
  whose names often tell who runs them.
- **The same workflow builds the programs for every push and for a release**
  (`build.yml`), so only the last step of a release, publishing, was new when
  the first candidate was published.
- **A program is only packed after it has shown the right version** on its own system. The
  Intel Mac therefore has a machine of its own instead of a build across systems.
- **The formula has no version before the first release.** `scripts/update-formula.sh`
  computes the checksum from the archive that GitHub makes of the tag, and accepts only tags
  such as `v0.1.0`, because the text ends up in a Ruby program.
- **Checksums do not prove who made a file.** `docs/INSTALL.md` says so; signing is left
  out (D43).
- **The search connects to all devices at once, but enters the code at one after the other.**
  One that a firewall hides would otherwise use up a third of the time. Trying the code at
  several at once would give each of them a guess.
- **A device that got the first message of a pairing and hung up counts as a failure**, not
  as unreachable, and ends the search. Its code may be used up, so trying again could only
  void the next one. Only the close code for "not open" says that nobody looked at the code.
- **The search leaves out nobody it has seen**, even if the device stops announcing itself,
  and tries every one again after three seconds (D63).
- **Being asked without an open window is no event** and causes no notification, however
  often it happens. It only shows in the log at the level `DEBUG`. This was so before, and
  is what keeps the repeated attempts from bothering anybody.
- **`pair start` counts down by its own clock**, only for people. The daemon decides.
- **`pair join --name` also changes the name this device has for itself**, but only once it
  has been let in. A failed attempt leaves everything as it was.
- **The request of `pair join` to the daemon has a new field.** The program and a daemon from
  before the update do not understand each other there. This concerns one computer only, and
  a restart of the daemon solves it.
- **A key without a state is only refused if a backup shows that there was one** (S23). Right
  after the first start a key without a state is normal, because the state is written with
  the first change, so refusing it always would keep new devices from starting. A backup in
  an older format whose group contains this device proves that the state is missing. The
  backup is not used instead: its clock is older, and timestamps could be used twice. A
  backup of another device or a damaged one says nothing about this key.
- **A state belongs to a key if its group has or had this device as a member**, which is
  what the engine has always demanded. A state without a group names nobody; no timestamps
  in it could be repeated. The check now comes before anything is written, also for the
  commands that work without a daemon and for `service install`.
- **`reset` deletes the key first.** Whatever is left after an interruption is refused by the
  daemon, with the advice to run `reset` again.
- **`reset` stops the service instead of removing it**, and starts it as it was set up, not as
  `service install` would do it now. On Windows, the launcher is taken from the registry, or
  is the one next to the program if its path has letters that `reg` does not print reliably.
- **`reset` leaves a service alone whose data directory it cannot recognise**, unless it is
  about the default directory and the service names none at all. Its daemon is then asked to end like one started by hand; if
  the service starts it again at once, the files are locked and nothing is deleted. On
  Windows it is used nevertheless: `reg` does not print a path with other letters reliably,
  so such a service is never recognised, and only the daemon of the named directory is
  stopped there in any case. It is only started again if it was running before.
- **The daemon empties the log instead of opening it itself** (D67). The service opens it, so
  that errors before the daemon runs and crashes end up in it as well. For systemd, `append:`
  is documented to open the file in append mode, and Windows only lets a handle with
  `FILE_APPEND_DATA` write at the end. `man launchd.plist` does not say, so on macOS and
  Linux the daemon also moves the position of its standard error back to the beginning, but
  only if that is the same file. The test of the real service starts each system with a full
  log and looks at the result.
- **While the log is copied and emptied, nothing else in the daemon can write to standard
  error**, not even a panic, which waits for the same lock.
- **The log is also checked when the daemon starts**, because what a daemon writes that
  cannot start does not pass through the logging. This is the only file that a daemon may
  touch that then refuses its key and state (S23).
- **Of a log that is longer than the limit, only the end is kept.** Versions without a limit
  may leave one of any size, and a copy of all of it could fill the disk.
- **If the log cannot be copied, it is not emptied**, and the next attempt comes after another
  5 MiB.
- **The same source of a message is the same line of code, not the same module** (D67). Five
  different messages of one module say more than five times the same one, and
  `RCLINC_LOG_DEPENDENCIES=debug` would be of little use otherwise. The minute begins with
  the first message.
- **After the log has started over, its first line is again the warning** about debug messages
  of other libraries, if there may be any.
- **Whether the public DNS service can be reached is read from the log messages of iroh.** Its
  `PkarrPublisher` registers in the background and offers no way to ask for the result. A
  layer in our subscriber sees "Failed to publish to pkarr" and "Published endpoint info to
  pkarr", even if they are not in the log, and keeps nothing but which one it was. A test
  with the real publisher and a server on this computer fails if the words change.
- **Three failures in a row count as blocked.** iroh waits one second longer after each, so
  this takes at least three seconds. A relay is only missed by `status` 30 seconds after the
  start of the daemon.
- **The missing relay stays part of the check `network`**, now with the same advice as the new
  check `dns`, instead of a second warning about the same thing.
- **`doctor` and `status` show where a connection leads** (D68), with an IPv4 address inside an
  IPv6 one written as IPv4. `status` has no `--redact`, so `doctor --redact` is what to pass
  on to others.
- **The answers of the daemon have new fields.** As after F2, a program and a daemon of
  different builds do not understand each other until the daemon has been restarted.
- **On Windows, a change is only read after 100 ms without another one**, and after 500 ms at
  the latest. Programs that use OLE, such as .NET and PowerShell, first promise a text and
  then open the clipboard again to hand it over. We used to read at once and waited for the
  text while the program waited for the clipboard. On Windows 11, 18 of 30 `Set-Clipboard`
  failed that way and took up to 1.3 s, and none do now. The two notices of such a program
  are now one change, so a marked text no longer counts twice as `sensitive`. The price is
  that of several texts copied within 100 ms only the last one is shared. What the daemon
  asks for meanwhile waits until the change has been read, so the order stays the same.
- **On Windows, line breaks are converted at the clipboard.** A `\r\n` read there becomes `\n`,
  and a `\n` written there becomes `\r\n` unless a `\r` precedes it already. A lone `\r`
  stays. Texts copied on Windows used to arrive elsewhere with a `\r` at the end of each line,
  and older programs on Windows showed those of others in a single line. Neither the protocol
  nor the other platforms change, and `rclinc push` still sends exactly what it gets.
- **A text that comes back from the clipboard of Windows as we have written it is still the
  original text**, not one with other line breaks. Otherwise a text from another device that
  contains `\r\n` would pass for a new copy and be sent again. The sequence number tells our own
  write from others. If something puts the same content there once more, which changes the
  number, the content is compared. Only another text ends this.

## Phase 5

- **The types of the control channel need neither a runtime nor the operating system.** The
  feature `connection` of `rclinc-client` adds what does. So `rclinc-ui-model` can use the
  same types without depending on tokio (D55).
- **Both sides of the control channel first send `rclinc` and a number of two bytes.** A daemon
  from before that takes it for the length of a request, finds it too large and hangs up,
  which the client then reports as a daemon that is too old. The message says which side to
  update. The version goes up with every change of a request or an answer, because postcard
  does not describe itself.
- **A daemon that speaks another version counts as running** where the program only wants to
  know that, for example before it sets up the service.
- **What changed is found by comparing the state after every step of the daemon**, not by
  announcing it wherever it may change, so nothing can be forgotten. This only happens while
  somebody is subscribed, and then also once a second, because the state of the clipboard and
  the path of a connection change without any step.
- **The time a message takes to a device and back is no change.** It is different every time.
- **At most 8 subscribers, and 64 announcements waiting for each.** One graphical interface
  needs one. Whoever is cut off subscribes again and asks for the state.
- **An announcement has five bytes: a length and the number of the topic.** There is no field
  that could carry a text by mistake.
- **The part of a test in `cli.rs` that plays a daemon exchanges versions now.** It reads and
  writes the control channel itself. What the test expects has not changed.
- **`rclinc-gui` is a workspace of its own**, with its own `Cargo.lock`. `scripts/check.sh` and
  the CI use `--workspace`, which would build every member no matter what `default-members`
  says, and then the command line would need graphics libraries after all (D56).
- **The page asks for the next view and gets an answer as soon as there is one.** The
  alternative is Tauri's event system, but then the page would be allowed to call functions
  of Tauri. Now it can call our own commands and nothing else (S22). After 20 seconds it
  gets an answer without a view and asks again, so no request stays open for long.
- **Only one interface for each data directory is ensured with a locked file and a second
  control channel** in `gui/` below the data directory. Tauri's plugin knows only one
  interface for each application, and on Linux it needs D-Bus.
- **The window never opens developer tools**, not even in a debug build.
- **On Windows, `build.rs` adds the manifest to everything it links.** Tauri only adds it to the
  program, and without it the tests do not start.
- **The self-test runs with `HOME` and similar variables pointing to a temporary directory**,
  so the web view leaves nothing in that of the user, and everything it writes can be
  searched for the marker (S21).
- **The model describes pages with a few kinds of blocks**, such as a sentence, a button, or
  something that went wrong with its three parts. The page of the web view draws blocks and
  knows nothing about devices or codes, so all decisions can be tested without a window.
- **Only `Line` can carry text into a view, and making one replaces control characters.** So
  S19 holds for every text, not only where somebody thought of it.
- **What the user presses goes back to the model as the action that came with the button.**
  The page never looks into it. An action that needs a second yes only works while its
  question is on the page.
- **`gui.hide_previews` keeps the interface from even asking for the texts.** Only "Show" gets
  them, and only one text is kept, until the user goes elsewhere.
- **"In the same network" is said for private addresses, "over the internet" for public ones of
  IPv4, and neither for public ones of IPv6**, which look the same in both cases.
- **The names of two devices with the same name are shown with the beginning of the id.**
- **Events have a kind and a number besides their English text**, because the interface has
  words of its own for them in two languages, and has to know which ones are new.
- **`Request::JoinProblem` tells programs why joining failed.** The text of the answer stays as
  it is for the command line, and nobody has to search in it.
- **The limit of five notifications a minute is in `rclinc-core` now**, so the daemon and the
  interface use the same one.
- **`toml_edit` changes single settings.** It keeps comments and everything it does not know.
- **"Only use the local network" writes `discovery.dns = false` and `relay.mode =
  "disabled"`.** Turning it off brings back `custom` if relays are listed, otherwise
  `default`.
- **Closing the window for the first time is explained in the window**, not with a
  notification, because those may be turned off or not work at all.
- **The daemon knows the part `[gui]` of `config.toml` but only checks it.** Otherwise it would
  refuse to start with a file that the interface has written.
- **The interface runs the `rclinc` next to it** for everything about the service, for the check
  and for starting over, instead of linking the daemon. So the command line and the interface
  do the same, and what an administrator reads about one is true for the other.
- **`service restart` and `service status --json` are new**, because the interface has to do and
  know that. `service restart` also starts a service that is not running.
- **A background service that the interface has started is asked to end when the interface
  does**, whether by its menu or because the system ends it. If the interface crashes, the
  background service goes on, and the next interface uses it like any other.
- **One switch for the background service and the interface.** Starting at login sets up the
  service and lets the interface open without its window, because without the interface
  nobody would see the icon. The crate behind Tauri's plugin does the second part. The
  plugin itself would add commands for the page (S22).
- **A service of another copy of rclinc is only replaced after a question.** The interface uses
  it, the switch is not there, and "Check" says which copy is running. The owner asked on
  2026-12-27 for a way to use the version in this app instead: if the other copy is too old,
  neither restarting it nor the computer helps. The question says what happens. It runs
  `service install --replace`, so key, settings and devices stay. An app in a disk image or an
  AppImage says why it cannot do that.
- **What starts at login decides about the advice, not the running daemon**, which may be too old
  to say anything. Settings that cannot be read count as another copy, because rclinc can read
  those it has written.
- **A daemon without a version of the control channel is stopped with the request of its own
  time**, five bytes that were the same in all those versions. On Windows nothing else would
  stop it.
- **No start at login from an AppImage, a disk image or a place from which macOS runs apps that
  were never moved.** The path is another one each time, so the service would point to
  nothing.
- **On Windows, ending a subscription throws away what the client has not read.** The crate for
  pipes would wait for the client, in one thread for all connections, so one client that
  never reads would keep all others open. A client that is cut off asks for the state anyway.
- **The page keeps the elements that are still right.** It compares blocks as text and only
  makes new ones where something has changed, so a list that is updated takes away neither
  the focus nor what somebody is typing. This is all it remembers.
- **The self-test compares all text in the order of the page**, including names for assistive
  technology, whether switches are on, and which action belongs to each button.
- **Entries in the menu of the icon carry their action in their name.** The menu may change
  while it is open, and then a number would mean something else.
- **Quitting never ends a background service that the system runs.** It asks first and says what
  goes on running.
- **The interface shows notifications with the crate behind Tauri's plugin**, because the plugin
  hides whether it has worked, and then the daemon could not take over (D59). On Linux it
  asks the desktop whether it understands markup, like the daemon does.
- **If the icon cannot be created, the interface goes on without one.** Starting rclinc again
  opens the window of the running one, and quitting is also in the settings.
- **The installers are made by the bundler of Tauri, with settings in
  `crates/rclinc-gui/bundle/`** that only `scripts/package-gui.sh` uses. They name programs
  that have to be built before, and without them a plain `cargo build` would fail.
- **The Linux packages are built on Ubuntu 22.04**, the oldest system with the web view that
  Tauri needs. Programs that are built on a newer one do not start on older ones.
- **The Debian package contains the GNOME extension**, in the directory for all users. It still
  has to be turned on by hand.
- **Without a certificate, apps for macOS get a signature that proves nothing (ad hoc).** Apple
  silicon refuses to run programs without any. macOS still warns, like without one.
- **The Windows installer is for one user and needs no administrator.** It stops the background
  service before it replaces the programs, and removing rclinc removes the service. Keys,
  settings and history stay.
- **Only a release can use the certificates.** A push to a branch builds the same installers
  without them.
- **`rclinc service stop` is new.** The installer needs it, and until now there was only
  `restart` and `uninstall`.
- **Relays of one's own wait in `gui.own_relays`** while "Only use the local network" is on. The
  daemon refuses a list of relays that is not used, which protects people who edit the file.
- **An update on Windows keeps starting at login.** The installer of Tauri suggests to run the
  uninstaller of the old version first. That one then leaves a note in the registry, and the
  installer brings back what it says. A service that belongs to an `rclinc` in another
  directory is not touched.
- **`scripts/version.sh` fails if the interface has another version** than the other crates. It is
  a workspace of its own and cannot inherit it.
- **The window is always light.** The owner decided this on 2026-12-27, instead of following the
  system. The language still follows it, and can be changed in the settings.
- **On a new computer, nothing starts before the user has left the first page.** It explains what
  the system may ask, and the firewall of Windows asks as soon as the background service
  listens. This was seen in a virtual machine.
- **`rclinc-gui --quit` ends the one that is open.** The installer for Windows uses it before an
  update. The check that Tauri has for this fails on Windows on ARM, where the system itself
  keeps programs for x64 open while they run.
- **"Delete the application data" in the uninstaller for Windows also deletes the keys.** Tauri
  shows this choice and only knows the directory of the web view. It is off by default.
- **On macOS, packing is tried up to three times.** Once, the CI could not eject the temporary
  disk image ("Resource busy"), although Tauri tries three times itself. Building is a step of
  its own, so that nothing is compiled again.
- **The commit is part of what `--version`, `doctor` and the settings show.** Before a release,
  all builds are 0.1.0. A build script asks git; without git or outside of the own repository
  the commit is `unknown`, and nothing fails. Changes that are not committed are not
  noticed, because then the build would have to ask every time. The first three lines of
  `rclinc --version` stay as they were. Two tests compared the whole output of `--version` and
  a line of `doctor`, and expect the commit as well now.
- **Two builds of the same version from different commits count as different** in `doctor` and
  in "Check". That is how one finds out that an update has not taken effect.
- **Tags of candidates are `v<version>-rc.<number>`** and become pre-releases on GitHub. The
  programs and files keep the plain version, because the installer for Windows only knows
  numbers and the final build should be the one that was tried. The commit tells them apart.
- **`scripts/publish.sh` creates the release**, not lines in the workflow, so that a test can run
  it with a stand-in for `gh`. It refuses to run outside of the CI.
- **"Check" has a third sentence about being found from other networks.** Shortly after the
  start, the daemon does not know yet whether it reaches the public servers, and neither "can be
  found" nor "is turned off" would be true.

## Release 0.1.0

- **A computer in use gets to other devices by a reset and then joining, not by merging two
  groups.** A group is the history of who let whom in, and each history starts with its own
  founder. Merging would need rules for two founders, for a device that one side has revoked,
  and for two logical clocks, and a change of the protocol. It would also give all devices of
  both sides access to each other after one code, although the user only wanted to move one.
  `reset` and `pair join` exist already and are tested; the interface only does one after
  the other.
- **The code is asked for before the reset**, so somebody who does not have one yet, or who
  mistypes it, has not lost anything.
- **After the reset, only `Unreachable` is tried again without asking**, for up to a minute. It
  always comes before the code is sent (S9), so the code is still good. After any other
  failure the page says that the old devices are left, and why connecting failed.
- **The Return key does not confirm the move.** It cannot be undone, so it needs its button.
- **The devices that stay behind are listed only if there are any**, and so is the hint that the
  other direction may be easier: without other devices it makes no difference.
- **The date in `CHANGELOG.md` is that of the last candidate**, not of the release, because
  both are built from the same commit.
- **`ci.yml` runs for branches and pull requests, not for tags.** A tag is on a commit that the
  CI has checked, and both workflows would compete for the machines with macOS.

## Phase 6

- **The control channel has version 2**, because the reports got new fields. The interface and
  `rclinc` of another version say so instead of misreading them. `service stop` and `restart` know
  the request that ends a daemon of version 1, so an update does not get stuck.
- **"Another version" is the answer 0x178 to a connection** (alert 120 of TLS, "no application
  protocol", RFC 9001 8.1). Nothing else means that nobody speaks our protocol, and an rclinc of
  the same version offers it from its first moment on. All other failures stay "offline".
- **That answer comes before the proof of who gives it.** With an address set by hand, it may be
  another program, so `doctor` and the interface also say so. Before, this case was reported
  as "another device answers at the address".
- **A greeting with the version 0 is still a violation.** No version of rclinc ever sent it, so
  "newer" would be a guess.
- **One event for each device whose version does not fit**, not one for each attempt to connect.
  The device keeps the mark while it is switched off, and loses it with the first greeting that
  this version understands. A restart of the daemon forgets it until the next attempt.
- **While pairing, another version is still reported as a wrong device.** The protocol for pairing
  has not changed, so there is nothing to tell apart yet.
- **The download page is opened by the program that each system has for it** (`open`, `xdg-open`,
  `start`), with a fixed address. The page of the interface only says "download" and cannot name
  an address.
- **Asking for the newest version is a crate of its own**, `rclinc-update`. The interface and
  `rclinc check-update` use it, the daemon does not (D73), and a test looks at the sources for that.
  Without its feature `request` it only knows how to compare versions, which is all that the
  model of the interface needs.
- **`reqwest` with `rustls` and `ring`**, because iroh brings the same. The certificates are checked
  by the system. `rustls` calls the way to `ring` deprecated since it has no post-quantum
  algorithms; the question and the answer are public, and the alternative needs a compiler for C
  and is not in our lock file.
- **The request has three headers**: `host`, `accept: */*` and `user-agent: rclinc/<version>`. GitHub
  demands the last one and only recommends those for the format and the version of its API.
- **A redirection is only followed on the same server**, up to three times. GitHub uses that when a
  repository gets another name.
- **Not more than 1 MiB of an answer is read, and not longer than 15 seconds.**
- **A tag that is no usual version number counts as "nothing new"**, not as a mistake. A 404 counts
  as "no released version", because GitHub leaves out pre-releases there.
- **The time of a request is written down before it is sent.** So an interface that is started
  again and again does not ask again and again, and a failure also waits for the next day.
- **If the settings cannot be read, nothing is asked automatically**, because the user may have
  turned it off.
- **A new version is not told by a notification to somebody who has just pressed the button.**
- **`gui.check_updates` is only in the file while it is `false`.** 0.1.0 does not start with a name
  that it does not know, which was tried with a real one.
- **Two interfaces compare their whole version, with the commit.** Whoever opens another build
  wants that one. The question is a new first byte, which 0.1.0 takes for "show the window" and
  answers without a version, so that one is asked to end as well.
- **If the first interface does not end, the second one explains that and ends.** It takes a
  directory of its own for the web view, since the usual one is in use.
- **The part of a self-test with two programs has a hidden option, `--pretend`.** It only works
  together with `--self-test`, which needs `--data-dir`.
- **"Clear all" is above the list, not below it**, because the list can be long.
- **A self-test keeps its page awake.** macOS stops a page that is covered by other windows until it
  can be seen again. That is fine for the interface, but one self-test in about a hundred never
  ended.
- **The test of the doctor contains the program.** Its executable starts itself again as `rclinc`, so
  that both sides are the same build whatever happens in the repository meanwhile.
- **The formula is also tried with the source code of the commit.** There is no tag for it yet, so
  otherwise nobody would know whether it works at all. It is a job of its own and does not say
  that the released version works.
- **Whether there is a version to install is looked up on Linux.** So a missing tag costs no machine
  with macOS, and GitHub shows the job with the released version as skipped, not as passed.
- **`scripts/check-site.py` only knows the elements and attributes that the site uses.** A list of
  what is allowed cannot overlook a new way to load something. A rule in the pages also tells the
  browser to load nothing from elsewhere.
- **The site only links to the project on GitHub**, and has no address of its own anywhere, since
  nobody has published it yet.
- **What the engine sends is dropped if it has not heard of the current connection yet.** The network
  counts the connections that the consumer of its events does not know. Numbers in every event and
  command would do the same with a wider interface.
- **`scripts/interop.sh` stays strict about "unexpected message",** although 0.1.0 can still cause it
  when both sides connect at the same moment. An exception could hide the same mistake in the new
  version. It was seen once in eight runs on CI, caused by the new version before it was corrected, and
  never in 161 runs of the same program on the development machine.
- **This repository is its own Homebrew tap** (the owner's wish: no second repository). The formula is
  in `Formula/`, one of the places where Homebrew looks. People name the address once, in `brew tap`.
  In return, a release has one step less, and there is only one copy of the formula.

## Phase 7

- **The version is chosen by the side that accepts a connection.** That is how iroh handles several
  protocols, so its list has the second version first. The specification expected the list of the
  dialing side to decide.
- **The engine decides which images are here and which to fetch, but never looks into one.** It keeps
  the bytes, because they have to go with their item at once. Whether they are a valid image is found
  out by the daemon, which has a library for that.
- **At most two images are fetched at a time**: one that the user has chosen, and the newest item. A
  newer one takes the place of the older one. So a device never needs room for more than that beside
  its store, however many images others announce.
- **Fingerprints are only used in the daemon.** A copied image that looks like one on this device
  becomes that one before the engine hears of it. For the engine, it is an ordinary repetition.
- **A written image stays known until something else is in the clipboard.** Reports about it are
  ignored until then, however many come. A text is only recognised once, because its bytes stay the
  same and a repetition does no harm.
- **`flate2` stays at 1.1.11.** 1.2.0 lists new dependencies that rclinc would not use, but that would
  be in the list of what the program is made of. The graphical interface has the same version.
- **A backend does not report an image that it wrote itself**, unlike a text. It knows its own write by
  the change count (macOS) or the sequence number (Windows). If a system converts the image later and
  counts that as a change, the fingerprint in the daemon is what catches it.
- **On Windows, the bitmap that a program copied is read before the one that Windows makes from it.**
  The specification always puts `CF_DIBV5` before `CF_DIB`. Windows makes either from the other, and
  lists what it makes last, so the order of the list tells which one is real.
- **Images are converted while the clipboard is closed.** On Windows, nobody else can use it while it is
  open. In return, an uncompressed bitmap is in memory for as long as the conversion takes; for the
  largest image that is 200 MB.
- **On macOS, the size of an image is only known after the system has handed it over.** There is no
  function that tells the length first. It is checked before rclinc makes a copy or unpacks anything.
- **Images on the clipboard are an option of the backends**, `BackendOptions::images`. Without it, they
  do not even look at images.
- **On Linux, rclinc offers and reads images itself on X11**, because `arboard` cannot send a large one
  in pieces (INCR) and only knows images as unpacked pixels. On other Wayland desktops,
  `wl-clipboard-rs` does all that is needed.
- **On X11 and Wayland, our own image is known by its owner**: the window that offers it on X11, and on
  Wayland a format with the number of this process in its name, which is offered next to the image.
- **Files on Linux are known by three formats that file managers add**
  (`x-special/gnome-copied-files`, `x-special/mate-copied-files`, `application/x-kde-cutselection`).
  `text/uri-list` alone only keeps an image from being shared, not a text, because some programs also
  offer it for a link.
- **The extension reads images with `Meta.Selection.transfer_async`**, not with
  `St.Clipboard.get_content` as specified. The first takes a limit, so that an image of any size
  cannot fill the memory of GNOME Shell. It asks for one byte more than allowed, to tell what is too
  large. Writing uses `St.Clipboard.set_content`.
- **An image passes over D-Bus as an ordinary argument.** 16 MiB fit into a message (128 MiB) and into
  an array (64 MiB), so no file is needed.
- **The extension knows its own image because GNOME reports the change while `set_content` runs.** The
  daemon compares the fingerprint as well.
- **The extension waits a moment after the program with the clipboard has ended.** GNOME then puts back
  what it had kept of it, which is no new copy. A copy by another program in that moment still counts.
- **An older extension is no failure.** Texts go on, the state is `degraded`, and the page "Check",
  `status` and `doctor` say to log out and in again. The daemon only calls methods for images if the
  annotation says version 2, and the extension only sends images to a daemon that has asked for them.
- **The control channel has version 3.** The number of the request that ends a daemon stayed the same in
  0.1.0 and 0.1.1, so both can still be replaced by a newer one.
- **The version in the greeting is the bare number**, without the commit, because the protocol allows
  neither spaces nor more than 32 characters.
- **`rclinc copy` waits for an image that is on another device**, and fails if nobody can send it. It
  said "copied" before, although there was nothing to paste.
- **A thumbnail is made when somebody asks for it, and the daemon does not keep it.** So one thing less
  stays in its memory.
- **The page draws thumbnails on a canvas.** It gets the name of a picture with the content of the page,
  and asks the program for the bytes with a command of its own. The policy of the page therefore did not
  change at all: neither `data:` nor `blob:` is allowed. The program only hands out thumbnails that the
  page shows at that moment.
- **Thumbnails are asked for one after the other, and only while they can be seen**: the window is open,
  the page is "Recent", and nothing is hidden.
- **`sync.images` is only in the file while it is `false`.** 0.1 does not start with a name that it does
  not know, like with `gui.check_updates`.
- **The test with an old version is a Rust test that gets the path of the old program.** The released
  program has no simulated clipboard, and neither has the present one outside of tests, so a script alone
  cannot copy an image.
- **Images of 1 MiB and more are kept in memory that comes straight from the system.** On Linux, the
  allocator takes large blocks from areas of their own for each thread, once it has given one back for
  the first time, and only returns the end of such an area. With 20 images of 16 MiB in a row, up to two
  gaps of that size stayed behind, and more were possible with more threads. The CI found that, in one of
  two runs of the same program. The alternatives were an allocator of our own for the whole program, or a
  setting of the usual one, which needs `unsafe` or a variable in the environment.

## 0.2.1

- **GNOME Shell is asked over D-Bus, with the interfaces that its own tools use.**
  `org.gnome.Shell.Extensions` is what `gnome-extensions` calls, and `org.gnome.SessionManager.Logout(0)`
  is what `gnome-session-quit --logout` calls. So neither tool has to be installed, and no dependency was
  added. `0` is the kind with the question of the system; the two others are never used.
- **What is on the disk and what GNOME Shell runs are compared.** GNOME Shell looks for extensions once,
  when it starts, takes the copy of the user before those of packages, and loads the code of each only
  once (`extensionSystem.js`, `fileUtils.js`, versions 42.9, 46.0 and 48.0). On Wayland it cannot be
  restarted without ending the session (`runDialog.js`). So "log in again" is only right if the new
  copy would then be the first one.
- **rclinc removes the old copy itself, and not with `UninstallExtension`.** That function deletes
  whatever directory GNOME Shell has loaded, with everything in it, and ends the extension at once. rclinc
  removes what the user has been shown, file by file and only files that belong to the extension, and then
  the empty directory. The old one goes on running until the user logs out, so texts are still shared.
- **A copy is only removed if it is in the way.** It has to be in the home directory of the user without
  any link on the way, older than the one it hides, and contain nothing but files of our extension. All of
  this is checked again at the moment of removing.
- **Only turning on a single extension happens without a second question.** It changes nothing else, and
  the button says what it does. If all extensions are turned off, the others would run again as well, so
  the app asks.
- **The background service is restarted after turning on**, because it only looks for the extension while
  it starts. What it had noticed before is only in its memory, like after any other restart.
- **The model only looks at the extension on GNOME with Wayland**, which the environment tells, like for
  the choice of the backend. Its effects name neither a path nor an extension (S22).
- **The clipboards say when an image of ours has arrived.** Before, the daemon waited for a report of each
  image that it had written. Most clipboards never send one, so the copy of an older image was taken for
  it. Now it knows when its own image is there, and everything after that is a copy by the user. The
  fingerprint still keeps the present image from becoming a new entry (S28).
- **A text that the daemon writes is never taken for one that GNOME has put back.** Both are in the
  memory of GNOME Shell, which is how the extension recognised the latter. GNOME puts a text back while it
  still tells that the program has ended, so a call by the daemon always comes after that.
- **The tests let other programs run until the end.** When a program with X11 ends, Mutter 46 puts its
  text back, and that can replace what another program copies at about the same time. Then nobody can
  paste the new copy, with or without rclinc, so there is nothing that rclinc could report.
- **GNOME Shell is started six times in the test of an update.** Each start is a login of the same
  made-up user, whose home directory is temporary. The old extension is the released one of 0.1.1.

## Phase 8

- **The node is a crate of its own, `rclinc-node` (D86).** An app on Android cannot rely on running another
  program, so there the node runs inside the app. The daemon is the same node with a control channel. Two
  copies of the code that drives the engine would drift apart.
- **Whoever starts a node shares the lock of the data directory with it.** The daemon may only give it up
  after its socket is gone. Otherwise it could remove the socket of the next one.
- **Rules in `RCLINC_LOG` for `rclinc_daemon` also apply to `rclinc_node`,** unless there are some for that.
  `docs/VERIFY.md` and the notes of users name the daemon, and what it said then now comes from the node.
- **The app for phones belongs to the workspace of the graphical interface** and is a crate of its own. It needs
  Tauri, like that one (D56). The program for computers does not depend on it, so nobody needs the tools
  of Android for a computer.
- **What the two interfaces share is in `rclinc-shell`.** It connects the model with a node and a page, and
  knows neither Tauri nor the system.
- **Android 10 (API 29) is the oldest version.** Since then, an app in the background cannot read the
  clipboard, so all versions that can install this one have the same rules. The owner asked for Android 14.
- **Our part in Kotlin is in the app and not in a plugin of Tauri.** A plugin could be called by the page,
  and S22 allows nothing but our four commands. The node also has to run without any page.
- **`jni` 0.22 is the only new dependency in Rust**, and only on Android. Tauri and iroh use it already. Its
  macro checks the types of our functions, so that `unsafe` is still not needed in our code.
- **The process starts the node, and not the window.** Android may close the window and keep the process.
- **Nothing is created before the user has read the first page**, so there is no key of somebody who only
  looked at the app.
- **The self-tests are part of the app, but not of a release.** They are compiled only with
  `debug_assertions`, and Kotlin asks for them only if `BuildConfig.DEBUG` is set.
- **Gradle 9.9.2, the plugin for Android 9.5.2 and Kotlin 2.2.10 come from Tauri's template**, and so do
  `androidx.webkit` 1.14.0, `androidx.appcompat` 1.7.1, `androidx.activity` 1.10.1 and
  `androidx.lifecycle` 2.10.0. `com.google.android.material` was removed, because nothing uses it. JUnit
  4.13.2 is only for tests. The wrapper checks the hash of the Gradle it downloads.
- **On Android, a key in the Keystore encrypts the key of the device (S32).** AES in GCM mode, made for this app
  alone, in the chip for that if there is one. It does not need the user, because rclinc also has to work after
  a restart. The file begins with `rclinc-sealed-key-1`, and the format on computers has not changed.
- **A key that cannot be read any more is not replaced without asking.** The phone would be a stranger to the
  other devices, so the app says what has happened and offers to start over. If the Keystore only fails for the
  moment, it says that instead.
- **Kotlin tells the node about the network.** The part of iroh that notices a change does not exist for
  Android, and neither does the list of servers for names. Without it, a phone would go on asking the servers
  of its last network. A change ends all pauses between attempts and starts mDNS again, because that only
  listens in the networks present at its start.
- **The app hears multicasts only while it is in front.** The lock for that costs power, and two devices that
  know each other do not need it to stay connected.
- **Android asks about the local network only after the user has pressed "Allow"** on a page that gives the
  reason. Nobody has to agree, because devices also meet over the internet.
- **`FLAG_SECURE` also prevents screenshots that the user wants.** Hiding the page from the recent apps alone is
  only possible in newer versions, and other apps could still record the screen.
- `zeroize` 1.9 is used directly by the app now. The workspace has used it before.
- **A QR code of rclinc is a text and not a link (D89):** `RCLINC 1 <id> <code> <IP>+<port>...`, in the
  characters that need the least space. No other app offers to open it. A higher number than 1 means that the
  phone needs a newer version of rclinc, and the page says so.
- **It has at most three addresses,** first those of networks at home and in offices. Each one makes the picture
  harder to read. Without any, the devices can still find each other like those who type the code.
- **`Request::Accept` is a request of its own,** beside the one for a typed code. An address that somebody has
  typed is kept, and one that was scanned is not (S36). The protocol between devices has not changed: a
  computer with 0.1.1 cannot tell whether the phone has scanned or typed.
- **The page draws the squares one by one.** The policy of the page forbids pictures from texts (S20), and this
  needs neither those nor any code from elsewhere.
- **The page asks for the addresses when it has the code.** The digits are there at once, and the picture
  follows. If there is a problem with the addresses, the digits are enough.
- `qrcodegen` 1.8 draws the QR code. It has no dependencies.
- `rqrr` 0.12 reads them, only in the app for phones and in tests. Google's library needs the Play services
  (D92), and ZXing is a second large one in Java. `rqrr` runs on the Mac as well, so that tests cover it.
- `androidx.camera` 1.7.0 gives the picture of the camera. Without it, we would have to deal with the
  differences between cameras ourselves. The pictures stay in memory and only until the next one.
- **The setting for staying connected is off at first, and the app says what it costs.** With it, a service in the
  foreground keeps the process (D88). Its type is `connectedDevice`, which is for work with other devices over
  the network and has no limit in time. `dataSync` would end after six hours a day since Android 15.
- **The service only keeps the process.** The node runs in the process with or without it, so nothing has to be
  handed over, and ending the service cannot lose anything.
- **Android does not say whether an app in the background may write to the clipboard,** and it does not
  tell the app if it has ignored that. So the app marks what it writes, and looks for the mark when it is in front
  again. The mark is in the description of the clipboard, which can be read without the notice of Android that an
  app has pasted something. Once a phone has ignored it, a notification with a button takes over from then
  on. Another version of the system is tried again.
- **Whoever has just copied something and opens the app wants to send it.** What arrives during the first 15
  seconds does not replace something that was copied on the phone in the two minutes before. It is still in the
  recent copies.
- **A small window sends what other apps share, and the app itself does not open.** It says what has become of it
  for two seconds, or longer if there is something to explain. It is an entry of its own, because the main window
  is exported as well and should not take content from others.
- **The tile opens such a window too,** because Android only lets the app in front read the clipboard. This one
  is not exported: another app could otherwise make rclinc send the clipboard whenever it wants.
- **Nothing is read from the clipboard before the user asks for it.** The page only needs to know whether there
  is something and when it was copied, and Android tells that without reading.
- **The settings of phones are in `[mobile]` of `config.toml`.** Computers know the part and ignore it, like
  `[gui]` in phase 5, so that one check covers the whole file.
- **AndroidX brings a receiver for developers that other apps can reach, and the manifest removes it** (S35). The
  check looks at the manifest in the finished APK, because libraries add to it.
- **Images reach other apps through a provider of our own, from memory** (S37). Android has no other way to put an
  image into the clipboard. It is not exported: the system gives the app in which the user pastes the right to
  read that one address. The address is random, and there is only ever one image. It is gone when the system ends
  the process, and then pasting does nothing. Writing a file would avoid that and break S37.
- **A PNG file is sent as it is.** Everything else is decoded and encoded by Android, in memory, so there is no new
  library. Photos are turned as the camera was held.
- **A smaller copy has at most four million pixels.** So much fits into 16 MB even if nothing can be compressed,
  so one attempt is enough. Images with more than 24 million pixels are not even tried in full size: as a PNG
  they would be too large, and some phones do not have the memory.
- **The question about large images is in the small window,** also if the user has pressed the button in the app.
  There is one place for it, and it works without the app being open.
- **The box for remembering the answer is checked at first,** because whoever shares photos would be asked each
  time. The settings can change it.
- **`Input::SavesData` is new in the engine.** An image then waits in the history until the user wants it, which
  the second version of the protocol has been made for. Computers never send this input.
- **An image that is on its way is not stopped when the network changes.** What has arrived would be lost.
- **A second app plays the other apps in the emulator.** It is in `gen/android/tester`, and nobody gets it. Only
  another app can show that Android refuses it an address (S35) and that what it pastes is the same file.
- **The page is the same on phones, and only the style knows about fingers.** It asks the browser whether the
  pointer is a coarse one. Computers with a mouse look as before.
- **The self-test also looks for what is too wide,** on computers as well. No person has to look at hundreds of
  screens in six sizes for that.
- **The list of devices says "Phone" or "Tablet",** and nothing about computers, so it looks as before for
  everybody without a phone. The kind has been in the protocol since 0.2.0. `PeerReport` has a new field for it,
  which older programs ignore, and the output of `--json` has not changed.
- **Pictures for the documents come from a debug build with made-up content.** Only the window of that test may be
  photographed, and it never shows anything of the real node (S33).
- **The signed app is built by a job of its own, and never by Gradle with the key.** Gradle and the build scripts of
  all crates run before, without the key among their variables. Only `apksigner` gets to see it.
- **`scripts/check-apk.sh` decides what people may get,** in the build and again when publishing. It refuses what
  has no signature, the key for tests, a build for debugging, another version and another app.
- **A release without the app for Android is a normal one.** The owner has no key yet, and the computers should not
  have to wait for it. The run and the notes say so.
- **The release has the app for 64-bit ARM only.** The one for tests also contains the part for emulators, which makes
  it larger and is useless on phones.
- **`tauri.conf.json` of the app names the version.** Tauri takes the one of the crate for installers, but not for
  Android, where the app called itself 1.0. `scripts/version.sh` and `scripts/check-android.sh` check it.
