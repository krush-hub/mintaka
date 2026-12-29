# Zorya PowerToys Command Palette / PowerToys Run Extension (`zorya-ptrun`)

`zorya-ptrun` is a standalone, zero-dependency Rust helper that connects Windows launcher tools (PowerToys Command Palette, PowerToys Run, Flow Launcher, Raycast for Windows) to Zorya's [Local Authenticated API](../../docs/api.md).

## Building

```powershell
cargo build --release --manifest-path tools/powertoys-extension/Cargo.toml
```

## Prerequisites

1. Open **Zorya → Settings → Local automation API** and turn on **Enable local automation API**.
2. Zorya writes `%LOCALAPPDATA%\Zorya\api-token.json` containing the loopback port (`53320`) and a 256-bit Bearer token.

## Usage

### Querying Palette Items

```powershell
zorya-ptrun query ""
zorya-ptrun query "ring"
zorya-ptrun query "https://zorya.dev"
```

Outputs a JSON array of palette commands (`send-clipboard`, `ring`, `camera` `photo`/`scan`, `send-url`, `send-text`, plus recent timeline items).

### Invoking an Action

```powershell
zorya-ptrun invoke ring
zorya-ptrun invoke send-clipboard
zorya-ptrun invoke camera photo
zorya-ptrun invoke camera scan
zorya-ptrun invoke send-url "https://zorya.dev"
zorya-ptrun invoke send-text "Copied from PowerToys"
zorya-ptrun invoke send-file "C:\Users\Alice\Desktop\notes.pdf"
```
