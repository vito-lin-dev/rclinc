# State files of released versions

Written by the released programs themselves with
[`scripts/make-state-fixture.sh`](../../../../../scripts/make-state-fixture.sh), not by
the present code. `upgrade.rs` checks that they can still be read.

| Directory | Built from | Format |
| --- | --- | --- |
| `phase-1` | `35b8df2`, the first version (local tag `m11-report`) | 1 |
| `phase-2` | `48d7e39` (local tag `p8-report`) | 1 |
| `phase-3-early` | `cced261` (local tag `t5-copy`), only ever on a branch | 2 |
| `phase-3` | `cdf7c3c`, the head of `main` when phase 4 began | 3 |

Each is a group with two members and one revoked device after the history was cleared.
`peers` is what the old program printed, `revoked` the id of the revoked device.

**The files `test-key` are private keys made for these tests only.** No real device uses
them.
