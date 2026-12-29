# Zorya on a Server

A computer without a screen, like a home server, a NAS or a Raspberry Pi, can join Zorya with `zorya daemon`. It stays online, takes files your phone and PCs send it, can keep the text they send, and rings when you ring it. Your phone and PCs show it as a server and offer only what it does.

## What you need

- Linux (x86_64 or ARM64). It also runs on Windows and macOS in a terminal.
- The `zorya` command:
  - From the `.deb` or `.rpm` package: it's installed as `/usr/bin/zorya`, with the systemd units below.
  - On a server without the desktop app, the CLI archive from the [releases page](https://github.com/krush-hub/zorya/releases): `Zorya-<version>-linux-x86_64-cli.tar.xz` or `…-linux-aarch64-cli.tar.xz`. Unpack it and put `zorya` somewhere on your `PATH`, such as `/usr/local/bin`. It needs no Qt or desktop libraries.
- Zorya 0.1.7 or later on your phone and PCs to see it as a server. Older apps show it as a PC that needs updating, and offer things it can't do; update them to see it as it is.

## Start it and pair

1. Run `zorya daemon`. It says its name and where received files go, and keeps running until you press Ctrl+C.
2. In another terminal, run `zorya pair`. It shows a QR code and a pairing link.
   - On your phone, scan the code in Zorya.
   - On a PC, open **Settings › Devices › Pair a new device**, choose **Pair nearby instead** and pick the server. When both show the same 6 digits, answer `y` in the terminal and click **Codes match** on the PC.
3. `zorya status` lists what's paired and whether it's connected.

Pairing only happens when you run `zorya pair`. The server never accepts a pairing by itself.

## Commands while it runs

While the daemon runs, these commands go through it and use its identity and paired devices:

| Command | What it does |
| :--- | :--- |
| `zorya status` | The server's name, ID, folders and paired devices |
| `zorya devices` | Only the paired devices |
| `zorya send <device> <files…>` | Sends files and waits until they've arrived |
| `zorya clip <device> "<text>"` | Puts text on a phone's or PC's clipboard |
| `zorya ring <device>` | Rings a phone or PC (`--off` stops it) |
| `zorya toggle <device> [switch] [on\|off]` | Shows or changes what a device may do here, such as `files` or `clipboard` |
| `zorya unpair <device>` | Unpairs a device |
| `zorya pair` | Pairs a new device |
| `zorya stop` | Stops the daemon |

`<device>` is a device's name or the start of its ID. Ctrl+C on `send` cancels the transfer, and on `pair` ends pairing. `zorya id` prints the server's ID and addresses, as it does without a daemon. Other commands, such as `mirror`, say that they don't go through the daemon yet. Stop the daemon to use them, or pass `--data-dir` to use another identity.

## Settings

The daemon reads `~/.config/zorya/node.toml`, or the file named by `--config` or `ZORYA_CONFIG`. Every key is optional, and a key it doesn't know stops it with that key's name. `zorya daemon --check` reads the file and prints the settings it gives. The packages and the CLI archive include a commented example, `node.toml.example`.

```toml
name = "Attic NAS"        # the name other devices show (default: the computer's name)
data_dir = "~/.local/share/Zorya/node"  # its identity and paired devices
port = 41641              # a fixed UDP port for a firewall rule (default 0: any)
lan = true                # find devices on this network
away = false              # reach devices away from home through relays

[files]
folder = "~/Zorya"   # where received files go

[clipboard]
receive = "off"           # "off", "file" or "command"
command = []              # with "command": the program and its arguments
```

`~` is your home folder. A relative path is read from the config file's folder. `--data-dir` (or `ZORYA_DATA_DIR`) overrides `data_dir`.

### Text sent to the server

A server has no clipboard of its own, so text is off by default and other devices don't offer to send it. To keep it:

- `receive = "file"` adds each text to `clipboard.txt` in the files folder, under a line with the time it came.
- `receive = "command"` runs `command` with the text on its input, for example `command = ["/usr/local/bin/keep-text", "--from", "zorya"]`. No shell reads it, so spaces in paths are fine. A command still running after a minute is stopped, and at most four run at once: text that comes while four are still running is refused.

Passwords sent from a password manager, and text the sender keeps out of clipboard history, are never written to the file or given to the command. A PC with **Sync clipboard** on sends its copies to the server by itself; turn off **Clipboard** for the server in that PC's **Settings › Clipboard** to stop that.

## What your phone and PCs show

The server appears among your PCs, with only what it does:

| On | What works with the server |
| :--- | :--- |
| A phone | Send files, send it text (when it takes text). From the server, `zorya ring` and `zorya clip` reach the phone |
| A PC | Send files, send clipboard, ring it |

Phones don't send the server their notifications. A phone with an older app, which takes the server for a PC, still sends them, and the server drops them without keeping any.

Everything else, like notifications, messages, mirroring, the webcam, unlocking and the PC's power actions, is hidden or shows **Not on a server**, since a server can't do it and nothing can be installed to change that. The usual switches still apply: turning off **Files** for the server on a phone or PC stops files both ways.

## Running it as a service

### For your own user (systemd)

```sh
systemctl --user enable --now zorya-node
loginctl enable-linger "$USER"   # keep it running while you're logged out
journalctl --user -u zorya-node
```

With the CLI archive, copy `systemd/user/zorya-node.service` to `~/.config/systemd/user/` first and change `ExecStart` if `zorya` isn't in `/usr/bin`.

### As a system service

The system unit runs it as a user of its own, with its identity and received files in `/var/lib/zorya` and its settings in `/etc/zorya/node.toml`:

```sh
sudo systemctl enable --now zorya-node
sudo zorya status --data-dir /var/lib/zorya
sudo zorya pair --data-dir /var/lib/zorya
```

Use `--data-dir /var/lib/zorya` only while the service runs. Otherwise the command would start a node of its own, and Zorya refuses that, since the folder belongs to the service's user. The service may only write to `/var/lib/zorya`. To save files somewhere else, set `files.folder` and allow the folder with `sudo systemctl edit zorya-node`:

```ini
[Service]
ReadWritePaths=/srv/inbox
```

### Windows and macOS

Run `zorya daemon` in a terminal. To start it when you log in, use Task Scheduler on Windows or a launchd agent on macOS; Zorya doesn't install either.

## Privacy and security

- Pairing and encryption are the same as between a phone and a PC.
- The server's identity key is kept in its data folder, readable only by the user it runs as (like an SSH host key). Anyone who can read that folder can act as the server. A new data folder is made private to that user, and a folder that belongs to another user is refused.
- Commands reach the daemon through a socket (on Windows a named pipe) that only its own user can open. On Windows a command also checks the pipe is the daemon's, run by the same user, before it sends anything. Nothing listens on the network for them.
- The log (stderr, or `journalctl`) says who connected and how many files arrived, never file names or texts.

## Limits

- No screen, sound or clipboard of its own: no mirroring, notifications, messages, calls or webcam.
- Only one daemon per data folder. While it runs, a command that doesn't go through it can't use its folder, and while such a command runs, the daemon can't start. The data folder must be on a filesystem with file locks.
- A Windows service and a container image aren't provided.
- Every pairing is between two devices; the server doesn't pass anything on from one device to another.
