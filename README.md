# Pumpkin Unified Core

<p align="center">
  <a href="https://github.com/SSIT2051/pumpkin-unified-core-/actions/workflows/build-wasm.yml"><img alt="Build" src="https://github.com/SSIT2051/pumpkin-unified-core-/actions/workflows/build-wasm.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/SSIT2051/pumpkin-unified-core-/releases"><img alt="Release" src="https://img.shields.io/github/v/release/SSIT2051/pumpkin-unified-core-?label=release&color=orange"></a>
  <a href="https://ssit2051.github.io/pumpkin-unified-core-/"><img alt="Docs" src="https://img.shields.io/badge/docs-online-2ea44f?logo=readthedocs&logoColor=white"></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/badge/license-GPL--3.0-blue"></a>
  <a href="https://github.com/Pumpkin-MC/Pumpkin"><img alt="Pumpkin" src="https://img.shields.io/badge/Pumpkin-0.2.2%2B26.3--26.60-orange"></a>
  <a href="https://docs.pumpkinmc.org/plugin-dev/introduction"><img alt="WASI" src="https://img.shields.io/badge/WASI-wasm32--wasip2-654ff0"></a>
</p>

<p align="center">
  <a href="https://ssit2051.github.io/pumpkin-unified-core-/"><img alt="CMI refugees" src="https://visitor-badge.laobi.icu/badge?page_id=SSIT2051.pumpkin-unified-core&amp;left_text=CMI%20refugees&amp;left_color=black&amp;right_color=orange"></a>
</p>

<p align="center">
  <b>One Wasm plugin. One data folder. One command surface.</b><br>
  EssentialsX, LuckPerms, chat/tab, staff tools, holograms, portals and light tracking for
  <a href="https://github.com/Pumpkin-MC/Pumpkin">Pumpkin</a>.
</p>

<p align="center">
  <a href="https://ssit2051.github.io/pumpkin-unified-core-/">Documentation</a> ·
  <a href="https://ssit2051.github.io/pumpkin-unified-core-/docs/getting-started/installation">Install</a> ·
  <a href="https://ssit2051.github.io/pumpkin-unified-core-/docs/reference/commands">Commands</a> ·
  <a href="https://ssit2051.github.io/pumpkin-unified-core-/docs/guides/world-tools">World tools</a> ·
  <a href="https://ssit2051.github.io/pumpkin-unified-core-/docs/compatibility/migration">CMI migration</a> ·
  <a href="https://ssit2051.github.io/pumpkin-unified-core-/docs/development/roadmap">Roadmap</a>
</p>

> The visitor counter is the only part of this project not sandboxed.

One Wasm plugin for [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin) that replaces the
EssentialsX/LuckPerms stack most Java servers install separately. It targets Pumpkin's
stable Wasm plugin ABI and is built as a `wasm32-wasip2` component, not a native `.so`.

The plugin covers server basics, chat/tab, staff tools, light player tracking, text and
item holograms, right-click block portals, elevators and command signs. Image holograms,
particle portals, armour-stand poses and offline inventory editing are tracked in the
[Roadmap](#roadmap).

## Compatibility

| Component | Supported |
| :--- | :--- |
| Pumpkin plugin API | `0.2.1+26.3-26.51` (published crate line, WIT `0.1`) |
| Build target | `wasm32-wasip2`, required by the released WIT `0.1` host runtime |
| Pumpkin server tested | `0.2.2+26.3-26.60`, with the released `0.2.1` plugin crate |
| Pumpkin Minecraft version | 26.3 (`CURRENT_MC_VERSION`); the crate is built for the 26.3 protocol line |
| Plugin artifact | `pumpkin_unified_core.wasm` (`wasm32-wasip2`) |
| Host feature flag | none required; uses the stable `plugin` WIT ABI |

## Official plugin ABI notes

Checked against the official documentation and repositories on 2026-11-30:

- The published API line is `pumpkin-plugin-api 0.2.1+26.3-26.51`. The current Pumpkin
  `master` workspace is `0.2.2+26.3-26.60`. There is no `2.0` plugin API yet, and the
  official docs still describe the API as early and subject to change.
- The official Rust guide is
  [Creating a new project](https://docs.pumpkinmc.org/plugin-dev/rust/creating-project):
  `crate-type = ["cdylib"]`, the `pumpkin-plugin-api` dependency and a `plugin` metadata
  declaration. The guide currently shows `wasm32-wasip3` because it follows the `0.2.x`
  API line.
- The published `0.2.1` crate uses WIT `plugin@0.1.0`, and the released Pumpkin runtime
  for that WIT links WASI 0.2 only. This project therefore targets `wasm32-wasip2`.
  A `wasm32-wasip3` build is rejected by the released host with
  "Plugin API 0.1 supports WASI 0.2 only"; this was reproduced against the official
  `0.2.2+26.3-26.60` Linux release, while the `wasm32-wasip2` build loaded.
- The plugin is a WASI component; Pumpkin also has a native loader, but this project uses
  the sandboxed Wasm loader. The host's `plugin-v0_2` feature and the `0.2.2` path API
  are newer and still moving, so this plugin pins the published `0.2.1` crate and does
  not enable that feature. Moving to the `0.2.x` WIT and `wasm32-wasip3` should be a
  separate, tested migration.
- Host permissions must use the plugin's namespace, so the plugin registers
  `Pumpkin Unified Core:pumpkin.unified.*` (and namespaced `essentials.*` aliases when
  enabled). Command permissions are prefixed by the host the same way. Group and user
  data keeps the shorter `pumpkin.unified.*` / `essentials.*` nodes because the plugin
  strips the host prefix before resolving them.
- File access uses the capability names `fs.read.data` and `fs.write.data`; the plugin
  requests only those two permissions and no network, process or environment access.
  Host plugin settings live under `[plugins]` in `pumpkin.toml`.

Official sources:
- <https://docs.pumpkinmc.org/plugin-dev/introduction>
- <https://docs.pumpkinmc.org/plugin-dev/rust/creating-project>
- <https://docs.pumpkinmc.org/config/plugins>
- <https://github.com/Pumpkin-MC/Pumpkin>
- <https://github.com/Pumpkin-MC/Pumpkin-Docs>

## Install

1. Download `pumpkin_unified_core.wasm` from
   [Releases](https://github.com/SSIT2051/pumpkin-unified-core-/releases), or build it:

   ```bash
   rustup target add wasm32-wasip2
   cargo build --locked --release --target wasm32-wasip2
   ```

2. Copy the component into the server's plugin folder:

   ```bash
   cp target/wasm32-wasip2/release/pumpkin_unified_core.wasm /path/to/server/plugins/
   ```

3. Pre-approve the plugin's two data permissions in `pumpkin.toml`. A headless server
   cannot answer the console prompt and skips the plugin otherwise:

   ```toml
   [plugins]
   enabled = true
   allow_unsigned = true

   [plugins.overrides."Pumpkin Unified Core"]
   enabled = true
   allowed_permissions = ["fs.read.data", "fs.write.data"]
   ```

4. Start Pumpkin. The log should contain a line like:

   ```text
   Pumpkin Unified Core 0.2.0 loaded from ...
   ```

5. Edit the generated `config.toml`, `kits.toml` and `permissions.json`, then run
   `/puc reload`. `/puc info` shows the active data path and storage settings.

The plugin needs Pumpkin's file-system data permissions (`fs.read.data`,
`fs.write.data`) so it can keep its own JSON/TOML files. It does not request network,
environment or process permissions. The override key is the plugin metadata name,
`Pumpkin Unified Core`, including the space.

## What it does

### Player basics

`/spawn`, `/setspawn`, `/home`, `/sethome`, `/delhome`, `/homes`, `/warp`, `/setwarp`,
`/delwarp`, `/warps`, `/tpa`, `/tpahere`, `/tpaccept`, `/tpdeny`, `/tptoggle`, `/back`,
`/tp`, `/tphere`, `/tppos`, `/near`, `/kill` (`/suicide`).

Homes are stored per player and warps are global locations, both with configurable
limits, cross-world rules and cooldowns. `/back` prefers the last death location and falls back
to the previous teleport. A warp's explicit `permission` in `warps.json` is always enforced;
`[warps] per_warp_permissions = true` also requires `pumpkin.unified.warp.<name>` for warps
that do not set one.

### Economy

`/balance` (`/bal`, `/money`), `/pay`, `/baltop`, `/eco give|take|set`.

Amounts accept `100`, `1.5k`, `2m`, and similar suffixes. A configurable payment tax is
deducted from the sender and the receiver gets the net amount. Starting balances,
minimum/maximum balances and the currency symbol are configurable.

### Kits

`/kit`, `/kits`, `/createkit`, `/delkit`.

Kits live in `kits.toml`, so they are easy to edit by hand. The first run includes a
small `starter` kit; `/createkit` snapshots the first 36 inventory slots, including
custom names, enchantments and lore. Component text
is stored as plain text, so colours and click/hover events are not preserved. A kit
without a `permission` entry uses the normal `pumpkin.unified.kit` check; set
`permission` on a kit to require an extra node. Per-kit cooldowns are supported.

### Player state and staff tools

`/gamemode` (`/gmc`, `/gms`, `/gma`, `/gmsp`), `/fly`, `/god`, `/heal`, `/feed`,
`/speed`, `/vanish`, `/kick`, `/ban`, `/tempban`, `/unban`, `/mute`, `/unmute`,
`/warn`, `/warnings`.

Moderation can be disabled as a group. Mutes are stored in player profiles; bans use
Pumpkin's ban manager. Both survive restarts. Muted players can be blocked from chat,
private messages and, if configured, most commands. Vanished players stay hidden from
players who join later.

### Chat, tab and information

`/msg` (`/tell`, `/whisper`), `/reply`, `/broadcast`, `/list`, `/whois`, `/seen`,
`/ping`, `/playtime`, `/afk`, `/motd`, `/rules`.

Chat supports legacy colour codes, hex colours, blocked-word filtering, local chat
range and a configurable format with group prefixes and suffixes.
The tab list can show online counts, TPS, ping, playtime and the player's primary group.

### Holograms and portals

`/hologram create|addline|setline|removeline|movehere|delete|list` keeps text displays
in `holograms.json` and respawns them after a restart or `/puc reload`. New holograms are
anchored above the player. Text uses the same legacy colour codes as chat.

`/hologram createitem <name> <item>` creates a floating item display, for example
`/hologram createitem diamond_sword showcase`. `/hologram setitem` changes the item,
`/hologram settext` turns the display back into text, and `/hologram scale` resizes it
from `0.25` to `4.0`. Item IDs may be bare (`diamond`) or namespaced
(`minecraft:diamond`).

`/portal create <name> <warp>`, `/portal link`, `/portal permission`, `/portal delete`
and `/portal list` turn the block you are looking at into a right-click portal. Portals
store the destination location, so they keep working if the warp is later removed. Set
`permission` to a node to gate a portal; otherwise `pumpkin.unified.portal.use` applies.
Portal use is rate-limited by `[portals] cooldown_seconds`.

### Interactive blocks and audit

Right-clicking the configured elevator block moves a player up; sneaking moves them down.
`/audit [page]` shows recent joins, leaves, block changes, economy changes, portal and
command-sign use. Block logging is configurable and bounded by `[audit] max_entries`.

### Permissions

`/perm group ...` and `/perm user ...` manage groups, inheritance, prefixes, suffixes and
per-player nodes. The data model follows LuckPerms closely enough for familiar commands:

```text
/perm group create vip 10
/perm group perm set vip pumpkin.unified.home true
/perm group prefix vip &7[VIP]
/perm group create admin 100
/perm group parent add admin vip
/perm user Steve group add admin
/perm user Steve perm set pumpkin.unified.fly true
```

Both the compact `/perm group perm set <group> <node> <value>` form and the
LuckPerms-style `/perm group <group> permission set <node> <value>` form are accepted.
Permission nodes are also mirrored to their EssentialsX/CMI aliases when
`permissions.essentials_aliases` is enabled. A user or group node always wins over the
node's default; otherwise the default (`ALLOW`, `DENY`, `OP1`..`OP4`) applies.

### Automation

Announcements, timed commands, delayed first runs, autosave, tab refresh and AFK checks
run on Pumpkin's scheduler. Nothing here starts its own thread. Data writes are small,
atomic file replacements.

## Commands and permissions

Every command has a `pumpkin.unified.*` node. The default level is shown in
parentheses. Full aliases are listed in `permissions.rs`; the common ones are:

| Area | Commands | Main nodes |
| :--- | :--- | :--- |
| Spawn | `/spawn`, `/setspawn` | `spawn` (ALLOW), `spawn.set` (OP2) |
| Homes | `/home`, `/sethome`, `/delhome`, `/homes` | `home`, `home.set`, `home.delete`, `home.list` (ALLOW), `home.others` (OP3); per-limit `homes.<n>` nodes are registered up to `max_limit` |
| Warps | `/warp`, `/setwarp`, `/delwarp`, `/warps` | `warp`, `warp.list` (ALLOW), `warp.set`, `warp.delete` (OP2) |
| Teleport | `/tpa`, `/tpahere`, `/tpaccept`, `/tpdeny`, `/tptoggle`, `/back`, `/tp`, `/tphere`, `/tppos`, `/near`, `/kill` | `tpa`, `tpahere`, `tpaccept`, `tpdeny`, `tptoggle`, `back`, `near` (ALLOW); `tp`, `tphere`, `tppos`, `kill` (OP2); `tp.others`, `kill.others` (OP3) |
| Economy | `/balance`, `/pay`, `/baltop`, `/eco` | `economy.balance`, `economy.pay`, `economy.baltop` (ALLOW), `economy.admin` (OP3) |
| Kits | `/kit`, `/kits`, `/createkit`, `/delkit` | `kit` (ALLOW), `kit.admin` (OP2) |
| Player state | `/gamemode`, `/fly`, `/god`, `/heal`, `/feed`, `/speed`, `/vanish` | `gamemode` (OP2), `gamemode.others` (OP3), `fly`/`god`/`heal`/`feed`/`speed` (OP2), `*.others`, `vanish` (OP2) |
| Moderation | `/kick`, `/ban`, `/tempban`, `/unban`, `/mute`, `/unmute`, `/warn`, `/warnings` | `kick`/`ban`/`unban` (OP3), `mute`/`warn` (OP2), `warnings` (ALLOW), `warnings.others` (OP2) |
| Chat | `/msg`, `/reply`, `/broadcast`, `/whois`, `/seen` | `msg`, `ping`, `seen`, `playtime`, `afk`, `motd`, `rules` (ALLOW), `broadcast` (OP2), `whois` (OP2), `whois.ip` (OP2) |
| Admin | `/puc info`, `/puc reload`, `/puc help`, `/perm ...` | `info` (ALLOW), `admin` (OP4) |
| Protection | build events | `build` (ALLOW) |
| Chat extras | colour and filtering | `chat.color`, `chat.bypass` (OP2) |
| Holograms | `/hologram ...`, including `createitem`, `setitem`, `settext`, `scale` | `hologram.admin` (OP2) |
| Portals | `/portal ...` | `portal.admin` (OP2), `portal.use` (ALLOW) |
| Interactive | right-click elevator/sign | `elevator`, `sign.use` (ALLOW) |
| Audit | `/audit [page]` | `audit` (OP3) |

`/puc` also answers to `/pumpkinunified`, `/unified` and `/cmi` for muscle memory.

The official Pumpkin plugin docs are at <https://docs.pumpkinmc.org/plugin-dev/introduction>.
They describe the `0.2.x` API line and show `wasm32-wasip3`. This project pins the
published `0.2.1` crate and the stable `plugin@0.1.0` WIT, whose host runtime is WASI
0.2, so it builds for `wasm32-wasip2` and also runs on hosts that have not enabled the
experimental `plugin-v0_2` feature.

## Configuration

The first run writes a commented `config.toml`. The important sections are:

- `[general]`: prefix, join/leave messages, `/back` behaviour, MOTD and rules text.
- `[storage]`: autosave interval and IP-history length.
- `[homes]`, `[warps]`, `[tpa]`: limits, cooldowns, cross-world rules and timeouts.
- `[economy]`: starting balance, min/max balance, pay tax, currency symbol.
- `[kits]`: default cooldown.
- `[moderation]`: enable moderation, keep-inventory-on-death, mute behaviour, warning
  expiry and ban broadcasts.
- `[chat]`: enable/format chat, local range, blocked words and message length.
- `[tab]`: enable the tab list and choose which placeholders to show.
- `[scheduler]`: announcements and timed commands.
- `[afk]`: timeout, kick-after and broadcast behaviour.
- `[holograms]`: enable displays, line limits, width, see-through and shadow.
- `[portals]`: enable portals, portal limit and use cooldown.
- `[interactive]`: elevator block, range, command-sign prefix and cooldown.
- `[audit]`: enable logging, retained records and which event groups are recorded.
- `[permissions]`: group-data overrides and EssentialsX/CMI alias registration.

On the host side, set `[plugins] max_memory_mb` and `hot_reload = false` for production
servers. Hot reload is supported by the plugin's join/leave and unload cleanup. Use
`/puc reload` after editing plugin data; it also re-registers scheduled tasks.

`/puc reload` reloads config, permissions, warps, kits, spawn, holograms, portals and the
audit log, respawns holograms, then cancels and re-registers the tab, AFK, announcement,
timed-command and autosave tasks from the new configuration. New commands and changed intervals take effect without a restart.
Changing `permissions.essentials_aliases` still needs a restart because host
registrations cannot be removed at runtime. Player profiles are saved atomically after
every mutation and again on autosave/unload.

## Data files

All files are plain JSON/TOML and are safe to back up or edit while the server is
stopped:

```text
config.toml
kits.toml
permissions.json
warps.json
spawn.json
holograms.json
portals.json
audit.json
players/<uuid>.json
```

`players/<uuid>.json` holds balance, homes, kit cooldowns, warnings, mute state, IP
history, first/last join and playtime. Bans use Pumpkin's ban manager, not the plugin data
folder. Missing fields fall back to defaults, so newer builds can add fields without
breaking old profiles.

The exact folder is the one printed by the plugin at startup and by `/puc info`. Current
Pumpkin host builds expose it as the plugin's WASI `data` preopen.

## Migrating from EssentialsX/CMI

- Command names and the most common aliases are the same. `/cmi` shows the unified
  plugin info and points to `/puc help`.
- Enable `permissions.essentials_aliases` to register `essentials.*` and `cmi.command.*`
  aliases next to the canonical `pumpkin.unified.*` nodes.
- Import homes, warps and balances by converting them into the JSON shapes above while
  the server is stopped. There is no one-shot importer yet; the formats are intentionally
  simple so a script can do it.
- LuckPerms users can recreate groups and nodes with `/perm` or by editing
  `permissions.json`. Contexts and tracks are not implemented yet; parent inheritance,
  weights, prefixes/suffixes and per-user nodes are.

## Roadmap

The CMI feature split has eight parts. This module covers 1, 3, 5, 7, most of 2, 4 and
6, and a light version of 8. Remaining work needs host APIs that are still settling:

- Image holograms, per-player visibility and line spacing controls.
- Particle portals and portals that run a command on entry.
- Armour-stand pose editing and clickable command blocks beyond signs.
- Offline inventory editing; the current host exposes online inventories only.
- Deeper player tracking (item audit, IP-history UI, exports).
- LuckPerms contexts, tracks and bulk import/export.

## Development

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --target wasm32-wasip2 -- -D warnings
cargo test --workspace --target x86_64-unknown-linux-gnu
cargo build --locked --release --target wasm32-wasip2
```

CI runs the same checks in `.github/workflows/build-wasm.yml` and uploads the Wasm
artifact. The repository does not automate deployment; copy the artifact to the server's
`plugins/` folder yourself.

`crates/puc-core` is pure logic with no Pumpkin dependency, so its tests run on the host.
`crates/pumpkin-unified-core` is the thin Wasm layer: command registration, event
handlers, text conversion and persistence. Keep gameplay work in the synchronous tick
and use Pumpkin's scheduler rather than background threads.

### Manual smoke test

1. Start a scratch Pumpkin server with the component in `plugins/`.
2. Run `/puc info`, `/kit starter`, `/sethome`, `/home`, `/pay`, `/perm group default
   permission set pumpkin.unified.home true`, then `/puc reload`.
3. Run `/hologram create test Hello`, look at a block and run `/portal create gate spawn`,
   then right-click both. Check that `/audit` lists the join and portal use.
4. Join with a second client and check `/tpa`, `/msg`, `/vanish` and that a banned or
   muted player is handled correctly.
5. Stop the server and confirm the JSON/TOML files were written, including
   `holograms.json`, `portals.json` and `audit.json`.

## License

GPL-3.0, matching Pumpkin.
