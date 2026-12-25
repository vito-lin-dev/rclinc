# Progress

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
