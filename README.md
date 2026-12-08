<p align="center">
  <img src="assets/logo.svg" alt="otot: a tiny TOTP authenticator for your terminal" width="760">
</p>

<p align="center">
  <strong>Your authenticator codes, one keystroke away.</strong><br>
  No app, no cloud, no account. Just a folder of secrets and a single fast binary.
</p>

<p align="center">
  <a href="https://github.com/samjoch/otot"><img alt="Written in Rust" src="https://img.shields.io/badge/rust-stable-f74c00?logo=rust&logoColor=white"></a>
  <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/license-MIT-8b5cf6"></a>
  <a href="https://datatracker.ietf.org/doc/html/rfc6238"><img alt="RFC 6238" src="https://img.shields.io/badge/TOTP-RFC%206238-06b6d4"></a>
  <img alt="macOS and Linux" src="https://img.shields.io/badge/platform-macOS%20%7C%20Linux-30363d">
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#add-an-account">Add an account</a> ·
  <a href="#usage">Usage</a> ·
  <a href="#security">Security</a>
</p>

---

`otot` shows the time-based 2FA codes you would get from Google Authenticator, Authy or 1Password, straight in your terminal. Codes refresh live with a countdown, just like a phone app, and one key copies a code to your clipboard.

```
 › github-com-me       123 456  ██████░░░░ 18s
   vercel-com-me       987 654  ██████░░░░ 18s

  ✓ Copied 123 456 code for github-com-me
```

## Features

- **Live view** with a countdown bar that turns red in the last 5 seconds
- **Copy in one key**: pick an account with the arrow keys and press Enter, or press its number
- **Plain files**: one file per account, easy to back up, sync or script
- **Paste anything**: a base32 key or a full `otpauth://` URI
- **Script friendly**: `--code`, `--copy` and `--once` modes, plain output when piped
- **Tiny and fast**: a single binary, tested against the RFC 6238 vectors

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/samjoch/otot/main/install.sh | sh
```

This downloads the prebuilt binary for your system (macOS or Linux, Intel or ARM), checks its SHA-256 checksum and puts it in `~/.local/bin`. Set `OTOT_INSTALL_DIR` to install somewhere else, or `OTOT_VERSION=v0.1.0` to pin a version.

Binaries are also on the [releases page](https://github.com/samjoch/otot/releases). To build from source with Rust instead:

```sh
cargo install --git https://github.com/samjoch/otot
```

## Add an account

Each file in a folder is one account: the file name is the label, and the content is the secret.

```sh
mkdir -p ~/.otot && chmod 700 ~/.otot
echo 'JBSWY3DPEHPK3PXP' > ~/.otot/github-com-me
chmod 600 ~/.otot/*
```

The secret can be:
- the base32 key a site shows under "can't scan the QR code?" (spaces, dashes and lowercase are fine), or
- a full `otpauth://totp/...?secret=...` URI. Its `digits` and `period` settings are respected.

Files that aren't valid secrets and hidden files are ignored.

Tell `otot` where the folder is, for example in `~/.zshrc`:

```sh
export OTOT_DIR="$HOME/.otot"
```

## Usage

```sh
otot                # live view of all codes (refreshes every second)
otot github         # only accounts whose name contains "github"
otot -c github      # copy the first matching code to the clipboard and exit
otot --once         # print once and exit (also the default when piped)
otot -q vercel      # print only the code, e.g. 123456 (one line per match)
otot -d ~/secrets   # read from another folder (overrides $OTOT_DIR)
```

In the live view:

| Key | Action |
| --- | --- |
| `↑` `↓` or `k` `j` | Select an account |
| `Enter` or `c` | Copy the selected code |
| `1` to `9` | Copy that account's code directly |
| `q`, `Esc` or `Ctrl-C` | Quit |

Your terminal keeps `Cmd+C` for copying selected text, so `otot` can't use it; press `Enter` or `c` instead.

The clipboard is reached through `pbcopy` on macOS and `wl-copy`, `xclip` or `xsel` on Linux. If none of them is available, `otot` falls back to the OSC 52 terminal escape, which also works over SSH in most modern terminals.

The folder is taken from `-d`, then `$OTOT_DIR`, and then the current directory.

## Security

Secrets are stored unencrypted, so anyone who can read the folder can generate your codes. Keep the folder `chmod 700`, keep it out of backups you don't trust, and never commit it to git.

## Development

```sh
cargo test   # includes the RFC 6238 test vectors
```

## Releasing

Push a version tag and GitHub Actions builds and uploads the binaries:

```sh
git tag v0.1.0 && git push origin v0.1.0
```

## License

[MIT](LICENSE)
