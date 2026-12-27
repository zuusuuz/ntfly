# Ntfly

A native [ntfy](https://ntfy.sh) client for Linux: small, quick, and at home in the system tray. Not Electron.

**Status:** early. The background service works. The window, more ntfy features and packages come next.

## What works now

- Subscribes to topics on any number of ntfy servers, over WebSockets, and reconnects by itself, also after sleep
- Shows popups with markdown, emoji tags, priorities, links and buttons (`view` and `http` actions)
- Follows updates, clears and deletes of a message
- Fetches messages missed while offline, and sums them up when there are many
- Tray icon with unread counts, "mark as read" and a one-hour pause
- Password, access token, private certificate authority and client certificate support
- Local history

## Build and run

You need Rust 1.89 or newer and a C compiler.

```sh
cargo build --release
mkdir -p ~/.config/ntfly
cp config.example.toml ~/.config/ntfly/config.toml   # then edit it
./target/release/ntflyd check
./target/release/ntflyd
```

For a server with a login, set `auth` in the configuration file, then run `ntflyd login https://ntfy.example.com`.

If ntfy is behind a proxy, turn on the proxy's WebSocket support (in Nginx Proxy Manager: "Websockets Support" on the proxy host). Without it, many proxies hold messages back.

## Security

- Logins are stored in the desktop's keyring, never in a file, and are not sent over plain `http` to another computer unless the configuration allows it.
- Messages cannot open anything but `http`, `https` and `mailto` links, and HTML in them is shown as text.
- The request of an `http` button never carries a server's login or client certificate.
- Redirects from an ntfy server are refused.

## Layout

- `crates/ntfly-core`: messages, markdown, configuration and history. No desktop code.
- `crates/ntflyd`: the background service. It does not use Qt.

## Tests

```sh
cargo test
# Also run the service against a real ntfy server program:
NTFY_BIN=/path/to/ntfy dbus-run-session -- cargo test -- --include-ignored
```
