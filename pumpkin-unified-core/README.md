# Pumpkin Unified Core

One Wasm plugin for [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin) that replaces the
EssentialsX/LuckPerms stack most Java servers install separately. It targets Pumpkin's
stable Wasm plugin ABI and is built as a `wasm32-wasip3` component, not a native `.so`.

The plugin currently covers the server-basics, chat/tab, staff-tools and light
player-tracking parts of the CMI feature set. Holograms, custom portals and interactive
blocks are deliberately out of scope for this first module; see [Roadmap](#roadmap).

## Compatibility

| Component | Supported |
| :--- | :--- |
| Pumpkin plugin API | `0.2.1` (WIT `0.1`, the stable `plugin` ABI) |
| Build target | `wasm32-wasip3`, as required by the current official Pumpkin plugin docs |
| Pumpkin Minecraft version | 26.3 (`CURRENT_MC_VERSION`) |
| Plugin artifact | `pumpkin_unified_core.wasm` (`wasm32-wasip3`) |
| Host feature flag | none; this is the default ABI |

Pumpkin's `plugin-v0_2` feature and the `0.2.2` API line are newer and still moving.
This plugin does not enable them, so it keeps loading on current `master` and on servers
that have not opted into the v0.2 ABI. The official docs build plugins for
`wasm32-wasip3`; this crate uses that target. The v0.2 WIT is opt-in on the host and is
not required by this plugin.

## Install

1. Build the plugin (or download the CI artifact):

   ```bash
   rustup target add wasm32-wasip3
   cargo build --locked --release --target wasm32-wasip3
   ```

2. Copy the component into the server's plugin folder:

   ```bash
   cp target/wasm32-wasip3/release/pumpkin_unified_core.wasm /path/to/server/plugins/
   ```

3. Start Pumpkin. The log should contain a line like:

   ```text
   Pumpkin Unified Core 0.1.0 loaded from ...
   ```

4. Edit the generated `config.toml`, `kits.toml` and `permissions.json`, then run
   `/puc reload`. `/puc info` shows the active data path and storage settings.

The plugin needs Pumpkin's file-system data permissions (`fs.read.data`,
`fs.write.data`) so it can keep its own JSON/TOML files. It does not request network,
environment or process permissions.

## What it does

### Player basics

`/spawn`, `/setspawn`, `/home`, `/sethome`, `/delhome`, `/homes`, `/warp`, `/setwarp`,
`/delwarp`, `/warps`, `/tpa`, `/tpahere`, `/tpaccept`, `/tpdeny`, `/tptoggle`, `/back`,
`/tp`, `/tphere`, `/tppos`, `/near`, `/kill` (`/suicide`).

Homes are stored per player and warps are global locations, both with configurable
limits, cross-world rules and cooldowns. `/back` prefers the last death location and falls back
to the previous teleport.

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

### Permissions

`/perm group ...` and `/perm user ...` manage groups, inheritance, prefixes, suffixes and
per-player nodes. The data model follows LuckPerms closely enough for familiar commands:

```text
/perm group default create
/perm group default permission set pumpkin.unified.home true
/perm group default meta prefix set &7[Default] 
/perm group admin parent add default
/perm user Steve parent add admin
/perm user Steve permission set pumpkin.unified.fly true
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

`/puc` also answers to `/pumpkinunified`, `/unified` and `/cmi` for muscle memory.

The official Pumpkin plugin docs are at <https://docs.pumpkinmc.org/plugin-dev/introduction>.
They currently target `wasm32-wasip3` and describe the `0.2.x` API line; this project
pins the published `0.2.1` crate and the stable `plugin@0.1.0` WIT so it also runs on
hosts that have not enabled the experimental `plugin-v0_2` feature.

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
- `[permissions]`: group-data overrides and EssentialsX/CMI alias registration.

On the host side, set `[plugins] max_memory_mb` and `hot_reload = false` for production
servers. Hot reload is supported by the plugin's join/leave and unload cleanup, but a
restart is still the safest way to apply changes to scheduled tasks.

`/puc reload` reloads config, permissions, warps, kits and spawn. Player profiles are
saved atomically after every mutation and again on autosave/unload. The scheduled
announcement and command lists are read when the plugin loads, so restart the server
after adding tasks or changing their intervals. `/puc reload` does apply the
`[scheduler] enabled` flag and updated announcement text. Tab, AFK and autosave
intervals also need a restart to change.

## Data files

All files are plain JSON/TOML and are safe to back up or edit while the server is
stopped:

```text
config.toml
kits.toml
permissions.json
warps.json
spawn.json
players/<uuid>.json
```

`players/<uuid>.json` holds balance, homes, kit cooldowns, warnings, ban/mute state, IP
history, first/last join and playtime. Missing fields fall back to defaults, so newer
builds can add fields without breaking old profiles.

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

The CMI feature split has eight parts. This module covers 1, 3, 5, 7 and a light version
of 8. The remaining parts need host APIs that are still settling, so they are tracked
separately instead of being half-implemented here:

- 2. Holograms (text/item/image displays and per-player visibility).
- 4. Custom portals (block/particle portals that run commands or teleport).
- 6. Interactive blocks (elevators, command signs, armour-stand poses).
- Deeper player tracking (block/item audit log, IP history UI, exports).
- LuckPerms contexts, tracks and bulk import/export.

## Development

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --target wasm32-wasip3 -- -D warnings
cargo test --workspace --target x86_64-unknown-linux-gnu
cargo build --locked --release --target wasm32-wasip3
```

`crates/puc-core` is pure logic with no Pumpkin dependency, so its tests run on the host.
`crates/pumpkin-unified-core` is the thin Wasm layer: command registration, event
handlers, text conversion and persistence. Keep gameplay work in the synchronous tick
and use Pumpkin's scheduler rather than background threads.

### Manual smoke test

1. Start a scratch Pumpkin server with the component in `plugins/`.
2. Run `/puc info`, `/kit starter`, `/sethome`, `/home`, `/pay`, `/perm group default
   permission set pumpkin.unified.home true`, then `/puc reload`.
3. Join with a second client and check `/tpa`, `/msg`, `/vanish` and that a banned or
   muted player is handled correctly.
4. Stop the server and confirm the JSON/TOML files were written.

## License

GPL-3.0, matching Pumpkin.
