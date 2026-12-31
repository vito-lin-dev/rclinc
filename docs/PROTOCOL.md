# Protocols

What the code does today, for `rclinc/sync/1`, `rclinc/sync/2` and `rclinc/pair/1`. If this
document and the code disagree, the code is right and this is a bug. There is no
promise that later versions stay compatible; before 1.0, the second number of the version
changes with the protocols, see [CHANGELOG.md](../CHANGELOG.md).

The control channel between other programs and the daemon is not described here. It is
local, private to one user and can change with every version. Scripts use the output
described in [JSON.md](JSON.md).

## Transport

All protocols run over QUIC connections made by [iroh](https://www.iroh.computer/). Each
device has an ed25519 key. The public half is its **device id** and also its iroh
endpoint id. The TLS handshake of QUIC proves that the other side owns the key of its id
and encrypts everything after it, also when a relay passes on the packets.

The protocol is chosen by ALPN: `rclinc/sync/1`, `rclinc/sync/2` or `rclinc/pair/1`. Each
connection has one bidirectional stream, opened by the side that dialed.

### Frames

```text
+----------------------+------------------------+
| length, u32          | payload                |
| big-endian, 4 bytes  | `length` bytes         |
+----------------------+------------------------+
```

The payload is one message in the [postcard](https://postcard.jamesmunns.com/wire-format)
format:

- An enum starts with the number of its variant, counted from 0 in the order of the
  tables below. The fields follow in the order given, without names.
- `u16`, `u64` and lengths of lists and strings are varints. Strings are UTF-8.
- An optional value is the byte 0, or the byte 1 followed by the value.
- `[u8; 32]` is 32 bytes without a length.

The receiver checks the length before it allocates anything. The limit is 2 MiB for
sync and 512 bytes for pairing. A payload that does not decode, or that has bytes left
over, is refused.

### Common types

| Type | Fields |
| --- | --- |
| `DeviceId`, `ContentHash` | `[u8; 32]` |
| `DeviceName` | string, not empty, at most 64 bytes, without control characters |
| `LamportTs` | `counter: u64`, `device: DeviceId` |
| `Item` | `ts: LamportTs`, `origin: DeviceId`, `hash: ContentHash`, `text: string` |
| `Record` | `statement: Statement`, `signature`: 64 bytes, ed25519 |

`LamportTs` orders by `counter` first and by `device` second. It is at the same time the
unique id of an item. `hash` is the SHA-256 of the text.

| No. | `Statement` | Fields | Signed by |
| --- | --- | --- | --- |
| 0 | `Join` | `device: DeviceId`, `name: DeviceName`, `introducer: DeviceId`, `ts: LamportTs` | `introducer` |
| 1 | `Revoke` | `device: DeviceId`, `issuer: DeviceId`, `ts: LamportTs` | `issuer` |

The signature does not cover the postcard bytes but these, one after another:

1. `rclinc/membership/1` in ASCII
2. one byte: 0 for `Join`, 1 for `Revoke`
3. `device`, 32 bytes
4. the signer, 32 bytes
5. `ts.counter`, 8 bytes, big-endian
6. `ts.device`, 32 bytes
7. for `Join`, the bytes of `name`

## Rules both sides follow

**Members.** The records form a set that only grows. The founder of a group signs a
`Join` for itself, the genesis record. A join counts if its introducer has a join that
counts, back to the genesis. A revocation counts if its issuer has a join that counts.
Members are all devices with a join that counts and without a revocation that counts.
Revoking a device later does not undo the records it signed before. A record with a wrong
signature, or whose `ts.device` is not the signer, is dropped alone. A set with two
genesis records or more than 1024 records is refused as a whole.

**History.** Every device computes its history from the items it knows: drop those whose
origin is not a member, drop those at or below the clear mark, keep only the newest for
each hash, keep the 10 newest. The result does not depend on the order of arrival.

Devices that are connected with `rclinc/sync/2` and synchronise images end up with the same
history. A device that only knows `rclinc/sync/1` never hears of images, so its history consists of
texts only, and may reach further back. This is meant to be so.

**Clock.** The clock is a `u64`. Each event of its own raises it by one, and each counter
received raises it to at least that value. Any value is accepted. At `u64::MAX` the
device cannot create anything any more.

**Order of saving.** Clock, clear mark and records are written to disk before the
messages that depend on them are sent. Items are never written to disk.

## `rclinc/sync/1`

### Who may connect

Both sides check the id of the other one twice: right after the handshake, and again
before the stream is used. Only current members pass. No message is exchanged with
anybody else; the connection is closed with code 1.

A device that is joining a group has no member list yet. It dials the member that the
user named and accepts nobody.

### Messages

| No. | Message | Fields | When |
| --- | --- | --- | --- |
| 0 | `Hello` | see below | first message of each side, and again after a revocation |
| 1 | `MembershipRecords` | list of `Record`, at most 1024 | always the complete set |
| 2 | `HistoryItems` | list of `Item`, at most 10 | items the receiver does not have |
| 3 | `ItemPush` | `Item` | a new item |
| 4 | `ClearHistory` | `up_to: LamportTs` | everything at or below it is cleared |
| 5 | `Bye` | `reason` | before closing |

`Hello`:

| Field | Type | Meaning |
| --- | --- | --- |
| `version` | `u16` | 1. Any other value is a violation of the protocol |
| `name` | `DeviceName` | Name of the sender. Not used at the moment: names come from the records |
| `counter` | `u64` | Its clock |
| `cleared_up_to` | optional `LamportTs` | Its clear mark |
| `history` | list of `LamportTs`, at most 10 | The items it has |
| `membership` | `[u8; 32]` | Digest of its records |

The digest is the SHA-256 over the hashes of all records in a fixed order: joins before
revocations, then by the fields in the order of the table, last by signature. The hash of
a record is the SHA-256 of its signature followed by the signed bytes.

Reasons of `Bye`: 0 `Shutdown`, 1 `NotMember`, 2 `SenderRevoked`, 3 `Duplicate`,
4 `ProtocolError`. `Duplicate` is never sent; see [below](#duplicate-connections).

### Opening

```text
        A                                      B
        | -------------- Hello ------------->  |
        | <------------- Hello --------------  |
        |                                      |
        |   only if the two digests differ:    |
        | -------- MembershipRecords ------->  |
        | <------- MembershipRecords --------  |
        |                                      |
        | ----- HistoryItems, if any ------->  |
        | <---- HistoryItems, if any --------  |
        |                                      |
        | <==== ItemPush, ClearHistory, ====>  |
        |       MembershipRecords, Hello       |
```

1. Both send `Hello` at once, without waiting for the other.
2. Each side compares the digest in the other's `Hello` with the one in **its own
   `Hello`**, not with its current records, which may have changed in between. So both
   come to the same result. If the digests differ, both send their records and wait for
   those of the other.
3. After merging the records, a side that finds that the other one is not a member says
   `Bye` and closes. History is only exchanged after this point, so a device that has just
   been revoked gets nothing.
4. Each side takes the higher of the two clear marks. If records or its clear mark have
   changed since its `Hello`, it sends them again.
5. Each side sends the items whose timestamps are missing in the other's `Hello`, in as
   many `HistoryItems` as are needed to stay below the frame limit.

A joining device takes over the records it receives if they contain exactly one genesis
record and both itself and the member it dialed are members. Otherwise it stays without a
group and closes.

A message that does not fit the state is a violation: the receiver reports it, sends `Bye`
with `ProtocolError` and closes. A frame that is too large or does not decode is reported
as well and ends the connection at once with code 3, without a `Bye`.

### Receiving items

An item is dropped, alone and with an event, if the text is larger than 1 MiB, the hash
does not match, `origin` differs from `ts.device`, or `origin` is not a member. All others
are merged into the history.

If the newest entry changed to one that is newer than any before, and it comes from
another device, its text goes to the clipboard. An older entry that moves up because
others were cleared or revoked does not. While paused or `send-only`, nothing is written
to the clipboard; everything else stays the same.

### Forwarding

Not every pair of members has to be connected, so members pass on what they learn:

- **only if it changed something here:** an item that is new in the history after merging,
  a higher clear mark, a record that was not known;
- to all connections that have finished the opening, **except the one it came from**;
- in the same way whether it came by `ItemPush` or `HistoryItems`. It is passed on as
  `ItemPush`.

What arrives a second time changes nothing and stops there. With N members that are all
connected with each other, one copied text causes at most (N - 1)² `ItemPush` messages:
N - 1 from the origin, at most N - 2 from each of the others.

Records are sent before the items that depend on them, so an item of a new member does not
arrive before the record that makes it one.

Pausing and `sync.direction` do not influence forwarding, records or clearing. They only
decide whether a text copied here becomes an item and whether an item is written to the
clipboard here.

### After a revocation

A device that learns of a revocation

1. sends all records to its connections that have finished the opening, except the one the
   news came from. The revoked device gets them too, so that it learns about it;
2. says `Bye` to devices that are no longer members, with `NotMember`, and closes. A device
   that finds itself revoked does so with everybody, with `SenderRevoked`;
3. removes the items of the revoked device from its history;
4. sends a new `Hello` on the remaining connections.

The last step is needed because the removed items may have pushed out older ones here but
not elsewhere. Whoever receives a `Hello` after the opening answers with the items missing
in it, and nothing else. Connections still in the opening get this `Hello` at its end.

### Duplicate connections

Both sides may dial, so two connections can exist between the same devices. Both ends
decide with the same function, without talking about it:

- If they were dialed **from different sides** and the older one is at most 15 seconds old,
  the one dialed by the smaller device id stays.
- Otherwise the new one stays. A device only dials while it has no connection, so the other
  side has lost the old one.

The losing connection is closed with code 2, without a `Bye`. The dialer of a connection
closed this way tries again after one second if there is no connection by then.

Nothing that was meant for the losing connection may go to the other one, where it could arrive
before the `Hello`. Until 0.1.0, this could happen. The other side then closes the connection
because of an unexpected message, and both connect again after a second.

### Closing and dialing again

| Code | Meaning |
| --- | --- |
| 0 | Regular end |
| 1 | The other side is not a member |
| 2 | Another connection is kept, or the queue described below was full |
| 3 | A frame that is too large or does not decode, or no stream within 10 seconds |

After `Bye`, whose reason says more than the code, the sender waits up to two seconds for
the other side to close, so that the message is not lost.

While a member is not connected, it is dialed again and again, with pauses of 1, 2, 4 …
up to 60 seconds. One attempt may take 15 seconds. A connection that lasted for at least 5
seconds resets the pause. A connection whose queue of 64 outgoing messages is full is
given up and made anew.

If something else than the member answers at the address set for it, the next attempt waits
65 seconds and leaves the address out, and so does every second one after that.

Addresses set by hand and self-hosted relays are used for dialing only and never sent to
other members.

### Other versions

`rclinc/sync/1` and `rclinc/pair/1` have not changed since 0.1.0. What follows only happens inside
a program, from 0.1.1 on;
0.1.0 treats both cases as errors like any other.

- **The other side knows none of the versions that are offered.** TLS ends the attempt with the alert
  `no_application_protocol` (QUIC error 0x178) before the other side has shown its identity. The
  dialing side notes that this device probably uses another version. It cannot know: at an address
  that was set by hand, another program could answer the same.
- **The other side greets with a higher version in `Hello`.** It has proved its identity, so this is
  certain, and it is the newer one. The connection ends as with any other message that does not fit,
  with the same bytes.

The note is only kept in memory. It is shown to the user, and goes away as soon as an opening with
this device succeeds. After either case, the next attempt to connect waits 60 seconds.

## `rclinc/sync/2`

Since 0.2.0, and beside the first version, which has not changed. Everything said about
`rclinc/sync/1` is true here as well, except for what follows.

**Which version.** Whoever dials offers both. The side that accepts chooses the second if it knows
it, so two devices use the newest version that both know. A connection keeps its version to the
end. The rules about [duplicate connections](#duplicate-connections), closing and dialing again
are the same for both, also between two connections of different versions.

**Messages.** The numbers are the same. `Hello` has three more fields at its end:

| Field | Type | Meaning |
| --- | --- | --- |
| `version` | `u16` | 2 |
| … | | as in the first version |
| `capabilities` | `u64` | A set of bits. Bit 0: this device wants to hear of images. Others mean nothing and are ignored |
| `kind` | `u8` | 1 desktop, 2 phone, 3 tablet. Anything else is another kind of device. Only for showing |
| `app` | string | Version of the program, at most 32 visible ASCII characters, may be empty. Only for showing |

`Item` has `content` in place of `text`:

| No. | `content` | Fields |
| --- | --- | --- |
| 0 | `Text` | `text: string` |
| 1 | `Image` | `format`: 0 for PNG, `width: u32`, `height: u32`, `bytes: u32` |

An image does not travel with its item. `hash` is the SHA-256 of the image file, and `bytes` is its
length.

**Limits.** An item is dropped, alone and with an event, if its image is larger than 16 MiB, has a
side longer than 16384 pixels or more than 50 million pixels, or if one of the three numbers is 0.
These numbers belong to the protocol: with different ones, devices would have different histories.

**Who hears of images.** Only devices connected with this version whose `Hello` had bit 0. An item
with an image from somebody else is dropped by a device that did not ask for it. On a connection of
the first version, neither the items nor the timestamps of images are ever sent.

**Fetching an image.** Whoever wants the bytes opens another bidirectional stream on the same
connection, one for each image, and sends the 32 bytes of the hash. The answer:

| Bytes | Meaning |
| --- | --- |
| 1 | 0: the image follows. 1: the image is not here, and the stream ends |
| 4 | Length of the image, big-endian |
| length | The image |

- Either side may do that at any time after the main stream is open. There may be 4 streams at a
  time, with the main one, and at most 2 images are sent to one device at once. A third request
  waits.
- A device only answers with images that belong to an item in its history. It may have forgotten
  one: each keeps at most 64 MiB of them and drops the oldest first.
- The length has to be the one from the item. Whoever receives it checks that before it makes room
  for the image, then the hash, then the size in the header, and then unpacks the whole file to see
  whether it is valid. If anything is wrong, the image is dropped with an event, and the next device
  is asked. The connection stays.
- Nobody waits longer than 15 seconds for the next piece, or 10 minutes for the whole image.
- Messages go first: the main stream has a higher priority than images.
- Images above 2 MiB are not fetched through a relay unless the user asks for one. This is a choice
  of the receiving device, and so is what to fetch at all.

**Both versions in one group.** Texts, records, clear marks and revocations are the same in both and
pass from one kind of connection to the other. A device of the second version leaves out images, and
nothing else, when it talks to one of the first. That one may send an old text that the others have
pushed out with images: it is merged by the usual rules, and if that changes nothing, it is not
passed on. So nothing goes round in circles.

**Known limit.** Images do not pass through a device that only knows the first version. If two
devices are only connected through such a one, texts get across, but images do not.

## `rclinc/pair/1`

This is the only protocol open to strangers, and only while a pairing window is open.
`rclinc pair start` on a member, the **sponsor**, opens it for 5 minutes and shows a code of
six random digits. Everybody else is refused right after the handshake with close code 1,
and that costs nothing. One connection at a time can have the window.

### Messages

| No. | Message | Fields |
| --- | --- | --- |
| 0 | `Start` | `pake`: list of bytes |
| 1 | `Reply` | `pake`: list of bytes, `confirmation`: `[u8; 32]` |
| 2 | `Confirm` | `confirmation`: `[u8; 32]`, `name: DeviceName` |
| 3 | `Welcome` | |

### Order

```text
newcomer                              sponsor
   | ------------ Start -------------->  | takes the code away
   | <----------- Reply ---------------  | proves that it knows the code
   | ------------ Confirm ------------>  | adds the newcomer to the group
   | <----------- Welcome -------------  |
```

1. Both run SPAKE2 over Ed25519, with the six digits as password. The sponsor is side A,
   the newcomer is side B. The identities are `rclinc sponsor ` and `rclinc newcomer `, each
   followed by the 32 bytes of the device id **that the connection proved**. Somebody in the
   middle therefore ends up with two different keys.
2. With the first `Start`, the code is used up, whatever happens next. So nobody can guess
   twice. A connection that ends before that leaves the window open.
3. Each confirmation is an HMAC-SHA-256 with the SPAKE2 key over: `rclinc/pair/1 confirm
   sponsor ` or `rclinc/pair/1 confirm newcomer` (30 bytes each), the id of the sponsor, the
   id of the newcomer, the SPAKE2 message of the sponsor, that of the newcomer.
4. The newcomer checks the sponsor's confirmation first and sends its own only if it is
   right.
5. The sponsor signs the join record for the newcomer and then sends `Welcome`.
6. The newcomer closes the connection and joins over `rclinc/sync/1`, exactly as after
   `rclinc join`, or over `rclinc/sync/2`. The records travel there, not here.

| Code | Meaning |
| --- | --- |
| 0 | Paired |
| 1 | No window is open, or somebody else is using it |
| 2 | Pairing failed. If the newcomer closes with it instead of sending `Confirm`, the code was wrong |

The whole exchange may take 10 seconds. Without `--peer`, the newcomer tries every device it
finds through mDNS, for up to 30 seconds. It asks those that cannot be reached or have no open
window again every 3 seconds. It never sends a second `Start` after one that was not
answered with close code 1: otherwise a crowd of fake devices would get one guess each.

## Differences from the specifications

rclinc was built from three specifications that are not part of this repository. Where the
protocol differs from them:

| Specified | What the code does | Why |
| --- | --- | --- |
| `Hello` is sent once per connection | It is sent again after a revocation | Otherwise members keep different histories, see [above](#after-a-revocation) |
| Of duplicate connections, the one dialed by the smaller id always stays | Only within 15 seconds; later the new one wins | A device that crashed and came back would be refused until the old connection times out |
| `ItemPush` is sent for new local items | Members forward it as well | Added in the first version, given rules in the second |
| After opening, only `ItemPush`, `ClearHistory` and `MembershipRecords` | `Hello` too | As above |
| The missing history goes into one `HistoryItems` | As many as needed | Ten items of 1 MiB do not fit into a frame of 2 MiB |
| `Bye` announces every deliberate end | Not for duplicates and undecodable frames, which only have a close code | The close code is enough |
| After pairing, the sponsor sends the records to the newcomer | The newcomer fetches them over the sync protocol | One way to join instead of two |
| Changing the clear mark or the records during the opening is not mentioned | They are sent again at its end | Otherwise the change would be lost until the next connection |

The reasons in detail are in [DECISIONS.md](DECISIONS.md). The third specification
demanded that neither protocol changes, and neither did.
