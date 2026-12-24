# LaserIO → Horizon (0.2.32, the SDK package)

A Horizon port of **LaserIO 1.9.11** (`Direwolf20-MC/LaserIO`, **MIT**), from the
exact ATM10 pack jar `laserio-1.9.11.jar` (SHA-256 `03e8537d…9ef4df`, kept at
`../_shared/licence-cache/`).

**What it does:** the `laser_node` block keeps up to nine item cards per side
(upstream's `CARDSLOTS`; a node overclocker lets more of them operate per tick);
`laser_connector` joins the node's network and relays its facing container.
The **node overclocker item** (`laserio:overclocker_node`) installs on a
node's side by right-clicking it and lets
`n + 1` of that side's cards operate per tick, up to the slot's stack of eight.
The node's menu carries the item-backed overclocker slot too (menu slot 15,
upstream's ninth handler slot): a click with the item carried inserts one, an
empty-hand click takes the whole stack back out onto the cursor (vanilla's
pickup), a **shift-click** moves the whole stack (in from the inventory, or
out into it when the slot holds some), a **hotbar key** swaps the slot with
that hotbar slot, a **quick-craft drag** across it and another slot installs
the share vanilla's distribution gives it (two of four carried over two
slots), and the side's count follows in `/laserio info`.
The **card overclocker item** (`laserio:overclocker_card`) is the card half of
that family: the card menu's second fixed slot is item-backed too (menu slot 1,
upstream's `CardOverclockSlot`), the slot shows the card's stack (empty at
zero, at most upstream's four), a click inserts one or takes the whole stack
out, a shift-click moves the whole stack, a hotbar key swaps it and a
**quick-craft drag** across the slot installs the share vanilla's
distribution gives it (one of two carried over two crossed slots), and every
installed overclocker takes five ticks off that card's cadence (`/laserio
info` prints `every 10 ticks (2 overclocker(s))` for two).
An extract card moves up to its amount out of the inventory on its side on a
20-tick operation (five ticks shorter per card overclocker, floor one), and
the overclocker count also caps what one operation may move: at most
`max(n * 16, 8)` items (eight with none, 32 with two, 64 with four), so a
full-stack rate moves eight with no overclocker and a full stack with four.
Channels route: it reaches only the insert cards on its own channel, a
connector relays for every channel, and a channel no destination serves
extracts nothing. Each card carries **its own** settings: a filter **list**
(basic/mod/tag/NBT entries, matched as the union; deny mode inverts the
answer, and the same predicate judges what an extract card takes and what an
insert card accepts), an insert count cap, a stock level, a sensor mode with a
count-filter threshold and an and-mode (every entry, instead of any), an
rsout output (weak or strong), an rsin input, a redstone gate and its own
overclocker count - two cards on one side move independently. A save from
before per-card settings keeps its side-wide set on the side's first card. A node's **menu** opens on a right-click with
an empty hand (or `/laserio menu <pos>`): it lists each side's card and the
selected side's settings, a card selector addresses any card of that side, a
slot click changes one setting of the addressed card, and its overclocker slot
holds the selected side's node-overclocker stack (a click inserts one from the
hand or the inventory, an empty-hand click takes one out); a **right click on a
side's slot** opens the addressed card's own menu instead (upstream's
`LaserNodeSlot` right-click). A side's
**card menu** (`/laserio cardmenu <pos> <side> [index]`, the card half of upstream's
`CardItemContainer`) lists the card, its overclocker stack, its filter
entries and its amount: a click on a filter slot takes that entry out, or
puts in the first item of the inventory on that side the list does not hold
yet, and a click on the amount slot raises it. Both menus carry a custom
LaserIO GUI drawn over them: a header over the panel, one side tab per side
on the node menu and buttons for the settings, and a press on any of them
acts on its menu slot exactly as a slot click does. The **laser wrench**
pairs two connectors: right-click one to select it, another within eight
blocks to link them, and a click on a linked connector removes the link (both
sides); a paired connector joins its partner's run to its own network, so a
card reaches a chest the touching network does not. The **advanced connector**
(`laser_connector_advanced`, upstream's `LaserConnectorAdvBE`) pairs with
another advanced connector at any distance and across levels: its link saves
the partner's dimension key, the readout names the level when it differs, and
the network walk lists the far member. Only the level being ticked can be moved
through, so a cross-level pair reports its far end but transfers nothing there
(recorded `blocked`, see `notes.md`). The connector **beam** renders between
paired connectors in the mod's red, brighter while the wrench is held; a
pending wrench selection is rimmed green on its block; flow particles walk the
beam; `/laserio beam <pos>` reads what the client draws for one block. The
pin's textured-beam surface (`world_drawn`) is a raw render place this SDK
package cannot take, so it is recorded `blocked` (see `notes.md`). `/laserio` is
the harness path for every setting the menus do not cover yet (real backing
card slots are still a gap; see `notes.md`).

## Layout (one flat `.hmod`, the SDK format of 2026-11-18)

| Path | What |
|---|---|
| `horizon-mod.toml` | the only manifest and the only identity (`id`, `version`, `api`, `side`, `[native]` pins) |
| `Cargo.toml` | one crate; its only dependency is `horizon-mod-api` from `.horizon/sdk/` |
| `src/lib.rs` | the one `#[mod_api::horizon_mod] impl Hooks` |
| `src/beam.rs` | the client half: the beam lines, the highlight rims and the flow particles |
| `src/laser.rs` | game glue: the node part, the tick queue, the network pass, the link read/write, the card placement, the node and card menus and `/laserio` |
| `src/runtime.rs` | the pure card/network/link rules and their tests |
| `assets/laserio/`, `data/laserio/` | the carried content: node, connector, cards, the wrench, models, textures, lang, recipes, loot |
| `data/c/tags/item/` | the `c:` tags the recipes name, declared against the vanilla items |
| `laserio.hmod` | **the delivered package** — content and code in one file |
| `tools/e2e.sh`, `tools/craft_check.py` | the in-game scenario (a launcher-built game, `--offscreen`) |
| `FINDINGS.md` | what the jar and upstream do, and what the slices implement |
| `notes.md`, `VALIDATION.md`, `CONTENT.md` | the port record, the ladder evidence and the carried-content list |

## Commands

The slice pipeline is **GitHub-hosted** (`ports/tools/gh-slice.sh` on the
author repo's `test/github-actions-laserio` branch); see
`ports/_shared/github-actions-pipeline.md`. The workflow runs the ladder
(fmt, unit tests, clippy `-D warnings`), the package build twice (byte
compare), `check`/`fits`, and the game e2e with the inverted SELFTEST leg;
`gh-slice.sh mirror` deploys the delivered `.hmod`. The commands the workflow
runs in this directory are:

```sh
cargo fmt --check                           # never `cargo fmt --all`: it formats the SDK
cargo test                                  # the pure rules and the glue
cargo clippy --all-targets -- -D warnings    # lints of *this* crate
rm -f Cargo.lock && cargo horizon-mod build  # the package (a packed lock changes the artifact)
cargo horizon-mod check laserio.hmod         # the registry check
cargo horizon-mod fits laserio.hmod --build ee172b7  # fits the campaign pin
```

Local-only until the maintainer approves publishing (ARCHITECTURE.md §8); MIT
allows derivatives and redistributing this port with its licence and source.
