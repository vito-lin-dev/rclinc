# Choosing from the history with a launcher

`rclinc pick` shows a menu in a terminal. If you would rather press a key and choose in a
window, connect rclinc to a launcher of your system. It takes two commands:

1. `rclinc history --json --show` prints the history, newest entry first, as described in
   [JSON.md](JSON.md).
2. `rclinc copy --hash <hash>` copies an entry again, with everything that applies to
   [`copy`](../README.md#commands), such as a pause.

Use the hash and not the number: the numbers change as soon as somebody copies something.

**The texts can come from other devices and contain anything.** Hand them to other
programs as arguments or on standard input. Never build a command or a script out of them,
and never let a shell read them again.

| Example | State |
| --- | --- |
| The filter for `jq` that all but the last use | Run on macOS with a text full of quotes, line breaks and control characters, and with an image |
| macOS, `osascript` | **Not run** |
| Linux, `rofi` and `fuzzel` | **Not run** |
| Windows, PowerShell | **Not run** |

## Common part for macOS and Linux

Save this as `rclinc-entries` in your `PATH` and make it executable. It prints one line for
each entry: the hash, a tab, and the beginning of the text with everything unusual replaced
by spaces, or the size of an image. The version for 0.1 stops at an image. It needs [jq](https://jqlang.org/), which recent versions of macOS include.

```bash
#!/bin/sh
rclinc history --json --show |
    jq -r '.entries[] | .hash + "\t" + (.text // "Image, \(.image.width) x \(.image.height)"
        | .[0:200] | gsub("[[:cntrl:]]+"; " "))'
```

## macOS

Run this script with the app Shortcuts ("Run Shell Script") and give the shortcut a key.
`choose from list` belongs to macOS. The lines reach the script as arguments, not as part
of its text. Programs started by Shortcuts may not know your `PATH`; then write the full
paths of `rclinc` and `rclinc-entries`.

```bash
#!/bin/bash
lines=()
while IFS= read -r line; do lines+=("$line"); done < <(rclinc-entries)
[ ${#lines[@]} -gt 0 ] || exit 0
choice=$(osascript \
    -e 'on run argv' \
    -e 'set choice to choose from list argv with prompt "Copy again:"' \
    -e 'if choice is false then return ""' \
    -e 'return item 1 of choice' \
    -e 'end run' -- "${lines[@]}")
[ -n "$choice" ] && rclinc copy --hash "${choice%%$'\t'*}"
```

## Linux

Give this script a key in the settings of your desktop. For Wayland, `fuzzel --dmenu` can
take the place of `rofi -dmenu -i`.

```bash
#!/bin/sh
choice=$(rclinc-entries | rofi -dmenu -i -p "Copy again")
[ -n "$choice" ] && rclinc copy --hash "$(printf '%s' "$choice" | cut -f 1)"
```

## Windows

`Out-GridView` belongs to Windows PowerShell. Save this as `rclinc-pick.ps1` and create a
shortcut with a key for `powershell -WindowStyle Hidden -File <path>`.

```powershell
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$history = rclinc history --json --show | ConvertFrom-Json
$choice = $history.entries |
    Select-Object hash, origin, length, text, @{n='image'; e={if ($_.image) {"$($_.image.width) x $($_.image.height)"}}} |
    Out-GridView -Title 'Copy again' -OutputMode Single
if ($choice) { rclinc copy --hash $choice.hash }
```
