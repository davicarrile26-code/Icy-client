<p align="center">
  <img src="launcher/assets/mark.svg" alt="Icy Client" width="120">
</p>

<h1 align="center">Icy Client</h1>

<p align="center">
  A Minecraft: Java Edition 1.8.9 PvP client and launcher, written in Rust.<br>
  <a href="https://github.com/davicarrile26-code/Icy-client">Source code</a> ·
  <a href="https://github.com/makoclient/makoclient">Upstream Mako project</a> ·
  <a href="LICENSE">GPL-3.0</a>
</p>

Icy Client is a customized fork based on the open-source [Mako Client](https://github.com/makoclient/makoclient). This repository keeps the upstream Rust game engine and Minecraft 1.8.9 focus while developing the Icy Client identity, launcher experience, and additional changes. The original project and its contributors remain credited; see the upstream repository and the license for provenance and terms.

## Features inherited from the Mako codebase

- **Minecraft 1.8.9 PvP:** its own Rust game engine; it is not a Forge or Fabric mod.
- **Microsoft accounts:** authenticate through Microsoft's device-code flow and verify Minecraft: Java Edition ownership.
- **Offline profiles:** use a local nickname for single-player and servers configured for offline-mode. Offline profiles cannot authenticate with online-mode servers.
- **Built-in mods:** HUD and PvP features such as keystrokes, CPS, FPS, armour and potion status, toggle sprint, freelook, zoom, crosshair settings, and themes.
- **Single-player:** an integrated world is included in the client.
- **Peakstone support:** Rust mods compiled to WebAssembly run in a sandbox with declared permissions.

This is an actively customized fork. Some inherited upstream capabilities, packaging paths, and internal crate names still use the Mako name; those internal identifiers are not all user-facing branding.

## Build from source

Use the Rust toolchain specified by `rust-toolchain.toml`. On Linux, the upstream build requires development packages for libxkbcommon, Wayland, ALSA, GTK 3, WebKitGTK 4.1, and OpenSSL.

Build the client and launcher in release mode:

```sh
cargo build --release -p mako-client -p mako-launcher
```

The launcher expects the `mako-client` executable beside it. Internal package and executable names are retained for compatibility while the product is branded Icy Client.

For development:

```sh
cargo build -p mako-client -p mako-launcher
cargo run -p mako-launcher
cargo run -p mako-client
```

See [CONTRIBUTING.md](CONTRIBUTING.md), [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), and the upstream [Mako repository](https://github.com/makoclient/makoclient) for further technical and licensing context.

## License and attribution

This project is distributed under [GPL-3.0](LICENSE). Icy Client is an independent fork and is not affiliated with Mojang or Microsoft. Minecraft is a trademark of Microsoft/Mojang.
