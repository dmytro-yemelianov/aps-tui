# 🌼 APS TUI

Terminal User Interface for Autodesk Platform Services.

Part of the [RAPS](https://rapscli.xyz) (rapeseed — **R**ust **A**utodesk **P**latform **S**ervices) ecosystem. A visual, keyboard-driven terminal application for interacting with APS APIs.

## Features

- **Authentication** - Test 2-legged auth, login with 3-legged OAuth
- **Buckets** - List, create, delete OSS buckets
- **Objects** - Browse objects in buckets, delete objects
- **Hubs** - Browse ACC/BIM 360 hubs and projects
- **Translation** - Coming soon

## Requirements

- Rust 1.70+
- APS Application credentials (Client ID & Secret)

## Setup

1. Copy environment template:
   ```powershell
   copy .env.example .env
   ```

2. Edit `.env` with your APS credentials:
   ```
   APS_CLIENT_ID=your_client_id
   APS_CLIENT_SECRET=your_client_secret
   APS_CALLBACK_URL=http://localhost:8080/callback
   ```

3. Build and run:
   ```powershell
   cargo build --release
   .\target\release\aps-tui.exe
   ```

## Keyboard Shortcuts

| Key        | Action                    |
|------------|---------------------------|
| `Tab/1-6`  | Switch between tabs       |
| `r`        | Refresh current view      |
| `j/k ↑/↓`  | Navigate up/down          |
| `Enter`    | Select/Open item          |
| `c`        | Create new item           |
| `d/Del`    | Delete item               |
| `Esc`      | Go back / Cancel          |
| `q/Ctrl+C` | Quit application          |

### Auth Tab
| Key | Action                  |
|-----|-------------------------|
| `t` | Test 2-legged auth      |
| `l` | Login (3-legged OAuth)  |
| `o` | Logout                  |

## Screenshots

```
┌─ APS Terminal UI ────────────────────────────────────────────┐
│  1 Auth │ 2 Buckets │ 3 Objects │ 4 Hubs │ 5 Translate │ 6 Help │
├──────────────────────────────────────────────────────────────┤
│ ┌─ 2-Legged (Client Credentials) ─────────────────────────┐  │
│ │  Status: ✓ Authenticated                                │  │
│ │  Client ID: RCM7xCwFeGSag...                           │  │
│ └─────────────────────────────────────────────────────────┘  │
│ ┌─ 3-Legged (User Login) ─────────────────────────────────┐  │
│ │  Status: ✓ Logged in                                    │  │
│ │  User: John Doe                                        │  │
│ └─────────────────────────────────────────────────────────┘  │
├──────────────────────────────────────────────────────────────┤
│ ● 2L+3L │ Authentication successful                          │
└──────────────────────────────────────────────────────────────┘
```

## License

MIT

