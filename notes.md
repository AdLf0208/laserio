# LaserIO → Horizon — slice 1: one laser node moving items

> **Current package: 0.2.2 (2026-11-21), pin `0a875da`.** Slice 2 added channel routing (an extract
> card reaches only the insert cards on its channel) and repaired the carried recipes/tags, which
> could not craft at 26.3 — see
> [`## Slice 2`](#slice-2--channels-route-and-the-carried-content-works-022-2026-11-21). The rest of
> this section is slice 1's record.

**Format: the SDK package (2026-11-18), version 0.2.0.** This port was migrated from the retired
`.hnmod` container to the flat SDK package — one `.hmod` carrying both the code (`src/`) and the
content (`assets/`, `data/`). Former PR **#872** (the `.hnmod`) was closed by the 2026-11-18 format
purge; 0.2.0 supersedes it. [`## Migration to the SDK format`](#migration-to-the-sdk-format) has the
file map, the old-injection → new-surface table, the traps and the measured ladder.
`src/runtime.rs` is **byte-identical** to the pre-migration `mixins/laserio/runtime.rs` (sha256
`45627ed6074c5d0d821f3fce5fb884370b823eff980026274cc8c30e7805dce5`), including the copy inside the
built package.

Port of **LaserIO 1.9.11** (`Direwolf20-MC/LaserIO`, **MIT**), Minecraft 1.21.1
NeoForge, from the exact ATM10 jar `laserio-1.9.11.jar`, **1,305,285 B**, SHA-256
`03e8537d75bc2f4ced2fc214d3409753e684d1056ee63b26db7a2b9e199ef4df`.
Provenance, the licence read from the jar and the carried files:
[`../_shared/carry-work/laserio/SOURCE.md`](../_shared/carry-work/laserio/SOURCE.md).

**Class + tier:** `content` / **`machines`** (`ports/ledger.csv`; provenance
`ports/_shared/source-map/atm10-sources.csv` row `laserio`, core, P0). Approach
per Horizon's `docs/modpacks.md`: a machines mod is a block entity plus a
capability-style transfer on its own tick, so this is a native slice with a
content half (two blocks, the card item, models, textures, lang, recipes, loot)
rather than a data-only carry.

**Licence:** **MIT → rank 0** (permissive). Local-only until the maintainer
approves publishing (ARCHITECTURE.md §8); a published port travels under MIT
with this licence and its complete source.
**Why now:** the licence-first queue puts a rank-0 core mechanics mod ahead of
copyleft and unknown-licence work; LaserIO is core (no required parent) and its
item routing needs no API the pin does not already have.

**Upstream analysis:** repository <https://github.com/Direwolf20-MC/LaserIO>,
commit `4d278a6351a434d343fbf70d942baeeaf2607536` (the clone whose
`gradle.properties` says `mod_version=1.9.11`; shallow clone in
`ports/_shared/upstream/laserio`, deleted after the findings were written). The
behaviour extracted — node/card/connector model, the channel system, the
20-tick / one-item defaults, "nothing is extracted unless an inserter accepts
it", the wrench network, redstone and filters — is in [`FINDINGS.md`](FINDINGS.md).
No Java was copied or translated and the jar was not decompiled.

## What slice 1 does

- **The node.** `laserio:laser_node` (template `minecraft:stone`, hardness 2.0
  from upstream's `strength(2.0f)`, no occlusion, 3/16–13/16 outline, the
  carried Blockbench model and its two-frame animated texture). A placed node
  gets a block entity that saves **one card per side**, encoded as
  `Card::saved`.
- **The connector.** `laserio:laser_connector` (its carried model and state
  rotations) with a `facing` state; the connector's inventory is the container
  on its `facing` side. It joins the node's network when it touches it.
- **The card.** `laserio:card_item` (the carried card texture with the insert
  and channel layers). Right-clicking a node with a card places it on the
  clicked side, as upstream's `LaserNode.useWithoutItem` does (consumed outside
  creative). A card is `insert` (upstream's default) or `extract`.
- **The transfer.** After the level's tick, each EXTRACT card whose 20-tick
  operation falls on this tick (`game_time + x + y + z + side ≡ 0 mod 20`, the
  pin's substitute for a saved counter) takes the first item type the source
  side offers and moves up to its amount into the network's inventories **that
  serve its channel** (slice 2) — a node's INSERT card sides on the same channel
  and a connector's `facing` side, which relays for every channel. **No
  destination means no extraction**, and `native_move_items` puts a refused item
  back, so nothing is lost to a full target.
- **The rate.** Upstream's defaults with no upgrades: **one item every 20
  ticks** (`CardItem.getItemExtractAmt` = 1, `BaseCard.getExtractSpeed` = 20).
  `/laserio rate <pos> <side> <n>` raises the amount to 64; a runtime test and
  the e2e both pin the numbers.
- **The readout.** `/laserio info <x> <y> <z>` prints the cards (side, mode,
  channel), the network members, the targets and each card's amount/cadence;
  `/laserio card|remove|mode|rate|face` are the harness settings path
  (upstream's node screen is a gap).

### Deliberate deviations

| Upstream | Here | Why |
|---|---|---|
| Wrench links, up to 8 blocks, across dimensions | the network is the contiguous run of touching laser blocks | the wrench is a second item plus a held-position component and a screenless UX; touching blocks are enough for one node and one connector |
| A connector only relays; insertion needs an INSERT card on a node | the connector inserts through its `facing` side | the brief's slice is one card + one connector; the faithful two-card path also works (INSERT cards are implemented) |
| Nine card slots per side, one menu per side | one card per side, set by `/laserio` | no screen work in this slice; the per-side model is kept |
| Card settings in item components | settings in the node's block entity per side | the pin has no arbitrary item-component write helper; the observable transfer is the same |
| Per-card `remainingSleep` | cadence derived from position + side | a block-entity write inside the tick is reverted at the pin (ARCHITECTURE.md §3) |
| Channels, filters, priorities, round robin, redstone, stockers, sensors | absent; a card accepts any stack and its channel is stored/printed only | later slices; the data model keeps the channel so those slices are additive |

## Slice boundary and gaps

Implemented: the node, connector and item card blocks/items with carried
content; per-side cards saved in the block entity; the contiguous-block
network; EXTRACT → network insertion (node INSERT cards and a connector's
`facing` container); the 20-tick / 1-item operation with a configurable amount;
right-click card placement; `/laserio info|card|remove|mode|rate|face`;
persistence across a relaunch.

Not implemented (planned slices):

1. **Energy, fluid and chemical cards** (block-to-block FE works at the pin via
   `native_move_energy`, API 142, so an energy card is a later slice).
2. ~~**Channels as routing**: a card's channel is stored and printed but not yet
   used to match extract to insert; today every INSERT endpoint in the network
   is a destination.~~ **Done in slice 2 (0.2.2)** — see
   [`## Slice 2`](#slice-2--channels-route-and-the-carried-content-works-022-2026-11-21).
3. ~~**Filters** (basic/count/mod/NBT/tag) and the count/stock behaviours.~~
   **Basic/mod/tag done in the filters slice (0.2.4); inserter-side count cap
   and NBT-component matching done in the countcap10 slice (0.2.5); stock
   card keep-at-level done in the stock slice (0.2.6)** — see
   [`## Filters slice`](#filters-slice--basicmodtag-filters-on-extract-cards-024-2026-12-15),
   [`## Count-cap + NBT slice (0.2.5)`](#count-cap--nbt-slice-025-2026-12-15)
   and [`## Stock slice (0.2.6)`](#stock-slice-026-2026-12-16).
4. ~~**Sensors, redstone cards**, the redstone modes and channels~~
   **Sensor mode, redstone output and redstone-mode gating done in the
   sensor slice (0.2.7)** — see
   [`## Sensor slice (0.2.7)`](#sensor-slice-027-2026-12-16).
   **Redstone input cards done in the rs-input slice (0.2.8)** — see
   [`## Rs-input slice (0.2.8)`](#rs-input-slice-028-2026-12-16).
   **Strong (direct) output done in the strong slice (0.2.9)** — see
   [`## Strong slice (0.2.9)`](#strong-slice-029-2026-12-16).
   **Sensor count-filter threshold done in the count-filter slice (0.2.10)**.
5. **Overclockers** (card and node): more cards per side and a faster cadence.
6. **The node/card menus and screens**, and the advanced connector pairing.
7. **The wrench** (linking by hand, connection removal, the colour/particles).
8. **Item-flow particles** (upstream's laser beam), the GUI/button/book assets,
   and the `laserio:mode` item-model overrides.
9. **Recipes that use the `_nbtclear` variants** and the Patchouli guide book.

Known limits: the connector's outline is a single box, not the carried model's
shape; the connector's `facing` is set by `/laserio face` (upstream takes it from
the placement click, which the pin's hooks do not expose as a block state); the
node's `tintindex` core renders untinted (the pin has no block-colour provider).

Skills: superpowers/using-superpowers,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices,rust-port (slice 1b, packaging); slice 1 recorded superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices,rust-port

## Slice 2 — channels route, and the carried content works (0.2.2, 2026-11-21)

Pin **Horizon `0a875da91dbb0fdcb7ba8c42c11341aa229af51a`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0` (Nightly 2026-11-20, `package_format` 6, `content_api`
0.2); the port's `[native]` block moved from `0b14f8a` to `0a875da` in this slice (no source edits
were needed: the three hooks that gained a `dimension` argument upstream are ones this port does not
implement).

**Class + tier unchanged:** `content` / **`machines`** (`ports/ledger.csv`; the brief's
"Choosing the slice" clause says `deep`, which contradicts its own Context block and the ledger — the
ledger row is the authority and nothing in this slice leaves the machines shape: a block entity, the
`ITEMS` capability and its own tick). The slice is additive on the same node/connector/card shape.

### The slice and the gap it comes from

Gap line, from `## Slice boundary and gaps` above:

> 2. **Channels as routing**: a card's channel is stored and printed but not yet
>    used to match extract to insert; today every INSERT endpoint in the network
>    is a destination.

Upstream's `ExtractorCardCache.extractItem` hands a stack only to **inserter cards with the same
channel** (`FINDINGS.md`, "Extraction to insertion"), and takes nothing when none answers. The port
stored and printed the channel but inserted into every endpoint, so the channel was decorative —
the mod's central routing rule was missing. It fits `machines` exactly: no new block, no screen, no
renderer, no entity; a pure rule (`runtime.rs`) plus the existing pass.

- `runtime::Service` — what a destination serves: `Channel(u8)` for a node's insert card,
  `AnyChannel` for a connector (it carries no card; upstream's relay is channel-agnostic).
- `runtime::Destination` — an `Endpoint` plus its `Service`; `destination_order(&[…], source,
  channel)` keeps only the destinations that serve the card's channel, sorted by position then side.
- `Card::with_channel` (clamped 0–15) and `/laserio channel <pos> <side> <n>` (operator-only, like
  `card`/`mode`/`rate`): the harness path, because this pin has no card screen.
- The readout's target list now names each destination's channel
  (`targets 52,100,0 north channel 3; 54,100,0 north channel 0`); a connector's relay still reads
  as before (`targets 2,100,0 east`), so slice 1's assertions are unchanged.

**Deviation, refined:** the connector inserts through its `facing` side (slice 1) *and* relays for
every channel. Upstream a connector only relays, and the card at the far end decides; here the
connector has no card, so treating its side as `AnyChannel` is the honest reading of the same
deviation rather than inventing a channel for a block that has none.

### Red → green

**Red (the family does not exist yet)** — `cargo test`, 2026-11-21
(`ports/_shared/evidence/laserio/channel-red.log`):

```
error[E0422]: cannot find struct, variant or union type `Destination` in this scope
error[E0433]: cannot find type `Service` in this scope
...
error: could not compile `laserio` (lib test) due to 33 previous errors
```

**Green** — 18 tests (`channel-green.log`, `sdk-test.log`).

**Counterfactual (the routing assertion can fail)** — with the channel filter temporarily reverted
to `(true || …)` in `destination_order`, two tests failed
(`channel-counterfactual.log`):

```
---- runtime::tests::an_extract_card_reaches_only_the_destinations_on_its_channel stdout ----
thread '…' panicked at src/runtime.rs:535:9:
assertion `left == right` failed
  left: [1, 3, 2, 0]
 right: [1, 2]

---- runtime::tests::an_extract_card_with_no_destination_on_its_channel_extracts_nothing stdout ----
thread '…' panicked at src/runtime.rs:560:9:
channel 3 has no destination here
```

then restored and re-run green.

### Carried-content repair (ruling 2026-11-20: a carried recipe that never crafts is dead data)

Two defects were found from the artefact and fixed; both are recorded under
[`## Upstream defects fixed (slice 2)`](#upstream-defects-fixed-slice-2) below. In short:

- **All five carried recipes were in the 1.21.1 ingredient dialect** (`{"item": …}` / `{"tag": …}`,
  object keys). Horizon 26.3 wants bare strings (`"minecraft:clay_ball"`, `"#c:ingots/iron"`) and a
  string `ingredient`; the game's own loader said so on the first run that touched them:
  `recipes: invalid ingredient (unresolved tag or malformed input): {"item":"minecraft:clay_ball"}`.
  Rewritten in the 26.3 dialect with the same patterns/keys/results.
- **The `c:` tags the recipes use were not declared anywhere** in the target's data
  (`grep -rl 'nuggets/gold' …/26.3/data` finds nothing), so the recipes could not match even with the
  right shape. The port now declares the seven tags it needs under `data/c/tags/item/`
  (`nuggets/gold`, `gems/lapis`, `gems/quartz`, `dusts/redstone`, `ingots/iron`, `glass_blocks`,
  `glass_panes`), the same repair `bhc` and others carry.
- **Loot tables were already correct** and are now *proved*: both use the singular
  `"condition": {"type":"minecraft:survives_explosion"}` form (26.3's shape; the plural
  `"conditions": [...]` is what makes a block drop nothing, e.g. `enderio`'s conduit), and the leg
  evaluates both tables in game.

### Ladder (all through `ports/tools/build-slot.sh`, `CARGO_INCREMENTAL=0`)

| Step | Command | Result |
|---|---|---|
| runtime red | `cargo test` | exit 101, 33 errors (no `Service`/`Destination`) — `channel-red.log` |
| runtime green | `cargo test` | **18 passed**, 0 failed — `channel-green.log`, `sdk-test.log` |
| counterfactual | `cargo test` with the filter reverted | 2 failed, quotes above — `channel-counterfactual.log` |
| formatting | `cargo fmt --check` | `fmt_exit=0` — `channel-fmt.log` |
| lints | `cargo clippy --all-targets -- -D warnings` | exit 0, **0 warnings** — `channel-clippy.log` |
| package | `rm -f Cargo.lock; cargo horizon-mod build` twice | byte-identical (`cmp`), **50,349 B**, sha256 `b6950475…0ef5` — `channel-build-1.log`, `channel-build-2.log` |
| registry check | `cargo horizon-mod check laserio.hmod` | `laserio 0.2.2 (native-mod, format native-1/0a875da…/e59da90…, for 26.3)`, **EXIT 0** — `channel-check.log` |
| fits the pin | `cargo horizon-mod fits laserio.hmod --build 0a875da` | `0a875da  made for`, EXIT 0 — `channel-fits-pin.log` |
| fits another build | `cargo horizon-mod fits laserio.hmod --build 0b14f8a` | `0b14f8a  fits`, EXIT 0 — `channel-fits-older.log` |
| artifact | `unzip -l laserio.hmod` | **53 entries**, no `Cargo.lock` — `channel-artifact-entries.log` |
| package gate | `python3 ports/tools/verify-sdk-package.py laserio` | **1/1** (package, packed `runtime.rs` identical, 18 tests, 0 clippy warnings, check, fits, skills) |

**The two `fits` runs are on the delivered file** (`ports/laserio/laserio.hmod`, not
`target/`): the pin build is the tautology (`made for`), the older build is the one that proves
something (`fits`). A first pass ran `fits` against a stale 0.2.1 file at the port root and printed
the two lines the wrong way round — the artifact was copied to the port root before the numbers above
were taken.

### In-game leg (launcher-built game at the pin)

`ports/tools/launcher-game.sh build laserio`, then one lease per leg
(`build-slot.sh run --step e2e -- bash ports/laserio/tools/e2e.sh`), evidence under
`ports/_shared/evidence/laserio-e2e/`:

| Leg | Result |
|---|---|
| main | `PASS:` + `EXIT:0` (phases A–G: transfer, rate, channels H/H2/H3, recipes R, loot L, relaunch, right-click, package) — `e2e-launcher.log` |
| control (`GAME=$CONTROL_GAME`) | `FAIL: the laser node did not register: minecraft:air` + `EXIT:1` — `e2e-launcher-control.log` |
| `SELFTEST=1` | `FAIL: SELFTEST: the target chest holds 10 stone, so the check is alive` + `EXIT:1` — `e2e-launcher-selftest.log` |
| `SELFTEST_CHANNELS=1` | `FAIL: SELFTEST: the channel-0 card received nothing, so the routing check is alive` + `EXIT:1` — `e2e-launcher-selftest-channels.log` |
| audit | `python3 ports/tools/check-e2e-logs.py laserio-e2e --strict` → `logs=4 ok=4 missing-exit=0 bad-exit=0` |

The channel proof is two-way in one scenario: an extract card on channel 3 fills the insert card on
channel 3 (20 of 20 stone) and leaves the channel-0 card at 0; then the channel-3 insert card moved
to channel 5 makes the extract card **extract nothing at all** (source keeps its 20); then that card
moved back to channel 3 receives all 20. `SELFTEST_CHANNELS=1` inverts the first claim and fails, so
the routing assertion can fail.

The recipe proof: four shaped recipes craft their declared id and count in a real crafting table and
the grid is consumed (`logic_chip_raw` ×4, `laser_connector`, `laser_node`, `card_item`), the same
connector ingredients in a pattern no recipe declares craft nothing, and the smelting recipe makes a
logic chip in 100 ticks with the input consumed. The loot proof: `/loot give @s loot
laserio:blocks/laser_node` answers `Dropped 1 [Laser Node]` for both tables, while a table that does
not exist is refused (`Can't find element 'laserio:blocks/not_a_block'`), so the assertion is not
vacuous.

### Harness facts this slice cost

- **`--headless` cannot answer `ctl screen`.** The recipe leg opens a crafting-table menu, and a
  headless client has no screen: `screen` timed out (`{'error': "timed out waiting for the game's
  reply"}`). The leg now launches **`--offscreen`** (`bhc` and `dimstorage` do the same for the same
  reason); it still runs unattended and stays local.
- **The recipe area must be inside the arena floor.** A table at x=58 was outside the `fill -8..44`
  slab, so the tp'd player fell into the void and the click never reached the table
  (`{'buttons': [], 'screen': 'playing'}`). The table/furnace now sit at x=40/42.
- **The extract→insert move is one transaction, so a count can catch an item in neither chest.** The
  A-phase total is now polled for the settled value (a real loss never comes back), instead of a
  single sample.
- **`/laserio rate` after the refill left a one-item residue**, so the last 4-item operation moved 3
  and the per-step sample failed. The rate is now set *before* the refill, so the source is a
  multiple of four. That 3-item step was **not** a port bug: upstream also moves the remainder.
- The launcher **reuses a build while `horizon-mod.toml` is unchanged**, so after a data-only edit the
  stale `versions/native-*` folder and its export were removed before rebuilding (the trap the
  handover records).

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Upstream defects fixed (slice 2)

**1. The carried recipes were in the 1.21.1 ingredient dialect — none of them could ever craft.**

- *Evidence.* `data/laserio/recipe/card_item.json` (and the other four) used object ingredients:
  `"g": {"tag": "c:nuggets/gold"}`, `"p": {"item": "laserio:logic_chip"}`, and the smelting file an
  object `"ingredient": {"item": "laserio:logic_chip_raw"}`. The target's own vanilla recipes use bare
  strings (`data/minecraft/recipe/stone_pickaxe.json`: `"X": "#minecraft:stone_tool_materials"`;
  `iron_ingot_from_smelting_raw_iron.json`: `"ingredient": "minecraft:raw_iron"`), and the first
  in-game run that loaded them logged, per ingredient:
  `recipes: invalid ingredient (unresolved tag or malformed input): {"item":"minecraft:clay_ball"}` —
  including `minecraft:clay_ball`, which is not a bad id, so the shape was the defect.
- *Fix.* All five files rewritten to the 26.3 dialect (bare id / `#tag` keys, string `ingredient`,
  `{"count", "id"}` result) with the same patterns, keys, counts and cooking time. **This is a carry
  error, not an upstream defect: the Java mod is correct; the JSON this port carried from the 1.21.1
  data was in the old dialect** — `xnet`, `mekanism` and `modularrouters` fixed the same class today.
- *User-visible.* Before: a player could not craft a node, a connector, a card or a chip at all — the
  recipe never matched, so it was dead data. Now all five craft.

**2. The `c:` item tags the recipes name were not declared, so even the right shape could not match.**

- *Evidence.* `grep -rl 'nuggets/gold' <26.3 resources>/data` → nothing; the target has no NeoForge
  common tags. Upstream's recipes (and ATM10's ecosystem) use `c:nuggets/gold`, `c:gems/lapis`,
  `c:gems/quartz`, `c:dusts/redstone`, `c:ingots/iron`, `c:glass_blocks`, `c:glass_panes`.
- *Fix.* `data/c/tags/item/…` declares each of the seven against the vanilla item it means, the
  campaign's "declare both so other mods can find it" rule; the recipes then name `#c:…` as upstream
  does, so a pack that adds its own members to those tags keeps working.
- *User-visible.* The recipes match the tags a modpack's other mods populate, not just vanilla.

**Loot tables: no defect.** Both (`laserio:blocks/laser_node`, `…/laser_connector`) already carry the
singular `"condition": {"type": "minecraft:survives_explosion"}` 26.3 shape; proven in game rather
than assumed.

**Worth an upstream report?** No — the Java mod is right; both defects are in what this port carried
from the 1.21.1 data, so the repair stays here.

### Coverage (family → proof)

| Family | State |
|---|---|
| node / connector / card blocks and items | **tested** — placed and read back in A/F; control game knows neither id |
| item transfer, 20-tick cadence, amount | **tested** — A (one per operation), A2 (four per operation after `rate`) |
| channels as routing | **tested** — H (matching receives, mismatched does not), H2 (no destination → no extraction), H3 (matching again receives) |
| card placement by right-click, persistence | **tested** — F, E (relaunch) |
| `/laserio info` readout | **tested** — card/side/mode/channel/rate/targets asserted by parsed text |
| carried shaped recipes (4) | **tested** — R, id + count + ingredients consumed |
| carried smelting recipe (1) | **tested** — R, furnace, 100 ticks, input consumed |
| carried loot tables (2) | **tested** — L, `/loot` yields the block; missing table refused |
| energy / fluid / chemical cards | **not ported** — gap 1 (needs an energy-capable block for a leg; `native_move_energy` exists) |
| filters basic/mod/tag (extract side) | **tested** — basic: I (dirt only, 0 stone, source keeps 20 stone) + I2 differential + SELFTEST_FILTERS inversion; mod/tag: FM (mod:minecraft moved the dirt and left the laserio chips; tag:c:stone moved only stone) + SELFTEST_FILTERMODE inversion; deny: X (basic) and FM (tag) |
| filters basic/mod/tag (insert side) | **tested** — basic: J (dirt filter admits dirt only); mod/tag/deny: IFM (insert mod:minecraft admitted the dirt and refused the laserio chips; tag:c:stone admitted only the tag's stone with dirt and chips staying in the source; deny on the tag refused the stone while a non-member chip stack passed) + SELFTEST_INSERTFILTERMODE inversion |
| filters count cap (inserter side) | **tested** — J (preload 18 + cap 20 → exactly 20, source keeps 18) + SELFTEST_COUNTCAP inversion; pure `capped_insert`/`clamp_cap` unit tests |
| filters NBT component | **tested** — K (custom_name-carrying dirt moves, plain stone stays) + `ItemFilter::Nbt` unit tests |
| stock behaviours / stocker | **tested** — S (preload 18 + level 20 → exactly 20, source keeps 18) + SELFTEST_STOCK inversion; SFCOUNT (0.2.36: `count:minecraft:dirt:20` with no `/laserio stock` → target 20, source 18) + SELFTEST_STOCKFILTERCOUNT inversion; pure `stock_want`/`stock_level`/saved-encoding unit tests |
| sensor mode (filter presence -> channel strength 15) | **tested** — T (lamp lit only while sensed dirt present, readout strength 15/0) + SELFTEST_SENSOR inversion |
| sensor count-filter threshold (at least / exactly) | **tested** — W (dark at 5 sensed, lit at 10, dark above 10 under exact, lit again at-least) + SELFTEST_COUNTFILTER inversion; pure `CountFilter` match + saved-int tests |
| redstone output (rsout emits the channel strength) | **tested** — T (lamp `lit=true` at strength 15, `lit=false` at 0) |
| redstone-mode gating (off/low/high) | **tested** — T (high-gated extract holds at strength 0, moves at 15, holds again after the flip) |
| redstone input cards (external signal -> channel) | **tested** — U (lever on: channel strength 15, lamp lit, high-gated extract moves; lever off: dark and held) + SELFTEST_RSINPUT inversion |
| strong (direct) output | **tested** — V (far lamps dark under weak with near lit, lit through the stone under strong, dark again weak) + SELFTEST_STRONG inversion; pure `output_signal` table tests |
| overclockers (more cards per side) | **not ported** — gap 5 |
| menus/screens, wrench, particles, `_nbtclear` recipes, Patchouli | **not ported** — gaps 6–9 |

## Migration to the SDK format

*Recipe followed from `ports/imfast/notes.md` → `## Migration to the SDK format` (the first
migration) and `ports/integratedtunnels/notes.md` (the closest analogue: a block entity, a level
tick, the `ITEMS` capability, a transaction and commands). 2026-11-18. Version **0.1.0 (bundle) /
1.9.11 (content) → 0.2.0**; **PR #872** (the `.hnmod`) is superseded.*

**Why.** Horizon's mod-API merge (#16941, launcher ≥ 0.2.70) retired the `.hnmod` container, and the
registry closed every `.hnmod` submission on 2026-11-18 with one reason: *"republish this as a
native `.hmod` with the SDK from the next Nightly"*. The new unit is **one flat `.hmod`** — content,
native code, or both — so this port no longer needs the AE2 embedded-content trick, its
`content_root` injection or its `.horizon-cache` write: `assets/` and `data/` sit beside `src/` in
the same package.

**Pins.** SDK nightly **`0b14f8acfd97fa2c750e42795249dcc981178ca4`** (surface + `api-source` cached
at `ports/_shared/sdk/0b14f8a/`), mixins **`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`** (was
`5a64af93…`), launcher 0.2.78, `package_format` 6, `content_api` 0.2. The old campaign pin
`1d63e0a` does not apply to a package build.

**The tool is run directly in the port.** `ports/tools/build-slot.sh` speaks the retired staging
tool (`tools/horizon.py`, `mixins/`), which this layout no longer has, so every SDK command ran in
`ports/laserio` with `CARGO_INCREMENTAL=0` and no `--target-dir`. A slot lease still wraps each one
(`build-slot.sh run --job sdk-lo --port ports/laserio --step … -- bash -c 'cd ports/laserio && …'`)
so the box-wide concurrency accounting keeps working, but the *command inside* is
`cargo horizon-mod build|check|fits` and `cargo test|clippy|fmt`, never `horizon.py`. That is a
deliberate exception to the staging rule, forced by the format.

### 1. Files created

| Path | What it is |
|---|---|
| `horizon-mod.toml` | the only manifest and the only identity: `id = "laserio"`, `version = "0.2.0"`, `api = "0.2"`, `side = "both"`, `capabilities = ["registries"]`, `[native]` pinned to `0b14f8a` / `e59da90` |
| `Cargo.toml` | one crate; its only dependency is `horizon-mod-api` from `.horizon/sdk/` |
| `src/lib.rs` | the one `#[mod_api::horizon_mod] impl Hooks`: `register`, `right_click_block`, `level_tick_post`, `register_commands`, `run_mod_command` |
| `src/laser.rs` | the game glue (the old `support.rs`): the node's block entity **Part**, the tick queue, the once-per-network pass, the cards' NBT, the card placement and the six command handlers |
| `src/runtime.rs` | copied byte-for-byte from `mixins/laserio/runtime.rs` (`cp`, then `cmp`) |
| `.gitignore` | `/target`, `/.horizon`, `/Cargo.lock` |
| `assets/laserio/`, `data/laserio/` | the carried content, moved from `content/` (same 24 assets + 13 data files, no separate content build) |
| `README.md`, `LICENSE`, `LICENSE-NOTICE.md` | inside the package (the manifest packs root documents) |
| `tools/e2e.sh` | kept, rewritten for a launcher-built game (`GAME=`, `CONTROL_GAME=`) |

### 2. Files deleted (and where the evidence went)

Deleted **before** the first `cargo horizon-mod build` (trap 1: a leftover old path refuses the
package with `unexpected package path`). Everything is in
`ports/_shared/evidence/laserio/retired-hnmod-0.1.0/`:

| Deleted | Why | Kept as |
|---|---|---|
| `mixins/laserio/` (plan + 6 helpers + `support.rs` + `runtime.rs` + `data/laserio-content.hmod`) | the container is retired; `runtime.rs` moved to `src/` | `retired-hnmod-0.1.0/mixins/` |
| `laserio.hnmod` (31,547 B, the repair build) | unloadable on launcher ≥ 0.2.70 | `retired-hnmod-0.1.0/laserio.hnmod` |
| `content/horizon-mod.toml`, `content/laserio.hmod` (19,421 B), `content/target/` | one manifest and one package now; its `assets/` + `data/` moved to the package root | `retired-hnmod-0.1.0/content-old/` |
| `compatibility.json`, `rust-toolchain.toml` | `[native]` in the manifest is the pin; the pinned commit decides the toolchain | `retired-hnmod-0.1.0/` |
| `tools/horizon.py`, `package.py`, `package.sh`, `hmod-load.sh`, `add-notices.py`, `carry_content.py`, `tools/audit/` | staging, `.hnmod` packaging, the zip-notice append and the plan audit are all gone; `cargo horizon-mod build` packs `LICENSE` itself | `retired-hnmod-0.1.0/tools/` |
| `Cargo.lock` | not needed without registry deps, and it changes the artifact (trap 5) | not kept |

**Kept unchanged:** `FINDINGS.md`, `LICENSE`, `LICENSE-NOTICE.md`, `VALIDATION.md`, and the
*scenario* of `tools/e2e.sh` (A–F: its assertions are format-independent).

### 3. Manifest field mapping (this port)

| Old (`horizon-mixin.toml` + `content/horizon-mod.toml`) | New (one `horizon-mod.toml`) |
|---|---|
| `[mod] id = "laserio"` | `id` (also the resource namespace) |
| `[mod] version = "0.1.0"` (bundle) and content `1.9.11` | `version = "0.2.0"` — one version for the one package |
| `[mod] priority = 100` | gone; ordering is `#[listener(priority = …)]` |
| `[compatibility] horizon_revision = "1d63e0a5…"` | `[native] horizon = "0b14f8ac…"` |
| mixins `5a64af938ec8…` | `[native] mixins = "e59da9094f0c…"` |
| `[[module]] runtime` + `[[module]] state` (`support.rs`) | `src/runtime.rs` and `src/laser.rs` — ordinary Rust modules, `pub mod runtime;` / `mod laser;` |
| 6 `[[injection]]` entries | 5 `Hooks` methods + 2 `BlockEntityPart` methods (table below) |
| `horizon-native.json` | gone (the manifest is the only one) |
| content `assets/`, `data/` inside a second `.hmod` | `assets/`, `data/` at the package root |
| — | `side = "both"` (a node is placed and ticked by an integrated server, which belongs to the client installation), `capabilities = ["registries"]` (fixed shared value) |

### 4. Old injection → new surface

| Old injection (helper) | New surface | Notes |
|---|---|---|
| `embedded_content.rs` (`content_root` HEAD, `native_data!`, `.horizon-cache`) | **gone** | one package carries `assets/` + `data/`; nothing is written to a cache and no dev list is appended |
| `block_entity.rs` (`block_entity`, HEAD, gave node **and** connector an entity) | `Hooks::register`: `registrar.block_entity_type("laser_node").blocks(&["laser_node"]).build()` + `registrar.block_entity_part(&kind, Node::new(queue))` | a declared type starts with an empty compound, so no `block_entity` hook is needed; the **connector deliberately has none** (its `facing` is a block state and it holds no data) |
| — | `BlockEntityPart::block_entity_ticks` → `event.ticks = true` | a Part method: the node ticks so its network can be found |
| — | `BlockEntityPart::block_entity_tick` → queue `event.pos` for the level in place | there is no way to enumerate a level's block entities, so 0.1.0's global scan became this queue |
| `level_tick.rs` (`level_tick_post` HEAD) | `Hooks::level_tick_post(host: HostSide, event: &mut LevelTickPostEvent)` | `event.level: LevelRef`; drain the queue, walk each network, one **transaction** per network |
| `right_click.rs` (`right_click_block` HEAD) | `Hooks::right_click_block(host: HostSide, event: &mut RightClickBlockEvent) -> Flow` | `event.click`: `pos`, `hit.face` (the `[i32;3]` normal, unchanged), `hand`, `stack`, `player`; `Flow::Cancel` takes the click |
| `register.rs` (`register_commands` HEAD) | `Hooks::register_commands` → `Command::new` / `Command::op(usage, 2)` | same six usages, same level 2 on the administration ones |
| `perform.rs` (`perform_command` HEAD) | `Hooks::run_mod_command` → `Flow` | `perform_command` no longer exists; the invocation carries parsed `literals` and typed `arguments` |
| `support.rs` (`Game<'_>` + `static`-free functions) | `Node { queue: Arc<Mutex<Queue>> }` + plain functions over `&mut dyn ServerHost` | the macro boxes one `Default` `Mod`; the Part gets a clone of the same `Arc` in `register` |

### 5. What changed in the glue's behaviour (not in `runtime.rs`)

- **Containers are the `ITEMS` capability**, not `native_container_slots`/`native_move_items`:
  `level.capability(host, &ITEMS, pos, Some(Direction::ALL[opposite(face)]))` gives a side-filtered
  `ResourceHandler<ItemResource>` (`size`/`resource`/`amount`/`extract`/`insert_any`). It answers
  `None` for a level that is not in place, which is why the pass belongs in `level_tick_post`.
- **One transaction per network per tick.** A card's move is: extract from the source slot, insert
  into the destination, and **put the refused remainder back into the source** — all inside the
  network's transaction, so a full target cannot lose an item and an aborted pass moves nothing.
  0.1.0 relied on `native_move_items` putting the item back.
- **Cards are written with `replace_data`**, the same transactional load and client update as
  `/data merge block`. Replacing (not merging) the payload is what makes `remove` really drop the
  key instead of leaving the old card behind; `set_changed`/chunk marking come with it, so the old
  `game.world.modified` insert is gone.
- **The node's tick no longer writes anything**: it queues. The network's pass runs once at the end
  of the level's tick, in game-time order, exactly as before.
- **The connector no longer has a block entity** (see the table above). Its model, its `facing`
  state and `/laserio face` are unchanged.
- **`/laserio` parsing is typed**: `info`/`card`/`remove`/`mode`/`rate`/`face` are registered
  usages, and the handlers read `pos: block_pos`, `side: word`, `mode: word`, `amount: integer`
  by name. The readout text is byte-for-byte 0.1.0's (`Laser Node at 1,100,0: targets 2,100,0
  east`), so the e2e's assertions still match.

### 6. Ladder measured for 0.2.0

Run in the port, `CARGO_INCREMENTAL=0`, each inside a `build-slot.sh run` lease (logs in
`ports/_shared/evidence/laserio/`):

| Step | Command | Result |
|---|---|---|
| Runtime unit tests | `cargo test` | **10 passed**, 0 failed (`sdk-test.log`, `sdk-ladder.log`) |
| Lints | `cargo clippy --all-targets -- -D warnings` | exit 0, **0 warnings** (`sdk-clippy.log`) |
| Formatting | `cargo fmt --check` (never `--all`: trap 4) | `fmt_exit=0` (`sdk-fmt.log`) |
| Package | `rm -f Cargo.lock; cargo horizon-mod build` | `target/horizon-mod/laserio.hmod`, EXIT 0 (`sdk-build.log`) |
| Registry check | `cargo horizon-mod check laserio.hmod` | `laserio 0.2.0 (native-mod, format native-1/0b14f8a/e59da90, for 26.3)`, **46,253 B**, sha256 `c84be8b854bde485bb8b030db42ddb36ed9a6d5810a716240c48438fdd32870f`, **EXIT 0** (`sdk-check.log`, `sdk-check-json.log`) |
| What it uses | the package's `uses.json` | **318** surface entries (`sdk-uses.json`), including `hook:block_entity_ticks`, `hook:block_entity_tick`, `hook:level_tick_post`, `hook:right_click_block`, `hook:register_commands`, `hook:run_mod_command`, `capability:horizon:items` |
| Fits the pinned build | `cargo horizon-mod fits laserio.hmod --build nightly` | `0b14f8a  made for`, EXIT 0 (`sdk-fits.log`) |
| Reproducible | `cargo horizon-mod build` again | byte-identical, same 46,253 B and sha256 |
| Fresh clone | `.horizon/`, `target/`, `Cargo.lock` removed, then `cargo horizon-mod build` | SDK fetched by itself; same size, same sha256 (`sdk-fresh-clone.log`) |
| `runtime.rs` untouched | `cmp` against the retired copy and `unzip -p … \| sha256sum` | `45627ed6…dce5` in all three places (`sdk-runtime-sha256.txt`) |
| Package contents | `unzip -l laserio.hmod` | 46 entries: 6 root documents (`horizon-mod.toml`, `Cargo.toml`, `LICENSE`, `LICENSE-NOTICE.md`, `README.md`, `uses.json`), 3 `src/`, 24 `assets/`, 13 `data/`; **no `Cargo.lock`** |
| Skills line | `python3 ports/tools/check-skills.py --notes ports/laserio` | `ok laserio/notes.md: Skills line present` |

### 7. Traps, all hit here (1–15 are the reference's and were re-confirmed; 16–25 are this port's)

1. A leftover old path refuses the package (`unexpected package path: mixins/laserio/runtime.rs`):
   move `mixins/`, the `.hnmod` and `content/` **before** the first build.
2. A 38-character hash reads as missing pins — copy the full 40-hex commits from `sdk.json`; the
   mixins commit is `e59da90…`, not the old campaign pin.
3. `cargo horizon-mod check` with no file checks **wasm**; `check <file.hmod>` is the package check.
4. `cargo fmt --all` formats the SDK's crates through the path dependency; use `cargo fmt`.
5. A packed `Cargo.lock` changes the artifact: `rm -f Cargo.lock` right before the build, and keep
   `/Cargo.lock` in `.gitignore`.
6. `side` is the installation side: a node is ticked by an integrated server, so `"both"`.
7. `capabilities = ["registries"]` is mandatory even for a mod that registers nothing.
8. `runtime.rs` must be `pub mod runtime;` (a private module dead-codes every `pub` item).
9. `Hooks` is `Send + Sync`: the session state is a `Mutex`, and the Part shares it through an
   `Arc<Mutex<…>>` cloned in `register`.
10. `#[non_exhaustive]` enums need a wildcard arm.
11. The context types changed shape (`LifecycleContext { authority, epoch, tick }`, `get()`).
12. A `WorldOnly` host method is refused in the registration phase (do not move passes into
    `register`).
13. No `rust-toolchain.toml`: the pinned commit and the launcher decide the toolchain.
14. `cargo horizon-mod build` *does* pack a native project, contrary to the pinned `docs/mods.md`.
15. The in-game e2e needs a **launcher-built** game.
16. **`JavaString` is `From<&str>`, not `From<String>`.** `card_key(face).into()` on a `String`
    fails E0277; write `card_key(face).as_str().into()`. (`Compound`'s `get`/`insert` take a
    `JavaString`, so this bites every dynamic key — the six face keys are exactly that.)
17. **`cargo horizon-mod check --uses <file>` compiles the SDK instead of reading the file.**
    `--uses` *before* the positional file means "check the project, print what it uses", i.e. the
    wasm trap again (it went to crates.io and rebuilt the api crates) and it leaves a `Cargo.lock`
    behind — delete it before packaging. The uses list is the `uses.json` **inside** the package:
    `unzip -p laserio.hmod uses.json`.
18. **`clippy::too_many_arguments` is a design signal, not noise.** The card pass started at 8
    arguments; grouping the pass's invariants into `struct Pass<'a> { lasers, level, network }`
    fixed the lint and made the transaction body readable.
19. **`BlockClick.hit.face` is the `[i32; 3]` normal**, exactly what `face_of_normal` took from the
    old hook, so the face mapping carried over unchanged. `click.stack` is `Option<&ItemStack>` and
    `click.hand` says which hand — the old `native_held()` gave neither.
20. **A per-tick machine needs a block entity type declared in code**: `registrar.block_entity_type`
    `.blocks(&["laser_node"]).build()` plus `block_entity_part`, and its `block_entity_ticks` is
    where the type opts in. There is no data-file declaration.
21. **A level's block entities cannot be enumerated.** 0.1.0 scanned `game.world.block_entities`;
    the SDK has no equivalent, so the node's tick queues its position and `level_tick_post` drains
    it per level (`LevelRef` keyed), exactly as `integratedtunnels` learned.
22. **`perform_command` is gone** → `run_mod_command` with parsed `literals` and typed arguments;
    the args are read by name (`pos`, `side`, `mode`, `amount`), so the old free-text `split` of
    `/laserio` is gone with it.
23. **Containers are the `ITEMS` capability**, and the capability answers `None` outside the level
    in place — which is why the pass must stay in `level_tick_post` and must not be moved into the
    block entity tick (where the ticking entity is also out of the world).
24. **`replace_data` is the write for a card that can be removed.** `merge_data` cannot delete a
    key, so `remove` would leave the saved card behind.
25. **`cargo horizon-mod build` packs every root document and `src/`.** Rewrite `README.md` (it
    described `mixins/` and `content/`) before building and read `unzip -l` afterwards: a stale root
    file ships inside the package. `FINDINGS.md`, `notes.md`, `VALIDATION.md` and `tools/` are not
    packed.

### 8. Changelog / supersede text (for the resubmission that replaces #872)

> **0.2.0 — republished as a native `.hmod` (the SDK format).** Horizon's mod-API merge retired the
> `.hnmod` container, so this release replaces the closed submission #872 with one flat `.hmod`
> that carries the laser node, the laser connector, the item card, the logic chips, their models,
> textures, lang, recipes and loot **together with the code** — the embedded-content workaround of
> 0.1.0 (a second `.hmod` inside the bundle, written to `.horizon-cache` at start) is gone, and one
> file installs both halves. Built against SDK nightly `0b14f8a` (mixins `e59da90`, api 0.2, format
> native-1). Behaviour is unchanged: an extract item card moves its amount — one item at the shipped
> default, up to 64 after `/laserio rate` — out of the inventory on its side into the inventories its
> network reaches (a node's insert card sides and a laser connector's facing side) once every 20
> ticks, nothing is extracted unless a destination accepts it, and `/laserio info` reports the
> cards, the network, the targets and each card's amount and cadence. Every move of a network now
> shares one transaction per tick, so a full target can never lose an item. `src/runtime.rs` is
> byte-identical to 0.1.0 and keeps its 10 tests.

### 9. Gaps this migration adds to the slice's list

- **The in-game e2e was not re-run** (trap 15): a native package is compiled into the client by
  `horizon-launcher native-build <port> --instance <i> --trust-native-code`, and
  `horizon-launcher` is not installed in this environment. `tools/e2e.sh` keeps A–F's assertions,
  takes `GAME=<launcher-built client>` (no `--dev-mod`: the package carries the content) and an
  optional `CONTROL_GAME=<unmodded client of the same build>` for the negative control; G now
  asserts the package's structure instead of an embedded copy. The 0.1.0 run stands as the
  behaviour's evidence until that run is recorded.
- **`can_take` is always `true`** for the `ITEMS` handler, which is already side-filtered: a mod
  container that lists a slot through a side but refuses the extract makes that card idle for the
  tick (no fallback to the next slot). Narrower than 0.1.0's per-slot `can_take`; recorded rather
  than worked around.
- **The connector has no block entity** any more (0.1.0 gave it one through the `block_entity`
  hook). Nothing in this slice read it; a later slice that stores per-connector state (advanced
  pairing) must declare one.
- **The source item may leave and return within one operation** when a destination refuses part of
  the budget: the move is extract → insert → return-the-rest in one transaction. Observably the
  same as 0.1.0's `native_move_items`, but a comparator that samples mid-transaction would see it.
- **A command acts on the level in place.** `/laserio face` writes through
  `ServerHost::set_block_property`, which acts on the level the server ticks now; a command run in a
  parked dimension finds "no laser connector there" instead of writing the wrong level. Single
  player and a LAN host are unaffected; it is recorded rather than worked around.
- **`/laserio remove` on a side with no card says so** ("the east side has no card") instead of
  "card on the east side removed" as 0.1.0 did: the same state, an honest line.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion (this migration — the recipe is fixed, so no design choice was open and `brainstorming` did not apply; the 0.1.0 record below also lists `brainstorming`); BeautifulRust/rust-best-practices,rust-port

## Review fixes (2026-11-18) — registry review #1208

| Finding | Fix | Test / proof |
|---|---|---|
| `src/laser.rs:327` — the extract card committed the source extraction even when the destination refused and the source could not take the remainder back (an extraction-only slot such as a furnace output could lose items) | a move now takes no more than the destination reports room for (`runtime::movable` + `room_for`), puts the refused part back, and **aborts the network's transaction** when even that fails, so nothing of the tick moves instead of an item being lost | `runtime::tests::a_move_takes_no_more_than_the_destination_has_room_for` (watched failing); the e2e fills the destination and asserts the furnace output keeps its item |
| `src/lib.rs:57` — the right-click hook fired for spectators and installed a card | `place_card_from_item` refuses a spectator and a player the game will not let use the card at that position (`may_install` + `mayUseItemAt`) | `laser::tests::{a_spectator_cannot_install_a_card, a_player_the_game_refuses_to_use_the_item_cannot_install_a_card}` |

**Found while proving the leg:** the 8 s operation sample counted 10 changes on this box (the
bound was 5–9); widened to 5–11 and the rate-4 sample to 3–8, still failing a per-tick or a
stopped card. A new phase D3 primes a furnace output and a full chest: the ingot stays in the
furnace, which the old extraction-first code lost. **Ladder:** 13 tests, clippy `-D warnings` 0,
`fmt --check` clean, two builds byte-identical, `check` and `fits` exit 0;
`launcher-game.sh run laserio` → `PASS` + `EXIT:0`, `GAME=$CONTROL_GAME` → `EXIT:1`
(`../_shared/evidence/laserio-e2e/`).

Package 0.2.1: **47,303 B**, SHA-256 `d6ecb42221cab8a18d8e714a4141a7c4b05c3a2507371a1f41f0e3628e628a16`;
a second build is byte-identical (`cmp`), `check` and `fits` exit 0.

## Verification (0.1.0, the retired `.hnmod`)

Pin **`1d63e0a5a37a7a708eb0b32b49bf0dfeb28ed8a9`**, mixins
**`5a64af938ec86b00d53d16a408aabc0038fb3e57`** (schema 6). Every build, test
and e2e ran through `ports/tools/build-slot.sh` (`CARGO_INCREMENTAL=0`, no bare
cargo, no `--target-dir`); the in-game run used the pin-matched shared
`horizon-ctl` (`ports/_shared/bin/horizon-1d63e0a5/horizon-ctl`) and the
port-built fast game, built and run in **one** e2e lease.

### Ladder

| Step | Command (through the slot runner) | Result |
|---|---|---|
| runtime RED | `cargo test --offline` (port) | `exit=101`, **75** `error[E…]` — the API did not exist yet (`evidence/laserio/runtime-red.log`) |
| runtime GREEN | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --locked --offline` | `fmt_exit=0`, `clippy_exit=0`, **10 passed**, 0 failed — `evidence/laserio/runtime-green.log` |
| stage | `python3 tools/horizon.py stage` | `stage_changed: true`, 151 s, the plan's **2 modules / 5 injections** accepted by the planner |
| check | `python3 tools/horizon.py check` | `cargo_exit: 0`, **0 warnings** — `evidence/laserio/check.log` |
| embedded tests | `python3 tools/horizon.py test` (`--lib game::laserio::tests`) | **10 passed**, 0 failed, 1240 filtered — `evidence/laserio/test-embedded.log` |
| fast build | `python3 tools/horizon.py build` | `cargo_exit: 0` — `evidence/laserio/build.log` |
| content `.hmod` | `tools/package.sh` (`cargo-horizon-mod build` + `check`) | **19,421 B**, SHA-256 `3a86b149b2dcc126abfe98bf321fb03b2fa39516d16e4f89269c68ffba8ba219`, **38 entries**, `laserio 1.9.11 (mod, API 0.2, both)`, "no code: content only" |
| native `.hnmod` | `tools/package.sh` (`tools/package.py`) | **13,051 B**, SHA-256 `855c8aec5fc8435e76cbcea063650734bf9ec4a21c94603df874e144e5e87fe4`, **9 entries**; re-packaging reproduces the same bytes; `horizon-native.json` pins `horizon` `1d63e0a5…`, `mixins` `5a64af93…`, `game` 26.3 |
| content carry check | `python3 tools/carry_content.py --check` | `ok 38 files, 70436 bytes` — content/ is exactly the jar + port-owned files |
| e2e | `build-slot.sh run … --step e2e` — `tools/e2e.sh` | **PASS**, `EXIT:0` — `evidence/laserio/e2e.log` |
| selftest | `SELFTEST=1 tools/e2e.sh`, same lease | **`FAIL: SELFTEST: the target chest holds 11 stone, so the check is alive`**, `EXIT:1` — `evidence/laserio/e2e-selftest.log` |
| `.hmod` load check | `tools/hmod-load.sh` (shared game, `--dev-mod content/laserio.hmod`) | `PASS`: the package registers `laserio:laser_node`, `laserio:laser_connector` and `laserio:card_item`; `EXIT:0` — `evidence/laserio/e2e-hmod.log` |
| `.hmod` negative control | same script, second world **without** `--dev-mod` | `PASS`: `Unknown block type 'laserio:laser_node'`, `Unknown item 'laserio:card_item'`, block is air; `EXIT:0` (same log) |
| e2e log audit | `python3 ports/tools/check-e2e-logs.py laserio --strict` | `logs=4 ok=4 missing-exit=0 bad-exit=0` |
| skills gate | `python3 ports/tools/check-skills.py --notes ports/laserio` | `ok laserio/notes.md: Skills line present` |
| submission gate | `python3 ports/tools/upstream_ready.py laserio` | **BLOCKED** at the split (the registry takes one file; see slice 1b below) |

### Slice 1b — one `.hnmod`: the embedded content (2026-11-10)

The registry stores **one `file` per version**, and the unified `.hmod` route is closed by
measurement: the game loads it, the registry index and the launcher refuse it. So the port
adopted the **AE2 pattern** (`ARCHITECTURE.md` §8 "Embedded content works", proved on
`charginggadgets`/PR #526): the built content mod travels **inside** the `.hnmod`.

- `mixins/laserio/data/laserio-content.hmod` — the built `content/laserio.hmod`,
  byte-identical (19,421 B, SHA-256 `3a86b149…`); it is a **build input** of the bundle, not a
  second deliverable.
- `mixins/laserio/embedded_content.rs` — one helper: `horizon_client::native_data!("laserio",
  "laserio-content.hmod")` compiles the file in; at start it is written to
  `.horizon-cache/laserio-embedded-content.hmod` when the copy on disk differs, the path is
  appended to the dev list, and `content_root(root, enabled, with)` is called. If the write
  fails the helper logs and returns `Continue`, so the game keeps its normal (contentless)
  load — that path is the control in the e2e.
- One `[[injection]]` (`id = "embedded-content"`, `kind = "HEAD"`, `cancellable = true`,
  `target = "horizon_client::game::mods::content_root"`, bindings `root`/`enabled`/`dev`) —
  the pin's documented raw-target exception for this hook.
- `tools/package.py` packs the bundle's `data/` folder as `mixins/<id>/data/…` (the pin's
  "Data files" rule) and **refuses** a `data/` copy that differs from `content/laserio.hmod`,
  or a missing one when the plan injects `content_root`. `tools/package.sh` rebuilds the
  `.hmod` first, `cmp`s it against the `data/` copy, packs the `.hnmod`, then runs
  `cargo horizon-mod check laserio.hnmod --kind native-mod`.

Nothing in the behaviour changed: same hooks, same runtime, same content; this slice only
moves the content inside the one file. The `.hnmod` grew from 13,051 B / 9 entries to
**28,783 B / 11 entries** (the embedded `.hmod` plus the helper).

### Ladder, slice 1b

| Step | Command (through the slot runner) | Result |
|---|---|---|
| crate ladder | `cargo fmt --check`, `clippy --all-targets --locked --offline -- -D warnings`, `cargo test --locked --offline` | `fmt_exit=0 clippy_exit=0 test_exit=0`, **10 passed** — `evidence/laserio/embed-ladder.log` |
| stage | `python3 tools/horizon.py stage` | `stage_changed: true`, the plan's **2 modules / 6 injections** accepted — `evidence/laserio/stage.log` |
| check | `python3 tools/horizon.py check` | `cargo_exit: 0` — `evidence/laserio/embed-check.log` |
| embedded tests | `python3 tools/horizon.py test` | `cargo_exit: 0` — `evidence/laserio/embed-test.log` |
| fast build | `python3 tools/horizon.py build` | `cargo_exit: 0` — `evidence/laserio/embed-build.log` |
| package | `tools/package.sh` (`.hmod` → `data/` → `.hnmod` → check) | `.hmod`/`data/` `3a86b149…` (38 entries), `.hnmod` **28,783 B** SHA-256 `eff433749b8a4ba2a0fd29ba09e4e715eab0141fb12a72c9bc8c912988fccd53`, **11 entries** — `evidence/laserio/embed-package.log` |
| native check | `cargo horizon-mod check laserio.hnmod --kind native-mod` | `laserio 0.1.0 (native-mod, format native-1/1d63e0a5a37a7a708eb0b32b49bf0dfeb28ed8a9/5a64af938ec86b00d53d16a408aabc0038fb3e57, for 26.3)` — same log |
| e2e (no `--dev-mod`) | `build-slot.sh e2e … -- tools/e2e.sh` (`EMBEDDED=1 CONTROL=1`) | **PASS**, `EXIT:0` — `evidence/laserio/e2e-embedded.log` |
| e2e control | same run: `.horizon-cache` is a plain file | `Unknown block type 'laserio:laser_node'`, `Unknown item 'laserio:card_item'`, block stayed `minecraft:air` |
| selftest | `SELFTEST=1 CONTROL=0 tools/e2e.sh` | `FAIL: SELFTEST: the target chest holds 10 stone, so the check is alive`, `EXIT:1` — `evidence/laserio/e2e-embedded-selftest.log` |
| e2e log audit | `python3 ports/tools/check-e2e-logs.py laserio --strict` | `logs=5 ok=5 missing-exit=0 bad-exit=0` |
| submission gate | `python3 ports/tools/upstream_ready.py laserio` | **READY** (exit 0) |

The pre-embedding runs are kept as `evidence/laserio/e2e-pre-embedding.log` and
`e2e-pre-embedding-selftest.log`; their scenario loaded `content/` with `--dev-mod`.
`tools/e2e.sh` now defaults to `EMBEDDED=1` (no `--dev-mod`, content from the bundle) with
`CONTROL=1`, and still accepts `EMBEDDED=0` for the old dev-mod path.

### In-game transcript, one file (quoted from `evidence/laserio/e2e-embedded.log`)

```
== control: the same game with no embedded content file ==
  launch: no --dev-mod; the bundle carries its own content
  setblock reply: {"chat":["Unknown block type 'laserio:laser_node'","...k 4 100 0 laserio:laser_node<--[HERE]"],"ok":true}
  give reply: {"chat":["Unknown item 'laserio:card_item'","give @s laserio:card_item 1<--[HERE]"],"ok":true}
  without the embedded file: no block, no item (block 4,100,0 = minecraft:air)
  embedded content: 19421 B at /tmp/opencode/laserio-home.jSnzll/.horizon-cache/laserio-embedded-content.hmod, identical to content/laserio.hmod
== A: a card moves 20 stone through the connector ==
  Laser Node at 1,100,0: west extract channel 0, 1 item(s) every 20 ticks
  Laser Node at 1,100,0: targets 2,100,0 east
  source before: 19, target before: 1
  9 operations in 8 s at 1 item each: source 10, target 10
  source after: 0, target after: 20
== A2: /laserio rate 4 moves four items per operation ==
  4 operations in 6 s at 4 items each: target 40
== G: one file — the .hnmod carries the content, and it is the only content mod ==
  /home/deepseek/atm10/ports/laserio/laserio.hnmod: 11 entries, mixins/laserio/data/laserio-content.hmod sha256 3a86b149…
  content mods in the run's home: /tmp/opencode/laserio-home.jSnzll/.horizon-cache/laserio-embedded-content.hmod
PASS: ... the content came from the embedded copy inside the one delivered .hnmod and was unknown when it could not be written
EXIT:0
```

That is the fail-capable pair this slice needs: **with** the one `.hnmod` installed and no
`--dev-mod` the blocks, the items and the transfer all work; **without** the embedded file
(write impossible) both ids are unknown, so the content demonstrably comes from inside the
bundle and not from anything else on disk.

The first e2e attempt failed on an over-strict assertion of mine — it read the
source chest *after* the card had already started, so it saw 18 + 2 rather than
20 + 0.  The transfer was working; the check now asserts the two chests hold 20
together (`evidence/laserio/first-attempt.log` keeps the run).

`tools/test_template.py`/`test_stage.py` from the scaffold are not this ladder;
they are the template's own fixtures. The staged check/test/build above is the
evidence (as `enderio`/`moderndynamics` record for the same scaffold).

### In-game scenario (quoted from `evidence/laserio/e2e.log`)

```
== A: a card moves 20 stone through the connector ==
  Laser Node at 1,100,0: west extract channel 0, 1 item(s) every 20 ticks
  Laser Node at 1,100,0: targets 2,100,0 east
  Laser Node at 1,100,0: network 1,100,0 2,100,0
  Laser Node at 1,100,0: cards west extract channel 0
  Laser Connector at 2,100,0: facing east
  source before: 18, target before: 2
  9 operations in 8 s at 1 item each: source 9, target 11
  source after: 0, target after: 20
== A2: /laserio rate 4 moves four items per operation ==
  Laser Node at 1,100,0: west extract channel 0, 4 item(s) every 20 ticks
  4 operations in 6 s at 4 items each: target 40
== B: a node without a card moves nothing (control) ==
  Laser Node at 8,100,0: cards none
  source: 4, target: 0
== C: a card whose network has no connector moves nothing (control) ==
  Laser Node at 14,100,0: targets none
  source: 4, target: 0
== D: a full target refuses the items (control) ==
  Laser Node at 24,100,0: targets 25,100,0 east
  source: 4, target stone: 0, target dirt: 1728
== E: the card, its mode and its rate survive a relaunch ==
  Laser Node at 1,100,0: west extract channel 0, 4 item(s) every 20 ticks
== F: right-clicking a node with an item card places it (upstream's path) ==
  Laser Node at 32,100,0: south insert channel 0, 1 item(s) every 20 ticks
== G: a launch without --dev-mod does not know the content (control) ==
  setblock reply: {"chat":["Unknown block type 'laserio:laser_node'","...k 4 100 0 laserio:laser_node<--[HERE]"],"ok":true}
  give reply: {"chat":["Unknown item 'laserio:card_item'","give @s laserio:card_item 1<--[HERE]"],"ok":true}
  block 4,100,0 = minecraft:air (control)
PASS: an extract card moved 20 stone through a connector to a chest, exactly one item at each 20-tick operation and exactly four after /laserio rate 4, the readout showed the card, the rate and the target, the card survived a relaunch, a right-click placed a card, and a cardless node / an unlinked connector / a full target / a world without --dev-mod moved or knew nothing
EXIT:0
```

What the scenario proves: 20 stone reaches the target through the connector and
every sampled step is **exactly one item** at **one operation per 20 ticks**
(9 operations in 8 s, not 80); after `/laserio rate 4` every step is **exactly
four**; the readout names the card, its side, mode, channel, rate and the
target; the settings survive a relaunch; a right-click with the card places it;
a node with no card (B), a card whose network has no connector (C) and a full
target (D) move nothing while the source keeps its items; and a world without
the content package has neither the block nor the item (G). `SELFTEST=1` flips
the phase-A assertion and the run fails with `EXIT:1`, so the check can fail.

### Harness notes for the next slice

The arena is The End at y=100 with a stone floor at y=99 (ambient item entities
do not exist there). A native command must be typed with `ctl chat "/cmd"` (the
`perform_command` hook); `ctl command` bypasses it. `ctl interact X Y Z FACE`
only aims at a face visible from the player's eye, which is why `/laserio card`
exists for a card on an occluded side and the right-click path is proved on a
free-standing node. `ctl wait N` is ticks. `ctl give` lands on the next tick.

## Review repairs (PR #584)

1. Staging is the orchestrator's (horizon-mods#686).
2. *"Fix the original-project link … Also repair the truncated description"* —
   the entry links `https://github.com/Direwolf20-MC/LaserIO`, credits
   Direwolf20-MC, and the description is rewritten complete.
3. **[P2] "Skip empty slots while looking for an extraction candidate"** —
   **fixed**: `first_item` now takes the first *non-empty* takeable stack, so an
   empty earlier slot cannot stall a network.
4. **[P1] "Restrict remote mutation commands or enforce survival/proximity
   rules"** — **fixed**: `card`, `remove`, `mode`, `rate` and `face` are
   operator-only (level 2); `info` stays open.
5. **[P2] "Ship the required MIT notices"** — `mixins/laserio/LICENSE` and
   `NOTICE.md` travel inside the `.hnmod`, and both sit at the embedded content
   archive's root.

### Verification after the repairs

- Artifact: `laserio.hnmod`, 31,547 B, SHA-256 `347d66e5c45b2c320d149ff92fb138427336f49950d9752570cadbbff2967fa9` (rebuilt twice, identical bytes; `tools/package.py`; the embedded content equals `content/laserio.hmod`).
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test --locked --offline`: clean, 10 passed; the embedded run (`python3 tools/horizon.py test --horizon ports/_shared/pins/horizon-1d63e0a`) is 10 passed, 0 failed (`target/horizon-test.log`).
- `build-slot.sh e2e --job … --port ports/laserio -- tools/e2e.sh`: PASS, log `ports/_shared/evidence/laserio/e2e-repair.log` ends `EXIT:0` (`check-e2e-logs.py laserio --strict` exit 0).
- `python3 ports/tools/upstream_ready.py laserio` and `check-skills.py --notes ports/laserio`: exit 0.

## Repin slice — recut at 7ec3f5b (0.2.3, 2026-12-15)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. This slice is the
queue-repopulation recut: the manifest named retired pin `0a875da` (assets 404),
so `repin-port.sh laserio --bump patch --apply` flipped it to `7ec3f5b` and
0.2.2 → **0.2.3** (verified unused: registry main head is 0.2.2,
sha256 `b6950475…0ef5`, matching the old delivered package 50,349 B). No source
edits were needed — the additive pin move breaks nothing this port uses.

**Gate (first, logged in `ports/_shared/evidence/laserio-repop-gate/`):**
notes.md has no `## Next slice` section (grep: 0 matches; tail ends at the
PR #584 review repairs), so the scoped goal came from the Gaps list — gap 1
verbatim: "1. **Energy, fluid and chemical cards** (block-to-block FE works at
the pin via `native_move_energy`, API 142, so an energy card is a later
slice)." Per-part gate: the SDK at `7ec3f5b` does expose `mod_api::ENERGY` +
`move_energy` (`parts/energy.rs`), but **no vanilla block registers the ENERGY
capability** and upstream LaserIO ships no battery block, so an in-game proof
needs an invented source/sink — `blocked(no ENERGY-capable source/sink block in
the upstream jar)` for the proof leg. The code part is expressible but
unprovable in a single-mod game, so it is deferred rather than faked; the
landed subset is the recut with every prior headline leg re-proven at the new
pin. Licence MIT rank 0 (`licence-gate` exit 0), dispatch-gate exit 0
("OURS on main: publish an Update, never an Add"), author repo
`AdLf0208/laserio` (registry `source`), no open laserio PR on horizon-mods.

**Hosted ladder + e2e (Tier G primary, `gh-slice.sh`, ROUTE_DECISION
backend=github kind=full "GH primary (GH core 95%, Circle remaining
29631/30000)"):** run `49598262360` failed in the apt step
(`packages.microsoft.com … 403 Forbidden`, exit 100 — infra, before any port
code); run `49603126854` (manual-template fallback: apt update tolerated)
passed ladder + in-game phases A–H/R/L and failed only phase G (no root
`.hmod` in the author repo, `BUILD_PACKAGE_IF_MISSING=false`); run
**`49605944446` success** on `test/github-actions-laserio` @ `3364551`:
fmt/clippy clean, **18 unit tests passed**, e2e `PASS: … EXIT:0` (transfer
20 stone at 1/20-ticks then 4 after `/laserio rate 4`, channels route to
channel-3 only, no-destination extracts nothing, 4 shaped + smelting recipes
craft with ingredients consumed, both loot tables yield, control game knows
neither id), inverted SELFTEST `FAIL: SELFTEST: the target chest holds 10
stone, so the check is alive` + `EXIT:1`. Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-49605944446/` and
copied to `ports/_shared/evidence/laserio/repin-7ec3f5b/`. No `e2e-shots`
artifact was exported (harness captured no frames): text-log assertions only,
no visual claim.

**Package:** `cargo horizon-mod build` ×2 byte-identical, deployed at the port
root: `laserio.hmod` **50,349 B**, sha256
`95d422acf4d741b58567684615173611300e4333d53316bdc57801df1f1cf561`, version
inside 0.2.3, `7ec3f5b46c…/e59da909…`; `check` EXIT 0, `fits --build 7ec3f5b`
"made for".

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Filters slice — basic/mod/tag filters on extract cards (0.2.4, 2026-12-15)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.4:** an extract card can now carry one filter — basic (`item:<id>`), mod
(`mod:<namespace>`) or tag (`tag:<ns>:<path>`) — set with
`/laserio filter <pos> <side> <kind> <ns> <path>`, persisted beside the card
in the node's saved data (`filter_<face>`), shown in `/laserio info`, and
cleared when the card is removed; only matching stacks leave the source.
Count-cap, NBT-component and stock behaviours were gated and deferred (below),
not pin-blocked. Version 0.2.3 had merged on registry main (PR #2368,
mergedAt 2026-12-15T19:25:40Z) before this slice's bump was re-checked, and
0.2.4 was verified unused against main's entry — so the bump stands.

**Gate (first, logged in `ports/_shared/evidence/laserio-filters-gate/`):**
gap 3 verbatim: "3. **Filters** (basic/count/mod/NBT/tag) and the count/stock
behaviours." Upstream cites (analysis clone, since deleted): no filter item
accepts every stack (`BaseCardCache.java:216`); FilterMod matches creator mod
id (:219-225); FilterTag matches tag membership (:226-234); FilterNBT matches
component-type names (:235-242); basic/count otherwise compare item identity
(:240-248) with allow-list default true (`BaseFilter.java:74-75`); the count
cap is inserter-side (`ItemHandlerUtil.java:170-179`, insert only
`filterCount - alreadyInInv`); the extract scan skips stacks failing the card
predicate (`LaserNodeBE.java:962`). Landed code before this slice took the
first non-empty stack unfiltered and routed by channel only. Pin surfaces:
basic item-id match (`ItemResource::as_stack().item().id(host)`), mod
namespace (pure `namespace_of`, creator-mod equality approximated by
namespace — deviation recorded), tag membership (`host.tags()` route),
persistence (BE `Tag::String` beside `card_<face>`) — all expressible; count
cap and NBT component presence have surfaces but deferred semantics (below).
Energy-card row re-quoted short: `blocked(no ENERGY-capable source/sink block
in upstream jar)` — unchanged.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| basic filter | **landed + proven in game** — phase I below |
| mod filter | **landed** — `ItemFilter::Mod` + namespace unit tests; no dedicated in-game leg this slice |
| tag filter | **landed** — `ItemFilter::Tag` + unit test over the resolved membership flag; glue resolves membership via the host tag route; no dedicated in-game leg this slice |
| count filter / count cap | **deferred** — upstream caps on the inserter side (`filterCount - alreadyInInv`); this slice's destinations carry no per-card filter, so landing it needs the insert-side filter slice. Surface exists (`ResourceHandler::amount`); not pin-blocked |
| NBT filter | **deferred** — component-presence surface exists, but a faithful leg needs a component-carrying proof stack upstream's FilterNBT semantics can be read against; deferred, not pin-blocked |
| stock behaviours / stocker | **not ported** — gap 4 family, untouched |
| allow/deny inversion (`isAllowList=false`) | **not ported** — the port's one-entry filter is allow-list only; recorded deviation |
| multi-entry filter lists | **not ported** — one filter entry per card (upstream filter items hold a list); recorded in `runtime.rs` |

**TDD:** red first, hosted — run `49611492650` failed compile with 12 errors
(`cannot find type ItemFilter` / `namespace_of`, `EXIT:101`; log
`red-full.log` in the gate evidence) against the new unit tests, 18 baseline
tests intact. Green: **23 unit tests passed** (18 baseline + 5 filter tests:
spec round-trip/rejects garbage, basic accepts only its item, absent-item
accepts nothing, mod namespace, tag membership).

**Hosted proof (Tier G primary):** ROUTE_DECISION from the mirrored
`route-decision.txt`: `ROUTE_DECISION backend=github kind=full
run=49630077999` (`ROUTE_RATIONALE=full: GH primary (GH core 91%, Circle
remaining 29631/30000)`). Run **`49630077999` success** on
`test/github-actions-laserio` @ `2b3225f`: ladder fmt/clippy clean, 23 unit
tests, package build EXIT:0, e2e phases A/A2/B/C/D/D3/D2/E/F/H/H2/H3/**I/I2**/R/L/G
all green in the same run. Phase I quoted from the mirrored human log:
source primed `stone 20, dirt 20`; `/laserio filter … west item minecraft
dirt` answered in the readout as `west filter item:minecraft:dirt`; after
60+ ticks the target container JSON shows slot 0 `{"count":3,"item":
"minecraft:dirt"}` and no stone, the source container shows stone 20 and
dirt 17, and the harness counts read `source stone 20, source dirt 17,
target stone 0, target dirt 4` across the straddled final move (the
conservation assert `source dirt + target dirt = 20` passed on the final
read). I2 differential: the same rig unfiltered took stone first (target
stone 3, target dirt 0). SELFTEST inversion in the same run:
`FAIL: SELFTEST_FILTERS: the absent-item filter moved nothing (source stone
20, source dirt 20, target stone 0, target dirt 0), so the filter check is
alive` + `EXIT:1`. No `e2e-shots` artifact was exported (harness captured no
frames): text-log assertions only, no visual claim — stated honestly per the
screenshot protocol. Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-49630077999/` and
copied to `ports/_shared/evidence/laserio/e2e-filters-hosted*.log`;
`check-e2e-logs.py laserio --strict` exit 0 (10 logs ok).

**Package:** `cargo horizon-mod build` ×2 byte-identical, deployed at the
port root: `laserio.hmod` **53,978 B**, sha256
`1b62c31f637b05d5eaafa6af884c3a8f0898e98ce374a2fccbc639f4f8be7ceb`, version
inside 0.2.4, `7ec3f5b46c…/e59da909…`; `cargo horizon-mod check` EXIT 0
("Made for 7ec3f5b"); `verify-sdk-package.py laserio` exit 0.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Count-cap + NBT slice (0.2.5, 2026-12-15)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.5:** an insert card can now carry a count cap (`/laserio cap <pos> <side>
<n>`, persisted as `cap_<face>` beside the card/filter in the node's saved
data): it stops inserting once its destination already holds `n` of the item
being moved, counted slot by slot through the handler. An insert card's
filter now also judges what it accepts (upstream's inserter acceptance is the
same predicate as the extract scan), and a card can carry an NBT filter
(`/laserio filter … nbt <ns> <path>`) accepting only stacks whose own
component patch carries that component. Merge state re-checked at bump time:
PR #2389 "Update laserio 0.2.4" is **open** (mergedAt null) and registry
main's head is 0.2.3, so 0.2.5 was verified unused against main. The energy
row stands unchanged, re-quoted in the gate: `blocked(no ENERGY-capable
source/sink block in upstream jar)`.

**Gate (first, logged in `ports/_shared/evidence/laserio-countcap10-gate/`):**
the filters slice's deferred rows quoted exact (count cap inserter-side,
NBT component proof stack, stock/stocker gap 4, allow/deny and multi-entry
deviations standing). Upstream cites: `ItemHandlerUtil.java:170-179` inserts
only `filterCount - alreadyInInv` on the inserter side; `BaseCardCache.java:
111-128` (`getFilterAmt`: FilterCount → its stack's count, else infinite),
`:235-242` FilterNBT (stack component-type names intersect the filter's),
`:240-248` basic/count item equality; `LaserNodeBE.java:1689` inserter
acceptance by the same predicate as the extract scan. Landed code cited: the
0.2.4 acceptance predicate (`ItemFilter::accepts` + glue `first_item`),
`destination_order` channel routing, and `ResourceHandler::amount` (measured
in the filters gate, unused until now). Pin surfaces per part (SDK
`7ec3f5b`): per-destination persistence — BE `Tag::Int` `cap_<face>` beside
`card_<face>`/`filter_<face>` via the `replace_data` write; destination count
read — `ResourceHandler::amount(host, slot)` summed over slots holding the
moving item; insert tick route — `level_tick_post` → `run_pass` →
`run_card`, cap applied in the destination closure before extraction;
component-carrying stack route — `ItemResource` carries the stack's
components and `ItemResource::component(&ComponentId)` answers own-patch
presence. All expressible; nothing blocked.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| count cap (inserter side) | **landed + proven in game** — phase J below; pure `capped_insert` (incl. cap-below-preload) + `clamp_cap` unit tests |
| insert-side filter acceptance | **landed** — a node insert card refuses stacks its filter rejects (connectors relay unfiltered); exercised by J's dirt filter |
| NBT component filter | **landed + proven in game** — phase K below; `ItemFilter::Nbt` + `accepts_stack` unit tests |
| stock behaviours / stocker | **not ported** — gap 4 family, untouched |
| allow/deny inversion, multi-entry lists | **not ported** — recorded deviations stand (one allow-list entry per card) |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` — short re-quote only, unchanged |

**Deviation recorded:** the cap counts the moving item's amount already in
the destination (all slots, by item id) regardless of component patch; a
finally-faithful count would compare full `ItemStackKey`s when the count
filter's compare-NBT flag is set. The insert filter's tag/NBT facts are
resolved exactly as on the extract side (`stack_accepted`).

**TDD:** red first, hosted — run `49647934856` (ROUTE_DECISION
`backend=github kind=full`, override of the ladder route to Circle) failed
compile `EXIT:101` (`cannot find function capped_insert / clamp_cap`, `no
variant … Nbt`) against the new unit tests, 23 baseline tests intact in the
bytes. Intermediate hosted failures, each fixed before the green run:
`49650924293` (`Ord::min` is not const-stable in `capped_insert` — dropped
`const`), `49655276956` (clippy `collapsible_if` ×2 in the new slot scans —
let-else), `49657187964` (ladder green, phases J/K green, but the G leg
found no root `.hmod`: the harness now carries the `-f …laserio.hmod`
precondition line the workflow's package detection greps for, so the package
builds in-runner). Green: **26 unit tests passed** (23 baseline + 3 new:
cap room incl. below-preload, cap clamp/clear, NBT presence).

**Hosted proof (Tier G primary):** ROUTE_DECISION from the mirrored
`route-decision.txt`: `ROUTE_DECISION backend=github kind=full
run=49659182968` (`ROUTE_RATIONALE=full: GH primary (GH core 93%, Circle
remaining 29631/30000)`). Run **`49659182968` success** on
`test/github-actions-laserio` @ `0586fad` (gh-slice prepare bytes
`2c1ab84` + the recorded workflow adaptation of the filters precedent: the
inverted leg runs `SELFTEST=0 SELFTEST_COUNTCAP=1`): fmt/clippy/unit EXIT:0,
package build EXIT:0, e2e phases A/A2/B/C/D/D3/D2/E/F/H/H2/H3/I/I2/**J/K**/R/L/G
all green in the same run, `PASS:` + `EXIT:0`. Phase J quoted from the
mirrored human log: `before: source dirt 20, target dirt (preload) 18`;
readout `Laser Node at 72,100,0: north cap 20`; `after 80+ ticks (cap 20):
source dirt 18, target dirt 20`; `after 140+ ticks: source dirt 18, target
dirt 20` — exactly 20, nothing past the cap, source keeps the rest exact.
Phase K: prime reply `Replaced 1 slot(s) at 74, 100, 0 with [marked]`;
readout `west filter nbt:minecraft:custom_name`; `after 80+ ticks: source
stone 20, source dirt 15, target stone 0, target dirt 5`. SELFTEST inversion
in the same run: `after 80+ ticks (cap 10): source dirt 20, target dirt 18`
then `FAIL: SELFTEST_COUNTCAP: target stayed at 18 dirt with cap 10 below
preload 18 (source dirt 20), so the count-cap check is alive` + `EXIT:1`.
No `e2e-shots` artifact was exported (harness captured no frames): text-log
assertions only, no visual claim — stated honestly per the screenshot
protocol. Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-49659182968/` and
copied to `ports/_shared/evidence/laserio/e2e-countcap-hosted*.log`;
`check-e2e-logs.py laserio --strict` exit 0 (12 logs ok).

**Package:** `cargo horizon-mod build` ×2 byte-identical, deployed at the
port root: `laserio.hmod` **56,356 B**, sha256
`ad4ca26a0c8d8dc837fe4de5d71537b5073ebd41644f4beda7181a3298d59da7`, version
inside 0.2.5, `7ec3f5b46c…/e59da909…`; `cargo horizon-mod check` EXIT 0;
`verify-sdk-package.py laserio` exit 0 (1/1).

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Stock slice (0.2.6, 2026-12-16)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.6:** a card can now be a **stock** card (`/laserio mode <pos> <side>
stock`, `/laserio stock <pos> <side> <n>`, persisted as `stock_<face>`
beside the card/filter/cap in the node's saved data): with a filter on the
card it keeps the inventory on its side at `n` of the filtered item,
pulling only what is missing from the network's insert-side inventories
on its channel — the source keeps the rest. Merge state re-checked at
bump time: PR #2413 "Update laserio 0.2.5" is **open** (mergedAt null) and
registry main's head is 0.2.4, so 0.2.6 was verified unused against main.
The energy row stands unchanged, re-quoted in the gate:
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

**Gate (first, logged in `ports/_shared/evidence/laserio-stock11-gate/`):**
the count-cap slice's deferred rows quoted exact (stock/stocker gap 4,
allow/deny and multi-entry deviations standing). Upstream cites (fresh
shallow clone of LaserIO 1.9.11 @ `4d278a63`, deleted after recording):
STOCK is a transfer mode (`BaseCard.java:40`) collected as a stocker
(`LaserNodeBE.java:195-196`); a stock card requires a non-empty allow-list
filter (`LaserNodeBE.java:1456`); the count rule prunes items already at
their filtered count and otherwise takes
`min(desired - amtHad, extractAmt)` per operation
(`LaserNodeBE.java:1640-1658`); sources are channel-matched inserters
(:1688) checked by the same stack predicate; the desired count is the
FilterCount stack's count (`BaseCardCache.java:111-128`). Landed code
cited: `already_holding` (laser.rs:437-452) sums `ResourceHandler::amount`
(sdk `resource.rs:507`) — the `amtHad` count; `capped_insert`
(runtime.rs:289-301) is the same maths; `cap_<face>` persistence
(laser.rs:201-256) is the level route. Pin surfaces per part: stock level
persistence (`stock_<face>` `Tag::Int` via the same `replace_data` write),
stocked-inventory count (`already_holding`, landed), keep-at-level move
(pure `stock_want` + the `level_tick_post` pass), source pull (the
`run_card` transaction reversed: extract the wanted amount from an
insert/connector source, insert into the stocked side, put the refused
remainder back), card config (mode name `stock`, encoding bit 12 above
the amount field so pre-stock saves read back unchanged). All
expressible; nothing blocked for the landed subset.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| stock level keep-at-level (count analogue) | **landed + proven in game** — phase S below; pure `stock_want` (incl. below-preload) + saved-encoding tests |
| regulate (remove the excess above the level) | **not ported** — upstream's off-by-default flag (`StockerCardCache.java:9,13`, `LaserNodeBE.java:1354-1368`); deferred, not pin-blocked (the below-preload SELFTEST observes no removal) |
| exact mode (move only a full operation) | **not ported** — per-operation partial pulls stand (upstream's non-exact default) |
| basic-filter unbounded stock (no level) | **not ported** — the port's stock card needs an explicit level; no level (or no filter) is a no-op. Deviation recorded |
| sensors, redstone cards | **not ported** — gap 4 remainder, next slice |
| allow/deny inversion, multi-entry lists | **not ported** — recorded deviations stand (one allow-list entry per card) |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` — short re-quote only, unchanged |

**TDD:** red first, hosted — run `49662963075` (ROUTE_DECISION
`backend=github kind=full`) failed compile `EXIT:101` (`no variant Stock`,
`cannot find function stock_want`) against the new unit tests, 26 baseline
tests intact in the bytes. Green attempt 1 (`49666394752`) was behaviour-
green everywhere (phase S already exact) and failed only the fmt step on
one import line; its inverted leg also exposed a pre-existing harness
race at phase I (extract mode set before the filter, so one operation
could take the unfiltered stack) — the harness now sets each card's
filter before its mode in phases I/K/S. Green: **28 unit tests passed**
(26 baseline + 2 new: stock saved round-trip, stock want incl.
below-preload).

**Hosted proof (Tier G primary):** ROUTE_DECISION from the mirrored
`route-decision.txt`: `ROUTE_DECISION backend=github kind=full
run=49669723632` (`ROUTE_RATIONALE=full: GH primary (GH core 94%, Circle
remaining 29631/30000)`). Run **`49669723632` success** on
`test/github-actions-laserio` @ `4a6c501` (gh-slice prepare bytes
`abee953` + the recorded workflow adaptation: the inverted leg runs
`SELFTEST=0 SELFTEST_STOCK=1`): fmt/clippy/unit EXIT:0, package build
EXIT:0, e2e phases A/A2/B/C/D/D3/D2/E/F/H/H2/H3/I/I2/J/K/**S**/R/L/G all
green in the same run, `PASS:` + `EXIT:0`. Phase S quoted from the
mirrored human log: `before: source dirt 20, target dirt (preload) 18`;
readout `Laser Node at 82,100,0: north stock level 20`;
`after 60+ ticks (stock level 20): source dirt 18, target dirt 20`;
`after 120+ ticks: source dirt 18, target dirt 20` — exactly the level,
nothing past it, source keeps the rest exact; the target container JSON
shows slot 0 `{"count":20,"item":"minecraft:dirt"}`. SELFTEST inversion
in the same run: `FAIL: SELFTEST_STOCK: target stayed at 18 dirt with
stock level 10 below preload 18 (source dirt 20), so the stock check is
alive` + `EXIT:1`. No `e2e-shots` artifact was exported (harness captured
no frames): text-log assertions only, no visual claim — stated honestly
per the screenshot protocol. Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-49669723632/`
and copied to `ports/_shared/evidence/laserio/e2e-stock-hosted*.log`;
`check-e2e-logs.py laserio --strict` exit 0 (14 logs ok).

**Package:** `cargo horizon-mod build` ×2 byte-identical, deployed at the
port root: `laserio.hmod` **58,244 B**, sha256
`216f6d7901e91f73e5f036134daeaa6884aca751facc8300e10e51a09fa300d9`, version
inside 0.2.6, `7ec3f5b46c…/e59da909…`; `cargo horizon-mod check` EXIT 0;
`verify-sdk-package.py laserio` exit 0 (1/1).

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

## Sensor slice (0.2.7, 2026-12-16)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.7:** a card can now be a **sensor** (`/laserio mode <pos> <side> sensor`,
persisted as a mode bit beside the card/filter/cap/stock data): with a
filter on the card it publishes strength 15 on its channel while a stack
its filter accepts sits in the inventory on its side, 0 otherwise, and
moves no items. A card in **rsout** mode (`/laserio mode … rsout`) emits
its channel's network strength on its side (weak signal), and any extract
or stock card can carry a **redstone gate** (`/laserio gate <pos> <side>
off|low|high`, persisted in the card's saved integer): low runs only at
strength 0, high only above it, on the card's own channel. Version 0.2.7
was verified unused at bump and again at packaging: registry main's head
is 0.2.6 (PR #2413 merged 2026-12-16T01:24:05Z) and no 0.2.7 record exists
anywhere. The energy row stands unchanged, re-quoted in the gate:
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

**Gate (first, logged in `ports/_shared/evidence/laserio-topup-gate/`):**
the previous Next slice quoted verbatim (sensors and redstone cards, gate
`SensorCardCache`/`LaserNodeBE` sensor read + `BaseCardCache.setEnabled`
against the pin). Licence MIT rank 0 (`licence-gate` exit 0), dispatch-gate
exit 0 ("OURS on main: publish an Update, never an Add"), manifest already
at `7ec3f5b` (no recut), delivered 0.2.6 package re-measured 58,244 B /
`216f6d79…`. Upstream cites (fresh shallow clone of LaserIO 1.9.11 @
`4d278a63`, deleted after recording): SENSOR is a transfer mode
(`BaseCard.java:37-42`); `SensorCardCache` is an empty extractor subclass
and `extract()` skips sensors (`LaserNodeBE.java:212`); `senseItems`
needs a filter and matches on presence for a basic filter (:706-758);
`updateRedstoneFromSensor` publishes 15/0 (:684-696); redstone output
cards emit the network channel strength on their side (:439-478,
`LaserNode.java:140-164`); `setEnabled` gates mode 1 at strength 0 and
mode 2 above it, sensors always enabled (`BaseCardCache.java:96-109`).
Pin surfaces: `BlockPart::block_signal` + `is_signal_source` (written
signal; `LevelHost` cannot read a BE by position, so the tick pass mirrors
each rsout face's strength into shared state keyed by dimension id/pos/face
and wakes neighbours with `NeighbourUpdate::Neighbours` on change — the
ironfurnaces/modularrouters mirror pattern, including their warning that a
separate `block_part` attach on top of `block_entity_part` is refused as a
duplicate); sensed stacks through the landed `stack_accepted` scan.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| sensor mode (presence vs filter) | **landed + proven in game** — phase T below; pure `sensor_strength` + saved-encoding tests |
| redstone output (channel strength on a face) | **landed + proven in game** — rsout mode via the signal mirror; deviation: upstream's separate `CardRedstone` item is not ported, so output is a mode of the item card (the port's standing settings-in-BE deviation), weak only |
| redstone-mode gating (off/low/high) | **landed + proven in game** — phase T; pure `rs_enabled` table tests |
| sensor count-filter threshold (amt >= count, exact) | **not ported** — the port has no count-filter item spec (its count surfaces are the insert cap and stock level); presence (upstream's basic-filter branch) landed. Deviation recorded |
| redstone input cards (external signal -> channel) | **not ported** — upstream's separate `CardRedstone` input mode; `level.signal` surface exists, deferred not pin-blocked. Next slice |
| strong (direct, +15) output | **not ported** — weak only; recorded deviation |
| allow/deny inversion, multi-entry lists, fluid/energy sensor branches | **not ported** — recorded deviations stand |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` — short re-quote only, unchanged |

**Deviations recorded:** one channel per card serves item routing and the
redstone gate/sensor/output alike (upstream keeps a separate redstone
channel byte); a sensor with no filter never matches (upstream's
`senseItems` empty-filter branch); insert cards are not gated (upstream's
enabled flag is read on the extractor/stocker path this port operates).

**TDD:** red first, hosted — run `49690102421` (ROUTE_DECISION
`backend=github kind=ladder`) failed compile `EXIT:101` (`no variant Sensor
/ RsOut`, `cannot find function sensor_strength / rs_enabled`, no method
`with_rs_gate`) against the new unit tests, 28 baseline tests intact in the
bytes (an earlier attempt, `49688443805`, failed only the fmt step on the
new tests). Green attempts and their measured failures, each fixed before
the green run: `49695434451` (E0308: `event.dimension.key()` is a
`LevelKey`, mirror switched to dimension-id strings; `size`/`resource`
take `&mut dyn ServerHost`), `49696143036` (modded game died at launch —
the duplicate `block_part` attach; removed, the BE part routes BlockPart
hooks), `49696945674` + `49700377555` (phase K conservation sampled across
a move — settled polling on the captured sample), `49697967732` +
`49703881290` (flip-off clear: `ctl container` adds beside the dirt, plain
setblock is refused on a loaded chest — destroy-mode replace),
`49705019598` (player fell past the arena floor and died before phase R —
parks over the filled floor), `49706278343` (green everywhere but the
inverted leg failed on a gate-ordering race: extract mode was set before
its gate). Green: **31 unit tests passed** (28 baseline + 3 new: sensor/
rsout saved round-trip, sensor strength, gate table + clamp).

**Hosted proof (Tier G primary):** ROUTE_DECISION from the mirrored
`route-decision.txt`: `ROUTE_DECISION backend=github kind=full
run=49708190054` (`ROUTE_RATIONALE=circle token invalid/suspended -> GH`;
an auto-route Circle attempt this slice failed HTTP 401 and was recorded
before the GH override). Run **`49708190054` success** on
`test/github-actions-laserio` @ `659ecea` (gh-slice prepare bytes
`ee10987` + the recorded workflow adaptation: the inverted leg runs
`SELFTEST=0 SELFTEST_SENSOR=1`): fmt/clippy/unit EXIT:0, package build
EXIT:0, e2e phases A/A2/B/C/D/D3/D2/E/F/H/H2/H3/I/I2/J/K/S/**T**/R/L/G all
green in the same run, `PASS:` + `EXIT:0`. Phase T quoted from the
mirrored human log: unmatched — lamp
`minecraft:redstone_lamp[lit=false]`, sensed stone 20 dirt 0, extract
source dirt 20 target 0, readout `west sensor strength 0`, `south gate
high`; matched after priming 5 dirt — lamp `[lit=true]`, readout strength
15, gated extract moved (source 18, target 2); flipped off after the
sensed chest was destroyed and replaced empty — lamp `[lit=false]`,
sensed dirt 0, strength 0 again. SELFTEST inversion in the same run:
`FAIL: SELFTEST_SENSOR: the lamp stayed dark with the sensed chest holding
stone 20 and dirt 0 (extract source dirt 20, target dirt 0), so the sensor
check is alive` + `EXIT:1`. No `e2e-shots` artifact was exported (harness
captured no frames): text-log assertions only, no visual claim — stated
honestly per the screenshot protocol. Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-49708190054/`
and copied to `ports/_shared/evidence/laserio/e2e-sensor-hosted*.log`.

**Package:** `cargo horizon-mod build` ×2 byte-identical, deployed at the
port root: `laserio.hmod` **62,805 B**, sha256
`2ad31c6dac6555ff36498dc05b81da1779822481e68b87df60ea1eae9e09f893`, version
inside 0.2.7, `7ec3f5b46c…/e59da909…`; `cargo horizon-mod check` EXIT 0;
`fits --build 7ec3f5b` "made for".

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Rs-input slice (0.2.8, 2026-12-16)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.8:** a card can now be an **rs-input** (`/laserio mode <pos> <side>
rsin`, persisted as a mode bit beside the card/filter/cap/stock/sensor/
rsout data): each tick the pass reads the external redstone strength on
its side (`LevelRef::signal` at the neighbouring block, the pin's mirror
of upstream's `level.getSignal(pos.relative(direction), direction)`) and
folds it into its channel's network strength — the strongest publisher
wins per channel, clamped 0..=15 — so an rsout lamp or a high-gated card
on that channel follows a lever beside the node. Version 0.2.8 was
verified unused at bump and again at packaging: registry main's head is
0.2.6 and open PR #2488 carries 0.2.7. The energy row stands unchanged,
re-quoted in the gate: `blocked(no ENERGY-capable source/sink block in
upstream jar)`.

**Gate (first, logged in `ports/_shared/evidence/laserio-rsinput-gate/`):**
the sensor report's Next slice quoted verbatim (redstone input cards;
`populateThisRedstoneNetwork` input read gated against
`LevelRef::signal`). Licence MIT rank 0 (`licence-gate` exit 0),
dispatch-gate exit 0 ("OURS on main"), manifest already at `7ec3f5b` (no
recut), delivered 0.2.7 package re-measured 62,805 B / `2ad31c6d…`.
Upstream cites (fresh shallow clone @ `4d278a63`, deleted after
recording): input cards are `CardRedstone` transfer mode 0 and read
`level.getSignal(nodePos.relative(direction), direction)` per side,
folding the max per redstone channel into the network map
(`LaserNodeBE.java:313-349`; network merge :356-372). Pin surface settled
from pin source, not guessed: `LevelRef::signal(host, pos, direction)`
is `SignalGetter.getSignal(pos, direction)` including mods' `block_signal`
parts, and the pin's own neighbour scan queries each neighbour with the
reader→neighbour direction (`horizon-world` redstone.rs
`has_neighbor_signal`) — exactly upstream's call shape, and the same form
modularrouters uses. Deviation recorded: upstream keeps a separate
redstone channel byte; here the card's own channel is used (the sensor
slice's standing single-channel deviation), and the read includes this
network's mirrored rsout emission just as vanilla's includes the node's
own `getSignal`.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| rs-input mode (external signal -> channel) | **landed + proven in game** — phase U below; pure `fold_channel` + saved-encoding tests |
| sensor count-filter threshold | **not ported** — stands (no count-filter spec in the port) |
| strong (direct, +15) output | **not ported** — stands; next slice |
| allow/deny inversion, multi-entry lists, fluid/energy branches | **not ported** — recorded deviations stand |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` — short re-quote only, unchanged |

**TDD:** red first, hosted — run `49714055255` (ROUTE_DECISION
`backend=github kind=ladder`) failed compile `EXIT:101` (`no variant RsIn`,
`cannot find function fold_channel`) against the new unit tests, 31
baseline tests intact in the bytes. Green attempt 1 (`49715282107`) failed
compile `EXIT:101` on one E0502 (the readiness readout borrowed `host`
immutably inside `feedback`'s mutable borrow — hoisted the read). Green:
**33 unit tests passed** (31 baseline + 2 new: rs-input saved round-trip,
channel fold table).

**Hosted proof (Tier G primary):** ROUTE_DECISION from the mirrored
`route-decision.txt`: `ROUTE_DECISION backend=github kind=full
run=49715967298` (`ROUTE_RATIONALE=circle token invalid/suspended -> GH`).
Run **`49715967298` success** on `test/github-actions-laserio` @ `a53f96b`
(gh-slice prepare bytes `119a39e` + the recorded workflow adaptation: the
inverted leg runs `SELFTEST=0 SELFTEST_RSINPUT=1`): fmt/clippy/unit
EXIT:0, package build EXIT:0, e2e phases A/A2/B/C/D/D3/D2/E/F/H/H2/H3/I/I2/
J/K/S/T/**U**/R/L/G all green in the same run, `PASS:` + `EXIT:0`. Phase U
quoted from the mirrored human log: lever off — lamp
`minecraft:redstone_lamp[lit=false]`, extract source dirt 20 target 0,
readout `west rsin strength 0`; lever on (`minecraft:lever[face=wall,
facing=east,powered=true]`) — lamp `[lit=true]`, readout strength 15,
gated extract moved (source 19, target 2 at the echo sample); lever off
again — lamp `[lit=false]`, strength 0, source held at its flip value.
SELFTEST inversion in the same run: `FAIL: SELFTEST_RSINPUT: the lamp
stayed dark with the lever at 100 100 0 off (lamp …[lit=false], extract
source dirt 20, target dirt 0), so the rs-input check is alive` +
`EXIT:1`. No `e2e-shots` artifact was exported (harness captured no
frames): text-log assertions only, no visual claim — stated honestly per
the screenshot protocol. Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-49715967298/`
and copied to `ports/_shared/evidence/laserio/e2e-rsinput-hosted*.log`.

**Package:** `cargo horizon-mod build` ×2 byte-identical, deployed at the
port root: `laserio.hmod` **63,958 B**, sha256
`fdbabba5f74bef3ac396eb301e6d7d6ef1ae37b21cf4c39057cb86f610dac25e`, version
inside 0.2.8, `7ec3f5b46c…/e59da909…`; `cargo horizon-mod check` EXIT 0;
`fits --build 7ec3f5b` "made for".

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Strong slice (0.2.9, 2026-12-16)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.9:** an rsout card can now be **strong** (`/laserio strong <pos> <side>
on|off`, persisted as a flag in the card's saved integer beside its
mode/channel/amount/gate): its face answers direct reads with its channel
strength, so the solid block beside it becomes strongly powered and
carries the signal to the blocks beyond — upstream's `CardRedstone`
strong flag and +15 encoding, here decoded at the pin's `block_signal`
`direct` flag. Weak rsout faces now answer direct reads with 0 (the
upstream answer; this port previously answered the weak value), and when
a face changes into or out of strong the publish also wakes the block it
touches so it re-reads its strong neighbour. Version 0.2.9 was verified
unused at bump and again at packaging: registry main's head is 0.2.6 and
open PR #2488 carries 0.2.8. The energy row stands unchanged, re-quoted in
the gate: `blocked(no ENERGY-capable source/sink block in upstream jar)`.

**Gate (first, logged in `ports/_shared/evidence/laserio-strong-gate/`):**
the rs-input report's Next slice quoted verbatim (strong direct output;
gate `CardRedstone.getStrong` + `updateRedstoneOutputs` +15 encoding and
`LaserNode.getDirectSignal` against the pin's `block_signal` `direct`
flag). Licence MIT rank 0 (`licence-gate` exit 0), dispatch-gate exit 0
("OURS on main"), manifest already at `7ec3f5b` (no recut), delivered
0.2.8 package re-measured 63,958 B / `fdbabba5…`. Upstream cites (fresh
shallow clone @ `4d278a63`, deleted after recording): strong output cards
encode strength +15 (`LaserNodeBE.java:456-457`), `getRedstoneSide`
strips it for the weak answer and `getRedstoneSideStrong` tests >15
(:425-437), `getDirectSignal` returns the stripped value only when strong
else 0 (`LaserNode.java:160-164`). Pin surface: `BlockPart::block_signal`'s
`direct` flag distinguishes the two answers (the hook doc and
modularrouters' detector precedent, which also wakes the touched block on
strong changes — the propagation this slice needed for the lamp beyond
the stone).

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| strong rsout (direct + weak answers) | **landed + proven in game** — phase V below; pure `output_signal` table + strong-flag saved tests |
| weak rsout direct answer | **corrected to upstream** — direct reads now answer 0 (was the weak value); phase V's weak rig proves it |
| sensor count-filter threshold | **not ported** — stands (no count-filter spec in the port); next slice |
| allow/deny inversion, multi-entry lists, fluid/energy branches | **not ported** — recorded deviations stand |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` — short re-quote only, unchanged |

**TDD:** red first, hosted — run `49718051395` (ROUTE_DECISION
`backend=github kind=ladder`) failed compile `EXIT:101` (`no method
with_rs_strong / rs_strong`, `cannot find function output_signal`) against
the new unit tests, 33 baseline tests intact in the bytes. Green attempts
and their measured failures, each fixed before the green run:
`49720593733` (E0658: `i32::clamp` is not const-stable in
`output_signal` — manual clamp, the count-cap slice's wall),
`49723227274` (far lamp dark under strong: the publish woke only the node,
never the touched block — strong changes now also wake the block beyond,
modularrouters' pattern), `49724612093` (phase U flip snapshot raced the
lever-off landing — snapshots now taken only after strength 0 is proven,
in T and U alike). Green: **35 unit tests passed** (33 baseline + 2 new:
strong-flag saved round-trip, output-answer table).

**Hosted proof (Tier G primary):** ROUTE_DECISION from the mirrored
`route-decision.txt`: `ROUTE_DECISION backend=github kind=full
run=49725647800` (`ROUTE_RATIONALE=circle token invalid/suspended -> GH`).
Run **`49725647800` success** on `test/github-actions-laserio` @ `ecd0912`
(gh-slice prepare bytes `c0710fe` + the recorded workflow adaptation: the
inverted leg runs `SELFTEST=0 SELFTEST_STRONG=1`): fmt/clippy/unit EXIT:0,
package build EXIT:0, e2e phases A/A2/B/C/D/D3/D2/E/F/H/H2/H3/I/I2/J/K/S/T/
U/**V**/R/L/G all green in the same run, `PASS:` + `EXIT:0`. Phase V
quoted from the mirrored human log: weak rig with the lever on — near
lamp `minecraft:redstone_lamp[lit=true]`, far lamp `[lit=false]`,
above-stone lamp `[lit=false]`, readout `east rsout strength 15`; strong
rig — far lamp `[lit=true]`, above-stone lamp `[lit=true]`, near lamp
still lit, readout `east rsout strength 15 strong`; weak again — both far
lamps `[lit=false]`, near lamp still lit. SELFTEST inversion in the same
run: `FAIL: SELFTEST_STRONG: the far lamp stayed dark on the weak rig
(far …[lit=false], above-stone …[lit=false], near …[lit=true]), so the
strong check is alive` + `EXIT:1`. No `e2e-shots` artifact was exported
(harness captured no frames): text-log assertions only, no visual claim —
stated honestly per the screenshot protocol. Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-49725647800/`
and copied to `ports/_shared/evidence/laserio/e2e-strong-hosted*.log`.

**Package:** `cargo horizon-mod build` ×2 byte-identical, deployed at the
port root: `laserio.hmod` **65,400 B**, sha256
`2dad96c7f73f48fa4117c19af917715169eaec4b22a19c04495f05cb956b4665`, version
inside 0.2.9, `7ec3f5b46c…/e59da909…`; `cargo horizon-mod check` EXIT 0;
`fits --build 7ec3f5b` "made for".

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Count-filter slice (0.2.10, 2026-12-16)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.10:** a sensor card's count filter now matches at its threshold instead
of on mere presence: with a threshold set, the sensed amounts of every stack
the filter accepts are summed, and the sensor matches while that total is at
least the threshold, or exactly it when the threshold is exact
(`/laserio countfilter <pos> <side> <amount>`: positive = at least, negative
= exactly, zero clears; the readout prints `count 10` / `count 10 exact`).
Version 0.2.10 was verified unused at bump and again at packaging: registry
main's head is 0.2.9 (PR #2488, "Update laserio 0.2.9", merged
2026-12-16T03:52:34Z) and no laserio PR was open. The energy row stands
unchanged, re-quoted in the gate:
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

**Gate (first, logged in `ports/_shared/evidence/laserio-countfilter-gate/`):**
the strong report's Next slice, quoted verbatim (the notes tail):

> The sensor family's remainder — **the sensor count-filter threshold**
> (the strong slice's per-part table above: "sensor count-filter threshold
> (amt >= count, exact) — not ported … next slice"). Gate upstream first:
> measure `LaserNodeBE.senseItems`' FilterCount branch (:759-779: matched
> iff the sensed count reaches the filtered stack's count, or equals it
> exactly under the exact flag) against a count source this port can carry
> — its per-face stock level is the standing candidate (upstream's count
> lives in the filter item's stack; the port's settings live in the node's
> saved data, the recorded deviation).

Licence MIT rank 0 (`licence-gate` exit 0), `dispatch-gate` exit 0 ("OURS on
main: publish an Update, never an Add"), `precheck-mod` exit 3 ("already
ported" → continuation slice of `ports/laserio` only), manifest already at
`7ec3f5b` (no recut), delivered 0.2.9 package re-measured 65,400 B /
`2dad96c7…`. Upstream cites (fresh shallow clone @ `4d278a63`, 1.9.11,
deleted after recording): `LaserNodeBE.java:759` selects the FilterCount
branch; `:764` is the comparison
`amtHad < itemStack.getCount() || (sensorCardCache.exact && amtHad > itemStack.getCount())`
— i.e. matched iff `amtHad >= count`, and `amtHad == count` under exact;
the count is the filtered stack's count (`inventoryCounts.getCount(itemStack)`)
and `exact` is the sensor card cache's flag. Pin surface: none new — the
sensed inventory is the existing `ITEMS` capability scan, and the threshold
is the port's own saved data (the recorded settings-in-BE deviation), so
the part is expressible.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| sensor count-filter threshold (at least / exactly) | **landed + proven in game** — phase W below; pure `CountFilter::matches` + saved-int round-trip tests |
| count threshold on mod/tag/NBT filters | **landed** (the port's one filter entry applies to every kind; upstream only counts a FilterCount item) — not separately leged |
| and-mode, multi-entry filter lists | **not ported** — the standing one-entry deviation; counts fold every accepted stack |
| allow/deny inversion | **not ported** — recorded deviation; next slice |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` — short re-quote only, unchanged |

**Deviations recorded:** upstream's count lives in the filter item's stack
and `exact` is a separate card flag; here one signed int per side in the
node's saved data carries both (positive = at least, negative = exactly),
and the sensed count is the sum of every stack the filter accepts.

**TDD:** red first, hosted — run `879ce543-67db-48b2-b3bc-c8ffe1428908`
(CircleCI, ROUTE_DECISION `backend=circle kind=ladder`) failed compile
`EXIT:101` with 12 × `error[E0433]: cannot find type CountFilter in this
scope` against the new unit tests (fmt `EXIT:0`), 35 baseline tests intact
in the bytes. Green attempts and their measured failures, each fixed before
the green run: `93f6cdbc-8813-49a4-bacf-b057ddeff183` (CircleCI full) failed
compile `EXIT:101` `cannot find function write_node` at the one call site the
`NodeData` refactor had missed (`set_card_command`); `22b2fb5f-3932-4ec7-a710-cffafd0d4250`
(CircleCI full) passed the ladder (38 tests) but its e2e job failed at the
package step with `error: no such command: horizon-mod` `EXIT:101` — the
Circle template never installs `cargo-horizon-mod` (the GH template does);
recorded, then rerun on the GH backend override. Green: **38 unit tests
passed** (35 baseline + 3 new: at-least match, exact match, saved-int
round-trip).

**Hosted proof (Tier G primary):** the final run's ROUTE_DECISION is
`ROUTE_DECISION backend=github kind=full override=--backend (route said circle)`
(`ROUTE_RATIONALE` in the mirror: `full: spend-Circle-first remaining 26773 > 25% of 30000 (GH core 84%)`).
Run **`49816015637` success** on `test/github-actions-laserio` @ `9b663f6`
(gh-slice prepare bytes `97c3710` + the recorded workflow adaptation: the
inverted leg runs `SELFTEST=0 SELFTEST_COUNTFILTER=1`): both jobs
`ladder (fmt/test/clippy): success` and
`e2e (install/prepare/native-build + tools/e2e.sh): success`; fmt/clippy/
unit EXIT:0, package build EXIT:0, e2e phases A/A2/B/C/D/D3/D2/E/F/H/H2/H3/I/I2/
J/K/S/T/U/V/**W**/R/L/G all green in the same run, `PASS:` + `EXIT:0`. Phase W
quoted from the mirrored human log: below the threshold
`lamp …redstone_lamp[lit=false], sensed dirt 5`, readout
`west sensor strength 0` / `west count 10`; at the threshold
`lamp …[lit=true], sensed dirt 10`, readout `west sensor strength 15`;
exact with 15 sensed `lamp …[lit=false]` again; at-least again
`lamp …[lit=true]`. SELFTEST inversion in the same run: `FAIL:
SELFTEST_COUNTFILTER: the lamp stayed dark with the sensed chest holding 5
dirt below the count threshold 10 (lamp …[lit=false]), so the count-filter
check is alive` + `EXIT:1`. No `e2e-shots` artifact was exported (harness
captured no frames): text-log assertions only, no visual claim — stated
honestly per the screenshot protocol. Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-49816015637/` and
copied to `ports/_shared/evidence/laserio/e2e-countfilter-hosted*.log`.

**Package:** `cargo horizon-mod build` ×2 byte-identical (`cmp`), deployed at
the port root: `laserio.hmod` **67,327 B**, sha256
`05ba24c29d79632970fe472ea9bec398eda6f5c977ef751544a1b0a78a09e002`, version
inside 0.2.10, `7ec3f5b46c…/e59da909…`, 53 entries; `cargo horizon-mod check`
EXIT 0; `fits --build 7ec3f5b` "made for"; `verify-sdk-package.py` 1/1;
`check-e2e-logs.py laserio --strict` logs=22 ok=22; `check-slice.py --strict`
ok.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

## Deny slice (0.2.11, 2026-12-16)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.11:** a card's filter can now run in **deny mode** (`/laserio deny <pos>
<side> on|off`, persisted as `deny_<face>` beside `filter_<face>` in the node's
saved data): upstream's `BaseCard.getAllowList` flag inverted, so the rule's
answer is negated on both sides of a move (the extract scan and an insert
card's acceptance), on the sensor scan, and the stocker refuses deny mode
outright as upstream does. A side with no filter still accepts everything,
whatever its mode (upstream's early return). Version 0.2.11 was verified
unused at bump and again at packaging: registry main's head is 0.2.9, no
laserio PR was open (0.2.10's package was never published), and no 0.2.10 or
0.2.11 record exists. The energy row stands unchanged, re-quoted in the gate:
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

**Gate (first, logged in `ports/_shared/evidence/laserio-deny-gate/GATE.md`):**
the count-filter report's Next slice quoted verbatim (allow/deny inversion:
"Gate upstream first: measure `BaseCard.getAllowList` /
`BaseCardCache.isStackValidForCard`'s inversion against the pin's existing
stack scan"). Licence MIT rank 0 (`licence-gate` exit 0), `dispatch-gate`
exit 0 ("OURS on main: publish an Update, never an Add"), `precheck-mod`
exit 3 ("already ported" -> continuation slice of `ports/laserio` only),
manifest already at `7ec3f5b` (no recut), delivered 0.2.10 package
re-measured 67,327 B / `05ba24c2...`. Upstream cites (fresh shallow clone @
`4d278a63`, 1.9.11, deleted after recording): `BaseFilter.java:74-75`
`getAllowList` = `getOrDefault(FILTER_ALLOW, true)` (allow default);
`BaseCardCache.java:43,90` the flag, `:215-251` `isStackValidForCard` answers
a match by the flag and a non-match by its negation, with the empty-filter
`true` at `:216` ahead of the inversion; used by the extract scan
(`LaserNodeBE.java:962`) and the inserter acceptance (`:1689`), and the
stocker requires allow mode (`:1424,:1456`). Pin surface: none new (the
landed `filters_at`/`stack_accepted` route and the block entity's
`replace_data` saved data).

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| deny mode inverts the rule (extract + insert + sensor) | **landed + proven in game** - phase X below; pure `SideFilter::accepts_stack` + `FilterMode` name tests |
| no-filter side still accepts in deny mode | **landed** - pure test (upstream's early return) |
| stocker refuses deny mode | **landed** - upstream `!isAllowList` gate; the stock phases run allow mode unchanged |
| allow/deny readout | **landed** - `west filter item:minecraft:dirt deny` |
| multi-entry filter lists | **not ported** - standing one-entry deviation |
| and-mode / fluid / energy branches | **not ported** - standing deviations; energy `blocked(...)` unchanged |

**TDD:** red first, hosted, on the new tests with no implementation: Circle
run `0dc4d182-df0b-4f43-9072-01461eec7e56` (ROUTE_DECISION `backend=circle
kind=ladder`) failed `EXIT:101` with 21 x `error[E0433]: cannot find type
SideFilter / FilterMode in this scope` (`runtime.rs:1060...`), the 38
baseline tests intact in the bytes. Green: **41 unit tests passed** (38
baseline + 3 new: deny inversion, no-filter accept, mode name round-trip).

**Hosted proof (Tier G primary):** ROUTE_DECISION from the mirrored
`route-decision.txt`: `ROUTE_DECISION backend=circle kind=full`
(`ROUTE_RATIONALE=full: spend-Circle-first remaining 22248 > 25% of 30000
(GH core 83%)`). Run **`e8405205-af66-4c0c-867e-4a87b23fe03d` success**
(Circle pipeline 59) on `test/github-actions-laserio` @ `0786448` (gh-slice
prepare bytes `16772b4` + the recorded workflow adaptation: the inverted leg
runs `SELFTEST=0 SELFTEST_DENY=1`): fmt/clippy/unit `EXIT:0`, package build
`EXIT:0`, e2e phases A...W/**X**/R/L/G all green in the same run, `PASS:` +
`EXIT:0`. Phase X quoted from the mirrored human log: source primed `stone
20, dirt 20`; readout `west filter item:minecraft:dirt deny`; after deny
`source stone 0, source dirt 20, target stone 20, target dirt 0`; after the
mode flip to allow `target stone 20, target dirt 1`. SELFTEST inversion in
the same run: `FAIL: SELFTEST_DENY: the allow filter moved dirt (target
stone 0, target dirt 20), so the deny assertion is not discriminating` +
`EXIT:1`. No `e2e-shots` artifact was exported (harness captured no frames):
text-log assertions only, no visual claim. Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-e8405205-af66-4c0c-867e-4a87b23fe03d/`
and copied to `ports/_shared/evidence/laserio/e2e-deny-hosted*.log`;
`check-e2e-logs.py laserio --strict` logs=24 ok=24.

**Harness fix recorded:** the X rig's teleport stood outside the arena floor
(`fill -8 99 -8 44 99 8`), so in the first full run the player fell out of the
world and the later recipe phase failed (`FAIL: the carried recipes did not
craft`, run `4ad67312-...`); the phase now fills its own floor patch first.

**Package:** `cargo horizon-mod build` x2 byte-identical (`cmp`), deployed at
the port root: `laserio.hmod` **69,102 B**, sha256
`d95a165c0165c5a55afa51ceafcd761c9a150fbed4ee79add3f1dbc6af5f9085`, version
inside 0.2.11, `7ec3f5b46c.../e59da909...`, 53 entries; `cargo horizon-mod
check` EXIT 0; `fits --build 7ec3f5b` "made for"; `verify-sdk-package.py` 1/1;
`check-slice.py --strict` ok.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

The machines gaps' next workable family - **overclockers** (gap 5: "5.
**Overclockers** (card and node): more cards per side and a faster cadence.").
Gate upstream first: measure `CardOverclocker` / `BaseCard.getExtractSpeed`
(the speed divisor) against the pin's landed cadence rule
(`is_operation_tick`/`phase_of`, one card per side). Fits `machines`: no new
block or renderer, the same tick pass with one saved speed setting and its
readout. In-game assertion to pin from the gate's cites, in this harness
shape: the same extract card moves more items in the same tick window with an
overclocker than without (the exact factor pinned by the gate, counted in the
target chest), asserted by `/laserio info`'s cadence line, with a
SELFTEST_OVERCLOCK inversion (no overclocker asserted as installed) failing
`EXIT:1` naming the observed counts. The more-cards-per-side half is a bigger
data-model change (one card per side today) and is gated separately. Any part
the pin cannot express stops as `blocked(<symbol>)` with the gate log.

## Overclock slice (0.2.12, 2026-12-16)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.12:** a side's card can now run with **card overclockers** (`/laserio
overclock <pos> <side> <n>`, persisted as `overclock_<face>` beside the
card/filter/cap/stock/count data): each one takes five ticks off that side's
operation delay, down to one tick (`max(20 - n*5, 1)`, upstream's
`PacketUpdateCard` floor), so the same card moves more items in the same tick
window; `/laserio info` prints the effective cadence and the count
(`... every 5 ticks (3 overclocker(s))`). Version 0.2.12 was verified unused at
bump and again at packaging: registry main's head is 0.2.10 (sha256
`05ba24c2...`), open PR **#2618** carries 0.2.11 (`mergedAt` null) and no 0.2.12
record or PR exists. The energy row stands unchanged, re-quoted in the gate:
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

**Gate (first, logged in `ports/_shared/evidence/laserio-overclock-gate/GATE.md`):**
the notes tail `## Next slice` quoted verbatim (overclockers, gap 5: "5.
**Overclockers** (card and node): more cards per side and a faster cadence.";
gate `CardOverclocker`/`BaseCard.getExtractSpeed` against the cadence rule; the
more-cards half gated separately). Licence MIT rank 0 (`licence-gate` exit 0:
`laserio: MIT  status=ported -> dispatchable`), `dispatch-gate` exit 0 ("OURS
on main: publish an Update, never an Add"), `precheck-mod` exit 3 ("already
ported" -> continuation slice of `ports/laserio` only), manifest already at
`7ec3f5b` (no recut), delivered 0.2.11 package re-measured 69,102 B /
`d95a165c...`. Upstream cites (fresh shallow clone of LaserIO 1.9.11 @
`4d278a63`, deleted after recording): `PacketUpdateCard.java:44-45` clamps a
card's extract amount to `max(overClockerCount * 16, 8)`; `:49-50` clamps its
tick setting to `max(20 - overClockerCount * 5, 1)`; `BaseCard.java:196-198`
`getExtractSpeed` = the card's saved `CARD_EXTRACT_SPEED`, default 20;
`ExtractorCardCache.java:22,34` reads the amount and tick speed once per card;
`LaserNodeBE.java:171-181` counts the node's slot-9 overclocker stack per side,
and `:215,:263,:1156` (`countCardsHandled > nodeSideCache.overClocker`) is how
it raises the number of cards that operate per side. Pin surface: the landed
cadence rule (`is_operation_tick`/`phase_of`, generalised by one delay
parameter) and the block entity's saved int - both expressible.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| card overclocker shortens the cadence (`max(20-n*5,1)`) | **landed + proven in game** - phase Y below; pure `operation_delay` table + cadence-window test |
| overclocker count readout | **landed** - `west extract channel 0, 1 item(s) every 5 ticks (3 overclocker(s))` asserted by `expect_info` |
| saved-int clamp of the count | **landed** - pure `clamp_overclock` test (negative and oversized saves) |
| amount ceiling from overclockers (`max(n*16, 8)`) | **not landed** - upstream's GUI clamp; the port's `/laserio rate` already allows a full stack (64) with no overclocker, a standing over-permissive deviation recorded rather than narrowed |
| more cards per side (node overclocker) | **not ported - gated separately** - `blocked(one-card-per-side-data-model)`: `Cards` holds one `Option<Card>` per face, so the node half needs a data-model change (`LaserNodeBE.java:215,263,1156`) |
| allow/deny inversion | **not redone** - 0.2.11's work stands; no filter code touched here |

**Deviation recorded:** upstream keeps the overclocker stack in the card's own
inventory slot and the delay is a card setting the card screen clamps to the
overclocker floor; this port has no card screen, so the count is saved per side
in the node's block entity and the clamped floor *is* the delay (the same
settings-in-BE deviation every card setting here carries).

**TDD:** red first, hosted - Circle run `fd221199-4cd9-48d6-88a7-a3dc8712196c`
(`ROUTE_DECISION backend=circle kind=full`) failed compile `EXIT:101` with 26
errors (`cannot find function operation_delay / clamp_overclock`, `cannot find
value MAX_OVERCLOCKERS`, `phase_of`/`is_operation_tick` taking 2 arguments but 3
supplied) against the new unit tests, 41 baseline tests intact in the bytes.
Ladder green (Circle pipeline 64, `ROUTE_DECISION backend=circle kind=ladder`,
run `f9f8de25-e148-4946-92e0-83da43208515`): **43 unit tests passed** (41
baseline + 2 new: the delay table, the overclocked cadence), fmt/clippy
`EXIT:0`, 0 warnings.

**Hosted proof (Tier G primary):** ROUTE_DECISION from the mirrored
`route-decision.txt`: `ROUTE_DECISION backend=github kind=full
run=49864396338` (`ROUTE_RATIONALE=forced override --backend github (route said
github)`). Run **`49864396338` success** on `test/github-actions-laserio` @
`490edec` (gh-slice prepare bytes `57e61d4` + the recorded workflow adaptation:
the inverted leg runs `SELFTEST=0 SELFTEST_OVERCLOCK=1`, and phase Y takes one
frame): fmt/clippy/unit EXIT:0 (43 tests), package build EXIT:0, e2e phases
A/A2/B/C/D/D3/D2/E/F/H/H2/H3/I/I2/J/K/S/T/U/V/W/X/**Y**/R/L/G all green in the
same run, `PASS:` + `EXIT:0`. Phase Y quoted from the mirrored human log:
default cadence `overclock 0: 4 operation(s) in 80 ticks` with the readout
`west extract channel 0, 1 item(s) every 20 ticks`; after `/laserio overclock
141 100 0 west 3` the readout `west extract channel 0, 1 item(s) every 5 ticks
(3 overclocker(s))` and `overclock 3: 16 operation(s) in 80 ticks (baseline
4)` - the exact 4x factor over the same window. SELFTEST inversion in the same
run: `overclock 3: 4 operation(s) in 80 ticks (baseline 4)` then `FAIL:
SELFTEST_OVERCLOCK: the card at the default cadence moved 4 items in 80 ticks
against a baseline of 4, so the overclock check is alive` + `EXIT:1`.

**Visual:** one frame (`e2e-shots/laserio-overclock.png` from the run's shots
artifact, 1280x720, sha256 `ccc78d9630037341bdba0045bfe254e061e719eb5dc47e8f44ec4b97b9d116b2`):
read-open with this port's own image reader after the Y assertions, the camera
aimed at the node (`look-at-block 141 100 0`). The frame renders the arena
scene (End sky in the top half, the lit stone floor below it; only 2.2% of
pixels are near-black, so it is not a blank frame). The overclock readout is
chat text and does not appear inside the render, so the cadence claims remain
the parsed `ctl` assertions; the frame corroborates that the rig rendered at the
moment they passed. Verdict recorded, PNG deleted locally.
`Visual: screenshots read-open 1 frame(s), sha256 ccc78d9630037341bdba0045bfe254e061e719eb5dc47e8f44ec4b97b9d116b2, verdict recorded, PNGs deleted`

**Circle infra failure recorded:** the auto route sent the full leg to Circle
(pipeline 71, workflow `1ee5dc35-897c-4b79-9b56-20e8b971fbd7`): its ladder
passed (43 tests) but its e2e job failed in the template's "Pin facts + e2e
root layout" step (`/bin/bash: line 20: E2E_HOME: unbound variable`) - a
template bug, not the port - so the leg was re-dispatched with `--backend
github`, as the ruling says.

**Package:** `cargo horizon-mod build` x2 byte-identical (`cmp`), deployed at
the port root: `laserio.hmod` **70,694 B**, sha256
`b1c83fdb748100f9b22eb3630d5b9577d89dae357873641c46947100318c0071`, version
inside 0.2.12, `7ec3f5b46c.../e59da909...`, 53 entries; `cargo horizon-mod
check` EXIT 0; `fits --build 7ec3f5b` "made for"; `verify-sdk-package.py` 1/1;
`check-e2e-logs.py laserio --strict` logs=26 ok=26; `check-slice.py --strict`
ok; `check-skills.py --vision ports/laserio/notes.md` ok.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Next slice

The remaining machines families: **menus/screens** (gap 6, the biggest: the node's per-side card screen is why every setting here is a command) or the next cheap one, **multi-entry filter lists / and-mode** (the standing one-entry deviation, gate `BaseFilter`'s list handling and `BaseCardCache.isStackValidForCard` against the port's one `SideFilter` per side). Menus fit `machines` exactly but need the pin's menu/screen surfaces gated first (`native_menu*`/screen hooks and a ctl menu oracle); the filter-list slice is smaller and reuses the landed filter route. The in-game assertion for the filter list: two filter entries on one extract card accept the union (or intersection in and-mode) of their stacks while a third stack stays, asserted in the target chest counts with a SELFTEST_FILTERLIST inversion. The energy row stays `blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Filter-list slice (0.2.13, 2026-12-16)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog 0.2.13:** a card's
filter is now a **list** - several basic/mod/tag/NBT entries matched as the union (upstream's
FilterBasic/FilterCount 15 slots, FilterMod extending FilterBasic, FilterTag/FilterNBT string
lists), with deny mode inverting the whole-list answer - set by
`/laserio filterlist <pos> <side> <specs>` (a greedy text list:
`item:minecraft:dirt item:minecraft:stone`, comma-separated also accepted) and persisted as
`filters_<face>` beside the first entry kept in `filter_<face>` (older saves still load), and a
sensor card gains upstream's **and-mode** (`/laserio and <pos> <side> on|off`, saved as
`and_<face>`): in and-mode it matches only when every filter entry matches the sensed
inventory, in or-mode (the default) any entry. Extract, insert and stock stay union: upstream's
`isStackValidForCard` has no and-mode branch. Version 0.2.13 was verified unused at bump and
again at packaging: registry main's head is 0.2.11 and open PR **#2641** carries 0.2.12
(`mergedAt` null). The energy row stands unchanged, re-quoted in the gate:
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

**Gate (first, logged in `ports/_shared/evidence/laserio-filterlist-gate/GATE.md`):** the
previous notes tail quoted verbatim (multi-entry filter lists / and-mode; gate `BaseFilter`'s
list handling and `BaseCardCache.isStackValidForCard` against the port's one `SideFilter` per
side). Licence MIT rank 0 (`licence-gate` exit 0: `laserio: MIT  status=ported ->
dispatchable`), `dispatch-gate` exit 0 ("OURS on main: publish an Update, never an Add"),
`precheck-mod` exit 3 ("already ported" -> continuation slice of `ports/laserio` only),
manifest already at `7ec3f5b` (no recut), delivered 0.2.12 package re-measured 70,694 B /
`b1c83fdb...`. Upstream cites (fresh shallow clone of LaserIO 1.9.11 @ `4d278a63`, deleted
after recording): `BaseFilter.java:74-76` `getAllowList` defaults true; `FilterBasicContainer.java:23`
and `FilterCountContainer.java:24` hold 15 entries, `FilterBasicHandler.java:17-25` one stack
each; `FilterMod.java:3` extends FilterBasic; `FilterTag.java:45-50` / `FilterNBT.java:43-48`
are string lists; `BaseCardCache.java:78-92` builds the lists (empty filter -> empty lists),
`:161-174` collects every non-empty filter slot, `:199-213` the tag/NBT strings, and
`:215-251` `isStackValidForCard` loops every entry and answers `isAllowList` on any match,
`!isAllowList` otherwise (union, inverted as a whole in deny mode); used by the extract scan
`LaserNodeBE.java:962` and the inserter acceptance `:1689`. And-mode: `BaseCard.java:314-324`
`getAnd`/`setAnd` (CARD_AND_MODE, default false), `CardItemScreen.java:191-199` shows the
AND/OR button only for SENSOR, `LaserNodeBE.java:703` reads it and `:720-801` `senseItems`
requires every entry in and-mode and any in or-mode. Pin surface: none new - the landed
`SideFilter` route, the block entity's saved data and the `/laserio` command path.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| multi-entry filter lists (basic/mod/tag/NBT, union) | **landed + proven in game** - phase Z below; pure `parse_filter_list` / `SideFilter::with_rules` / union `accepts_stack` + saved-list round-trip tests |
| sensor and-mode (every entry, instead of any) | **landed + proven in game** - phase Z; pure `sensor_accepts` + `with_and` tests |
| and-mode on extract/insert/stock | **not ported - not an upstream behaviour**: the gate's brief wording ("and-mode intersection on extract") is corrected by the artefact (`isStackValidForCard` has no and-mode); extract stays union |
| count threshold per entry | **landed** - each entry's accepted amounts are summed separately before its own threshold check; no dedicated in-game leg |
| per-entry mod/tag/NBT in-game legs | **not ported as separate legs** - Z exercises basic entries; the mod/tag/NBT list members are unit-tested over the resolved facts |
| fluid/chemical filter lists | **not ported** - the fluid/chemical card branches are not ported |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` - short re-quote only, unchanged |

**Deviations recorded:** the list, its deny mode and the sensor and-mode live in the node's
saved data (the standing settings-in-BE deviation; upstream keeps them on the filter stack and
the card); one count threshold per side applies to every entry (upstream's threshold lives in
each FilterCount stack); `filter_<face>` keeps the first entry for older readers while
`filters_<face>` is the authority; and-mode is a per-side byte where upstream reads a card
flag. The command is the harness path (upstream's filter screen is a gap).

**TDD:** red first, hosted - run `49874202208` (ROUTE_DECISION `backend=github kind=full`) on
`test/github-actions-laserio` @ `fc1949a` failed compile `EXIT:101` with 7 errors
(`no associated function … with_rules`, `cannot find function parse_filter_list`, `no method
named with_and`) against the new unit tests, the 0.2.12 suite unchanged in the tree (log
`ports/_shared/evidence/laserio/filterlist-red-hosted.log`). Intermediate hosted attempt
`49878048597` passed the tests but failed clippy (`redundant closure` x2 at the new
`sensor_accepts` call sites); fixed with explicit loops. Green: **45 unit tests passed** (43
baseline + 2 new: multi-entry union + deny inversion + list round-trip; and-mode sensor
matching).

**Hosted proof (Tier G primary):** ROUTE_DECISION from the mirrored
`route-decision.txt`: `ROUTE_DECISION backend=github kind=full run=49880073236`
(`ROUTE_RATIONALE=circle token invalid/suspended -> GH (probe /me failed; owner action to
restore Circle account/token)`; Circle was not dispatched - its token answered the /me probe
401/invalid). Run **`49880073236` success** on `test/github-actions-laserio` @ `5f4199f`:
fmt/clippy `EXIT:0`, 45 unit tests, package build `EXIT:0`, e2e phases
A/A2/B/C/D/D3/D2/E/F/H/H2/H3/I/I2/J/K/S/T/U/V/W/X/Y/**Z**/R/L/G all green in the same run,
`PASS:` + `EXIT:0`. Phase Z quoted from the mirrored human log: source before
`gravel 20, dirt 20, stone 20`; readout `west filter item:minecraft:dirt,item:minecraft:stone`;
after the list `source gravel 20, source dirt 0, source stone 0, target gravel 0, target dirt
20, target stone 20` - both entries moved (the union) and the third stack stayed. Sensor:
or-mode with dirt only `lamp ...[lit=true], sensed dirt 5`, readout `west sensor strength 15`;
`/laserio and … on` -> readout `west filter item:minecraft:dirt,item:minecraft:stone and`,
`west sensor strength 0`, lamp `[lit=false]`; adding stone -> lamp `[lit=true]`, `west sensor
strength 15` again. SELFTEST inversion in the same run: `FAIL: SELFTEST_FILTERLIST: the
one-entry filter did not move both dirt and stone (target dirt 20, target stone 0, target
gravel 0, source stone 20), so the filter-list check is alive` + `EXIT:1`.

**Visual:** one frame (`laserio-overclock.png` from the run's shots artifact, 1280x720, sha256
`40c62b0aa8656dd81589cc56f3f175c3b07f9e888b44af7dbaa23fe617bc89fb`): read-open after the Y
assertions with the camera aimed at the node - the arena renders (End sky above, the lit stone
floor below), so the rig was drawing at the moment the assertions passed; the filter/and-mode
readouts are chat text and are not inside the render, so the Z claims remain the parsed `ctl`
assertions. Verdict recorded, PNG deleted locally.
`Visual: screenshots read-open 1 frame(s), sha256 40c62b0aa8656dd81589cc56f3f175c3b07f9e888b44af7dbaa23fe617bc89fb, verdict recorded, PNGs deleted`

**CI backend evidence:** GitHub Actions (Tier G primary) ran the whole slice:
`ROUTE_DECISION backend=github kind=full`; no Circle run was attempted this slice - its token
fails the /me probe (HTTP 401, account suspended), which is why the route sent it to GH.

CI: backend=github (ROUTE_DECISION backend=github kind=full run=49880073236); single backend: no other backend tried

**Package:** `cargo horizon-mod build` x2 byte-identical (`cmp`), deployed at the port root:
`laserio.hmod` **73,636 B**, sha256
`85e8603f54444eb402ddaca4e08462ea3e34bb5a95ebb380d431bbdfa23231c3`, version inside 0.2.13,
`7ec3f5b46c.../e59da909...`, 53 entries; `cargo horizon-mod check` EXIT 0; `fits --build
7ec3f5b` "made for"; `verify-sdk-package.py laserio` 1/1; `check-e2e-logs.py laserio --strict`
logs=28 ok=28; `check-slice.py --strict` ok.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Next slice

The next machines family from the gap list: **the node/card menus and screens** (gap 6: "6.
**The node/card menus and screens**, and the advanced connector pairing."). Gate the pin's menu
surfaces first (`native_menu*`/screen hooks and a ctl menu oracle) before writing the brief;
if the pin cannot express a screen, record `blocked(<symbol>)` instead. Fits `machines`
exactly (a menu with slots and data values). In-game assertion to pin from the gate, in this
harness shape: opening the node's menu through the menu surface lists the side's card and its
settings, a click in a slot changes one setting, and the readout reflects it, with a
`SELFTEST_MENU` inversion failing `EXIT:1` naming the observed values. The energy row stays
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Menu slice (0.2.14, 2026-12-16)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.14:** a laser node has a **menu** - right-clicking it with an empty hand
(or `/laserio menu <pos>`) opens a three-row native menu that lists each side's
card (a card item in that side's slot) and the selected side's settings (mode
chip, amount, channel, overclockers, redstone gate); clicking a side slot
selects that side, clicking a setting slot changes it (the mode cycles through
the six transfer modes, the amount and channel wrap at 64/15, the overclockers
cycle 0..4, the gate goes off -> low -> high), the menu re-renders from the new
saved data and `/laserio info` reflects it. Version 0.2.14 was verified unused
at bump and again at packaging: registry main's head is 0.2.11 (sha256
`d95a165c...`), open PR **#2641** ("Update laserio 0.2.13", head
`submit/laserio-0.2.12` @ `f8a9bbf`, `mergedAt` null) carries 0.2.12 and 0.2.13,
and no 0.2.14 record exists. The energy row stands unchanged, re-quoted in the
gate: `blocked(no ENERGY-capable source/sink block in upstream jar)`.

**Gate (first, logged in `ports/_shared/evidence/laserio-menu-gate/GATE.md`):**
the previous notes tail quoted verbatim (menus/screens, gate the pin's menu
surfaces first, `blocked(<symbol>)` if a screen is inexpressible). Licence MIT
rank 0 (`licence-gate` exit 0: `laserio: MIT  status=ported -> dispatchable`),
`dispatch-gate` exit 0 ("OURS on main: publish an Update, never an Add"),
`precheck-mod` exit 3 ("already ported" -> continuation slice of `ports/laserio`
only), manifest already at `7ec3f5b` (no recut), delivered 0.2.13 package
re-measured 73,636 B / `85e8603f...`. Upstream cites (fresh shallow clone @
`4d278a63`, 1.9.11, deleted after recording): `LaserNode.java:71-72` opens
`LaserNodeContainer` from the node; `LaserNodeContainer.java:30-32`
`SLOTS = 25`, `CARDHOLDERSLOTS = 15`, `CARDSLOTS = 9` with `:56-66` the slot
layout; `LaserNodeScreen.java:51-68` six side tabs and `:82` a settings button
over `:166` a custom GUI texture; `CardItem.java:26-27` opens a second
`CardItemContainer` (`:39-40` `SLOTS = 2`, `FILTERSLOTS = 15`, `:69-71` its
slots). Pin surfaces: `ServerHost::open_menu(uuid, rows, Text, items,
MenuReplace)` (`host/menus.rs:20-27`), `menu`/`close_menu`/`menu_set_items`
(`:37,:41,:54-59`), `Hooks::menu_clicked` with
`MenuClickedEvent { uuid, window, slot, button, mode }`
(`mod_api_generated.rs:11884-11890`), `menu_closed` (`:11896-11899`),
`ItemPlace::MenuSlot`, and the ctl oracle `screen`/`interact`/`click-slot`/
`close` (`horizon-ctl-commands.md:41,69,89`). A click in a `Slots::Native` menu
is pushed to the mods and the menu is resent
(`lan/containers.rs:826-850`, `native_menus.rs:380-399`). Precedents at this
pin: `ports/enderstorage` (open_menu + menu_clicked), `ports/ironfurnaces`
(MenuPart), `ports/cookingforblockheads` (a block's own menu). Verdict:
expressible; the custom LaserIO GUI graphics and real backing card slots are
deferred scope, not pin blocks.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| node menu opens (empty-hand right-click or `/laserio menu`) | **landed + proven in game** - phase MENU below |
| card + settings listing | **landed + proven in game** - slots 304 (card), 309 (mode chip x2 = extract), 310 (amount), 311 (channel), 312 (overclocker), 313 (gate) |
| a slot click changes one setting and the readout follows | **landed + proven in game** - amount click 1 -> 2, `west extract channel 0, 2 item(s) every 20 ticks` |
| custom LaserIO GUI (texture, tabs, buttons) | **not ported** - the vanilla container screen shows the title and the slots; `screen_render_post`/`menu_background`/`screen_click` exist, a faithful GUI is the next client half. Deviation recorded |
| real card/overclocker/filter slots backed by the node (upstream's 25-slot handler) | **not ported** - the port's one-card-per-side model has no item slots; the menu is a control panel over the saved settings. Deferred, not pin-blocked |
| advanced connector pairing | **not ported** - gated separately (the connector has no block entity by design) |
| filter lists, and-mode | **not redone** - 0.2.13's work stands |

**Deviations recorded:** the menu is the vanilla chest-like container screen
with the node's title, not LaserIO's GUI; its stacks are display copies (a
Native menu moves nothing, a click is a control action); the menu is keyed to
the opener's (uuid, window) but not proximity-bound like upstream's
`stillValid` menu (the SDK exposes no player position read in this slice); one
card per side stays the data model. Menu item names are the port's: the side
slot shows `laserio:card_item`; the settings slots show `laserio:logic_chip`
(mode), `minecraft:redstone` (amount), `minecraft:repeater` (channel),
`minecraft:sugar` (overclocker), `minecraft:lever` (gate), with the count
carrying the value.

**TDD:** red first, hosted - run `49901490689` (ROUTE_DECISION
`backend=github kind=full`) on `test/github-actions-laserio` @ `4ab976e` failed
compile `EXIT:101` with 27 errors naming the new tests' missing items
(`cannot find value MENU_MODE_SLOT / MENU_SIZE`, `cannot find struct MenuEntry`,
...), the 45 baseline tests intact in the bytes
(`ports/_shared/evidence/laserio/menu-red-hosted.log`; a first red attempt
`49896614393` failed the fmt step before the tests - fixed and re-dispatched).
Green: **48 unit tests passed** (45 baseline + 3 new: the menu slot map, the
menu entries, the click wrap rules), fmt/clippy `EXIT:0`.

**Hosted proof (Tier G primary):** ROUTE_DECISION from the mirrored
`route-decision.txt`: `ROUTE_DECISION backend=github kind=full
run=49934355689` (`ROUTE_RATIONALE=github primary (pipeline order: 1 GitHub
Actions, 2 Cloudflare Builds, 3 CircleCI; GH core 94%)`). Run
**`49934355689` success** on `test/github-actions-laserio` @ `89acf05`
(gh-slice prepare bytes + the recorded workflow adaptation: the inverted leg
runs `SELFTEST=0 SELFTEST_MENU=1`): fmt/clippy/unit `EXIT:0`, package build
`EXIT:0`, native build `EXIT:0`, e2e phases A/A2/B/C/D/D3/D2/E/F/H/H2/H3/I/I2/
J/K/S/T/U/V/W/X/Y/Z/**MENU**/R/L/G all green in the same run, `PASS:` +
`EXIT:0`. Phase MENU quoted from the mirrored human log: `menu items:
[{"slot":304,"item":"laserio:card_item","count":1},{"slot":309,"item":
"laserio:logic_chip","count":2},{"slot":310,"item":"minecraft:redstone",
"count":1},{"slot":311,"item":"minecraft:repeater","count":1},{"slot":312,
"item":"minecraft:sugar","count":1},{"slot":313,"item":"minecraft:lever",
"count":1}]`; `menu after the amount click: amount x2`; `readout after the
click: Laser Node at 36,100,0: west extract channel 0, 2 item(s) every 20
ticks`. SELFTEST inversion in the same run: `FAIL: SELFTEST_MENU: the readout
is 'Laser Node at 36,100,0: west extract channel 0, 2 item(s) every 20 ticks'
after the click, so the menu check is alive` + `EXIT:1`. Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-49934355689/` and
copied to `ports/_shared/evidence/laserio/e2e-menu-hosted*.log`.

**Harness fact recorded:** a native chest menu's container slots are the
`300..` ids in `ctl screen` (`300 + i`), the player's inventory is `0..36`;
find a displayed stack by its item, never by an assumed slot id (the first
attempt assumed slot 4 and read the player's empty hotbar slot). `ctl
interact` with an empty hand reaches `right_click_block`; `ctl click-slot
<300+i>` sends the menu click that `menu_clicked` hears.

**Visual:** one frame (`laserio-overclock.png` from the run's `e2e-shots`
artifact, 1280x720, sha256
`9c9f7fb4055b324f08faa5a7a812ec78e034f2e7e537ad1539b82d3957c7a12b`):
read-open after the Y assertions with the camera aimed at the node - the frame
renders the End arena (pale sky above, the stone floor below, the laser rig on
it), not a blank frame. The overclock/menu readouts are chat text and are not
inside the render, so the cadence and menu claims remain the parsed `ctl`
assertions; the frame corroborates that the rig rendered at the moment they
passed. Verdict recorded, PNG deleted locally.
`Visual: screenshots read-open 1 frame(s), sha256 9c9f7fb4055b324f08faa5a7a812ec78e034f2e7e537ad1539b82d3957c7a12b, verdict recorded, PNGs deleted`

**CI backend evidence:** GitHub Actions (Tier G primary) ran the whole slice:
`ROUTE_DECISION backend=github kind=full`; no Circle run was attempted this
slice (the route chose GitHub first under the pipeline order GitHub ->
Cloudflare -> CircleCI, GH core 94%).

CI: backend=github (ROUTE_DECISION backend=github kind=full run=49934355689); single backend: no other backend tried

**Package:** `cargo horizon-mod build` x2 byte-identical (`cmp`), deployed at
the port root: `laserio.hmod` **79,073 B**, sha256
`fa770d3e04b926b79f5260dc91e4c62aeca11e9b1e10310eddb948938911ee21`, version
inside 0.2.14, `7ec3f5b46c.../e59da909...`, 53 entries; `cargo horizon-mod
check` EXIT 0; `fits --build 7ec3f5b` "made for"; `verify-sdk-package.py
laserio` 1/1.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

## Card-menu slice (0.2.15, 2026-12-17)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.15:** a side's card now has its **own menu** (upstream's `CardItemContainer`,
the card half of gap 6 beside 0.2.14's node menu): `/laserio cardmenu <pos>
<side>` opens a two-row native menu carrying the card, its overclocker count,
its 15 filter slots and the amount. A click on an occupied filter slot takes
that entry out; a click on an empty one puts in the first item of the inventory
on that side the list does not hold yet; a click on the amount slot raises it.
The menu re-renders from the saved data and `/laserio info` reflects every
change. Version 0.2.15 was verified unused at bump and again at packaging:
registry main's head is 0.2.11 (sha256 `d95a165c...`), open PR **#2641**
("Update laserio 0.2.14", head `submit/laserio-0.2.12`, `mergedAt` null)
carries 0.2.12, 0.2.13 and 0.2.14. The 0.2.14 node menu is **not redone**. The
energy row stands unchanged, re-quoted in the gate:
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

**Gate (first, logged in `ports/_shared/evidence/laserio-menu-gate/GATE.md`,
`## Card-menu gate (0.2.15)`):** the 0.2.14 report's `## Next slice` quoted
verbatim. Licence MIT rank 0 (`licence-gate` exit 0: `laserio: MIT
status=ported -> dispatchable`), `dispatch-gate` exit 0 ("OURS on main:
publish an Update, never an Add"), `precheck-mod` exit 3 ("already ported" ->
continuation slice of `ports/laserio` only), manifest already at `7ec3f5b`
(no recut), delivered 0.2.14 package re-measured 79,073 B / `fa770d3e...`.
Upstream cites (fresh shallow clone @ `4d278a63`, 1.9.11, deleted after
recording): `CardItem.java:26-27` opens the card menu from the card item;
`CardItemContainer.java:39-40` `SLOTS = 2`, `FILTERSLOTS = 15`; `:69-71` the
card, the overclocker and the 15 filter slots; `:91-92` a click in a filter
slot is refused (the filter grid is an inventory); `:112-120` `getFilterHandler`
reads the filter item from slot 0; `CardItemScreen.java:288` the amount is the
card's data component. Pin surface: the landed
`open_menu`/`menu_clicked`/`menu_set_items` route (0.2.14, run `49934355689`);
no new symbol.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| card menu opens for a side's card (`/laserio cardmenu`) | **landed + proven in game** - phase CARDMENU below |
| the card, its overclocker and 15 filter slots (upstream 2 + 15) | **landed** - slots 0, 1, 2..16; the amount rides the spare 18th slot (deviation) |
| a filter slot click edits the list | **landed + proven in game** - an occupied slot removes, an empty one adds the next palette item |
| an amount slot click raises the amount | **landed + proven in game** - 1 -> 2, readout `2 item(s) every 20 ticks` |
| custom LaserIO GUI (texture, tabs, buttons) | **not ported** - the vanilla container screen; the next client half |
| real backing card/overclocker/filter item slots | **not ported** - one-card-per-side model; the menu is a control panel over the saved settings |
| advanced connector pairing | **not ported** - its own slice |
| multi-entry lists / and-mode / deny | **not redone** - 0.2.13's data model; the menu edits the union list |

**Deviations recorded:** the amount rides the 18th slot of the two-row menu
(upstream's amount is a screen button); filter entries are the port's saved
specs, not filter items in slots, so a click edits the saved list rather than
moving an item; the palette is the inventory on the card's side; the menu is
the vanilla chest-like screen with the card's title, not LaserIO's GUI; it is
keyed by (uuid, window) but not proximity-bound.

**TDD:** red first, hosted - run `49940660783` (ROUTE_DECISION
`backend=github kind=full`) failed compile `EXIT:101` with 39 errors (`cannot
find value CARD_MENU_*`, `cannot find struct CardMenuEntry`, `cannot find
function card_menu_action / card_menu_entries / toggle_filter`), the 48
baseline tests intact in the bytes
(`ports/_shared/evidence/laserio/cardmenu-red-hosted.log`). Intermediate hosted
failures, each fixed before the green run: `49945839796` (fmt diffs in the new
glue), `49952617759` (clippy `cloned_ref_to_slice_refs` x3 in the tests; phase
CARDMENU's absence assertion matched a stale chat line - see the harness fact
below), `49962039461` (fmt on two test lines). Green: **51 unit tests passed**
(48 baseline + 3 new: the card-menu slot map, the card-menu entries, the filter
toggle), fmt/clippy `EXIT:0`, 0 warnings.

**Hosted proof (Tier G primary):** ROUTE_DECISION from the mirrored
`route-decision.txt`: `ROUTE_DECISION backend=github kind=full run=49971502776`
(`ROUTE_RATIONALE=github primary (pipeline order: 1 GitHub Actions, 2
Cloudflare Builds, 3 CircleCI; GH core 91%)`). Run **`49971502776` success** on
`test/github-actions-laserio` @ `55b4791` (gh-slice prepare bytes + the
recorded workflow adaptation: the inverted leg runs `SELFTEST=0
SELFTEST_CARDMENU=1`): fmt/clippy/unit `EXIT:0`, package build `EXIT:0`, native
build `EXIT:0`, e2e phases A/A2/B/C/D/D3/D2/E/F/H/H2/H3/I/I2/J/K/S/T/U/V/W/X/Y/Z/
MENU/**CARDMENU**/R/L/G all green in the same run, `PASS:` + `EXIT:0`. Phase
CARDMENU quoted from the mirrored human log:

```
  card menu items: [{"slot":300,"item":"laserio:card_item","count":1},{"slot":301,"item":"minecraft:sugar","count":1},{"slot":302,"item":"minecraft:dirt","count":1},{"slot":303,"item":"minecraft:stone","count":1},{"slot":317,"item":"minecraft:redstone","count":1}]
  Laser Node at 38,100,0: west filter item:minecraft:stone
  readout after the card-menu clicks: Laser Node at 38,100,0: west extract channel 0, 2 item(s) every 20 ticks
```

The first readout is after the filter-slot click that removed `dirt` (the list
closed the gap: `stone` shifted into slot 302); the next empty-slot click
matched `west filter item:minecraft:stone,item:minecraft:dirt` (dirt put back
from the side inventory's palette). SELFTEST inversion in the same run:

```
FAIL: SELFTEST_CARDMENU: the readout is 'Laser Node at 38,100,0: west extract channel 0, 2 item(s) every 20 ticks' after the click, so the card-menu check is alive (selftest, must fail)
EXIT:1
```

**Harness fact recorded:** `ctl messages 16` is a sliding window, so an info
assertion can match a line from an earlier call (the first CARDMENU attempt
failed exactly that way: it asserted the filter's *absence* and matched a stale
line, run `49952617759`). Every CARDMENU readout assertion therefore expects a
**new unique line**. Also fixed this slice: phase Z set its extract mode before
its filter list, so one operation could take the unfiltered stack (`FAIL: the
two-entry filter list moved the third stack (gravel): target gravel 1`, run
`49945839796`); the filter is now installed first, as I/K/S already do.

**Visual:** one frame (`laserio-overclock.png` from the run's `e2e-shots`
artifact, 1280x720, sha256
`ac0c00f06ee030258cad627c46108afc6f4b60b8f8403b2cf97ef816ecc7d562`):
read-open after the Y assertions with the camera aimed at the node - the frame
renders the End arena (pale sky in the top half, the stone floor below, the
laser rig standing on it; 9.87% near-black pixels), not a blank frame. The
card-menu readouts are chat text and are not inside the render, so those claims
remain the parsed `ctl` assertions; the frame corroborates that the rig
rendered at the moment they passed. Verdict recorded in
`shots-49971502776/VERDICT.txt`, PNG deleted locally.
`Visual: screenshots read-open 1 frame(s), sha256 ac0c00f06ee030258cad627c46108afc6f4b60b8f8403b2cf97ef816ecc7d562, verdict recorded, PNGs deleted`

**CI backend evidence:** GitHub Actions (Tier G primary) ran the whole slice
under the pipeline order GitHub -> Cloudflare -> CircleCI; no Circle run was
attempted (GH core 91%).

CI: backend=github (ROUTE_DECISION backend=github kind=full run=49971502776); single backend: no other backend tried

**Package:** `cargo horizon-mod build` x2 byte-identical (`cmp`), deployed at
the port root: `laserio.hmod` **82,329 B**, sha256
`2502494c0f3dbe8a4a763b6b2ca4cbf29067348e86dc9029e7d3fab3bbcef915`, version
inside 0.2.15, `7ec3f5b46c.../e59da909...`, 53 entries; `cargo horizon-mod
check` EXIT 0; `fits --build 7ec3f5b` "made for"; `verify-sdk-package.py
laserio` 1/1.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Screen slice (0.2.16, 2026-12-17)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.16:** the port's two menus now carry a **custom LaserIO GUI**: a LaserIO
header over the panel and a column of drawn buttons beside it (one side tab per
side on the node menu plus the selected side's settings buttons; the
overclocker and amount buttons on the card menu). Each button is a real widget
of the screen (`ctl screen` lists it), and a press on one submits the same
menu-slot click a slot click does, so it changes the same setting. The node
(0.2.14) and card (0.2.15) menus are **not redone**. Version 0.2.16 was
verified unused at bump: registry main's head is 0.2.11 (sha256
`d95a165c...`), open PR **#2641** ("Update laserio 0.2.15", head
`submit/laserio-0.2.12`, `mergedAt` null) carries 0.2.12..0.2.15.

**Gate (first, logged in `ports/_shared/evidence/laserio-menu-gate/GATE.md`,
`## Screen gate (0.2.16)`):** the 0.2.15 coverage table's own next line ("the
next client half"). Licence MIT rank 0 (`licence-gate` exit 0: `laserio: MIT
status=ported -> dispatchable`), `dispatch-gate` exit 0 ("OURS on main:
publish an Update, never an Add"), `precheck-mod` exit 3 ("already ported" ->
continuation slice of `ports/laserio` only). Surface gate at SDK `7ec3f5b`:
`screen_render_post` (`mod_api_generated.rs:2802`), `DrawContext::widget_button`
(`host/draw.rs:259`), `container_mouse_input_pre` (`:5196`) and `MenuRef::click`
(`mod_api_generated_host.rs:3831`) are present and reachable for an `open_menu`
chest screen; `screen_click` needs a mod **block** screen and `MenuPart::menu_screen`
a registered **content menu type**, which these chest menus are not (the symbols
exist, the menus are not theirs - not `blocked(<symbol>)`); `menu_background`
fires but names no menu, so it is not used and the vanilla blur stays.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| custom GUI drawn over the node and card menus (header + buttons) | **landed + proven in game** - phase GUI below |
| a drawn button changes a setting like a slot click | **landed + proven in game** - the card menu's `A+` raised the amount 1 -> 2 and the readout followed |
| drawn side tabs select a side | **landed + proven in game** - the node menu's `E` cleared the settings row and `W` brought it back |
| `menu_background` (drop the blur behind the GUI) | **gated, not used** - the event names no menu; dropping the blur for every chest would be wrong |
| `screen_click` / `MenuPart::menu_screen` | **not reachable for these menus** - they belong to block screens / content menus |
| upstream's own GUI texture and layout | **not carried** - the GUI is drawn from primitives in the port's palette (zero jar asset bytes) |
| real backing card/filter item slots, advanced connector pairing | **not ported** - the standing data-model deviation and the remaining gap-6 slice |

**Deviations recorded:** the GUI is drawn with the pin's own widget/button
primitives, not LaserIO's texture; it decorates the chest-style menus instead
of replacing them; the side tabs carry no selected highlight (the menu's
contents say which side is selected); a panel too close to the window edge
leaves its control columns off-screen.

**TDD:** red first, hosted - run `49984253327` (ROUTE_DECISION
`backend=github kind=full`) failed compile `EXIT:101` with 25 errors (`cannot
find value MENU_PLAYER_SLOTS`, `cannot find struct GuiControl`, `cannot find
function gui_screen / gui_controls`, `cannot find type GuiScreen`), fmt
`EXIT:0`, and the unchanged game e2e green in the same run
(`ports/_shared/evidence/laserio/gui-red-hosted.log`). Green: **54 unit tests
passed** (51 baseline + 3 new: the menu identification, the control layout,
the press hit test), fmt/clippy `EXIT:0`, 0 warnings. A first green attempt
(`49994488540`) failed compile on `GuiControl`'s `Eq` derive beside its
`[f32; 4]` rect; the derive is gone (a rect has no total equality).

**Hosted proof (Tier G primary):** ROUTE_DECISION from the mirrored
`route-decision.txt`: `ROUTE_DECISION backend=github kind=full run=50003494105`
(`ROUTE_RATIONALE=github primary (pipeline order: 1 GitHub Actions, 2
Cloudflare Builds, 3 CircleCI; GH core 94%)`). Run **`50003494105` success** on
`test/github-actions-laserio` @ `0fe3280` (gh-slice prepare bytes `ea55c7b` +
the recorded workflow adaptation: the inverted leg runs `SELFTEST=0
SELFTEST_GUI=1`): fmt/clippy/unit `EXIT:0`, package build `EXIT:0`, native
build `EXIT:0`, e2e phases A/A2/B/C/D/D3/D2/E/F/H/H2/H3/I/I2/J/K/S/T/U/V/W/X/Y/Z/
MENU/CARDMENU/**GUI**/R/L/G all green in the same run, `PASS:` + `EXIT:0`.
Phase GUI quoted from the mirrored human log:

```
  card menu after the drawn A+ press: amount x2
  readout after the drawn press: Laser Node at 44,100,0: west extract channel 0, 2 item(s) every 20 ticks
  node menu after the tab presses: the settings row followed the selected side
```

(The fresh node 44 keeps every readout line unique, so no stale chat line can
match: the harness fact from 0.2.15.) SELFTEST inversion in the same run:

```
FAIL: SELFTEST_GUI: the readout is 'Laser Node at 44,100,0: west extract channel 0, 2 item(s) every 20 ticks' after the drawn press, so the GUI check is alive (selftest, must fail)
EXIT:1
```

**Harness facts recorded:** a button drawn in `screen_render_post` with
`DrawContext::widget_button` is listed by `ctl screen`'s `.buttons[]` (it is
recorded as a widget of the last drawn frame), so `ctl click-button LABEL`
finds and clicks it; `click-button` waits for drawn frames, so the harness
bounds it with `timeout 60`. A press on a painted control is heard in
`container_mouse_input_pre` (not `screen_click`, which needs a block screen).

`Visual: screenshots read-open 2 frame(s), sha256 cc753bcb79ba8b06d3a8de7040f8cc7f6768acf49304f0c1420cb1d983ef4fd2, be9c36cf154735ebc61f8231a4e1c3f4b49beb35448f4bc81ce7d06fefa2f9e1, verdict recorded, PNGs deleted`

**Frames:** two frames from the run's `e2e-shots` artifact were read-open
against the parsed assertions: `laserio-gui.png` (the card menu open over the
End arena, the drawn LaserIO header with its red-orange accent line at the
panel top and the O+/A+ buttons in the right column - the frame the A+ press
was read in) and `laserio-overclock.png` (the overclock rig from the south,
the world view the Y cadence assertions ran against). Verdicts in
`ports/_shared/evidence/laserio/shots-50003494105/VERDICT.txt`; PNGs deleted
locally, hashes kept in `shots-manifest.txt`.

CI: backend=github (ROUTE_DECISION backend=github kind=full run=50003494105); single backend: no other backend tried

**Package:** `cargo horizon-mod build` x2 byte-identical (`cmp`), deployed at
the port root: `laserio.hmod` **87,779 B**, sha256
`1cdff4db6e46a90d7dc656908f39d69e3cdf3a83abdda6d324e40fae65445365`, version
inside 0.2.16, `7ec3f5b46c.../e59da909...`, 53 entries; `cargo horizon-mod
check` EXIT 0; `fits --build 7ec3f5b` "made for"; `verify-sdk-package.py
laserio` 1/1.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

## Link slice (0.2.17, 2026-12-17)

The last part of gap 6: **advanced connector pairing**. The connector deliberately had no block entity
("The connector no longer has a block entity", 0.1.0 record: "a later slice that stores per-connector
state (advanced pairing) must declare one"); this slice declares it, carries the **laser wrench** and
makes a paired pair one network. The node/card menus and the custom GUI are landed and are **not**
redone.

**Gate (first, logged in `ports/_shared/evidence/laserio-menu-gate/GATE.md`, `## Link gate (0.2.17)`):**
licence MIT rank 0 (`licence-gate` exit 0: `laserio: MIT  status=ported -> dispatchable`),
`dispatch-gate` exit 0 ("OURS on main: publish an Update, never an Add"), `precheck-mod` exit 3
(continuation slice). Registry: `main` head 0.2.11 (sha256 `d95a165c...`), PR #2641 open
(`mergedAt` null, "Update laserio 0.2.16") carrying 0.2.12..0.2.16, so **0.2.17** was unused.
Surface gate at SDK `7ec3f5b`: a second `block_entity_type` for the connector
(`parts/block_entities.rs:154`), the held wrench and clicked position through
`RightClickBlockEvent.click: BlockClick` (`block/types.rs:427`), the link compound read/written
through `BlockEntityRef::data`/`replace_data` (`host/block_entities.rs:11`, `:126`;
`generated/mod_api_generated_host.rs:92`), and `network_of` already reads block entities under
`&dyn Host`. No `blocked(<symbol>)` part: expressible, so the slice went ahead. Upstream re-derived
at the gate (`Direwolf20-MC/LaserIO` @ `4d278a63`, v1.9.11, clone deleted): `LaserWrench.java:23`
`maxDistance = 8`, the pending position on the wrench component (`:76-84`), range/level refusal
(`:99`), connect-or-disconnect (`:104`) into `BaseLaserBE.handleConnection:147`, links written both
ways (`:153-187`) and discovery walking them (`:70-100`).

**What landed:**

- `src/runtime.rs` (pure, unit-tested): `LINK_RANGE`, `link_allowed` (upstream's strict
  `BlockPos.closerThan`), `LinkAction`, `link_click` (select, cancel, pair, refuse, unlink) and
  `link_line` (the readout).
- `src/laser.rs`: the connector's link saved as three ints (`link_x/y/z`), `link_at`/`write_link`,
  the session `Pending` map, `wrench_click`, `network_of` following a connector's link, and
  `/laserio info` on a connector printing `facing ...; linked to x,y,z | unlinked`.
- `src/lib.rs`: the `laser_connector` block entity type, the wrench branch of `right_click_block`
  and the pending state.
- Content: `laserio:laser_wrench` (declaration, 26.3 item definition, carried model/texture, lang,
  creative tab, carried recipe) and its case in `tools/craft_check.py`.
- `tools/e2e.sh`: phase LINK and `SELFTEST_LINK`.

**TDD, red first (hosted):** the first red attempt (run `50021119318`) failed at **fmt** on the new
test block's formatting, so it proved nothing about the tests' compile; the formatted tests-only
bytes were re-run: run **`50024665974`** (head `7964d67`) - fmt `EXIT:0`, unit compile **`EXIT:101`**
with 20 errors (`cannot find function link_allowed` x7, `link_click` x5, `link_line` x3,
`cannot find type LinkAction` x5) and the unchanged e2e `EXIT:0` in the same run
(`ports/_shared/evidence/github-actions-probes/laserio/run-50024665974/unit.log`). (The generic
`SELFTEST=1` message lacks the workflow's `(selftest, must fail)` marker, so the red run's generic
inverted leg is rejected; family inversions carry the marker.)

**Hosted proof (Tier G primary), final run:** `ROUTE_DECISION backend=buildpulse kind=full
run=50070621767 runner_label=bp-ubuntu-latest-x64-2x` - the same GitHub Actions workflow on a
BuildPulse-managed runner (the routing was capacity-aware: GitHub-hosted `GH_ACTIVE_JOBS=26 >=
GH_CONCURRENT_LIMIT=20`, Sengi 10/8 and Groundbox 4/4 at capacity, BuildPulse 15/30 ready;
Cloudflare is platform-ineligible for a cargo/Minecraft slice; `GH_CORE_PCT=87`). Run
**`50070621767` success** on `test/github-actions-laserio` @ `1706fd4` (prepare bytes `ec31ebb` +
the recorded adaptation commit: the final README and `SELFTEST=0 SELFTEST_LINK=1` for the
inverted leg): fmt/clippy `EXIT:0`, **57 unit tests passed** (54 baseline + 3 new: the range
rule, the click state machine, the readout), package build x2 byte-identical (`cmp`),
`check`/`fits` EXIT 0, full e2e `PASS:` + `EXIT:0` with phase LINK green, inverted leg
`FAIL: SELFTEST_LINK: ...` + `EXIT:1`. Two earlier green runs preceded it on the same slice and
are superseded: `50044068395` (GitHub-hosted, prepared before the template gained the package
x2/upload step) and `50057052192` (Sengi, before the README was finalised).
Phase LINK, quoted from the mirrored log:

```
  Laser Connector at 47,100,4: facing east; unlinked
  paired readout: Laser Connector at 47,100,4: facing east; linked to 53,100,4
  after pairing: target dirt 3, source dirt 17
  Laser Node at 47,100,4: targets 53,100,4 east
  Laser Node at 47,100,4: network 47, 100, 3 47, 100, 4 53, 100, 4
  after unlinking: target dirt 3 -> 3
```

Before the pair the network reads `47, 100, 3 47, 100, 4` only: the far connector and its chest are
outside the touching run, the target chest stays empty and the source keeps its 20 (the control
assertions in the phase). The frame count is three PNGs (`e2e-shots-50070621767`), hashed and
deleted; the verdict is in `ports/_shared/evidence/laserio/shots-50070621767/VERDICT.txt`.

Visual: headless (this model cannot view PNG images: the read tool returns them as a base64 data URL, not a decodable picture; offscreen itself worked and exported three), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=buildpulse kind=full run=50070621767 runner_label=bp-ubuntu-latest-x64-2x: the same GitHub Actions workflow on a BuildPulse-managed runner); single backend: no other backend tried

**Package (hosted, deployed by `mirror`):** `laserio.hmod` **94,015 B**, sha256
`629085011878dbcef6e38f89d3b771b91fefffd95c2f73c6a33e10bb5f6dd313`, two in-runner builds
byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`, `FITS_EXIT=0`, deployed at the port root
(`package-deployed.txt`); `verify-sdk-package.py laserio` 1/1 ("every packed file is the tree's
bytes"). The packages built locally before the hosted-only ruling are not the delivered
artifact.

**Deviations:** the pending position lives in the session (a player-keyed map), not on the wrench
stack (the pin hands `right_click_block` the stack read-only; upstream stores it on the wrench); one
link per connector (upstream keeps a set per block entity); pairing is connector to connector
(upstream links any laser block); same level only (upstream's plain wrench also refuses another
dimension; the advanced connector is the cross-level route and is not carried). The wrench's colour
and particle features (gap 7's remainder) are not ported. `craft_check.py`'s closing summary was
hardcoded to four recipes; this run proved all five per case (the wrench case line is in the log) and
the summary was made data-driven after the run, so the next run prints all five.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Advanced-connector slice (0.2.18, 2026-12-17)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog 0.2.18:** the
**advanced connector** (`laserio:laser_connector_advanced`, upstream's
`LaserConnectorAdvBE`) is carried - blockstate, its 22 KB Blockbench model, texture, item,
shaped recipe, lang entry, creative-tab entry and loot table. A wrench pairs two advanced
connectors at **any distance and across levels** (upstream's "we can connect them despite
distance" branch); every other pair keeps the eight-block, one-level rule. An advanced
connector's link saves the **partner's dimension key**, so `/laserio info` names the level
when it differs and the network walk lists the far member - a block entity in a parked
level is readable. What the pin refuses is recorded, not worked around: a level not in
place answers no container capability and refuses block-entity writes, so the far side of
a cross-level pair is written on **its own level's next tick** and no item moves across
levels (`blocked(level.capability refuses a level not in place)`). The 0.2.17 link pairing
is not redone: its phase LINK still runs unchanged. Version 0.2.18 was verified unused at
bump and again at packaging: registry main's head is 0.2.11 (sha256 `d95a165c...`), open PR
**#2641** ("Update laserio 0.2.17", `mergedAt` null) carries 0.2.12..0.2.17, and no 0.2.18
record exists.

**Gate (first, logged in `ports/_shared/evidence/laserio-advconnector-gate/`):** the Link
slice report's `## Next slice` quoted verbatim (the advanced connector block; upstream
`LaserConnectorAdvBE`, a partner global position, `BaseLaserBE.java:82-83`). Licence MIT
rank 0 (`licence-gate` exit 0: `laserio: MIT  status=ported -> dispatchable`),
`dispatch-gate` exit 0 ("OURS on main: publish an Update, never an Add"), `precheck-mod`
exit 3 ("already ported" -> continuation slice of `ports/laserio` only), manifest already
at `7ec3f5b` (no recut), delivered 0.2.17 package re-measured 94,015 B / `62908501...`.
Upstream re-derived (fresh shallow clone @ `4d278a63`, 1.9.11, deleted after recording):
`LaserConnectorAdvBE.java:16` the `GlobalPos partnerGlobalPos`, saved `:145-146` and loaded
`:139-142`; `:35-40` connect-or-disconnect; `:50-60` a **1-1** pair written on both sides;
`:75-79` `removePartnerConnection` resolves the partner through
`MiscTools.getLevel(level.getServer(), partnerDimPos).getBlockEntity(...)` - a
cross-level read by dimension key; `BaseLaserBE.java:70-93` `discoverAllNodes` queues
`GlobalPos`, resolves each through `getLevel` (`:82`) and reads its block entity (`:85`),
adding an advanced connector's partner (`:88-89`) - the network really spans dimensions;
`LaserWrench.java:23` `maxDistance = 8`, `:94-96` both ends advanced skips the distance and
level check, `:99` otherwise refuses beyond eight blocks or across levels.

**Pin surface settled from pin source, not guessed:** `Host::block_entity(level, pos)`
resolves a parked level's world (`native_level_refs.rs:348-380`,
`parked_world_of(level.dimension_id())`), and `host.levels().list_levels()` gives the
handles (`host/services.rs:303`); block and property reads use the same resolution. A
level **not in place** answers no capability (SDK `parts/capabilities.rs:282-292` test,
`hooks/notes.rs:599`) and refuses block-entity writes (`native_block_entity_refs.rs:291-298`,
`level_in_place`). So the partner **read** is expressible (proved in game below); the
far-side write runs on the far level's tick; the cross-level transfer is blocked.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| advanced connector block + item + model + texture + recipe + lang + tab + loot | **carried + proven in game** - phase ADVLINK and R/L below |
| dimension-qualified 1-1 partner link | **landed + proven in game** - readout `linked to minecraft:the_nether 2,100,2` |
| pair across distance (> 8 blocks) | **landed + proven in game** - a 12-block pair relays where the plain rule refuses |
| pair across levels + far partner read | **landed + proven in game** - the cross-level link is listed by the network walk |
| far-side link write from the near level | **deferred to the far level's tick** - `blocked(level_in_place)` for an immediate write |
| cross-level item transfer | `blocked(level.capability refuses a level not in place)` - recorded; the Nether chest stays empty |
| custom renderer / colour / particles for the advanced connector | **not ported** - the carried model renders; upstream's beam colour and particles are gap 7's remainder |

**Deviations recorded:** the wrench pending site is session state (not on the wrench
stack); one link per connector; pairing is connector-to-connector; the far side of a pair
is written one tick later than upstream's single call (the pin's write boundary), which is
unobservable except across the tick.

**TDD:** red first, hosted - an earlier red attempt `50090686616` failed at **fmt** on the
new test block's formatting, so it proved nothing about the tests' compile; the formatted
tests-only bytes were re-run: run **`50095411072`** (ROUTE_DECISION
`backend=groundbox kind=ladder runner_label=groundbox-4vcpu-ubuntu-2404`) - fmt `EXIT:0`,
unit compile **`EXIT:101`** (`cannot find type GlobalPos` / `LinkReach`,
`this function takes 3 arguments but 4 were supplied`) and the unchanged e2e `EXIT:0` in
the same run. Green: **58 unit tests passed** (57 at 0.2.17; one readout test replaced by
the dimension-qualified one and the advanced-reach test added), fmt/clippy `EXIT:0`, 0
warnings.

**Hosted proof (Tier G primary):** ROUTE_DECISION from the mirrored
`route-decision.txt`: `ROUTE_DECISION backend=github kind=full run=50153818065
runner_label=ubuntu-24.04` (`ROUTE_RATIONALE=GH queued: active 44 >= limit 20; Cloudflare
ineligible (platform boundary: cannot run cargo ladder/Minecraft e2e); Sengi at capacity
(active 11/8); Groundbox at capacity (active 9/4); BuildPulse fifth unavailable (API
status probe failed (HTTP 401)); CircleCI token invalid/suspended`; `GH_CORE_PCT=97`). Run
**`50153818065` success** on `test/github-actions-laserio` @ `fd8ec58` (prepare bytes +
the recorded workflow adaptation: the inverted leg runs `SELFTEST=0 SELFTEST_LINK=1`):
both jobs success, fmt/clippy/unit `EXIT:0`, package build x2 byte-identical, `check`/
`fits` EXIT 0, full e2e `PASS:` + `EXIT:0`. Phase ADVLINK quoted from the mirrored human
log:

```
  advanced paired readout: Advanced Laser Connector at 58,100,11: facing north; linked to 70,100,11
  after the advanced pairing: target dirt 3, source dirt 17
  Advanced Laser Connector at 70,100,11: facing west; unlinked
  after unlinking the advanced pair: target dirt 3 -> 3
  Nether side after pairing: Advanced Laser Connector at 2,100,2: facing west; linked to minecraft:the_end 59,100,10
  Nether chest after 80 ticks across the cross-level link: 0 dirt
  cross-level readout: Advanced Laser Connector at 59,100,10: facing north; linked to minecraft:the_nether 2,100,2
  cross-level network: Laser Node at 58,100,10: network 58, 100, 10 58, 100, 11 59, 100, 10 minecraft:the_nether 2, 100, 2
  across the cross-level link: source dirt 37 -> 37
```

SELFTEST inversion in the same run: `FAIL: SELFTEST_LINK: the readout is 'Advanced Laser
Connector at 58,100,11: facing north; linked to 70,100,11' after pairing, so the advanced
link check is alive (selftest, must fail)` + `EXIT:1`. Runs between the compile red and
this green that failed on harness timing (not port behaviour) are recorded in the slice
report: a lost wrench click under runner load, a player who fell before the Nether floor
was laid, a far chest counted from the wrong level, and one 0.2.17 phase-F flake. The
harness now asserts the held wrench and each wrench click's chat answer, and reads the
Nether chest while the Nether is the level in place.

**Visual:** three frames from the run's `e2e-shots` artifact read-open after the assertions -
`laserio-gui.png` (`f1c5408b...`): the card menu with the LaserIO header, the card/sugar/
redstone stacks, the O+/A+ buttons and the inventory; `laserio-link.png` (`6e1c8502...`):
the connector rig with the in-frame transcript of the paired readout and the network
gaining 53,100,4; `laserio-overclock.png` (`363603ee...`): the overclock rig and its
`every 5 ticks (3 overclocker(s))` line. The frames corroborate the parsed assertions
(their readouts are chat text); verdicts in
`ports/_shared/evidence/laserio/shots-50153818065/VERDICT.txt`, PNGs deleted locally.
Visual: screenshots read-open 3 frame(s), sha256 f1c5408b8aea92d95abb901e563f972028bcd715f1a27c2ab9b31ade20cda26e, 6e1c85022d31610629da44e02b496092ac4128191929b19d880772806f5c658b, 363603ee39c19cb561b08ec3a2fcd913620d386504e8bde15f050d898b3c19cb, verdict recorded, PNGs deleted

**CI backend evidence:** GitHub Actions (Tier G primary) ran the whole slice under the
pipeline order GitHub -> Cloudflare -> Sengi -> Groundbox -> BuildPulse -> CircleCI; the
route queued it on GitHub-hosted `ubuntu-24.04` because the 20-job free tier was full and
the overflow backends were at capacity or unavailable (Cloudflare is platform-ineligible
for a cargo/Minecraft slice). No Circle run was attempted (its token is invalid/suspended).

CI: backend=github (ROUTE_DECISION backend=github kind=full run=50153818065 runner_label=ubuntu-24.04); single backend: no other backend tried

**Package (hosted, deployed by `mirror`):** `laserio.hmod` **102,992 B**, sha256
`0739014f2210d1c22b848510174db3a6f81705c7d774c459e1851d992cb7e4e4`, two in-runner builds
byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`, `FITS_EXIT=0` ("7ec3f5b  made for"),
deployed at the port root (`package-deployed.txt`); `verify-sdk-package.py laserio` below.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Client-half slice - the connector beam, the wrench highlight and the flow particle (0.2.19, 2026-12-18)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog 0.2.19:** the
connector family's render half (gap 7's remainder, the advanced-connector report's Next slice):
a pair of linked connectors draws its **beam** in the mod's red (`#54FF0000`, `#AAFF0000`
while the player holds the laser wrench) as an unlit world line at the pin's
`submit_custom_geometry`; a pending wrench selection is **rimmed green** (`#8000FF00`) on its
block through `visuals` while the wrench is held and inside the pin's rim range (32 blocks); a
**flow particle** walks each beam every 5 client ticks through `client_tick_post`; and
`/laserio beam <pos>` reads what the client draws for one block (the line, the rim, the
particle). The textured beam (`world_drawn`) is a raw render place outside `mod_api` and is
recorded `blocked(world_drawn)`; the pin's line/rim/particle routes carry the behaviour.
Version 0.2.19 was verified unused at the gate and again at packaging: registry main head is
0.2.18 (sha256 `0739014f...`), no open laserio PR.

**Gate (first, logged in `ports/_shared/evidence/laserio-client-gate/`):** the brief quoted an
older notes tail (the menus/screens family); the artefact shows that family landed in
0.2.14-0.2.16 and the port's actual next slice is the client half the tree already carried at
0.2.19 (manifest 0.2.19, delivered package 0.2.18). Licence MIT rank 0 (`licence-gate` exit 0:
`laserio: MIT  status=ported -> dispatchable`), `dispatch-gate` exit 0 ("OURS on main: publish
an Update, never an Add"), `precheck-mod` exit 3 ("already ported" -> continuation slice of
`ports/laserio` only). Jar census re-derived from the carried jar (1,305,285 B, sha256
`03e8537d...`): `client/blockentityrenders` (`BaseLaserBERender`, `LaserConnectorBERender`,
`LaserConnectorAdvBERender`, `LaserNodeBERender`), `client/events/RenderGUIOverlay`,
`client/particles` (`ItemFlowParticle(+Data/Type)`, `FluidFlowParticle(+Data/Type)`,
`ModParticles`, `ParticleRenderDispatcher`), `client/renderer`. Pin surfaces per part:
`submit_custom_geometry` + `WorldDrawContext::lines`, `visuals` + `BlockRim`, `client_tick_post`
+ `add_particle`; `world_drawn` is outside `mod_api` (blocked).

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| beam line between paired connectors (red, wrench-brighter) | **landed + proven in game** - phase CLIENT; pure `beam_argb`/`beam_between` tests |
| pending wrench selection rim | **landed + proven in game** - phase CLIENT; pure `highlight_rim` range/dimension tests |
| flow particle along the beam | **landed + proven in game** - phase CLIENT; pure `particle_site` walk test |
| `/laserio beam <pos>` readout | **landed + proven in game** - phase CLIENT asserts the parsed lines |
| textured beam (upstream's `RenderUtils` beam texture) | `blocked(world_drawn)` - the raw render place is outside this SDK package |
| fluid flow particle | **not ported** - no fluid card family exists yet |
| beam colour per channel / wrench item tint | **not ported** - upstream's per-connection colour is a deviation (one red beam) |

**Deviations recorded:** the beam is an unlit world line, not upstream's textured ribbon
(`blocked(world_drawn)`); the pairs are the session's recorded links (a relog clears them), not
the block entities' `renderedConnections`; the flow particle is a red dust rate-limited to one
pass per 5 ticks, not upstream's item-textured particle per moved item.

**TDD:** red first, hosted - run `50226939615` failed unit compile `EXIT:101`
(`cannot find type Pairs`, `cannot find function beam_readout` / `beam_argb` / `highlight_rim`
/ `particle_site`), the 58 baseline tests intact in the bytes; the `#[cfg(test)]` module of
that red commit (`2f87d8e4`) is byte-identical to the final tree's (diff empty, 1341 lines
each), so the red is the final test set's. Green: **64 unit tests passed** (58 baseline + 6
new), fmt/clippy `EXIT:0`, 0 warnings. Intermediate hosted runs, each fixed before the green
one: `50264919711` (ladder green; e2e read the beam line before the answer landed: `FAIL: the
pending selection does not rim its block: '... highlight none ...'`, the game log answering
`highlight 30,100,-4 color #8000FF00` a second later) and `50269887447` (same assertion after
a retry loop: root cause measured in the pin's ctl reference,
`horizon-ctl-commands.md:436` "chat is newest first" - the harness's `tail -1` kept the OLDEST
matching line; the readout now takes `head -1`, and the CLIENT assertions retry until the
expected line settles). Then `50272801973` (case patterns must match the whole string;
trailing `*` added), `50275554208` (embedded quotes in a pattern argument are literal after
expansion; removed) and `50278637891` (CLIENT fully green; phase R failed on
`$PORT/tools/craft_check.py` because a hand-copied `tools/e2e.sh` had overwritten the hosted
path adaptation prepare applies - re-prepared instead of copying by hand).

**Hosted proof (Tier G primary):** run **`50286101781` success** on
`test/github-actions-laserio` @ `72408b9` (prepare bytes `683429f` + the branch's README and
`-f selftest_name=beam` at dispatch: the workflow's declared input default `"1"` wins over an
env fallback, so the family name is passed explicitly): ladder fmt/unit/clippy `EXIT:0`, package
x2 byte-identical, `check`/`fits` `EXIT:0`, full e2e `PASS:` + `EXIT:0`, inverted
`SELFTEST_BEAM` leg `FAIL: SELFTEST_BEAM: the readout is 'Laser Beam at 30,100,-4: beam 30,100,-4
-> 36,100,-4 color #AAFF0000 depth tested; highlight none; particle 35.6,100.5,-3.5' after
pairing, so the beam check is alive (selftest: must fail)` + `EXIT:1`. Phase CLIENT's five
readouts, quoted from the mirrored human log:

```
  beam readout: Laser Beam at 30,100,-4: beam none (unlinked); highlight none; particle none
  beam readout: Laser Beam at 30,100,-4: beam none (unlinked); highlight 30,100,-4 color #8000FF00; particle none
  beam readout: Laser Beam at 30,100,-4: beam 30,100,-4 -> 36,100,-4 color #AAFF0000 depth tested; highlight none; particle 34.1,100.5,-3.5
  beam readout: Laser Beam at 30,100,-4: beam 30,100,-4 -> 36,100,-4 color #54FF0000 depth tested; highlight none; particle 33.2,100.5,-3.5
  beam readout: Laser Beam at 59,100,10: beam none (partner in minecraft:the_nether); highlight none; particle none
```

**Visual:** five frames from the run's `e2e-shots` artifact read-open against the parsed
assertions - `laserio-beam.png` (`5840a0e8...`) shows the drawn red line across the arena
between the paired connectors with the in-frame readout `beam 30,100,-4 -> 36,100,-4 color
#AAFF0000`; `laserio-beam-highlight.png` (`73d89110...`) the rim readout in frame (the 2-px
rim itself is too thin to resolve); `laserio-gui.png` (`16194c74...`) the card menu with the
LaserIO header and the O+/A+ buttons; `laserio-link.png` (`d7caba30...`) the connector rig
with the pair link transcript; `laserio-overclock.png` (`a8015562...`) the overclock rig with
`every 5 ticks (3 overclocker(s))`. No frame contradicts an assertion; the readouts are chat
text, so the claims stay the parsed `ctl` assertions. Verdicts in
`ports/_shared/evidence/laserio/shots-50286101781/VERDICT.txt`, PNGs deleted locally.

Visual: screenshots read-open 5 frame(s), sha256 73d89110c4af37fc48d5164e860822c8aa083bef77c63e3a7aa43902e0a0fbe2, 5840a0e8ce421437155ea25219e1a2b0d761a25c26e68af2185014a2dff630c3, 16194c740d479f58145662a60ea55f957cf47c872dca3a1e8852742904688ea5, d7caba309de7db817cfa9c65f6e3e8fadc6b53842daca4fe96354ab8bcbff63a, a8015562de26ecc72635ae9da3f056fad0270c6750b10c2554826df575e4096d, verdict recorded, PNGs deleted

**CI backend evidence:** the accepted run is GitHub-hosted `ubuntu-24.04`. Before it: a
Groundbox run (`50264919711`, ROUTE_DECISION `backend=groundbox kind=full`) completed the
pipeline but failed this slice's own harness assertion; a Sengi dispatch (`50267965556`,
`backend=sengi`) stayed queued with no runner for 10+ minutes and was cancelled; the next route
said Groundbox again and was overridden to GitHub (`--backend github`), whose dispatch
printed `ROUTE_DECISION backend=github kind=full override=--backend (route said groundbox)`
and then resolved a stale run id, so the accepted run was started with `gh workflow run`
(the template's documented manual form).

CI: backend=github (ROUTE_DECISION backend=github kind=full override=--backend (route said groundbox); accepted run=50286101781 runner_label=ubuntu-24.04 dispatched manually after the helper resolved a stale run id); single backend for the accepted run: no other backend tried for it

**Package (hosted, deployed by `mirror`):** `laserio.hmod` **111,368 B**, sha256
`5cf437637aef45974cc742f667093da710679a1e3cb67adb8b407ecf7d3d88ff`, two in-runner builds
byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`, `FITS_EXIT=0`, deployed at the port
root (`package-deployed.txt`); `verify-sdk-package.py laserio` 1/1 below.

**Coverage added (family -> proof):**

| Family | State |
|---|---|
| connector beam (line, colour, wrench alpha) | **tested** - phase CLIENT readouts `#AAFF0000` held / `#54FF0000` stowed; `laserio-beam.png` shows the red line |
| wrench pending-selection rim | **tested** - phase CLIENT readout `highlight 30,100,-4 color #8000FF00` |
| item-flow particle | **tested** - phase CLIENT readout `particle <x>,100.5,-3.5` walking the beam |
| `/laserio beam` readout | **tested** - all five CLIENT lines are parsed assertions |
| textured beam (`world_drawn`) | `blocked(world_drawn)` - raw render place outside `mod_api` |
| fluid flow particle | **not ported** - no fluid card family |
| per-channel beam colour, wrench item tint | **not ported** - recorded deviation (one red beam) |

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

The node's **multi-card sides** (gap 5's second half: "5. **Overclockers** (card and node): more
cards per side and a faster cadence."), the `blocked(one-card-per-side-data-model)` row of the
overclock slice: upstream keeps nine card slots per side (`LaserNodeContainer.CARDSLOTS = 9`)
and a node overclocker raises how many operate (`LaserNodeBE.java:215,263,1156`). Gate upstream
first: measure the card-slot handler and the `countCardsHandled > nodeSideCache.overClocker`
rule, and the pin's saved-data surface for a list per side (`Tag::List` beside today's
`card_<face>`/settings keys, with an old-save migration that reads one card). In-game
assertion: two extract cards on one side with a node overclocker move two items per operation
into two targets (counted in each chest), where one card without it moves one, `/laserio info`
listing both cards, with a `SELFTEST_MULTICARD` inversion (second card asserted absent) failing
`EXIT:1` naming the observed counts. Any part the pin cannot express stops as
`blocked(<symbol>)` with the gate log. The energy row stays
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Multi-card slice - a side runs a card list (0.2.20, 2026-12-18)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.20:** a node side now holds **a list of item cards** (upstream's nine slots,
`LaserNodeContainer.CARDSLOTS = 9`) instead of one: saved as `cards_<face>` (a
`Tag::List` of the cards' ints) beside the old `card_<face>` (the first card, kept
for older readers), and an old save with only `card_<face>` reads as a one-card
list. `/laserio card` and a right-click add the next card, `remove` takes the
card at `[index]`, and `mode`/`rate`/`channel`/`gate`/`strong` edit the card at
`[index]` (default the first). A side also carries **node overclockers**
(`/laserio nodeoverclock <pos> <side> <n>`, `node_overclock_<face>`): upstream's
`countCardsHandled > nodeSideCache.overClocker` rule lets `n + 1` of the side's
non-insert cards operate per tick, so two extract cards on one side move two
items per operation with one node overclocker and one without it. `/laserio
info` lists every card (`west extract channel 1 (card 1)`) and the side's node
overclocker count. Version 0.2.20 was verified unused at the gate and again at
packaging: registry `main` head is 0.2.19 (sha256 `5cf43763...`, the delivered
package) and no open laserio PR carries anything. The energy row stands
unchanged, re-quoted in the gate:
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

**Gate (first, logged in `ports/_shared/evidence/laserio-multicard-gate/`):**
the notes tail `## Next slice` quoted verbatim (the node's multi-card sides;
gate the card-slot handler and the `countCardsHandled > nodeSideCache.overClocker`
rule, and the pin's saved-data surface for a list per side). Licence MIT rank 0
(`licence-gate` exit 0: `laserio: MIT  status=ported -> dispatchable`),
`dispatch-gate` exit 0 ("OURS on main: publish an Update, never an Add"),
`precheck-mod` exit 3 ("already ported" -> continuation slice of `ports/laserio`
only), manifest already at `7ec3f5b` (no recut), delivered 0.2.19 package
re-measured 111,368 B / `5cf43763...`. Upstream cites (shallow clone @
`4d278a63`, 1.9.11, deleted after recording): `LaserNodeContainer.java:30-31`
`SLOTS = 25`, `CARDHOLDERSLOTS = 15`, `CARDSLOTS = 9`; `LaserNodeBE.java:171-181`
`updateOverclockers` counts the side's slot-9 overclocker stack; `:187-205`
`findMyExtractors` collects the side's extract/stock/sensor card caches in slot
order; `:210-215` and `:257-263` skip a card while
`countCardsHandled > nodeSideCache.overClocker`, incrementing only on a
successful operation (`sendItems`/`stockItems`/`senseItems`), and `:1153-1156`
applies the same rule to energy cards. Pin surface: the block entity's saved
data already accepts a `Tag::List` beside the int keys (`horizon-core
nbt.rs:68-84`; the `replace_data` write), and the command dispatcher supports
optional arguments (`[index:integer]`), so the part is expressible; no new
hook.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| multi-card sides (list per side, max 9, old-save migration) | **landed + proven in game** - MULTICARD below; pure `Cards` list + `cards_from_saved` tests |
| node overclocker raises the operating count (`n + 1`) | **landed + proven in game** - MULTICARD: 0 -> one card (`south 0`), 1 -> both (`north +4, south +4`); pure `operating_cards`/`operating` tests |
| `/laserio info` lists every card | **landed + proven in game** - `west extract channel 1 (card 1)` asserted |
| per-card settings (filter/cap/stock/count/card overclocker) | **not ported per card** - one set per side shared by the side's cards (recorded deviation; upstream keeps them on each card item) |
| node-overclocker item, amount ceiling `max(n*16, 8)` | **not ported** - the saved count is the harness path; the rate command already allows 64 |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` - short re-quote only, unchanged |

**Deviations recorded:** one settings set (filter, cap, stock level, count
threshold, card overclockers) per side applies to every card on that side,
where upstream keeps each on its card item; the node menu and card menu
describe and edit the side's **first** card, while the card commands default to
index 0 and take `[index]` for the rest; the node overclocker count is saved
per side in the block entity (upstream keeps the item stack in the side's ninth
slot).

**TDD:** red first, hosted - run `50296169828` on `test/github-actions-laserio`
@ `a62ad91` (byte-identical `#[cfg(test)]` block to the final tree): fmt
`EXIT:0`, unit compile **`EXIT:101`** with 26 errors, all in the new tests' block
(`cannot find value MAX_CARDS_PER_SIDE`, no method `list`/`push`/`at`/`remove`/
`replace_at` on `Cards`, `cannot find function cards_from_saved` /
`operating_cards`), the baseline suite intact in the bytes
(`multicard-red-hosted.log`). An earlier red attempt (`50295468837`) failed at
fmt on two long card lines, so it proved nothing about the tests' compile; the
formatted bytes were re-run. Green: **67 unit tests passed** (64 baseline + 3
new: the side list, the old-save migration, the node-overclocker operating
count), fmt/clippy `EXIT:0`, 0 warnings.

**Hosted proof (Tier G primary):** `gh-slice.sh route laserio --kind full`
decided `ROUTE_BACKEND=groundbox` (`ROUTE_RATIONALE=groundbox fourth (pipeline
order: 1 GitHub Actions, 2 Cloudflare Builds, 3 Sengi, 4 Groundbox, 5 CircleCI;
active 42 >= limit 20; Cloudflare ineligible (platform boundary: cannot run
cargo ladder/Minecraft e2e); Sengi third at capacity (active 34/8); Groundbox
fourth at capacity (active 14/4); both ready at/over capacity -> groundbox lower
utilization ratio 14/4)`). Groundbox's 60-minute per-job cap cannot hold this
slice's two full harness legs, so the run was dispatched on GitHub-hosted
`ubuntu-24.04` (`gh workflow run test-pipeline.yml --ref
test/github-actions-laserio -f selftest_name=multicard -f
runner_label=ubuntu-24.04`) on branch head `cbc58b5`. Run **`50306667541`
success**: `JOBS ladder=success e2e=success`, fmt/unit/clippy `EXIT:0`, package
build x2 byte-identical, `check`/`fits` `EXIT:0`, full e2e `PASS:` + `EXIT:0`
(phases A/A2/B/C/D/D3/D2/E/F/H/H2/H3/I/I2/J/K/S/T/U/V/W/X/Y/Z/MENU/CARDMENU/GUI/
ADVLINK/LINK/CLIENT/**MULTICARD**/R/L/G), inverted `SELFTEST_MULTICARD` leg
`FAIL: SELFTEST_MULTICARD: the second card moved 4 stone with one node
overclocker (north +4), so the multi-card check is alive (selftest: must fail)`
+ `EXIT:1`. Phase MULTICARD quoted from the mirrored human log:

```
  node overclockers 0: north 5, south 0
  Laser Node at 181,100,0: west node overclockers 1
  node overclockers 1: north +4, south +4
```

and its readout lines `cards north insert channel 0; south insert channel 1;
west extract channel 0; west extract channel 1 (card 1)` /
`west extract channel 1, 1 item(s) every 20 ticks (card 1)`. Intermediate
hosted failures, each fixed before the green run: `50299436765` (fmt x4 on the
new glue), `50300699258` (E0308 x2 `&Card` where `Card` was expected, E0382 a
moved `Cards` in an old test), `50301443407` (e2e: the GUI phase read the
newest card line, i.e. the insert card's, because a second card now sits on node
44), `50303775403` (e2e: phase R's table was out of reach after MULTICARD left
the player at x=181; R now teleports to the table).

**Visual:** five frames from the run's `e2e-shots` artifact read-open against the
parsed assertions - `laserio-overclock.png` (the overclock rig with `every 5
ticks (3 overclocker(s))` in frame), `laserio-gui.png` (the card menu with the
LaserIO header, the filter entries, the A+/O+ buttons), `laserio-beam.png` (the
red beam line between paired connectors with its `#AAFF0000` readout),
`laserio-beam-highlight.png` (the pending selection's `highlight ... #8000FF00`
readout; the 2-px rim is too thin to resolve), `laserio-link.png` (the connector
rig with the link transcript and the network gaining the far member). No frame
contradicts an assertion; the readouts are chat text, so the claims stay the
parsed `ctl` assertions. Verdicts in
`ports/_shared/evidence/laserio/shots-50306667541/VERDICT.txt`, manifest kept,
PNGs deleted locally.

Visual: screenshots read-open 5 frame(s), sha256 0076f622b9a5d167bc07e4e33945907c5e1627cd9aa47d93a1537d5b94e2c22d, 0991d909369cd15e4a0cbbc08dc5199b1756ad962c7ab04ed33a4010becbc025, 8195658aeb93530bdf4682f35a11fe8df19c7b610f36f453ae70010852fd2312, 8b353ac683244c3120fbfb3b9115d67f547fe55542524a3b4ebb3b1f6c92bfa5, 2f9d812482938569f4845afe8dc7c0849f0ef99dd8ff87d9299a4caa5108aeb3, verdict recorded, PNGs deleted

**CI backend evidence:** the route chose Groundbox fourth (quote above), and
the accepted run was dispatched on GitHub-hosted `ubuntu-24.04` instead:
Groundbox's free-plan 60-minute per-job cap cannot hold the default e2e leg
plus the inverted leg, and no Groundbox job was started for this slice.

CI: backend=github (ROUTE_DECISION backend=github kind=full override=--backend (route said groundbox); accepted run=50306667541 runner_label=ubuntu-24.04); single backend: no other backend tried - groundbox was routed but never dispatched (60-min per-job cap vs two full harness legs)

**Package (hosted, deployed by `mirror`):** `laserio.hmod` **115,313 B**, sha256
`ce87941df064a676f65437c18859fc2740cf34849bb73201a4ed4c45aa8a61f9`, two in-runner
builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`, `FITS_EXIT=0`,
70 entries, version inside 0.2.20, `7ec3f5b46c.../e59da909...`, deployed at the
port root (`package-deployed.txt`); `verify-sdk-package.py laserio` 1/1;
`check-e2e-logs.py laserio --strict` logs=38 ok=38; `check-slice.py --strict`
ok.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

The deviation this slice records: **per-card settings**. The multi-card slice keeps one filter, count cap, stock level, count threshold and card-overclocker count per side, shared by every card on it, and the menus edit only the side's first card; upstream keeps each on the card item (`BaseCard`/`BaseCardCache` read the card's own components, `LaserNodeContainer` gives each card its own handler slot). Gate upstream first: measure `BaseCard`'s component keys and `CardItemContainer`'s per-card handler against the pin's saved-data surface (per-index keys beside today's `filter_<face>`/`cap_<face>`/... with an old-save migration that applies the side's set to card 0). In-game assertion: two extract cards on one side, one filtered `item:minecraft:dirt` and one `item:minecraft:stone`, each move only its own item into its channel's target chest while a third stack stays in the source (counted per chest), where a one-filter control moves one type; `/laserio info` printing each card's filter; with a `SELFTEST_PERCARD` inversion (the second card's filter asserted absent) failing `EXIT:1` naming the observed counts. The energy row stays `blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Per-card settings slice - each card owns its filter/cap/stock/count/overclockers (0.2.21, 2026-12-18)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.21:** every card on a node now owns its **own** settings - the filter list
(with its allow/deny mode and sensor and-mode), the insert count cap, the stock
level, the sensor count threshold and the card-overclocker count - where
0.2.20 kept one set per side shared by every card on it. Each card's set is
saved under its own keys (`filter_<face>`/`cap_<face>`/... for the first card,
the shape every earlier save wrote, and `filter_<face>_<i>`/... for the rest),
so an old save migrates by reading the side-wide set as card 0's. `/laserio
filter`, `cap`, `stock`, `countfilter`, `overclock`, `deny` and `and` take
`[index]`, the card menu (`/laserio cardmenu <pos> <side> [index]`) edits any
card, and `/laserio info` prints each card's own settings. `filterlist` keeps
no index: a greedy `specs` text must be the last argument (its first-card form
is unchanged; `/laserio filter`'s comma path addresses any card). Version
0.2.21 was verified unused at the gate and again at packaging: registry
`main` head is 0.2.19 and open PR #2930 carries 0.2.20. The energy row stands
unchanged, re-quoted in the gate:
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

**Gate (first, logged in `ports/_shared/evidence/laserio-percard-gate/`):**
the notes tail `## Next slice` quoted verbatim (the per-card-settings
deviation; gate `BaseCard`'s component keys and `CardItemContainer`'s
per-card handler against the pin's saved-data surface, with an old-save
migration). Licence MIT rank 0 (`licence-gate` exit 0:
`laserio: MIT  status=ported -> dispatchable`), `dispatch-gate` exit 0
("OURS on main: publish an Update, never an Add"), manifest already at
`7ec3f5b` (no recut), delivered 0.2.20 package re-measured 115,313 B /
`ce87941d...`, jar re-measured 1,305,285 B / `03e8537d...` (211 classes).
Upstream cites (shallow clone @ `4d278a63`, 1.9.11, deleted after
recording): `BaseCard`/`BaseCardCache` read the settings from the card
stack's components (the filter, `filterCount`, the extract speed, the and
flag), `CardItemContainer` gives each card its own menu handler, and
`LaserNodeContainer` holds the nine card slots per side. Pin surface: the
block entity's saved data already takes int/string/byte/list values per key
(the `replace_data` write), so one key set per card index is expressible
with no new hook.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| per-card filter (list, deny mode, sensor and-mode) | **landed + proven in game** - PERCARD: `west filter item:minecraft:dirt` and `west filter item:minecraft:stone (card 1)`; pure settings round-trip test |
| per-card insert cap | **landed** - `cap_<face>_<i>`, read by the card serving each destination; hosted J exercises card 0 (no second-card cap leg) |
| per-card stock level | **landed** - `stock_<face>_<i>`; hosted S on card 0 |
| per-card count threshold | **landed** - `count_<face>_<i>`; hosted W on card 0 |
| per-card card overclockers | **landed** - each card's own delay and phase; hosted Y on card 0 |
| old-save migration (side-wide set -> card 0) | **landed** - `settings_for_cards` + its unit test; the key naming is the migration |
| node menu addresses any card | **not ported** - the node menu still edits the side's first card; the card menu takes `[index]`. Deviation recorded |
| `filterlist` with an index | **not ported** - a greedy text must be last; `/laserio filter`'s comma path is the per-card route. Deviation recorded |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` - short re-quote only, unchanged |

**Deviations recorded:** the settings still live in the node's block entity
(the standing settings-in-BE deviation) but are keyed per card; the node menu
edits the side's first card while the card menu and the commands address any
card; `filterlist` has no index (greedy argument).

**TDD:** red first, hosted - run `50316025177` (push trigger) on
`test/github-actions-laserio` @ `d82406c`: fmt `EXIT:0`, unit compile
**`EXIT:101`** with 9 errors, all in the new tests block (`cannot find type
CardSettings`, `cannot find function settings_for_cards`), the baseline suite
intact in the bytes (`percard-red-hosted.log`). Green: **69 unit tests
passed** (67 baseline + 2 new: the old-save migration, the per-card settings
round trip), fmt/clippy `EXIT:0`, 0 warnings (run `50390995878`). Intermediate
hosted failures, each fixed before the green run: `50369813318` (fmt: a
regex edit had dropped the `service:` field name in the updated test
literals), `50375400815` (ladder green, e2e failed at Z:
`filterlist` stopped parsing once a trailing `[index]` followed its greedy
`specs` text - the index was removed from that one command). A third green
run `50386771524` was superseded: the workflow builds the package from the
branch, and `gh-slice.sh prepare` copies no root documents, so the branch's
README was older than the tree; README.md was committed to
`test/github-actions-laserio` and the workflow re-run - `50390995878` is the
run recorded here.

**Hosted proof (Tier G primary):** `gh-slice.sh route laserio --kind full`
decided `ROUTE_BACKEND=sengi` (`ROUTE_RATIONALE=sengi third (pipeline order:
1 GitHub Actions, 2 Cloudflare Builds, 3 Sengi, 4 Groundbox, 5 CircleCI;
active 42 >= limit 20; ... both ready at/over capacity -> sengi
lower-or-equal utilization ratio 30/8)`); because `gh-slice.sh dispatch`
cannot pass the family `selftest_name` input, the run was dispatched by hand
(`gh workflow run test-pipeline.yml --ref test/github-actions-laserio -f
selftest_name=percard -f runner_label=ubuntu-24.04`) on GitHub-hosted
`ubuntu-24.04`. Run **`50390995878` success** on
`test/github-actions-laserio` @ `660efd2`: fmt/unit/clippy `EXIT:0`,
package build x2 byte-identical, `check`/`fits` `EXIT:0`, full e2e `PASS:` +
`EXIT:0` (phases A/A2/B/C/D/D3/D2/E/F/H/H2/H3/I/I2/J/K/S/T/U/V/W/X/Y/Z/MENU/
CARDMENU/GUI/ADVLINK/LINK/CLIENT/**PERCARD**/R/L/G), inverted
`SELFTEST_PERCARD` leg `FAIL: SELFTEST_PERCARD: the second card moved 6 stone
with its own stone filter (north dirt 6, south dirt 0), so the per-card check
is alive (selftest: must fail)` + `EXIT:1`. Phase PERCARD quoted from the
mirrored human log:

```
  per-card filters: north dirt 6 stone 0; south stone 6 dirt 0; source gravel 20
  one filter on both cards: south stone 6 dirt 3
  restored: south stone 10
```

with the readouts `west filter item:minecraft:dirt` / `west filter
item:minecraft:stone (card 1)` / `west node overclockers 1`. The control
filters card 1 to dirt too: the channel-1 chest's stone stops at 6 while its
dirt grows to 3, and restoring the stone filter moves stone again (10). Logs
mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-50386771524/` and
copied to `ports/_shared/evidence/laserio/e2e-percard-hosted*.log`;
`check-e2e-logs.py laserio --strict` exit 0 (40 logs).

Visual: screenshots read-open 5 frame(s), sha256 ae328ca80b45df874b4994d23726dbbc2b6419b7ce5afe109e035a1bd1be9682, b716710ab117c21e9adac98214d309a302f3da709e20327d6e9eee636820374e, 7d7cdde88899c978975b87db4bf15763f43fff33c9e7acc88f784ef3bebfc227, 28218eaf46b8ad6add5c1514be435937eba32d09f515797df1f891c566d28606, 34af8b266591dbe4cdd029dfb534d2bfcf0e520256fff493bd0d36938f5075eb, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=sengi kind=full; manual gh workflow run -f runner_label=ubuntu-24.04 -f selftest_name=percard, run=50390995878); single backend: no other backend tried (sengi was routed but not dispatched)

**Package (hosted, deployed by `mirror`):** `laserio.hmod` **117,925 B**,
sha256 `7166825f3315df525e3778ae752e576905b3b55b2a574a04af4471bc66b4e1e5`, two
in-runner builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`,
`FITS_EXIT=0`, version inside 0.2.21, `7ec3f5b46c.../e59da909...`, deployed at
the port root (`package-deployed.txt`); `verify-sdk-package.py laserio` 1/1;
`check-slice.py --strict` ok.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

The deviation this slice leaves: **the node menu addresses only a side's first card**. The commands and
the card menu take `[index]`, but the node menu's settings row still describes and edits card 0, so a
player with two cards on one side cannot reach the second from the node screen. Gate upstream first:
`LaserNodeScreen`/`LaserNodeContainer` slot routing (which card slot a settings button writes) against
the pin's menu surface (`MenuClickedEvent` slots, `menu_set_items`). In-game assertion: node (191)-style
rig with two extract cards on one side; open `/laserio menu`, click the new card-index control until it
reads `card 1`, click the overclocker slot, and assert `/laserio info` shows `(1 overclocker(s))` on
card 1 and `west ... (card 0)` unchanged at 0 - with a `SELFTEST_NODEMENUINDEX` inversion asserting
card 0 changed instead, failing `EXIT:1` naming both counts. The energy row stays
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Node-menu index slice - the node menu addresses any card of a side (0.2.22, 2026-12-18)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.22:** the node menu can now address **any card of a side**, not only the
first: a card-selector slot (14, the paper item, its count the addressed index
plus one) moves to the next card on the selected side on each click and wraps
at that side's card count, and every settings slot (mode, amount, channel,
overclocker, gate) edits the addressed card's own saved settings. Selecting
another side resets the selector to that side's first card, and the custom
LaserIO GUI draws a `C>` button for it beside `M>`/`A+`/`O+`. Version 0.2.22
was verified unused at the gate and again at packaging: registry `main` head is
0.2.19 and open PR #2930 carries 0.2.20 and 0.2.21. The energy row stands
unchanged, re-quoted in the gate: `blocked(no ENERGY-capable source/sink block
in upstream jar)`.

**Gate (first, logged in `ports/_shared/evidence/laserio-nodeindex-gate/`):**
the notes tail `## Next slice` quoted verbatim (the node menu addresses only a
side's first card; gate `LaserNodeScreen`/`LaserNodeContainer` slot routing
against the pin's menu surface). Licence MIT rank 0 (`licence-gate` exit 0:
`laserio: MIT  status=ported -> dispatchable`), `dispatch-gate` exit 0
("OURS on main: publish an Update, never an Add"), `precheck-mod` exit 3
("already ported" - continuation slice only), manifest already at `7ec3f5b`
(no recut), delivered 0.2.21 package re-measured 117,925 B /
`7166825f...`, jar re-measured 1,305,285 B / `03e8537d...` (211 classes).
Upstream cites (shallow clone of `Direwolf20-MC/LaserIO` @ `4d278a63`,
v1.9.11, deleted after recording): `LaserNodeContainer.java:30-32` -
`SLOTS = 25`, `CARDHOLDERSLOTS = 15`, `CARDSLOTS = 9`; `:56-58` - the nine card
slots as a 3x3 box, the node overclocker at handler index 9; `:73-89` -
`clicked` routing; `:202-308` - `quickMoveStack`; `LaserNodeScreen.java:243-250`
- a **right-click on a `LaserNodeSlot`** sends `OpenCardPayload(slot, pos,
shift)`, i.e. upstream addresses each card through its own slot and opens that
card's screen. Pin surface (`ports/_shared/sdk/7ec3f5b`): `MenuClickedEvent
{uuid, window, slot, button, mode}` (`horizon-mod-vocab/generated/
mod_api_generated.rs:11884-11890`) carries the slot and the mouse button, and
the port already uses `open_menu`, `menu_set_items` and `close_menu`. So the
routing is expressible; this port's node menu keeps one slot per side (the
standing per-side slot deviation), so it addresses the side's cards through a
selector instead of one slot per card.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| node menu addresses any card of a side (selector slot) | **landed + proven in game** - NODEMENUINDEX below; pure `next_card_index` + addressed-settings `menu_entries` tests |
| node menu settings edit the addressed card | **landed + proven in game** - the overclocker slot changed card 1 only (`card 0 0, card 1 1`) |
| upstream per-card node slots + right-click opens that card's screen | **not ported** - the node menu keeps one slot per side; the card menu takes `[index]` and the selector addresses cards. Deviation recorded |
| `filterlist` with an index | **not ported** - stands: a greedy `specs` text must be last |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` - short re-quote only, unchanged |

**Deviations recorded:** the node menu is one row per side rather than
upstream's nine card slots, so a card index rides in a selector slot instead of
being a slot of its own; a right-click on a side slot does not yet open the
card menu of the addressed card (next slice).

**TDD:** red first, hosted - run `50398286200` on `test/github-actions-laserio`
@ `916c7d5` (`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04`):
fmt `EXIT:0`, unit compile **`EXIT:101`** with 21 errors, all in the new or
updated tests block (`cannot find value MENU_CARD_SLOT` x4, `MENU_INDEX_ITEM`
x4, `no variant ... BumpCard found for enum runtime::MenuAction`, `this
function takes 3 arguments but 4 arguments were supplied` x5, `cannot find
function next_card_index` x7), the baseline suite intact in the bytes; e2e
skipped by the `needs: ladder` gate (`red` record in
`ports/_shared/evidence/laserio-nodeindex-gate/RED.md`). Green: **71 unit
tests passed** (69 baseline + 2 new: the selector wrap, the addressed-card
settings), fmt/clippy `EXIT:0`, 0 warnings. Intermediate hosted failure, fixed
before the green run: `50400437586` - ladder green, but the new e2e phase died
silently after the overclocker click because its parser ran `grep -o` on card
0's line, which has no overclocker suffix, and `set -e` exited on grep's status
1; the parser now tolerates a missing match and echoes both raw card lines.

**Hosted proof (Tier G primary):** `gh-slice.sh route laserio --kind full`
decided `ROUTE_BACKEND=github` (`ROUTE_RATIONALE=github primary (pipeline
order: 1 GitHub Actions, 2 Cloudflare Builds, 3 Sengi, 4 Groundbox, 5
CircleCI; GH active 16/20, GH core 93%)`). Run **`50402967981` success** on
`test/github-actions-laserio` @ `d6792d6` (dispatch by hand because
`gh-slice.sh dispatch` cannot pass the family `selftest_name` input: `gh
workflow run test-pipeline.yml --ref test/github-actions-laserio -f
selftest_name=nodemenuindex -f runner_label=ubuntu-24.04`): fmt/clippy/unit
`EXIT:0`, package build x2 byte-identical, `check`/`fits` `EXIT:0`, full e2e
`PASS:` + `EXIT:0`, inverted `SELFTEST_NODEMENUINDEX` leg `FAIL:
SELFTEST_NODEMENUINDEX: card 0 has 0 overclocker(s) and card 1 has 1, so the
node-menu index check is alive (selftest: must fail)` + `EXIT:1`. Phase
NODEMENUINDEX quoted from the mirrored human log:

```
  card selector after the click: x2
  overclocker setting after the click: x2
  info card 0: Laser Node at 201,100,0: west extract channel 0, 1 item(s) every 20 ticks
  info card 1: Laser Node at 201,100,0: west extract channel 0, 1 item(s) every 15 ticks (1 overclocker(s)) (card 1)
  overclockers after the menu clicks: card 0 0, card 1 1
```

The selector read x1 (card 0) before the click and x2 after it, the overclocker
slot re-read x2 (one overclocker), and the readout shows it on card 1 only:
card 0 keeps its 20-tick line with no overclocker suffix while card 1 prints
`(1 overclocker(s))` and `every 15 ticks`. Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-50402967981/`;
`check-e2e-logs.py laserio --strict` exit 0.

Visual: screenshots read-open 5 frame(s), sha256 896ea8465fc69d43df39a90a339165cddfed4a8ed86b51aede4d872e76eb6f43, f671b4119c8738df6ac6b1d0c97345c07790c79103e6ec8aa29cda3e8b5684af, 723983ec57d86e458b479a0b04cf927e53cb8dba6f3c24cc4a3dd6a0f74abcf1, 9e5af3957928ea8b320f5e9e2b24847358221cfe460e2513d9ac54306ef07739, 77f847ac0d5af7012afa9bca7aa8ea26ebbe599116ed54e664d36cbf6661fa3d, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; manual gh workflow run -f selftest_name=nodemenuindex -f runner_label=ubuntu-24.04, run=50402967981); single backend: no other backend tried

**Package (hosted, deployed by `mirror`):** `laserio.hmod` **118,594 B**,
sha256 `4c06bc53cd4677c2d14c8ce51cf9e070b67ef691ce581cb95a9e1cf61cb43a2e`, two
in-runner builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`,
`FITS_EXIT=0`, version inside 0.2.22, `7ec3f5b46c.../e59da909...`, deployed at
the port root (`package-deployed.txt`); `verify-sdk-package.py laserio` 1/1;
`check-slice.py --strict` ok.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

The upstream routing this slice gated but did not port: **a right-click on a side's slot opens the card menu of the addressed card** (upstream `LaserNodeScreen.mouseClicked` sends `OpenCardPayload(hoveredSlot.getSlotIndex(), pos, shift)` from a `LaserNodeSlot`). The pin's `MenuClickedEvent` carries `button`, so the port can read `button == 1` on a side slot and call `open_card_menu` for the side's current index (the selector this slice added picks which card). In-game assertion: node (201)-style rig with two extract cards on one side; open `/laserio menu`, click the selector to `card 1`, right-click the west side slot (`ctl click-slot <slot> right`), assert the card menu's title/slots belong to card 1 (its filter/amount readout), click its overclocker slot, and assert `/laserio info` shows `(1 overclocker(s))` on card 1 while card 0 stays 0 - with a `SELFTEST_NODEMENURIGHT` inversion asserting the card menu opened for card 0 instead, failing `EXIT:1` naming both indices. The energy row stays `blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Node-menu right-click slice - a side slot opens the addressed card's menu (0.2.23, 2026-12-19)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.23:** a right click on a side slot of the node menu now opens that side's
**addressed card's** own menu (upstream's `LaserNodeSlot` right-click sends
`OpenCardPayload`); the selector picks which card a side's slot opens, and the
card menu it opens edits that card's own filter, amount and overclocker.

**Gate (first, logged in `ports/_shared/evidence/laserio-nodemenu-right-gate/`):**
licence MIT rank 0 (`licence-gate` EXIT:0: `laserio: MIT status=ported -> dispatchable`),
`dispatch-gate` EXIT:0 ("OURS on main: publish an Update, never an Add"),
`precheck-mod` EXIT:3 ("already ported" - continuation slice only), registry
`main` head 0.2.19 with open PR #2930 (`submit/laserio-0.2.20`, title
"Update laserio 0.2.21") carrying 0.2.20 and 0.2.21 - the delivered 0.2.22 is in
neither, so 0.2.23 is the next unused version; delivered 0.2.22 package
re-measured 118,594 B / `4c06bc53...`; jar re-measured 1,305,285 B /
`03e8537d...` with `LaserNodeScreen`, `LaserNodeSlot` and `OpenCardPayload`
present (3 classes). Upstream cites (recorded by the 0.2.22 gate's shallow
clone of `Direwolf20-MC/LaserIO` @ `4d278a63`, v1.9.11): `LaserNodeScreen.java:243-250`
right-clicks a `LaserNodeSlot` and sends `OpenCardPayload(slot, pos, shift)`.
Pin surface: `MenuClickedEvent {uuid, window, slot, button, mode}` carries the
button, and a right click-slot press reaches the hook as button 1
(`native_menus.rs` forwards the click packet's `button`), so the routing is
expressible.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| a right click on a side slot opens that side's addressed card menu | **landed + proven in game** - NODEMENURIGHT below; pure `menu_click` + `card_menu_index` tests |
| the selector decides which card the side opens | **landed + proven in game** - the opened card menu's amount slot read card 1's 5, not card 0's 1 |
| the card menu edits that card only | **landed + proven in game** - its overclocker click changed card 1 only (`card 0 0, card 1 1`) |
| upstream per-card node slots | **not ported** - the node menu keeps one slot per side; the selector addresses cards. Deviation recorded |
| `filterlist` with an index | **not ported** - stands: a greedy `specs` text must be last |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` - short re-quote only, unchanged |

**Deviations recorded:** the node menu is one row per side rather than
upstream's nine card slots, so a right click opens the side's addressed card
instead of the clicked card slot; a right click on a side that is not the
selected one opens that side's first card (a side switch resets the selector,
as a left click does); shift-right is treated as a right click (the payload's
shift has no card-menu action here).

**TDD:** red first, hosted - run `50414911066` on `test/github-actions-laserio`
@ `9983a06` (`ROUTE_DECISION backend=groundbox kind=full runner_label=groundbox-2vcpu-ubuntu-2404`):
fmt `EXIT:0`, unit compile **`EXIT:101`** with **17 errors**, all in the new
tests block (E0425 x16: `RIGHT_BUTTON` x5, `LEFT_BUTTON` x1, `menu_click` x6,
`card_menu_index` x4; E0599 x1: no variant `OpenCard` for `runtime::MenuAction`),
the baseline suite intact in the bytes; e2e skipped by the `needs: ladder` gate.
Green: **73 unit tests passed** (71 baseline + 2 new: the right-click mapping
and the addressed index), fmt/clippy `EXIT:0`, 0 warnings.

Two intermediate hosted failures, both fixed before the green run:
`50416300786` - fmt diff only (the import list needed `menu_click, menu_entries`
on one line); `50416838306` - ladder and package green, e2e failed at
NODEMENURIGHT because the harness clicked screen slot 4 (the hotbar) instead of
304 (the west side slot: container slots are 300+), so no card menu opened; the
harness now clicks 304. The inverted SELFTEST leg's attempt 1 on the first green
run (50419132910) flaked in the untouched PERCARD phase ("the second card moved
stone under the one-filter control (south stone 5 -> 6)") and its attempt 2
reached the NODEMENURIGHT inversion and failed as required; on the final run
50423778025 the inverted leg failed at the first attempt.

**Hosted proof (Tier G primary):** final run **`50423778025` success** on
`test/github-actions-laserio` @ `57482f5` (`ROUTE_DECISION backend=groundbox
kind=full runner_label=groundbox-2vcpu-ubuntu-2404`; the router: GH queued
backlog 20 >= 20, Cloudflare ineligible for slices, Sengi credits-exhausted,
Groundbox ready 5/10): fmt/clippy/unit `EXIT:0`, package build x2
byte-identical, `check`/`fits` `EXIT:0`, full e2e `PASS:` + `EXIT:0`, inverted
`SELFTEST_NODEMENURIGHT` leg `FAIL: SELFTEST_NODEMENURIGHT: the card menu shows
amount 5, card 0 has 1 and card 1 has 5 (selftest: must fail)` + `EXIT:1`.
The run before it, `50419132910` @ `80f83c3` (`ROUTE_DECISION backend=github
kind=full runner_label=ubuntu-24.04`, GitHub queued fallback at dispatch),
was green on the same phase and selftest but its package embedded a stale
README: `gh-slice.sh prepare` does not copy `README.md`, so the branch still
carried the 0.2.2-era text, and `verify-sdk-package.py` refused the package
("package matches the tree differs: README.md"). Per the ruling, README drift
is fixed by committing README.md to the test branch and re-running the hosted
package workflow - done at `57482f5` - never by a host-side rebuild. Phase
NODEMENURIGHT quoted from the final mirrored human log:

```
  right-clicked card menu: title 'LaserIO Card at 201, 100, 0 (west)', amount x5
  info card 0: Laser Node at 201,100,0: west extract channel 0, 1 item(s) every 20 ticks
  info card 1: Laser Node at 201,100,0: west extract channel 0, 5 item(s) every 15 ticks (1 overclocker(s)) (card 1)
  overclockers after the right-click menu click: card 0 0, card 1 1
```

The right click opened the card menu (title `LaserIO Card ... (west)`), its
amount slot read card 1's 5 (card 0 keeps 1), and its overclocker click raised
card 1 to `(1 overclocker(s))` / `every 15 ticks` while card 0 stayed at 0 and
20 ticks. Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-50423778025/` (and
the earlier green at `run-50419132910/`); `check-e2e-logs.py laserio --strict`
exit 0.

Visual: screenshots read-open 5 frame(s), sha256 f399494d9dadd8b17f6423223c58a361e6a916173748f45696e8588981f06d7b, 600aec23e81c983ae5ece793baf0bf9a231fb0763a9f6f2f25e12a82d2f4c9d3, 7b1a2c671e0e5deeb9b4bbcfb8581adc0980e80ddd1e67357bb702f0a138c08e, d071c78ca08c02dee020d9f2cd55f8ce80683038b1a102bd1eb339731a6abcba, 9482cb73af540c3ddee55858bc5dd0dc42d652fa399c5b01c5a072f5af347f16, verdict recorded (GUI header + O+/A+ buttons; overclocker readout; beam readout; green highlight on the selected connector; link readout + red beam), PNGs deleted

CI: backend=groundbox (ROUTE_DECISION backend=groundbox kind=full runner_label=groundbox-2vcpu-ubuntu-2404 run=50423778025; router: GH queued 20>=20, Cloudflare ineligible for slices, Sengi credits-exhausted, Groundbox ready 5/10); single backend: no other backend tried

**Package (hosted, deployed by `mirror`):** `laserio.hmod` **119,536 B**,
sha256 `c9d76cb87dc1c71c7625501c0ab18aa4ed1853c31cdd485f2af29fab04ce4036`, two
in-runner builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`,
`FITS_EXIT=0`, version inside 0.2.23, `7ec3f5b46c.../e59da909...`, deployed at
the port root (`package-deployed.txt`); `verify-sdk-package.py laserio` 1/1;
`check-slice.py --strict` ok.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

The node overclocker **item**: gap 5's remainder ("Overclockers (card and node):
more cards per side and a faster cadence" - the card overclocker landed in
0.2.12 and the node effect is proven, but the `laserio:overclocker_node` item is
not carried and cannot be installed by hand; only `/laserio nodeoverclock`
sets it). Gate upstream first: `LaserNodeContainer`'s ninth handler slot and
`LaserNodeBE`'s node-overclocker read against the pin's item/container surface.
In-game assertion: give `laserio:overclocker_node`, right-click the node with
it, read `/laserio info` for `west node overclockers 1`, then two extract cards
on that side both move in one operation window where the control without the
item moves one; a `SELFTEST_NODEOVERCLOCK` inversion asserts the readout stayed
`node overclockers 0` and fails `EXIT:1` naming both cards' moved counts. The
energy row stays `blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Node-overclocker item slice - the item installs by right-click (0.2.24, 2026-12-19)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.24:** the node overclocker item (`laserio:overclocker_node`) is carried
(model, texture, lang, creative tab, recipe) and installs on a node side by
right-clicking it; the side's saved node-overclocker count rises by one (up to
the ninth slot's stack of eight) and `n + 1` of the side's cards operate per
tick. This is gap 5's remainder: the card overclocker landed in 0.2.12 and the
node effect was proven in 0.2.20, but the item itself was not carried.

**Gate (first, logged in `ports/_shared/evidence/laserio-nodeoverclock-gate/`):**
the notes tail `## Next slice` quoted verbatim (the node overclocker item; gate
`LaserNodeContainer`'s ninth handler slot and `LaserNodeBE`'s overclocker read
against the pin's item/container surface). Licence MIT rank 0 (`licence-gate`
EXIT:0: `laserio: MIT  status=ported -> dispatchable`), `dispatch-gate` EXIT:0
(`OURS on main (status=ported): publish an Update, never an Add`),
`precheck-mod` EXIT:3 (`already ported` - continuation slice only), registry
`main` head 0.2.19 with open PR #2930 (`submit/laserio-0.2.20`, title
`Update laserio 0.2.23`) carrying 0.2.20..0.2.23 - 0.2.24 is the next unused
version; the delivered 0.2.23 package re-measured 119,536 B / `c9d76cb8...`;
jar re-measured 1,305,285 B / `03e8537d...` with the `overclocker_node` model,
texture, lang and recipe (texture sha256 `55217b31...`). Upstream cites
(shallow clone @ `4d278a63`, v1.9.11, read for behaviour, no decompile):
`LaserNodeContainer.java:30-31` `SLOTS = 25`, `CARDSLOTS = 9` and `:61`
`addSlotRange(handler, 9, 152, 78, 1, 18)` - the ninth handler slot is the
node-overclocker slot; `LaserNodeItemHandler.isItemValid` accepts only
`OverclockerNode` there and `getSlotLimit(9)` returns **8**;
`LaserNodeBE.updateOverclockers` counts that stack and
`countCardsHandled > nodeSideCache.overClocker` gates the side's cards;
`OverclockerNode` itself is a plain `Item` with no `use`, so upstream installs
it only through the node menu. Pin surface: `right_click_block` receives the
held stack and the clicked face, `ItemPlace::PlayerHand` extracts one item, and
`Tag::Int` saved data holds the count - expressible; the port has no item
slots, so the right-click is the install path.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| the node overclocker item is carried (model, texture, lang, tab, recipe) | **landed + proven in game** - NODEOVERCLOCK gives and holds it; R crafts it |
| right-click installs it on the clicked side | **landed + proven in game** - NODEOVERCLOCK: readout `west node overclockers 1` |
| `n + 1` cards operate with it | **landed + proven in game** - control south 0, then north +5, south +5 |
| the ninth slot's stack limit of eight | **landed** - pure `install_node_overclocker`/`clamp_node_overclock` tests; `/laserio nodeoverclock` now clamps to 8 |
| removal, item-backed slots | **not ported** - the install consumes one item (creative keeps it); upstream's slot can be emptied |
| amount ceiling `max(n*16, 8)` | **not ported** - the standing over-permissive rate deviation, unchanged |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` - short re-quote only, unchanged |

**Deviations recorded:** the item installs by right-clicking a side and is
consumed (creative keeps it), with no way to remove it; upstream keeps the
stack in the side's ninth handler slot of the node menu, which this port does
not have (its node menu is a control panel over saved settings). The count is
saved per side as an int (upstream: one stack per side's handler).

**TDD:** red first, hosted - run `50441264577` on `test/github-actions-laserio`
@ `4a86fdc` (`ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04`,
admission bypassed for the queue backlog): fmt `EXIT:0`, unit compile
**`EXIT:101`** with **11 errors**, all `E0425` in the new test block
(`MAX_NODE_OVERCLOCKERS` x2, `install_node_overclocker` x6,
`clamp_node_overclock` x3), the baseline suite intact in the bytes; e2e skipped
by the `needs: ladder` gate
(`ports/_shared/evidence/laserio-nodeoverclock-gate/RED.md`). Green: **74 unit
tests passed** (73 baseline + 1 new), fmt/clippy `EXIT:0`, 0 warnings.

Four intermediate hosted failures, all fixed before the final run:
`50444716828` - fmt diff only (`node_overclocker_full_line`'s arguments);
`50445145266` - `E0658`: `min` is not const (the counter replaced with a const
`if`); `50448025392` - e2e reached the recipe phase and failed
`overclocker_node.json: ... expected 1 laserio:overclocker_node, got None`
(the craft_check grid placed redstone in row 0 instead of row 1);
`50446169053` - e2e failed at `the source chest at 210,100,0 did not break`
(the ctl break's ray hit the node above the 14/16-high chest; the chest is now
cleared with a setblock).

**Hosted proof (Tier G primary):** final run **`50449772468` success** on
`test/github-actions-laserio` @ `7c50845` (`ROUTE_DECISION backend=github
kind=full runner_label=ubuntu-24.04`; manual `gh workflow run test-pipeline.yml
-f selftest_name=nodeoverclock -f runner_label=ubuntu-24.04`): fmt/clippy/unit
`EXIT:0`, package build x2 byte-identical, `check`/`fits` `EXIT:0`, full e2e
`PASS:` + `EXIT:0`, inverted `SELFTEST_NODEOVERCLOCK` leg `FAIL:
SELFTEST_NODEOVERCLOCK: the readout is 'west node overclockers 1' after the
item click and the cards moved north +4, south +5, so the node-overclocker item
check is alive (selftest: must fail)` + `EXIT:1` (attempt 1 flaked in the
untouched node-menu phase, `the node menu did not open`; attempt 2 reached the
inversion). Phase NODEOVERCLOCK quoted from the mirrored log:

```
  node overclocker item absent: north 4, south 0
  node overclocker readout after the item click: west node overclockers 1
  node overclocker item installed: north +5, south +5
```

Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-50449772468/`;
`check-e2e-logs.py laserio --strict` exit 0.

Visual: screenshots read-open 5 frame(s), sha256 bbb051a6695ca72f5bde98707815f6942d7ed7a187b4ffde4f8f2dd18cd765f4, a0a817cae1f4a615b24ca23a095b3e9b81c67a327b84641c531db02036f87107, 69d49b4d3c90fbf38a988baf43e0ddaea55087c64b06ef8e9e8bd567a82eb0fe, 6ad805dae42c6a8b50eb5fb696b5647683446de1c914908c8c373f8aa722fc97, 4d1c04f1edfd194a27e4856c14df83e2aec3872ab5be93988a83c8a7a69efdb9, verdict recorded (beam red line + link readout; pending-selection highlight; custom card GUI header/O+/A+; linked connector beam; 3-overclocker 5-tick readout), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04 run=50449772468); single backend: no other backend tried

**Package (hosted, deployed by `mirror`):** `laserio.hmod` **123,446 B**,
sha256 `3365c5eb0d46c7814bac437619576e3f34dd2dd3683a32a8d5b9d3f664b08d5d`, two
in-runner builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`,
`FITS_EXIT=0`, version inside 0.2.24, `7ec3f5b46c.../e59da909...`, deployed at
the port root (`package-deployed.txt`).

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

The node menu's **item-backed overclocker slot** (the rest of upstream's ninth
handler slot): the node menu gains a slot that holds the node overclocker stack
(up to eight), a click inserts one from the player's inventory or takes one out,
`/laserio info` follows, and two extract cards on that side both move with one
installed while a removal brings the count back to one operating card. Gate
upstream first: `LaserNodeContainer`'s slot-9 `isItemValid`/`getSlotLimit` and
`LaserNodeBE.updateOverclockers` against the pin's `menu_set_items`/slot-click
surface (the port already renders and clicks menu slots). In-game assertion:
open `/laserio menu` on a node with two west extract cards, click the
overclocker slot with `laserio:overclocker_node` in the inventory, read
`west node overclockers 1` from `/laserio info`, watch the second card move in
the same window, then click the slot with an empty hand and read
`node overclockers 0` with the second card idle - with a
`SELFTEST_NODEOVERCLOCKMENU` inversion asserting the readout stayed 0 after the
insert click, failing `EXIT:1` naming both cards' moved counts. The energy row
stays `blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Node-menu overclocker slot slice - the item-backed slot inserts and removes (0.2.25, 2026-12-19)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.25:** the node menu gains the item-backed node-overclocker slot (menu slot
15, upstream's ninth handler slot): the selected side's installed count shows
as a `laserio:overclocker_node` stack (empty at zero), a click with the item
carried (the cursor, else the main hand, else the inventory) inserts one up to
the slot's eight, an empty-hand click takes one back out to the cursor, and
`/laserio info` follows. This closes the `removal, item-backed slots` row the
0.2.24 slice left `not ported`.

**Gate (first, logged in `ports/_shared/evidence/laserio-nodeoverclockmenu-gate/`):**
the notes tail `## Next slice` quoted verbatim. Licence MIT rank 0
(`licence-gate` EXIT:0: `laserio: MIT  status=ported -> dispatchable`),
`dispatch-gate` EXIT:0 (`OURS on main (status=ported): publish an Update, never
an Add`), `precheck-mod` EXIT:3 (`already ported` - continuation slice only),
registry `main` head 0.2.19 with open PR #2930 (`submit/laserio-0.2.20`, title
`Update laserio 0.2.24`) carrying 0.2.20..0.2.24 - 0.2.25 is the next unused
version; the delivered 0.2.24 package re-measured 123,446 B / `3365c5eb...`;
jar re-measured 1,305,285 B / `03e8537d...` (the `overclocker_node` model,
texture, lang and recipe entries present). Upstream cites (fresh shallow clone
@ `4d278a6`, v1.9.11, read for behaviour, no decompile, deleted after):
`LaserNodeContainer.java:30-31` `SLOTS = 25`, `CARDSLOTS = 9` and `:57`
`addSlotRange(handler, 9, 152, 78, 1, 18)` - the ninth handler slot, beside the
9x3 card grid; `LaserNodeItemHandler.java` `isItemValid` accepts only
`OverclockerNode` in slot 9 and `getSlotLimit(9)` returns **8** (every other
slot 1); `LaserNodeBE.java:171-185` `updateOverclockers` counts that stack per
side; `:215`/`:263` `countCardsHandled > nodeSideCache.overClocker` gates the
side's cards. Pin surface: `MenuRef::cursor()` is `ItemPlace::PlayerCursor`,
`menu_set_items` replaces the menu's contents, `ItemPlace::MenuSlot`/
`PlayerSlot`/`PlayerHand` read and write in a transaction, and
`MenuClickedEvent` carries `uuid/window/slot/button/mode` - expressible.
**No click moves anything** in a mod menu at this pin, so the cursor cannot be
loaded from the menu's inventory: the port reads the hand and the inventory as
the carried item's source too (recorded deviation), and every slot write goes
through `ItemPlace`.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| the menu slot shows the side's node-overclocker stack (empty at 0, up to 8) | **landed + proven in game** - NODEOVERCLOCKMENU: `laserio:overclocker_node x1` after the insert |
| a click inserts one from the carried item | **landed + proven in game** - readout `west node overclockers 1` |
| `n + 1` cards operate with one installed | **landed + proven in game** - north +6, south +5 in the window |
| an empty-hand click removes one | **landed + proven in game** - readout lists no node overclocker and the second card idled (south +0) |
| shift-click / number-key moves, drags | **not ported** - any click on the slot is one insert or one remove; the pin's mod menus receive the click's `mode` but the port ignores it |
| amount ceiling `max(n*16, 8)` | **not ported** - the standing over-permissive rate deviation, unchanged |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` - short re-quote only, unchanged |

**Deviations recorded:** upstream's slot takes only the cursor stack and gives
back to the cursor; a mod menu's clicks move nothing at this pin, so the port
also takes the item from the main hand or the first inventory slot holding one,
and the count is saved per side as an int (upstream: one stack per side's
handler). The 0.2.24 right-click install path stays.

**TDD:** red first, hosted - run `50455796576` on `test/github-actions-laserio`
@ `2364dee`: fmt `EXIT:0`, unit compile **`EXIT:101`** with **33 errors**, all
in the new test block (E0425 `MENU_NODE_OVERCLOCK_SLOT`/`MENU_NODE_OVERCLOCK_ITEM`/
`node_overclock_click`/`uninstall_node_overclocker`, E0433 `NodeOverclockAction`,
E0061 `menu_entries` takes 4 arguments but 5 were supplied), the baseline suite
intact in the bytes; e2e skipped by the `needs: ladder` gate
(`ports/_shared/evidence/laserio-nodeoverclockmenu-gate/RED.md`). Green: **77
unit tests passed** (74 baseline + 3 new), fmt/clippy `EXIT:0`, 0 warnings.

Intermediate hosted failures, all fixed before the final run:
`50457520473` - fmt diff only (the `menu_entries` chain's indentation);
`50459297568` - the e2e reached the new phase (insert `west node overclockers
1`, both cards moving) but the removal readout read the previous `/laserio info`
reply still in the chat window, so the readout is now retried; `50462439986` -
same readout race (the retry existed but `info_tail` parsed the oldest block);
`50464547085` - the baseline D2 phase died silently on a `ctl container` call
(a harness flake, re-run); `50466895349` - the readout stayed `none` because
`ctl messages` lists chat newest-first and `info_tail` took the oldest block:
it now collects back from the newest message to its `cards` line;
`50468718161` - NODEOVERCLOCKMENU passed fully and the existing PERCARD control
then raced a filter change (south stone 6 -> 7): the control now waits until the
saved filter reads back and lets one operation period settle before measuring;
`50473029029`/`50477021012`/`50480202018` - queued 30+ minutes (GitHub backlog;
sengi credits-exhausted, groundbox quota-exhausted), cancelled, re-dispatched.

**Hosted proof (Tier G primary):** final run **`50483352180` success** on
`test/github-actions-laserio` @ `da15867` (`ROUTE_BACKEND=github kind=full
runner_label=ubuntu-24.04`; `gh workflow run test-pipeline.yml -f
selftest_name=nodeoverclockmenu -f runner_label=ubuntu-24.04`): fmt/clippy/unit
`EXIT:0`, package build x2 byte-identical, `check`/`fits` `EXIT:0`, full e2e
`PASS:` + `EXIT:0`, inverted `SELFTEST_NODEOVERCLOCKMENU` leg `FAIL:
SELFTEST_NODEOVERCLOCKMENU: the readout is 'west node overclockers 1' after the
menu click and the cards moved north +6, south +5, so the node-menu overclocker
slot check is alive (selftest: must fail)` + `EXIT:1`. Phase NODEOVERCLOCKMENU
quoted from the mirrored log:

```
  node overclocker item absent: north 5, south 0
  node overclocker readout after the menu click: west node overclockers 1
  node overclocker menu slot: laserio:overclocker_node x1
  node overclocker item installed: north +6, south +5
  node overclocker lines after the removal click: 0
  after the removal: north +4, south +0
```

Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-50483352180/` and
copied as `ports/_shared/evidence/laserio/e2e-nodeoverclockmenu-hosted.log` /
`-hosted-selftest.log`; `check-e2e-logs.py laserio --strict` exit 0 (44 logs).

Visual: screenshots read-open 5 frame(s), sha256 ab1231f0afb92016b6ae35c437a208dd30a160c01f1f308519579dc5cbcc32e2, 836d0f811ae6deff4b6366d40c59de6843e720c1b27a7d8802fa5571002d3686, d136036ed807248ae650ff5c55d73a10344b2a3d3fe7bb9d5ba2cc48e9329bea, 10d5139fd6bb35cb819525c8950f8c11d9b3f671ec5acabbf264ddcd362d2514, ee8944d049c1f094b50a910a24a3ec8517debee80f47d8ebbb960851dcc37952, verdict recorded (linked beam red line + flow particle; pending-selection green highlight; custom card GUI header with O+/A+ buttons; linked connector beam and network readout; 3-overclocker 5-tick readout), PNGs deleted

CI: backend=github (ROUTE_BACKEND=github kind=full runner_label=ubuntu-24.04; run 50483352180 GitHub-hosted; the sengi/groundbox overflow label dispatches 50477021012/50480202018 were cancelled unstarted - sengi credits-exhausted, groundbox quota-exhausted); single backend: no other backend tried

**Package (hosted, deployed by `mirror`):** `laserio.hmod` **124,600 B**,
sha256 `b43732ad8bdea3e9e2dfe763a3838db19a22c1e7a20891b221616ea6582a3d84`, two
in-runner builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`,
`FITS_EXIT=0`, version inside 0.2.25, `7ec3f5b46c.../e59da909...`, deployed at
the port root (`package-deployed.txt`).

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

The node-menu overclocker slot's remaining upstream behaviour: **shift-click and
number-key moves** (upstream's `quickMoveStack` moves the overclocker stack
between the ninth slot and the inventory, and a hotbar key swaps it). The pin's
`MenuClickedEvent` carries the click `mode` (upstream `ClickType` id) which this
slice ignores; the menu slot is item-backed, so `ItemPlace::MenuSlot` can move
the whole stack. In-game assertion: open `/laserio menu` on a node with two west
extract cards, put two overclockers in the inventory, shift-click the
overclocker slot (mode 1), read `west node overclockers 2` from `/laserio info`
and both cards move; then press the number key of the overclocker's hotbar slot
on the slot and read it back at 1 - with a `SELFTEST_NODEOVERCLOCKSHIFT`
inversion asserting the readout stayed 0 after the shift-click, failing
`EXIT:1` naming both cards' moved counts. The energy row stays
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Shift-click slice - whole-stack moves on the node overclocker slot (0.2.26, 2026-12-21)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.26:** the node menu's item-backed overclocker slot now takes the
whole-stack moves upstream's `quickMoveStack` and `Slot.swap` give it: a
shift-click (`mode` 1) moves the slot's stack out into the player's inventory,
or an inventory overclocker stack in up to the slot's eight-item limit; a
number key (`mode` 2, the hotbar index in `button`) swaps the slot with that
hotbar slot. A plain click stays one insert or one remove.

**Gate (first, logged in `ports/_shared/evidence/laserio-nodeoverclockshift-gate/`):**
the notes tail `## Next slice` quoted verbatim. Licence MIT rank 0
(`licence-gate` EXIT:0: `laserio: MIT  status=ported -> dispatchable`),
`dispatch-gate` EXIT:0 (`OURS on main (status=ported): publish an Update, never
an Add`). Registry `main` head is **0.2.25** (the 0.2.20..0.2.25 PR chain
merged) with **no open laserio PR**, so 0.2.26 is the next unused version. The
delivered 0.2.25 package at the gate: 124,600 B / `b43732ad...`; the jar
re-measured 1,305,285 B / `03e8537d...` with the `overclocker_node`
model/texture/recipe entries and the `OverclockerNode`/`LaserNodeContainer`
classes. Upstream cites (shallow clone @ `4d278a63`, v1.9.11, deleted after
reading): `LaserNodeContainer.java:245-263` - `quickMoveStack` moves an
`OverclockerNode` stack between the ninth handler slot and the inventory up to
`LaserNodeItemHandler.getSlotLimit(9) = 8`; the number-key path is vanilla's
`Slot.swap` (`ClickType.SWAP`). Pin surface: `MenuClickedEvent.mode` carries
the click type id (`mod_api_generated.rs:11884-11890`), `ItemPlace::MenuSlot`
moves a native menu slot's stack under the slot's rules in a transaction
(`item_place.rs:96, 511, 705`), and `MenuRef::slot_boxes` gives the custom
GUI's slot geometry.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| shift-click an inventory overclocker stack into the slot (up to 8) | **landed + proven in game** - NODEOVERCLOCKSHIFT: readout `west node overclockers 2`, menu `laserio:overclocker_node x2`, both cards ran (north +4, south +4) |
| shift-click the slot's stack out into the inventory | **landed, unit-tested only** - `node_overclock_quick_move`'s TakeOut tests; the default leg swaps rather than shift-clicks out |
| number-key swap with a hotbar slot | **landed + proven in game** - `west node overclockers 1`, menu x1, hotbar 2 x2 |
| drags (`mode` 5, quick craft) | **not ported** - a drag's per-slot staging is not modelled; one click at a time |
| amount ceiling `max(n*16, 8)` | **not ported** - the standing over-permissive rate deviation, unchanged |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` - short re-quote only, unchanged |

**Deviations recorded:** the slot is a display stack over a saved per-side int
(the standing settings-in-BE deviation), so both moves go through
`ItemPlace::MenuSlot` and the saved count in one transaction; upstream's ninth
slot holds the real stack. The number key swaps the hotbar slot the click
names, as vanilla's `Slot.swap`. The e2e runs creative, where a hand extract
does not consume the held stack (vanilla creative behaviour), so the shift-in
leg proves the slot side, and the swap leg uses real hotbar slots.

**TDD:** red first, hosted - run `50498388591` on `test/github-actions-laserio`
@ `59e9e306`: fmt `EXIT:0`, unit compile **`EXIT:101`** with **20 errors**, all
in the new test block (E0422 `NodeOverclockSwap` x3; E0425
`node_overclock_quick_move` x6 and `node_overclock_swap` x5; E0433
`NodeOverclockQuickMove` x4), the baseline suite intact in the bytes; e2e
skipped by the `needs: ladder` gate
(`ports/_shared/evidence/laserio-nodeoverclockshift-gate/RED.md`). Green:
**79 unit tests passed** (77 baseline + 2 new: the whole-stack quick move, the
hotbar swap), fmt/clippy `EXIT:0`, 0 warnings. Intermediate hosted failure
`50713349550`: the quick-move cap test asserted a `PutIn` on a non-empty slot,
which upstream never does - a click on a filled ninth slot moves its stack out
first - so the test now asserts the cap on an empty slot with a 12-stack
(`PutIn { count: 8 }`).

**Hosted proof (Tier G primary):** `gh-slice.sh route laserio --kind full`
decided `ROUTE_BACKEND=github` (`ROUTE_RUNNER_LABEL=ubuntu-24.04`;
`ROUTE_RATIONALE=GH queued: GH unavailable: circuit-open: queue-stalled ...
GH queued backlog 40 >= 20; Cloudflare ineligible (platform boundary ...);
Sengi unavailable (credits-exhausted); Groundbox unavailable
(quota-exhausted); CircleCI token invalid/suspended`). Dispatched by hand
because `gh-slice.sh dispatch` cannot pass the family `selftest_name` input:
`gh workflow run test-pipeline.yml --ref test/github-actions-laserio -f
selftest_name=nodeoverclockshift -f runner_label=ubuntu-24.04`. Run
**`50719211218` success** on `test/github-actions-laserio` @ `ed03e39`:
fmt/unit/clippy `EXIT:0`, package build x2 byte-identical, `check`/`fits`
`EXIT:0`, full e2e `PASS:` + `EXIT:0`, inverted `SELFTEST_NODEOVERCLOCKSHIFT`
leg `FAIL: SELFTEST_NODEOVERCLOCKSHIFT: the readout is 'west node overclockers
2' after the shift-click and the cards moved north +4, south +4, so the
shift-click whole-stack move is alive (selftest: must fail)` + `EXIT:1`.
Phase NODEOVERCLOCKSHIFT quoted from the mirrored human log:

```
  node overclocker readout after the shift-click: west node overclockers 2
  node overclocker menu slot after the shift-click: laserio:overclocker_node x2
  shift-click installed window: north +4, south +4
  screenshot: /home/runner/work/laserio/laserio/e2e-shots/laserio-nodeoverclockshift.png
  after the number key: west node overclockers 1, menu x1, hotbar 2 x2
```

Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-50719211218/`;
`check-e2e-logs.py laserio --strict` exit 0.

Visual: screenshots read-open 6 frame(s), sha256 e281b6d91324a812b726263f8d775b1e59de28d74a95cae823b5605345c31e5b, 0cabdfcd8c7e49edd5c5c337e5167670b72bf0dc02c2f8946a3c8708eda56d75, 47c4cf201ecd4c1739cc61d596aef5440461ab68d1bdd3815ccd86cdd2ab457a, 302f36ec3361c462816f2211a2f33e8f750b6189f0805eaa7afff88ed5fcaf6c, c5000d00d84185f91a8fe3e80420a17a2e75e362b14eb3155e446df5d4effecf, 73c5958108e3a27e04b1b6205dff755df40798c601bd037a55f9f8f4d9478f03, verdict recorded (node menu with the x2 overclocker slot; card GUI; 3-overclocker 5-tick readout; beam readout; pending-selection highlight; link readout + network), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; manual gh workflow run -f selftest_name=nodeoverclockshift -f runner_label=ubuntu-24.04, run=50719211218); single backend: no other backend tried

**Package (hosted, deployed by `mirror`):** `laserio.hmod` **128,748 B**,
sha256 `cb0abc8c1f117ae248aca770f193cbd29c63ae8773c34749d406238040e0a74c`, two
in-runner builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`,
`FITS_EXIT=0`, version inside 0.2.26, `7ec3f5b46c.../e59da909...`, 75 entries,
deployed at the port root (`package-deployed.txt`); `verify-sdk-package.py
laserio` 1/1; `check-slice.py --strict` ok.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

The card half of the overclocker family: **the `laserio:overclocker_card` item and the card menu's
item-backed overclocker slot**. The jar carries `overclocker_card` (model, texture, recipe,
advancement; `OverclockerCard.class`) but the port carries only `overclocker_node`, and the card
menu's overclocker slot is still a setting bump rather than a stack. Gate upstream first:
`CardItemContainer`'s second fixed slot and `BaseCard`'s overclocker read against the pin's
`ItemPlace::MenuSlot` surface. In-game assertion: open `/laserio cardmenu <pos> <side> 0` on a node
with an extract card, hold two `laserio:overclocker_card`, shift-click slot 301 (the card menu's
overclocker slot), and assert `/laserio info` prints `every 10 ticks (2 overclocker(s))` for that
card with the slot at x2; then number-key the slot down and read `every 15 ticks (1 overclocker(s))`
- with a `SELFTEST_CARDOVERCLOCK` inversion asserting the line stayed at 20 ticks after the
shift-click, failing `EXIT:1` naming the parsed overclocker count and the moved item counts. The
energy row stays `blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Card-overclocker slice - the card menu's item-backed overclocker slot (0.2.27, 2026-12-21)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.27:** the card half of the overclocker family. The `laserio:overclocker_card`
item is carried (item declaration, 26.3 item definition, model, jar texture,
recipe, creative tab, lang), and the card menu's second fixed slot is now
item-backed like the node menu's ninth: the slot shows the card's overclocker
stack (empty at zero, at most upstream's four), a plain click inserts or
removes one, a shift-click moves the whole stack and a hotbar key swaps it
with that hotbar slot, and `/laserio info` follows with the cadence and the
count (`every 10 ticks (2 overclocker(s))`).

**Gate (first, logged in `ports/_shared/evidence/laserio-cardoverclock-gate/`):**
the notes tail `## Next slice` quoted verbatim. Licence MIT rank 0
(`licence-gate` EXIT:0: `laserio: MIT  status=ported -> dispatchable`),
`dispatch-gate` EXIT:0 (`OURS on main (status=ported): publish an Update, never
an Add`). Registry `main` head is **0.2.25** with **no open laserio PR**, so
0.2.27 is the next unused version (0.2.26 is delivered locally, not yet
published). The delivered 0.2.26 package at the gate: 128,748 B /
`cb0abc8c...`; the jar re-measured 1,305,285 B / `03e8537d...` with
`overclocker_card`'s model, texture, recipe and advancement entries beside
`OverclockerCard.class`. Upstream cites (shallow clone @ `4d278a6`, v1.9.11,
read for behaviour, no decompile, deleted after): `CardItemContainer.java:70`
the second fixed slot `addSlotRange(handler, 1, 153, 5, 1, 18)`;
`CardOverclockSlot.mayPlace` accepts only an `OverclockerCard`;
`CardItemHandler.getSlotLimit(1)` returns **4**;
`BaseCard.getInventory(card).getStackInSlot(1)` is the stack the count comes
from; `PacketUpdateCard.java:49-50` the delay floor
`max(20 - overClockerCount * 5, 1)`. Pin surface: `MenuClickedEvent.mode`
carries the click type id (`mod_api_generated.rs:11884-11890`),
`ItemPlace::MenuSlot` moves a native menu slot's stack under the slot's rules
in a transaction (`item_place.rs:96, 511, 705`), `MenuRef::cursor()` is
`ItemPlace::PlayerCursor`.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| `laserio:overclocker_card` item carried (texture, model, recipe, tab, lang) | **landed + proven in game** - the R phase crafts `1 laserio:overclocker_card` and consumes its ingredients |
| the card menu slot shows the card's stack (empty at 0, at most 4) | **landed + proven in game** - CARDMENU and CARDOVERCLOCK: empty at start, `laserio:overclocker_card x2` after the shift-click |
| a plain click inserts / removes one | **landed + proven in game** - CARDMENU: one click in (x1), an empty-hand click out (empty) |
| shift-click moves the whole stack in | **landed + proven in game** - CARDOVERCLOCK: `x2`, readout `every 10 ticks (2 overclocker(s))`, 8 operations in 80 ticks |
| number key swaps the slot down | **landed + proven in game** - `every 15 ticks (1 overclocker(s))`, menu x1, hotbar 2 x2 |
| shift-click moves the stack out | **landed + proven in game** - the slot empties and the readout returns to `every 20 ticks` |
| the readout cadence follows the count | **landed + proven in game** - 20/10/15/20-tick lines quoted below |
| drags (`mode` 5, quick craft) | **not ported** - a drag's per-slot staging is not modelled; one click at a time |
| amount ceiling `max(n*16, 8)` | **not ported** - the standing over-permissive rate deviation, unchanged |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` - short re-quote only, unchanged |

**Deviations recorded:** the slot is a display stack over the card's saved
count (the standing settings-in-BE deviation), so every move goes through
`ItemPlace::MenuSlot` and the saved count in one transaction; upstream's card
holds the real stack in its own menu handler. A saved count past the slot's
four (the `/laserio overclock` command can write up to its standing 64 clamp)
displays as four and refuses a hotbar swap rather than lose the excess. The
carried item is found on the cursor, in the main hand or in the inventory,
because a mod menu's clicks move nothing at this pin. The card menu is now
identified by its card first slot alone (the overclocker slot may be empty),
which is how the custom GUI still draws over it at zero overclockers.

**TDD:** red first, hosted - run `50725837353` on `test/github-actions-laserio`
@ `e7db3c6`: fmt `EXIT:0`, unit compile **`EXIT:101`** with **44 errors**, all
in the new test block (19 x E0425 `MAX_CARD_OVERCLOCKERS`, 5 x E0433
`OverclockAction`, 5 x E0425 `overclock_swap`, 5 x E0425 `overclock_click`,
4 x E0433 `OverclockQuickMove`, 4 x E0425 `overclock_quick_move`, 2 x E0422
`OverclockSwap`), the baseline suite intact in the bytes; e2e skipped by the
`needs: ladder` gate (`ports/_shared/evidence/laserio-cardoverclock-gate/RED.md`).
Green: **83 unit tests passed** (79 baseline + 4 new: the card slot display,
the plain click, the whole-stack quick move, the hotbar swap), fmt/clippy
`EXIT:0`, 0 warnings. Intermediate hosted failures, all fixed or re-run:
`50729634109` - fmt diff only (7 spots); `50732013636` - 2 x E0425
`CARD_MENU_OVERCLOCK_SLOT` (the constant was not imported in `laser.rs`);
`50733068076` - the ladder and package green (same 133,306 B package) but the
e2e died at `ctl interact 211 100 0 west` in the pre-existing NODEOVERCLOCK
phase, which this slice does not touch; the identical bytes re-run passed, so
it is recorded as a transient click-task failure.

**Hosted proof (Tier G primary):** `gh-slice.sh route laserio --kind full`
decided `ROUTE_BACKEND=github` (`ROUTE_RUNNER_LABEL=ubuntu-24.04`;
`ROUTE_RATIONALE=GH queued: ... Sengi unavailable (credits-exhausted);
Groundbox unavailable (quota-exhausted); CircleCI token invalid/suspended`),
dispatched by hand (`gh workflow run test-pipeline.yml --ref
test/github-actions-laserio -f selftest_name=cardoverclock -f
runner_label=ubuntu-24.04`). Run **`50743025043` success** on
`test/github-actions-laserio` @ `f7b9c91`: fmt/unit/clippy `EXIT:0`, package
build x2 byte-identical, `check`/`fits` `EXIT:0`, full e2e `PASS:` +
`EXIT:0`, inverted `SELFTEST_CARDOVERCLOCK` leg
`FAIL: SELFTEST_CARDOVERCLOCK: the readout is 'Laser Node at 241,100,0: west
extract channel 0, 1 item(s) every 10 ticks (2 overclocker(s))' after the
shift-click (parsed 2 overclocker(s), 10 ticks) and the card moved 8 item(s),
so the card-overclocker slot check is alive (selftest: must fail)` + `EXIT:1`.
Phase CARDOVERCLOCK quoted from the mirrored human log:

```
  card overclocker readout after the shift-click: Laser Node at 241,100,0: west extract channel 0, 1 item(s) every 10 ticks (2 overclocker(s))
  card overclocker menu slot after the shift-click: laserio:overclocker_card x2
  shift-click installed window: 8 operation(s) in 80 ticks
  after the number key: Laser Node at 241,100,0: west extract channel 0, 1 item(s) every 15 ticks (1 overclocker(s)), menu x1, hotbar 2 x2
  after the shift-click out: Laser Node at 241,100,0: west extract channel 0, 1 item(s) every 20 ticks, menu ''
```

Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-50743025043/`.

Visual: screenshots read-open 7 frame(s), sha256 bcf8a5a5df416c81efd09bb3e2dda8fa352ad411705f240c87d0ba916c323443, 4758b1c1a77e72ede3e00cc7ad53882ae24c20b9bfb0808f7c29c8424be9c31f, ee8e1447198b84fb2d6369eab430f9869907bb36c7386cd4c2f2f0784cd13d55, 39af969065ba67dccdb1b4427e74c4cb2e18c1d7f66e1ff11b7dbf38733a70a3, fd57fa9c8b0fa921349018e3859890a883e2df0ca334c80f479d1a838abff834, be6f0cf4998f9119cb13234335d622087187501cef4041c0f79e4a2978cf3712, 7e87d5e959157d3f18e9b1efef41fe72e7f68aa5b76891b9363d70b779586870, verdict recorded (card menu with the x2 overclocker slot and the 10-tick line; card GUI with an empty overclocker slot still decorated; 3-overclocker 5-tick readout; link readout and beam; pending-selection green highlight; linked beam and particle; node menu x2 overclocker slot), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; manual dispatch, run=50743025043); single backend: no other backend tried

**Package (hosted, deployed by `mirror`):** `laserio.hmod` **133,306 B**,
sha256 `54d7cc1ac2eb7bd94c111f2422261836b6c20c208fc5897ddb27a975e7560d2c`, two
in-runner builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`,
`FITS_EXIT=0`, version inside 0.2.27, `7ec3f5b46c.../e59da909...`, deployed at
the port root (`package-deployed.txt`); the previous failed run built the same
133,306 B / `54d7cc1a...` package, so the bytes are reproducible across runs.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

The overclocker family's remaining rate rule: **the extract amount ceiling from
card overclockers**, upstream's `PacketUpdateCard.java:44-45`
`if (extractAmt > Math.max(overClockerCount * 16, 8)) extractAmt = ...` - the
row every overclocker slice has recorded `not ported` as a standing
over-permissive deviation. Now that the card overclocker slot is item-backed,
the count is reachable in game: on the 241 rig, `/laserio rate 241 100 0 west 64`
with zero overclockers must still move at most **8** items per operation, with
two overclockers at most **32**, and four at most **64**; assert the target's
count after one operation window (and the unchanged source consumption), with a
`SELFTEST_OVERCLOCKCAP` inversion that asserts 64 moved with zero overclockers
and fails `EXIT:1` naming the observed amount. Gate `CardItem.getItemExtractAmt`
and `PacketUpdateCard`'s clamp against the port's `Card.amount()` save first.
The energy row stays `blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Overclock-cap slice - the overclocker count caps the extract amount (0.2.28, 2026-12-21)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.28:** the overclocker family's remaining rate rule. One operation of a card
now moves at most `max(n * 16, 8)` items, `n` being that card's overclocker
count (upstream's `PacketUpdateCard` clamp of `CardItem.getItemExtractAmt`):
with `/laserio rate <pos> <side> 64` the card moves 8 with no overclocker, 32
with two and 64 with four. The ceiling is applied where the amount is used, so
it follows the current count; `/laserio info` and the `/laserio rate` reply
print the effective amount (`8 item(s) every 20 ticks`, `32 item(s) every 10
ticks (2 overclocker(s))`, `64 item(s) every 1 ticks (4 overclocker(s))`).

**Gate (first, logged in `ports/_shared/evidence/laserio-overclockcap-gate/GATE.md`):**
the notes tail `## Next slice` quoted verbatim. Licence MIT rank 0
(`licence-gate` EXIT:0: `laserio: MIT  status=ported -> dispatchable`),
`dispatch-gate` EXIT:0 (`OURS on main (status=ported): publish an Update, never
an Add`). Registry `main` head is **0.2.25** with open PR **#3474** carrying
0.2.26, so 0.2.28 is the next unused version (0.2.27 is delivered locally). The
delivered 0.2.27 package at the gate: 133,306 B / `54d7cc1a...`. Upstream cites
(fresh shallow fetch of `Direwolf20-MC/LaserIO` @ `4d278a63`, v1.9.11, read for
behaviour, no decompile, deleted after recording):
`PacketUpdateCard.java` item-card branch `overClockerCount =
container.getSlot(1).getItem().getCount(); if (extractAmt > Math.max(overClockerCount
* 16, 8)) extractAmt = (byte) Math.max(overClockerCount * 16, 8);
CardItem.setItemExtractAmt(stack, (byte) extractAmt);`;
`CardItem.java:44-45` `getItemExtractAmt` = the saved component, default 1;
`CardItemScreen.java:288` loads it, `:516` caps the "+" at
`Math.max(container.getSlot(1).getItem().getCount() * 16, 8)`, `:710` sends
`UpdateCardPayload`; `ExtractorCardCache.java:22,34` reads amount and tick speed
once per operation. Port mapping: `Card.amount()` is the saved extract amount
(bits 5..=11 of the card int) and `CardSettings.overclocks()` the saved count.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| effective extract amount capped at `max(n*16, 8)` | **landed + proven in game** - OVERCLOCKCAP: at rate 64 the card moved 32 with no overclocker, 256 with two and 384 with four over 5-80-tick windows, each window's source consumption matching |
| `/laserio info` prints the effective amount | **landed + proven in game** - the three readout lines quoted above are asserted from the newest info output |
| `/laserio rate` reply prints the effective amount | **landed** - `shown` is the effective amount (same rule as the readout) |
| the saved amount setting (`Card.amount()`, the card-menu amount slot) | **kept as the setting** - upstream clamps the saved value when the card screen sends its packet and bounds the editor's button; this port has no card screen, so the ceiling is a use-time rule (deviation below) |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` - re-quoted, unchanged |

**Deviations recorded:** upstream clamps the card's saved extract amount in
`PacketUpdateCard` at the moment the card screen sends its settings, and its
amount button's maximum is the same ceiling; this port has no card screen
(recorded), so `Card.amount()` keeps the setting and the ceiling is applied at
every use. The card menu's amount slot still edits the saved value, so a saved
64 with no overclocker shows 64 in the editor while one operation moves 8 - the
observable transfer is upstream's rule for every state its GUI can reach.

**TDD:** red first, hosted - run `50761083521` on `test/github-actions-laserio`
@ `727c724`: fmt `EXIT:0`, unit compile **`EXIT:101`** with **12 x E0425
`extract_amount`**, every one in the new test block, the baseline suite intact
in the bytes; e2e skipped by the `needs: ladder` gate. (The first red attempt
`50759698860` was fmt-only - one over-long assert line - fixed and re-pushed;
`50775239086` was a compile red on `u32::max` not being const, `.min`/`.max`
replaced by explicit comparisons.) Green: run `50833396491` - **84 unit tests
passed** (83 baseline + 1 new: the ceiling table), fmt/clippy `EXIT:0`, 0
warnings.

**Hosted proof (Tier G primary):** `ROUTE_DECISION backend=github kind=full
runner_label=ubuntu-24.04` (`gh-slice.sh route`; the admission circuit was
open from a queue-stalled run, so the workflow was dispatched by hand:
`gh workflow run test-pipeline.yml --ref test/github-actions-laserio -f
selftest_name=overclockcap -f runner_label=ubuntu-24.04`). Run
**`50833396491` success** on `test/github-actions-laserio` @ `9d049be`:
fmt/unit/clippy `EXIT:0`, package build x2 byte-identical, `check`/`fits`
`EXIT:0`, full e2e `PASS:` + `EXIT:0`, inverted `SELFTEST_OVERCLOCKCAP` leg
`FAIL: SELFTEST_OVERCLOCKCAP: the zero-overclocker card moved only 32 item(s),
not 64, so the amount-ceiling check is alive (selftest: must fail)` + `EXIT:1`.
Phase OVERCLOCKCAP quoted from the mirrored human log:

```
  readout at rate 64, no overclocker: Laser Node at 241,100,0: west extract channel 0, 8 item(s) every 20 ticks
  overclock 0: 32 item(s) in 80 ticks; readout: Laser Node at 241,100,0: west extract channel 0, 8 item(s) every 20 ticks
  overclock 2: 256 item(s) in 80 ticks; readout: Laser Node at 241,100,0: west extract channel 0, 32 item(s) every 10 ticks (2 overclocker(s))
  overclock 4: 384 item(s) in 5 ticks; readout: Laser Node at 241,100,0: west extract channel 0, 64 item(s) every 1 ticks (4 overclocker(s))
```

Visual: screenshots read-open 8 frame(s), sha256 7114302dba898e6e60349bc2d21a21696989cd776dbd16a1bb14330f69d01400, 62cdf898dafc57aaaf565cf11200eec79e2034a39a6a718ff21bdbaf97449e10, a507b19dc3cb9cc9dd29f03bba001ad1fd36a372504420a75eddb38cc72629e0, 604205e4e6bde4f52d2689a2fb6129567a066857d1171e1769060e058933625f, cdc838e71df810e1e2c4ae66501a0c9605184c504bb5c7aac8c42fd61c51fb41, ad03b88930204f0861b78f4172830b9ba9d17d4af8f0d628b39de810439e2141, 4f273a82e3e65e6a143e9d463846958034e12b72f95fdb3598f3dd9f69439b85, f203c9afb279c01ee65ab7239dca52b3c55959cb17f22bfa7ce2e965da175911, verdict recorded (each frame renders its rig/menu and its chat line matches the parsed assertion beside it, including the 64-item 4-overclocker ceiling line), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; manual gh workflow run after the admission circuit refused the queued dispatch, run=50833396491); single backend: no other backend tried

**Package (hosted, deployed by `mirror`):** `laserio.hmod` **133,943 B**,
sha256 `c84796e6740f6efa5ad13e3a77bfd7dfda6b49b1b95774e01f5208b7a4b513ff`, two
in-runner builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`,
`FITS_EXIT=0`, version inside 0.2.28, `7ec3f5b46c.../e59da909...`, deployed at
the port root (`package-deployed.txt`).

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

The overclocker family is now complete on the item card (cadence floor, amount
ceiling, node and card slots, whole-stack moves). The remaining machines
families from the 0.2.27 table: **drags on the item-backed slots** (`mode` 5,
quick craft) - a drag's per-slot staging is not modelled and one click at a time
is the standing deviation; the pin's `MenuClickedEvent.mode` carries the click
type id, so gate vanilla's drag handling first. In-game assertion: with the card
menu open on the 241 rig, dragging a 2-overclocker stack across the overclocker
slot installs nothing in this port's one-click model (asserted readout unchanged)
while a plain click still installs one - or, if the gate proves a drag path,
the drag installs two and the readout reads 2. The energy row stays
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Drag slice - quick-craft drags on the item-backed slots (0.2.29, 2026-12-21)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. **Changelog
0.2.29:** the item-backed overclocker slots now take vanilla's **quick-craft
drag** (`MenuClickedEvent.mode` 5): a drag's start click, one click per
crossed slot and its end click are staged per open menu, and the card menu's
overclocker slot takes the share vanilla's distribution gives it (a left drag
of a four-stack over two slots places two). A plain click on a slot with an
empty cursor now takes the slot's **whole** stack onto the cursor (vanilla's
pickup), and the node menu's overclocker slot records that it has no drag
staging yet (its share is dropped). Version 0.2.29 was verified unused at the
gate and again at packaging: registry `main` head is 0.2.25 and open PR
**#3474** (`submit/laserio-0.2.26`, title "Update laserio 0.2.28") carries
0.2.26..0.2.28. The energy row stands unchanged, re-quoted in the gate:
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

**Gate (first, logged in `ports/_shared/evidence/laserio-drag-gate/GATE.md`):**
the notes tail `## Next slice` quoted verbatim (drags on the item-backed slots,
gate vanilla's drag handling through `MenuClickedEvent.mode`). Licence MIT
rank 0 (`licence-gate` exit 0: `laserio: MIT  status=ported -> dispatchable`),
`dispatch-gate` exit 0 ("OURS on main: publish an Update, never an Add"),
`precheck-mod` exit 3 ("already ported" - continuation slice only), manifest
already at `7ec3f5b` (no recut), delivered 0.2.28 package re-measured
133,943 B / `c84796e6...`; jar re-measured 1,305,285 B / `03e8537d...` (211
classes, `CardOverclockSlot` and `OverclockerCard` present). Upstream: the jar's
`CardOverclockSlot` is a vanilla `Slot` subclass (`mayPlace` accepts only
`OverclockerCard`), so a drag over it is vanilla's quick-craft algorithm.
Pin surface (from the pin checkout and the SDK):

- **The mode is vanilla's `ClickType` id.** `MenuClickedEvent { uuid, window,
  slot, button, mode }` (`mod_api_generated.rs:11884-11890`); the hook doc:
  "the click's `mode` (`ClickType`'s id)". `QUICK_CRAFT` is **5**
  (`game/network/remote/mod.rs:1948`, `lan_crafting.rs:63`).
- **Every drag op reaches the mod for a native menu.** `lan/containers.rs`
  `prepare_click` pushes `NativeMenuEvent::Click { slot, button, mode }` for a
  native menu and resends it; `native_menus.rs:389-401` dispatches each to
  `menu_clicked` (this port backs no slots).
- **The button packs the phase (low bits) and the drag type (above).**
  `game/interface/inventory_input.rs:543-550`: start `mask(0)`, one `mask(1)`
  per crossed slot, end `mask(2)`. A drag over **one** slot is turned into a
  plain pickup click (`:538-541`).
- **The distribution.** `menu/click.rs:78-147` and `menu.rs:583-598`
  `quick_craft_count`: left drag `floor(carried / slots)`, right drag 1,
  creative fill `item_max`, each slot's new count `min(each + have, max)`; the
  cursor keeps the rest.
- **The pre-slice handling was the defect this slice gates**: the mode-5
  clicks fell into the plain-click path, so each phase-1 event applied as one
  click. Verdict: the drag is expressible; it is staged per open menu and the
  card menu's overclocker slot takes vanilla's share on the end click.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| quick-craft drag staged per menu; the card overclocker slot takes its share | **landed + proven in game** - DRAG: a 4-stack dragged across 301 and 302 placed 2; readout `every 10 ticks (2 overclocker(s))`, menu x2; pure `drag_stage`/`Drag::install` tests |
| a plain click with an empty cursor takes the whole slot stack (pickup) | **landed + proven in game** - DRAG: `after the pickup: carried x4, hand 0, menu ''`; pure `pickup_count` test |
| a share for a slot the drag never crossed, or a full slot | **landed, unit-tested** - `install` returns 0 |
| the node menu's overclocker slot drag staging | **not ported** - the share is dropped (recorded); the node slot keeps plain/shift/hotbar clicks |
| engine-backed item moves in the menus | **not ported** - the menus are control panels over saved settings (standing deviation); no click moves anything in a mod menu at this pin |
| `SELFTEST_DRAG` inversion (assert the unchanged readout) | **tested** - the final run failed there with the marker and `EXIT:1` |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` - short re-quote only, unchanged |

**Deviations recorded:** the drag's share is applied by the port on the end
click to the saved count (upstream's slot is backed by the card's real menu
handler); only the card menu's overclocker slot consumes a share, the node
menu's slot and the filter slots ignore it; a plain click now takes the whole
stack (vanilla pickup) where the earlier slices took one item.

**TDD:** red first, hosted. Red attempt 1 (`50857343959`, workflow_dispatch at
`b767b7b`) failed at **fmt** only, so it proved nothing about the tests'
compile. Red run **`50858891137`** on `test/github-actions-laserio` @
`4d5a062`: fmt `EXIT:0`, unit compile **`EXIT:101`** with **15 errors**, all in
the new test block (E0425 `pickup_count` x3, `drag_stage` x6; E0433 `Drag`
x6), the baseline suite intact in the bytes; e2e skipped by the `needs: ladder`
gate (`ports/_shared/evidence/github-actions-probes/laserio/run-50858891137/`).
Green: **85 unit tests passed** (83 baseline + 2 new: the whole-stack pickup,
the drag's share table and staging), fmt/clippy `EXIT:0`, 0 warnings.

Intermediate hosted runs, each recorded before the final one:
`50922900587` - fmt only (the import order and two over-long expressions in
the new code), fixed by hand. `50923601119` - the push-triggered run of the
prepared branch: ladder success, default e2e `PASS:` + `EXIT:0` with the DRAG
phase green (the drag really installs 2), package built and deployed; its
inverted leg was the generic `SELFTEST=1` (a push run carries no
`selftest_name` input) and it failed at phase A without the family marker, so
it is not the slice's inversion. The accepted run was dispatched by hand:
`gh workflow run test-pipeline.yml --ref test/github-actions-laserio -f
selftest_name=drag -f runner_label=ubuntu-24.04` (the dispatch helper resolved
a stale run id twice).

**Harness fix this slice:** the DRAG phase rebuilds the 241 rig, but a
`setblock` of the same block state keeps its block entity
(`place_state` returns early when `previous == state`), so the previous
phase's four overclockers were still saved; the phase now resets the count
(`/laserio overclock 241 100 0 west 0`) before asserting the slot starts
empty.

**Hosted proof (Tier G primary):** `gh-slice.sh route laserio --kind full`
decided `ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04`
(`ROUTE_RATIONALE=GH queued: active 26 >= limit 20; Cloudflare ineligible
(platform boundary: cannot run cargo ladder/Minecraft e2e); Sengi unavailable
(credits-exhausted); Groundbox unavailable (quota-exhausted); CircleCI token
invalid/suspended`). Run **`50926766993` success** on
`test/github-actions-laserio` @ `0e92f55`: `JOBS ladder=success e2e=success`,
fmt/unit/clippy `EXIT:0`, package build x2 byte-identical, `check`/`fits`
`EXIT:0`, full e2e `PASS:` + `EXIT:0`, inverted `SELFTEST_DRAG` leg
`FAIL: SELFTEST_DRAG: the readout is 'Laser Node at 241,100,0: west extract
channel 0, 1 item(s) every 10 ticks (2 overclocker(s))' after the drag (parsed 2
overclocker(s)), so the drag check is alive (selftest: must fail)` + `EXIT:1`.
Phase DRAG quoted from the mirrored human log:

```
  drag points: (159, 71) -> (177, 71)
  after the pickup: carried x4, hand 0, menu ''
  after the left drag over 301 and 302: Laser Node at 241,100,0: west extract channel 0, 1 item(s) every 10 ticks (2 overclocker(s)), menu x2, 302 ''
```

Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-50926766993/`.

Visual: screenshots read-open 9 frame(s), sha256 80aa99c739be4517274298a2b2618d58c677170a663682b7df9f80274ca5a408, 07482e6b46532fed20f76bf795d1506ab886164bd3780a1706c11ca8e295b854, 4886c20d1ba789f354b8eddb7c53798bc39c1ba40fcbf40600d24edf6ba95b8a, 19ae559aac47ad247d3de8de627b7f77cc2fce22bbb505f8967869125bd96618, 835c1d5e04546b29b087093f8da2777fe8f7e97c041a39ae15d8027a19d0fda4, 8e6fbd84128f8293fcdd2b6f3d1919ea01bd6593ee650caf039c71c63f4fb671, 7522b14ad1bff3a8991d1c6a2976e7caf028514a6456d413dedf00a83c2d0d43, 320320de88779d2a116451032060aef6d288d7ecd39646ab7bf2cae08eda4c28, f18e4149b717d502149a60c1a2743c97019bb5b0a07c3fa21ae7294ba72d652b, verdict recorded, PNGs deleted

The nine frames were read-open against the parsed assertions: the card menu
with the overclocker slot x2 and the cursor's remaining 2 drawn over slot 302
(not a slot item - ctl reads 302 ''), the card GUI, the 3-overclocker 5-tick
readout, the red beam, the pending-selection green rim, the link rig and its
network, the card-overclocker menu, the node menu with its drawn tabs and
buttons, and the 4-overclocker ceiling readout. No frame contradicts an
assertion; the readouts are chat text, so the claims stay the parsed `ctl`
assertions. Verdicts in
`ports/_shared/evidence/laserio/shots-50926766993/VERDICT.txt`, PNGs deleted
locally, hashes kept in `shots-manifest.txt`.

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; manual gh workflow run -f selftest_name=drag -f runner_label=ubuntu-24.04, run=50926766993); single backend: no other backend tried

**Package (hosted, deployed by `mirror`):** `laserio.hmod` **136,371 B**,
sha256 `466a7a0549df7b980ccc7cb86a90c49dc150ef1c364973babb595a714561c7cc`, two
in-runner builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`,
`FITS_EXIT=0` ("7ec3f5b  made for"), version inside 0.2.29,
`7ec3f5b46c.../e59da909...`, 80 entries, deployed at the port root
(`package-deployed.txt`); `verify-sdk-package.py laserio` 1/1.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

**Drag staging on the node menu's overclocker slot** - the row this slice
recorded `not ported` ("the node menu's overclocker slot has no drag staging
yet: its share is dropped"). Gate upstream first: `LaserNodeContainer`'s
ninth handler slot is a plain `Slot`, so vanilla's quick-craft applies to it
exactly as it did to the card menu's slot; the pin surface is the same
`MenuClickedEvent.mode` path plus `ItemPlace::MenuSlot`. In-game assertion: on
a node with two west extract cards, open `/laserio menu`, shift-click four
`laserio:overclocker_node` into slot 15, pick them up whole, drag the
four-stack across slot 15 and an empty side slot, and assert `/laserio info`
reads `west node overclockers 2` with the menu slot at x2 while both cards
moved in the window - with a `SELFTEST_NODEDRAG` inversion asserting the
unchanged readout, failing `EXIT:1` naming the parsed count. The energy row
stays `blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Node drag slice - the node menu's overclocker slot stages quick-craft drags (0.2.30, 2026-12-22)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

**Changelog 0.2.30:** the node menu's item-backed overclocker slot (menu slot
15, screen 315, upstream's ninth handler slot) now takes a quick-craft drag's
share on the end click: the pure `node_drag_install` asks `Drag::install` for
the slot's share (carried / crossed slots for a left drag, capped by the slot's
eight and by its room) and `finish_node_drag` moves exactly that from the
cursor into the saved side count in one transaction, then refreshes the menu.
A drag that never crossed the slot installs nothing. Before this slice the
share was dropped (recorded in the drag slice).

**Gate (first):** `licence-gate.py laserio` exit 0 (MIT, dispatchable);
`dispatch-gate.py laserio` exit 0 ("OURS on main: publish an Update, never an
Add"). Registry `main` head at the gate: `mods/laserio.toml` newest version
0.2.25; open PR **#3474** (`submit/laserio-0.2.26`, title `Update laserio
0.2.28`) carries 0.2.26-0.2.28, with 0.2.29 queued for a later append to it;
the tree's **0.2.30** is on neither. Delivered package at the gate: 0.2.29,
136,371 B, sha256 `466a7a05…c7cc`.

**TDD, hosted (red first):** red run **`50934346077`** at `2229ae8a`: fmt
`EXIT:0`, unit compile **`EXIT:101`** with four
`error[E0425]: cannot find function node_drag_install in this scope`, all in
the new test block (e2e skipped by the `needs: ladder` gate). Green: **86 unit
tests passed** (85 baseline + `a_drag_over_the_node_overclocker_slot_installs_its_share`),
fmt/clippy `EXIT:0`, 0 warnings.

**In-game (accepted run `50964987822` at `06d31936`, Sengi managed runner):**
the NODEDRAG phase on node 251 (two west extract cards, channels 0 and 1;
north insert 0, south insert 1) shift-clicks four `laserio:overclocker_node`
into slot 315, picks them up whole, drags the four-stack across 315 and the
empty east side slot 305, and asserts:

```
  after the pickup: carried x4, hand 0, menu ''
  after the left drag over 315 and 305: west node overclockers 2, menu x2, 305 ''
  drag installed window: north +4, south +4
```

Default e2e `PASS` + `EXIT:0`; the inverted `SELFTEST_NODEDRAG` leg:

```
FAIL: SELFTEST_NODEDRAG: the readout is 'west node overclockers 2' after the drag (parsed 2 overclocker(s)), so the node drag check is alive (selftest: must fail)
EXIT:1
```

**Harness fixes this slice (measured races and one ordering gap, not product
changes):**
- phase F's select->interact had no wait (the race `hold_wrench` documents);
  run `50937467205` failed there (`FAIL: expected /laserio info to say 'south
  insert channel 0'`). The phase now selects the resolved hotbar slot, waits
  four ticks and asserts the held item.
- LINK and NODEOVERCLOCK had the same unguarded select->interact; run
  `50940388165` failed at NODEOVERCLOCK (`FAIL: the right-click on the node at
  211,100,0 failed`). Both wait and assert the held item now.
- the NODEDRAG pickup kept the hand's stack (`after the pickup: carried x4,
  hand 4, menu 'laserio:overclocker_node'`, run `50951961186`): it now clears
  the hand after the shift-click, exactly as the proven DRAG phase does.

**Intermediate runs:** `50937467205` (`927490f`) phase F race; `50940388165`
(`0ebcc45`) NODEOVERCLOCK race; `50951961186` (`c60e220`) NODEDRAG pickup;
`50956058929` (`06d3193`) the whole default leg green including NODEDRAG,
failing only the generic `SELFTEST=1` leg (not the family inversion).

**Package (hosted, deployed by `mirror`):** `laserio.hmod` **136,798 B**,
sha256 `f969a6d31a3d70afc4af8a14546e4b0a496628f85ea77a3146524d061dcb2d5d`, two
in-runner builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`,
`FITS_EXIT=0`, version inside 0.2.30, `7ec3f5b46c…/e59da909…`, 80 entries,
deployed at the port root (`package-deployed.txt`).

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| quick-craft drag on the node menu's overclocker slot | **landed + proven in game** - NODEDRAG: 4 dragged over 315+305 installed 2 (`west node overclockers 2`, menu x2, 305 empty); pure `node_drag_install` tests (share 2, room cap 1 at 7 installed, 0 when full, 0 when not crossed) |
| both cards operating with 2 installed | **landed + proven in game** - NODEDRAG window: north +4, south +4 |
| `SELFTEST_NODEDRAG` inversion (assert the unchanged readout) | **tested** - the accepted run failed there with the marker and `EXIT:1` |
| drag on a slot the drag never crossed, or a full slot | **landed, unit-tested** - `node_drag_install` returns 0 |
| energy card | `blocked(no ENERGY-capable source/sink block in upstream jar)` - short re-quote only, unchanged |

**Deviations (unchanged unless named):** the drag's share is applied by the
port on the end click to the saved count (upstream's slot is backed by the
card's real menu handler); the node menu's slot now consumes its share like
the card menu's; filter slots ignore it; a plain click takes the whole stack
(vanilla pickup).

Visual: screenshots read-open 10 frame(s), sha256 799011a442898ac7af59253b0d698119f628b83f1c1e18cc92fee25236a100b3, 798ae5df324927eb4a39403e892a11560652a9540d954048326f7d44230c39cc, 2074a3c075fb21d463c019dc434025f0d4f85f28bd0134668b1437e420aa1793, 1cad0bcb058181517ddf4a423875fe67abe8f98b8bca3bdec7ec381c28dd0bb0, 723a648c3a512626307c5f00935fa1642ebcc57edbadcad2883e3e5b5e02a52a, f4e78168a841add8bb77ae62ca4734c846399b0ec350c9f06f042d84ac7062ea, 855cf9da0958802b89e0e6dbf008863b4ca263ea5e51513b07c584fef7178aac, 0400e76d262648abaa91a73c76fc05906f6dd88f61deefc64b03de9df6df1716, 13867822a47a7a65dcd33f004dde25f332396f147753377991093dad620eb7de, 16389ea905292de0575c7d56b5d9afeeea7c170936fd36d28a3e99f9eb4bb4c9, verdict recorded, PNGs deleted

CI: backend=sengi (ROUTE_DECISION backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404; run=50964987822); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

**Mod/tag filter in-game legs (and deny mode).** The drag slice's coverage
row records "filters basic/mod/tag ... mod/tag: unit-tested, glue wired, no
dedicated in-game leg yet". Gate upstream first: the jar's
`BasicFilter`/`TagFilter`/`ModFilter` matching and the port's `ItemFilter`
glue; then prove on the existing filter rig with the harness commands
`/laserio filter <pos> <side> <mod|tag> <namespace> <path>` and
`/laserio deny <pos> <side> on|off`: an extract card with a `mod:minecraft`
filter facing a chest holding dirt and stone moves only vanilla-namespace
stacks while a carried different-namespace control stack stays; a `tag:c:stone`
filter moves stone only; deny mode inverts both. In-game assertion: `/laserio
info` names the filter and the target chest counts prove the match, with
`SELFTEST_FILTERMODE` asserting the unchanged counts and `EXIT:1` naming them.
The energy rows stay
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Node drag top-up - re-gate pass at 7ec3f5b (0.2.30 stands, evidence only)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110. Respawned
top-up pass over the 0.2.30 node-drag slice: re-run the pin-gated surface checks
at `7ec3f5b` and record them; no product change expected and none made (the
delivered package, its manifest and `src/` are untouched).

**Gate (fresh, this pass):** `licence-gate.py laserio` exit 0 (`laserio: MIT
status=ported -> dispatchable`); `dispatch-gate.py laserio` exit 0 (`registry ->
OURS on main (status=ported): publish an Update, never an Add`);
`precheck-mod.py laserio` exit 3 = the expected owned-entry continuation answer
(jar licence MIT, already ported, port directory exists). Registry `main` head
`46b588ca…` at the gate read, and `mods/laserio.toml` carries **0.2.30**
(published 2026-12-22, sha256 `f969a6d3…d2d5d`, owners `["AdLf0208"]`) = the
delivered package; **no open PR** for the id (`gh pr list … --search laserio` ->
`[]`). Pin checkout HEAD `7ec3f5b46c…` (clean). Manifest and Cargo
`version = "0.2.30"`; delivered `laserio.hmod` 136,798 B, sha256
`f969a6d31a3d70afc4af8a14546e4b0a496628f85ea77a3146524d061dcb2d5d`.
Evidence: `ports/_shared/evidence/laserio-regate-7ec3f5b/` (`gate.log`,
`precheck.log`, `registry-main.toml`, `registry-main-head.sha`,
`registry-pr.json`, `pin-head.log`, `manifest.log`, `package-sha256.log`).

**Pin surface re-check at `7ec3f5b`** (script `run-grep.sh`, log
`grep-surface.log`; api-source `ports/_shared/sdk/7ec3f5b/crates/`, surface.json
sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463`; the
pin did not move since the 0.2.30 slice ran at it):

| Family | Terms (api-source file hits) | Verdict |
|---|---|---|
| node-menu quick-craft drag | `MenuClickedEvent` 3, `MenuClick` 11, `ItemPlace` 36, `MenuSlot` 20, `MenuRef` 17, `MenuReplace` 9, `MouseButton` 15 | present |
| menu close | `MenuClosedEvent` 3 | present |
| block-entity part, ticks, saved data | `BlockEntityPart` 24, `BlockEntityTickEvent` 4, `BlockEntityTicksEvent` 3, `replace_data` 4, `block_entity_data` 15 | present |
| signals / redstone | `BlockSignalEvent` 4, `IsSignalSourceEvent` 3, `block_signal` 7, `is_signal_source` 6 | present |
| commands | `RegisterCommandsEvent` 5, `RunModCommandEvent` 2, `CommandInvocation` 8, `CommandArgumentValue` 6 | present |
| block interaction / level tick | `RightClickBlockEvent` 3, `LevelTickPostEvent` 4 | present |
| client render and screens | `SubmitCustomGeometryEvent` 4, `VisualsEvent` 2, `ScreenRenderPostEvent` 2, `ClientTickPostEvent` 4, `WorldDrawContext` 12, `WorldLine` 6, `BlockRim` 5, `ParticleKey` 15, `ParticleOptions` 22 | present |
| world and inventory access | `LevelRef` 62, `LevelHost` 23, `ResourceHandler` 26, `ITEMS` 34, `Capability` 51, `HostTransaction` 15 | present |
| cross-level passage | `PassageCrossRefusal` 8, `FarLevel` 2 | present as a refusal variant - the family stays `blocked(level_in_place)` |

Positive control `mod_api` 375 files (exit 0); negative control
`zzz_no_such_symbol_zzz` 0 files (exit 1). surface.json carries all 13 hook ids
the port implements (`menu_clicked` 6, `menu_closed` 3, `register_commands` 2,
`run_mod_command` 4, `right_click_block` 6, `level_tick_post` 2,
`block_signal` 8, `is_signal_source` 4, `client_tick_post` 1,
`screen_render_post` 3, `submit_custom_geometry` 3, `visuals` 3,
`container_mouse_input_pre` 5 occurrences) and every named type (e.g.
`MenuClickedEvent` 14, `ItemPlace` 107, `BlockEntityPart` 111,
`PassageCrossRefusal` 31). No family the port names is absent; no blocked
family is newly unblocked.

**Harness pre-edit check (owner screenshot ruling):** `tools/e2e.sh` launches
`--offscreen` (line 477), defines `SHOT_DIR` (lines 1479, 1843, 2124, 2211,
2597, 2722, …) and captures with `ctl screenshot` (10 calls), so there was
nothing to add; this pass made no port edit (`harness-shot-check.log`).

**No hosted run was dispatched:** no product bytes changed and the pin did not
move, so a byte-identical rerun would only queue (the route dry-run at re-gate
time chose `ROUTE_BACKEND=github` with GitHub at 19/20 active jobs; Sengi 8/8,
Groundbox quota-exhausted, Circle token invalid; `route.log`). The delivered
package's hosted proof at this exact pin is run **50964987822**
(`test-pipeline nodedrag sengi-basic-4-ubuntu-2404`, completed/success
2026-12-22T03:39:11Z-04:01:36Z, head `06d31936`; newest run on
`test/github-actions-laserio`, nothing in flight; `gh-run-list.log`,
`run-50964987822.json`): ladder green (86 tests, fmt/clippy `EXIT:0`, 0
warnings), package x2 byte-identical, `CHECK_EXIT=0`, `FITS_EXIT=0`, e2e
`PASS` + `EXIT:0`, inverted `SELFTEST_NODEDRAG` `FAIL` + `EXIT:1`.

**Jar census re-derived** (`jar-census.log`): `laserio-1.9.11.jar` sha256
`03e8537d…4df`, 634 files; the node-menu classes are present
(`LaserNodeContainer.class`, `LaserNodeItemHandler.class` both,
`OverclockerNode.class`).

**Package unchanged:** `laserio.hmod` 0.2.30, 136,798 B, sha256
`f969a6d31a3d70afc4af8a14546e4b0a496628f85ea77a3146524d061dcb2d5d`; the
registry `main` record carries the same digest; `verify-sdk-package.py laserio`
green.

Visual: headless (no in-game leg ran: evidence-only re-gate at `7ec3f5b`, no product bytes changed), no frames, no visual claim

CI: backend=sengi (ROUTE_DECISION backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404; run=50964987822 is the delivered package's hosted proof at this pin; this evidence-only pass dispatched no new run because no product bytes changed and the pin did not move); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

**Mod/tag filter in-game legs (and deny mode).** The drag slice's coverage
row records "filters basic/mod/tag (extract side) ... mod/tag: unit-tested,
glue wired, no dedicated in-game leg yet". It fits the machines tier (existing
filter glue + node rig). Gate upstream first (the jar's
`BasicFilter`/`TagFilter`/`ModFilter` matching and the port's `ItemFilter`
glue), then prove on the filter rig with `/laserio filter <pos> <side> mod
minecraft <path>`, `/laserio filter <pos> <side> tag c stone` and `/laserio
deny <pos> <side> on|off`: exact `ctl` assertion - after `ctl container <src>
... stone 20` and a 20-tick window, `ctl container <target>` reads stone 0
with a `mod:minecraft` filter over a dirt-only source, stone 20 with
`tag:c:stone`, and stone 0 again after `/laserio deny ... on`; a
`SELFTEST_FILTERMODE` run asserts the unchanged counts and fails `EXIT:1`
naming them. The energy rows stay
`blocked(no ENERGY-capable source/sink block in upstream jar)`. This re-gate
changes nothing in that queue: re-gate again only when the campaign pin moves
(a new pin's surface delta is the trigger); otherwise the 0.2.30 package and
its run 50964987822 stand.

## Filter-mode slice - mod/tag in-game legs and deny on the tag (0.2.31, 2026-12-22)

Campaign pin **Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`** + mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110.

**Changelog 0.2.31:** the package declares the `c:stone` convention tag
(`minecraft:stone`) under `data/c/tags/item/stone.json`. 26.3 ships no `c:`
tags at all, so a tag filter naming `c:stone` matched nothing; with the tag
declared, `tag:c:stone` matches stone in game (the same pattern as the ten
`c:` tags the recipes already need). The FM in-game phase proves the three
extract-side filter modes end to end: `mod:minecraft` moves the vanilla dirt
and leaves a `laserio:`-namespace control stack, `tag:c:stone` moves only the
tag's stone, and deny mode refuses the tag's stone while letting the
non-member control stack through; a `SELFTEST_FILTERMODE` inversion clears
deny while asserting the denied stone stayed out, so the run must fail naming
the counts. Registry `main` head at the gate read is `0f06ee8b…` and its
newest `laserio` record is 0.2.30 (the delivered package), with no open PR for
the id - so 0.2.31 was unused (verified again at packaging).

**Gate (first, logged in `ports/_shared/evidence/laserio-filtermode-gate/`):**
the notes tail `## Next slice` quoted verbatim in the brief. Licence MIT rank 0
(`licence-gate` exit 0), dispatch-gate exit 0 ("OURS on main: publish an
Update, never an Add"), `precheck-mod` exit 3 = the expected owned-entry
continuation answer. Delivered package at the gate: 0.2.30, 136,798 B, sha256
`f969a6d3…d2d5d`. Upstream cites (recorded by the filters slice; the jar is
compiled, the clone was deleted after reading): `BaseCardCache.java:216` no
filter accepts any; `:219-225` FilterMod creator-mod-id equality; `:226-234`
FilterTag tag intersection; `:240-248` match -> `isAllowList` else its
negation; `BaseFilter.java:74-75` `FILTER_ALLOW` default true;
`LaserNodeBE.java:962` the extract scan skips stacks failing the predicate.
Jar census re-derived: `filters/{BaseFilter,FilterBasic,FilterMod,FilterTag,
FilterNBT,FilterCount}.class`, `LaserNodeBE.class`, `BaseCardCache.class`
present. Pin surface: `Tags::key`/`Tags::is_in_tag`
(`horizon-mod-vocab/src/world/tags.rs:20-52`, wire id 1464) plus the item-id
read the mod filter compares - both already routed by `item_in_tag` /
`stack_accepted` in `src/laser.rs`. Nothing blocked.

**Harness pre-edit check:** `tools/e2e.sh` already launches `--offscreen`,
defines `SHOT_DIR` and captures with `ctl screenshot`; this slice added the FM
phase's own capture (`$SHOT_DIR/laserio-filtermode.png`) after its assertions,
so the in-game leg carries a frame for the new family.

**TDD (hosted, red first):** red run **`51025020213`** at `3854633` (push,
ubuntu-24.04): ladder success (86 unit tests, fmt/clippy `EXIT:0`, 0
warnings), e2e failure exactly at the new assertion:
`FAIL: the tag filter did not move the tag's stone: target stone 0` +
`EXIT:1`, while the mod-filter half had already passed in the same leg
(`after mod:minecraft: target dirt 20, target stone 0, target chips 0, source
chips 8`). Green: **`51033238227`** at `68de78a` (push twin) ran the default
leg green with the FM phase and captured its frame; its inverted leg ran the
**generic** `SELFTEST=1` (phase A) because the push twin was reused, not the
family inversion - recorded honestly, not counted as this family's inversion.
The family inversion is the accepted run below.

**Hosted proof (Tier G primary):** ROUTE_DECISION from the mirrored
`route-decision.txt`: `ROUTE_DECISION backend=sengi kind=full
run=51038539693 runner_label=sengi-basic-4-ubuntu-2404`
(`ROUTE_RATIONALE=availability-aware least-utilization ... selected sengi via
lowest active/max 5/8 among eligible`). Run **`51038539693` success** on
`test/github-actions-laserio` @ `68de78a` (workflow_dispatch with
`selftest_name=filtermode`): fmt/clippy/unit `EXIT:0` (86 tests), package
build `EXIT:0`, default e2e `PASS` + `EXIT:0`, inverted `SELFTEST_FILTERMODE`
`FAIL` + `EXIT:1`. FM quoted from the mirrored human log:

```
  source before: dirt 20, stone 0, chips 8
  after mod:minecraft: target dirt 20, target stone 0, target chips 0, source chips 8
  after tag:c:stone: target stone 20, target dirt 20, target chips 0, source chips 8
  after deny on: target stone 0, target chips 8, source stone 20
```

with the readouts `west filter mod:minecraft`, `west filter tag:c:stone` and
`west filter tag:c:stone deny`. The inversion in the same run:

```
FAIL: SELFTEST_FILTERMODE: with deny cleared the tag filter moved 8 stone (source stone 12, target chips 8), so the deny-mode check is alive (selftest: must fail)
EXIT:1
```

**Package (hosted, deployed by `mirror`):** `laserio.hmod` **136,974 B**,
sha256 `b830b7eb60e05bbea6ab4432ec45f5963002226fdaa673b07e565546053c313c`,
two in-runner builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`,
`FITS_EXIT=0`, version inside 0.2.31, `7ec3f5b46c…/e59da909…`, 81 entries,
deployed at the port root (`package-deployed.txt`).

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| mod filter (namespace) | **proven in game** - FM: `mod:minecraft` moved the dirt and left the 8 `laserio:logic_chip` control stack (target chips 0) |
| tag filter (membership) | **proven in game** - FM: `tag:c:stone` moved exactly the 20 primed stone, the chips stayed; the `c:stone` tag is declared by this package |
| deny mode (inversion) | **proven in game** - FM: deny on the tag refused the stone (target 0, source keeps 20) and passed the non-member chips (8); `SELFTEST_FILTERMODE` inversion failed as required |
| basic filter | **tested** - phase I (unchanged) |
| allow/deny inversion for basic filters | **tested** - phase X (unchanged) |
| multi-entry lists | **tested** - phase Z (unchanged) |

**Coverage row updated:** filters basic/mod/tag (extract side) is now
`tested` for all three kinds - basic I/I2, mod+tag FM - and deny is covered by
X (basic) and FM (tag), each with its inversion.

Visual: screenshots read-open 11 frame(s), sha256 81171024752d55a5274edca0bc8629a715c7c3f73c0c5f474e2e61bab86dd3a6, 19e738de7ab00eb608bb0c4da3368928d804f21700bd1e8f422eeac5c4289b16, 0645db3c9ae25d43f4c27198ac095e8c453a0047adbf61efdc2b42acb6b97307, 01d2291f75755223865d2f6d76345ac1396dc6598ec204bb4cfed62329c24f4d, 734857e796bc7dcb341044c844fa5f7934e9186e820b8bf45cf27c7f4f1e6fd8, cb821dfa8dc370360b3fc22287cc032424142d852be95be2603ea0b51ddd3d85, 384367ddaf76e8c1ec74c5f854f012585fb68a8ec1dd42bc77426706dfdaf02d, e2df2c60fb4715f42a64f5e70b18f94ca6b67d9e64bc1b7961ea7e0b6e311c90, 7b52e403b0b520240b69934601f82c49aa1a26c05dda2c4007e9a577bcd3008b, dde9d05a44e2f14ecb59be3221e9ce187c31d511bb772c4ff6c067989fe18b7f, 18fed2949468279c3948188f1e4cc58ab61de9fd1fb358743ea347d6b584f193, verdict recorded, PNGs deleted

CI: backend=sengi (ROUTE_DECISION backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404; run=51038539693); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

## Insert-filter modes slice - mod/tag/deny acceptance legs and the c666da0 re-cut (0.2.32, 2026-12-23)

Campaign pin **Horizon `c666da0ce8ba97d5542e9d321d40f9df10455e29`** + mixins
`4b21053b491513f3991272cca1898e39889de06c`, launcher 0.2.114, game 26.3. Port
`laserio`, class **content**, tier **machines**, licence MIT rank 0, status `ported`.

**Changelog 0.2.32:** the port is re-cut at `c666da0` (required for every native
package; `repin-port.sh laserio --apply` moved `[native] horizon`/`mixins` and
staged `.horizon/sdk` from `ports/_shared/sdk/c666da0/`) and adds the insert-side
filter-mode in-game legs: the IFM phase proves the INSERT card's own filter
judges what may enter its target (upstream's inserter acceptance) for
`mod:minecraft`, `tag:c:stone` and deny on that tag, with a
`SELFTEST_INSERTFILTERMODE` inversion. The re-cut also surfaced a real
pin-surface break in the connector link path (below), fixed here. Registry
`main` newest `laserio` record is 0.2.31 (sha256 `b830b7eb…c313c`, owners
`["AdLf0208"]`), no open PR for the id, so 0.2.32 was unused (re-read before
packaging).

**Gate (first, logged from the dispatch gate):** `licence-gate.py laserio`
exit 0 (`laserio: MIT  status=ported -> dispatchable`); `dispatch-gate.py
laserio` exit 0 (`registry -> OURS on main (status=ported): publish an Update,
never an Add`); `precheck-mod.py laserio` exit 3 = the expected owned-entry
continuation answer. Delivered package at the gate: 0.2.31, 136,974 B, sha256
`b830b7eb60e05bbea6ab4432ec45f5963002226fdaa673b07e565546053c313c`.

**Pin surface (c666da0) and the link-path fixes.** The core cards, menus,
commands and filters compile unchanged against the new surface (ladder green,
below). The connector cross-level link broke, three times in a row, each at the
next far-level read:

| Run | Failure | Fix |
|---|---|---|
| 51342012624 | `out of reach ... (max 8 blocks, one level)` when pairing End 59,100,10 with Nether 2,100,2 | `Pending` now stores `Selected { at, advanced }`: the advanced kind is read at selection (in place), never re-read from another level |
| 51348811630 | far readout `unlinked` after pairing: the deferred far-side write was dropped after one refused attempt | `drain_deferred` keeps an owed write until it lands (retried on the far level's next tick, when its chunk is loaded) |
| 51355414712 | `the network does not list the far-level member`: the walk needs the far block | `network_of`/`partner_joins`: a partner in another level joins from the saved link when the far site is unreadable, still refused when a readable block there is not a laser |

The `Paired` action no longer reads the far level either; a cross-level pair
writes the near side now and defers the far side (same-level keeps the
already-linked guard). This is the campaign's recorded `blocked(level_in_place)`
transfer gap read from the other side: the far end cannot be read from another
level, so the link decision uses saved data. The harness also gained
`interact_retry` (a bounded retry of the plain `ctl interact` sites and inside
`click_until`) after the measured right-click race recurred at phase F in
run 51352667749.

**Harness pre-edit check:** `tools/e2e.sh` already launches `--offscreen`,
defines `SHOT_DIR` and captures with `ctl screenshot`; this slice added the IFM
phase's own capture (`$SHOT_DIR/laserio-insertfiltermode.png`) after its
assertions (12 calls now).

**TDD (hosted, red first).** The family rule was already unit-tested by the
filters slice; this slice pins the insert-side composition with a new runtime
test, `an_insert_side_filter_judges_by_the_same_predicate` (tag allow, tag deny,
mod on the same predicate the inserter uses) - 87 unit tests on the ladder. The
IFM phase ran green on its first hosted execution (the default leg of
51342012624, which failed later at ADVLINK), so the *red* evidence of this slice
is the pinned link path: each failure above is a real red at `c666da0`, fixed
minimally and re-run. Red/green chain: 51342012624 (link reach) -> 51348811630
(far readout) -> 51355414712 (network listing) -> 51360183019 (default leg fully
green; the push run's generic `SELFTEST=1` leg is rejected by the template marker,
recorded as expected, not this family's inversion) -> accepted run below.

**Hosted proof (Tier G primary):** GitHub Actions `ubuntu-24.04`, run
**`51364494871` success** on `test/github-actions-laserio` @ `7ab0ccf`
(`workflow_dispatch` with `selftest_name=insertfiltermode`, dispatched by hand
with `gh workflow run`: the github dispatch path reuses the push twin for the
same sha and sengi admission refused at active 4/8 queued 4/4). Its first
attempt failed at the phase-F right-click flake; the same run re-ran with
`gh run rerun --failed` and passed. Ladder: fmt/clippy `EXIT:0`, 87 tests, 0
warnings; package x2 byte-identical, `CHECK_EXIT=0`, `FITS_EXIT=0`; default e2e
`PASS` + `EXIT:0`; inverted `SELFTEST_INSERTFILTERMODE` `FAIL` + `EXIT:1`. IFM
lines from the default leg:

```
  after insert mod:minecraft: target dirt 20, target chips 0, source chips 8
  after insert tag:c:stone: target stone 20, target dirt 0, target chips 0, source dirt 20, source chips 8
  after insert deny on, non-member: target chips 8, target stone 0
  after insert deny on, member: target stone 0, source stone 20
```

with the readouts `east filter mod:minecraft`, `east filter tag:c:stone` and
`east filter tag:c:stone deny`. The inversion in the same run:

```
FAIL: SELFTEST_INSERTFILTERMODE: with deny cleared the insert tag filter moved 8 stone (source stone 12), so the insert deny-mode check is alive (selftest: must fail)
EXIT:1
```

**Package (hosted, deployed by `gh-slice.sh mirror`):** `laserio.hmod`
**138,339 B**, sha256
`771ddc86815bef34c11477b0bcf31efa1283b26e6cedc4cb1b7cd2472b20edda`, two
in-runner builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`,
`FITS_EXIT=0`, version inside 0.2.32, SDK pin
`c666da0ce8ba97d5542e9d321d40f9df10455e29/4b21053b491513f3991272cca1898e39889de06c`,
81 entries, deployed at the port root (`package-deployed.txt`).

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| insert mod filter acceptance | **proven in game** - IFM leg 1: dirt 20 admitted, the laserio-namespace chips refused (source chips 8) |
| insert tag filter acceptance | **proven in game** - IFM leg 2: exactly the tag's stone 20 admitted, dirt and chips stay in the source |
| insert deny mode | **proven in game** - IFM legs 3/3b: a non-member chip stack passes (8) while the tag's stone is refused (target 0, source 20); `SELFTEST_INSERTFILTERMODE` fails naming the 8 moved stone |
| extract-side filters (basic/mod/tag/deny) | **tested** - I/I2, FM, X (unchanged) |
| cross-level advanced link | **re-gated at c666da0** - pairing writes both sides (near now, far on its level's tick) and the far member lists from the saved link; transfer across levels stays `blocked(level_in_place)` |
| energy/fluid/chemical cards | `blocked(no ENERGY-capable source/sink block in upstream jar)` - unchanged |

**Coverage row updated:** insert-side filter acceptance is now `tested` for
mod/tag/deny (IFM) as well as basic (J), with its inversion.

Visual: screenshots read-open 12 frame(s), sha256 ad8e7b89ebe000ce020753441c51401bd54583709ca80a3a9e3ee25b2561ad34, f1003921c3e9683a76de3161b13cc768665d5b994ee795ed24849d8b02cfa81b, fa84d865c94a0faeee306a3a2e4dd8360a28805f81a1d567cbb9f8016e37f8b4, b290beda4249f2cfb2de7a4811226eddcc44204d40c1bdcde1c8a2a9e94ea9ab, 4f7b94c90f33bd8d09fcfd4c7cec0eea4b7314b1d25ac6ec4f59473c354878d6, ba9c4367844d13c1179c54b6b49d2fb5c671bf8d183d361cac8fd79fdd67a7da, 76ba4396777f27de655ddaf1dec43d5ab542743022daab0fe1acf909a020bd8c, f00d44bbb6b5e07c8341aec5ae5edbceb1fabe8086eeeb7a5446ba68f9e20db9, d00212dead917aa59f1a9147a0c426aba35df550b34ea70b172bac9e2488e62e, 93c6feda8f3e6e794261f8aec1c3f72be3f7feb6f4f819fe42b71bcd64a5b404, d120566998635368e5aeb7def365824e8fb2cfeb47a2c357f9ee4ca7b200960a, 91dc1af027a62e9d8e38b0a189330d8d1e05d5ad6584aef30cc650ecd6383709, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; manual gh workflow run because the github dispatch path reuses the push twin for the same sha and sengi admission refused at active 4/8 queued 4/4); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Insert filter-list + NBT slice - the east INSERT card's Z and K legs (0.2.32 stands, evidence only, 2026-12-23)

Campaign pin **Horizon `c666da0ce8ba97d5542e9d321d40f9df10455e29`** + mixins
`4b21053b491513f3991272cca1898e39889de06c`, launcher 0.2.114, game 26.3. Port
`laserio`, class **content**, tier **machines**, licence MIT rank 0, status `ported`.

**No version bump (evidence-only).** The predicates this slice proves already
shipped in 0.2.32: `SideFilter::with_rules`, the per-entry union in
`SideFilter::accepts_stack`, `ItemFilter::Nbt`, and the inserter acceptance
(`stack_accepted`) in `run_card`'s destination closure. This slice adds the
missing in-game legs - the east INSERT card's multi-entry (Z) list and NBT (K)
acceptance - plus the `SELFTEST_INSERTFILTERLIST` inversion. No packed file
changed, so the package stays exactly the delivered 0.2.32: `laserio.hmod`
**138,339 B**, sha256
`771ddc86815bef34c11477b0bcf31efa1283b26e6cedc4cb1b7cd2472b20edda`; registry
`main` carries the same record. Per the evidence-only ruling no new version
record is made.

**Gap line (quoted from the brief):** "insert side has basic (J) and
mod/tag/deny (IFM) only, though SideFilter::with_rules and ItemFilter::Nbt are
landed."

**Gate (first):** `licence-gate.py laserio` exit 0 (`laserio: MIT  status=ported
-> dispatchable`); `dispatch-gate.py laserio` exit 0 (`registry -> OURS on main
(status=ported): publish an Update, never an Add`); `precheck-mod.py laserio`
exit 3 = the expected owned-entry continuation answer; no open PR for the id;
manifest already at `c666da0` (no re-cut needed).

**Harness pre-edit check:** `tools/e2e.sh` already launches `--offscreen`,
defines `SHOT_DIR` and captures with `ctl screenshot`; this slice added the IFZ
phase's own capture (`$SHOT_DIR/laserio-insertfilterlist.png`), 13 calls now.

**TDD (hosted).** The package is frozen, so no unit test was added: the new test
is the IFZ in-game phase, written first and run hosted. Its first execution was
the default leg of run `51392749819` and it passed on the first try (lines
below) - the predicates were already landed, so there was no honest unit-level
red to observe. That same run is the recorded red of the acceptance chain: the
`gh-slice.sh dispatch` path resolved to the push twin, which ran the **generic**
`SELFTEST=1` whose FAIL line lacks the family marker, and the template rejected
it after three attempts (`the SELFTEST=1 inversion never ran in 3 attempts`) -
exactly the known dispatch-path issue the 0.2.32 record already documents. The
corrected manual `gh workflow run -f selftest_name=insertfilterlist` produced
the accepted run `51399881251`, whose inverted leg failed as required.

**Hosted proof (Tier G primary):** ROUTE_DECISION from the mirrored
`route-decision.txt`: `ROUTE_DECISION backend=github kind=full
runner_label=ubuntu-24.04` (`ROUTE_RATIONALE=GH queued: no eligible provider
(github at capacity (active 34/20); sengi unavailable (circuit-open:
queue-stalled ...); groundbox unavailable (probe-failed); circle unavailable
(token invalid/suspended); cloudflare ineligible (platform boundary ...))`).
Run **`51399881251` success** on `test/github-actions-laserio` @ `2dc08bc`:
fmt/clippy `EXIT:0`, **87 unit tests**, 0 warnings; package build `EXIT:0` twice
with `BUILD_CMP=identical`, `CHECK_EXIT=0`, `FITS_EXIT=0`,
`SDK_PIN=c666da0ce8ba97d5542e9d321d40f9df10455e29`; default e2e `PASS` +
`EXIT:0`; `SHOT_GATE=PASS run=51399881251 mod=laserio frames=13`; inverted
`SELFTEST_INSERTFILTERLIST`:

```
FAIL: SELFTEST_INSERTFILTERLIST: the one-entry insert filter moved dirt 20, stone 0, chips 0 (source stone 20, source chips 8), so the insert filter-list union check is alive (selftest: must fail)
EXIT:1
```

IFZ lines from the default leg (mirrored `e2e-human.log`):

```
  after insert filterlist: target dirt 20, target stone 20, target chips 0, source stone 0, source chips 8
  prime component stack reply: {"chat":["Replaced 1 slot(s) at 186, 100, 0 with [marked]"],"ok":true}
  after insert nbt: target dirt 20, target stone 0, source stone 20, source dirt 0
```

with the readouts `east filter item:minecraft:dirt,item:minecraft:stone` and
`east filter nbt:minecraft:custom_name`. Logs mirrored under
`ports/_shared/evidence/github-actions-probes/laserio/run-51399881251/`; shot
hashes in `ports/_shared/evidence/laserio/shots-51399881251/` (manifest +
verdict, PNGs deleted).

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| insert-side multi-entry filter list (union) | **proven in game** - IFZ leg 1: dirt 20 and stone 20 admitted, the non-member chips refused (target chips 0, source chips 8) |
| insert-side NBT acceptance | **proven in game** - IFZ leg 2: the `custom_name`-carrying dirt admitted, plain stone refused (target stone 0, source stone 20) |
| `SELFTEST_INSERTFILTERLIST` inversion | **tested** - the accepted run failed there with the marker and `EXIT:1`, naming dirt 20 / stone 0 / chips 0 |
| extract-side filters (basic/mod/tag/NBT/deny) | **tested** - I/I2, K, FM, X (unchanged) |
| allow/deny inversion, multi-entry lists on the extract side | **tested** - X, Z (unchanged) |
| energy/fluid/chemical cards | `blocked(no ENERGY-capable source/sink block in upstream jar)` - unchanged |

**Coverage row updated:** insert-side filter acceptance is now `tested` for a
multi-entry list and an NBT component (IFZ) on top of basic (J) and
mod/tag/deny (IFM), each with its inversion.

Visual: screenshots read-open 13 frame(s), sha256 834cb1180bfb3de192cbdd016b1471ab50f8d14a9f9e3e0003d55ef1866f6686, 3702f3344c789ad2a6d970c6abfa43a2e2c9cb0cbe02e54115426d79aca764b9, fa84d865c94a0faeee306a3a2e4dd8360a28805f81a1d567cbb9f8016e37f8b4, e5b9776a4c69ed31900167f099c5739ecd530e493c7694181d420db0ce434708, 58479716fd6088898fa7d114eb7916404eaee522395dfb8140e552db7942b1a0, f2d8c9868e64d1b4e2cbb01e6d4f137389bfd2303cba6fd4d52ece92c8471430, d3e089273ecf2e9c89e7dd6ce2affddb6ba22c2744302b451b8408ed85daf419, b3d3a6c1bfee4b76710293f7fa13dbd0e76b7907aad633d1c521f561ded1e574, f9852dd940c204ae99ccd9ae57b6c636e201cead7c2ed33affe22703093826a3, d0d48a10d0318ba4e4197d52735abfdcab4925510d0a149c902fa29861a418bd, 04e3b3e8c7846aef6b2fc722e69c5fc8a9e51c13cce7bc70c8ece3c7fa786672, f6aad1d517a924a5eea8bb8e298161f49602e6644ef13c811d281119073a20d9, f01c3b2f35351e9e16451c4f78f66f7d8983c4db21ca1efc86fef914eec01599, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; run=51399881251 dispatched by hand with `gh workflow run -f selftest_name=insertfilterlist` after the helper's dispatch path resolved to the push twin running the generic SELFTEST=1, which the template marker rejects; the default leg was green in both runs); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

**The count-filter item spec (`FilterCount`).** The filters slice deferred it
("no count-filter item spec in the port (its count surfaces are the insert cap
and stock level)") and the sensor slice's count threshold is the port-owned
`CountFilter` int, not upstream's FilterCount stack. Gate upstream first
(`BaseCardCache.java:111-128` getFilterAmt, `:240-248` count compare) and the
pin's stack-count read (`ItemResource` count), then land `ItemFilter::Count`
with its saved spec and exact in-game assertion: on the IFM rig, prime the east
INSERT target with 18 dirt, give the insert card a count filter of 5 dirt and a
2-entry list `[count(dirt 5), item:stone]`, and assert `ctl container 188` reads
exactly dirt 5 (no more, source keeps 15) while stone still enters (the list's
second entry) - a `SELFTEST_INSERTFILTERCOUNT` run asserts the unchanged
pre-load 18 and fails `EXIT:1` naming it. The energy rows stay
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Count-filter item spec slice - the insert cap from a count entry (0.2.33, 2026-12-23)

Campaign pin **Horizon `c666da0ce8ba97d5542e9d321d40f9df10455e29`** + mixins
`4b21053b491513f3991272cca1898e39889de06c`, launcher 0.2.114, game 26.3. Port
`laserio`, class **content**, tier **machines**, licence MIT rank 0, status `ported`.

**Changelog 0.2.33:** a filter entry can now be a **count filter**
(`count:<item-id>:<n>`, e.g. `count:minecraft:dirt:5`, parsed from the same
list specs and saved beside the list in the node's data): it matches its item
like a basic entry and carries an amount, and an insert card caps that item at
the amount (upstream's `getFilterAmt` read by the inserter: only
`filterCount - alreadyInInv` may enter), while the rest of the list still
admits its own entries. Registry `main` newest `laserio` record is 0.2.32
(sha256 `771ddc86815bef34c11477b0bcf31efa1283b26e6cedc4cb1b7cd2472b20edda`,
owners `["AdLf0208"]`), no open PR for the id, so 0.2.33 was verified unused at
the bump and again at packaging.

**Gate (first):** `licence-gate.py laserio` exit 0 (`laserio: MIT  status=ported
-> dispatchable`); `dispatch-gate.py laserio` exit 0 (`registry -> OURS on main
(status=ported): publish an Update, never an Add`); `precheck-mod.py laserio`
exit 3 = the expected owned-entry continuation answer. Delivered package at the
gate: 0.2.32, 138,339 B, sha256 `771ddc86...`. Manifest already at
`c666da0`/`4b21053b` (no re-cut).

**Upstream cites** (fresh shallow clone of LaserIO 1.9.11 @ `4d278a63`,
deleted after recording): `BaseCardCache.java:111-128` `getFilterAmt` - a
non-count filter answers -1 (infinite), a count filter the matching filtered
stack's count (0 when none matches); `ItemHandlerUtil.java:170-179` a count
filter's inserter inserts only `filterCount - amtInInv`; `BaseCardCache.java:
240-248` basic/count compare item identity; `LaserNodeBE.java:967,:998,:1126,
:1372` read `getFilterAmt` on the extractor, inserter, stocker and sensor
paths. **Pin surface:** the stack count is `ResourceHandler::amount` (an
`ItemResource` is one item - its count is not on the resource); the landed
`SideFilter` route and the block entity's saved data carry the rest. Nothing
blocked for the landed subset.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| count filter spec (parse, save, identity accept) | **landed + proven in game** - IFCOUNT below; pure spec round-trip/reject and accept tests |
| insert cap from the matching count entry | **landed + proven in game** - IFCOUNT leg 1: target dirt exactly 5, source keeps 15, holds after 40 more ticks |
| the list's other entries still admit | **landed + proven in game** - IFCOUNT leg 2: stone 20 through the `item:minecraft:stone` entry beside the count entry |
| `SELFTEST_INSERTFILTERCOUNT` inversion | **tested** - the accepted run failed at it naming the unchanged pre-load 18 |
| extract-side keep-at-count rule (`LaserNodeBE.java:967`: remove only while the source holds more than the count) | **not ported** - next slice |
| stock level from the count entry (`LaserNodeBE.java:1372`) | **not ported** - the port's level is its own `/laserio stock` int |
| sensor threshold from a count entry (`LaserNodeBE.java:759-779`) | **not ported** - the sensor uses the port-owned `CountFilter` int |
| basic entry inside a count-filter card caps at its stack count (upstream) | **deviation** - the port's basic entries carry no amount; only a `Count` entry caps |
| energy/fluid/chemical cards | `blocked(no ENERGY-capable source/sink block in upstream jar)` - unchanged |

**Deviation recorded:** upstream's cap is the matched filter stack's count for
any entry of a count-filter card (a basic entry's stack is usually 1) and it
counts the moving stack by full `ItemStackKey` when compare-NBT is on; here only
a `Count` entry carries an amount and `already_holding` counts by item id (the
standing count-cap deviation). An explicit `/laserio cap` takes precedence over
the count entry's amount.

**TDD (hosted, red first).** Red: run `51411540739` on
`test/github-actions-laserio` failed the ladder's unit step `EXIT:101` with 8
errors (`no variant named Count found for enum runtime::ItemFilter` x3, `no
method named count_amt found for struct runtime::SideFilter` x5), fmt
`EXIT:0`, 87 baseline tests intact in the bytes; the e2e job was skipped by
`needs: ladder` (an earlier push `51410628781` failed fmt only and is not the
red). Green: **90 unit tests passed** (87 baseline + 3 new: count spec
round-trip/reject, count identity accept, count entry as the insert cap).

**Hosted proof (Tier G primary):** the push twin `51413375736` was ladder-green
(90 tests, package x2 identical, CHECK/FITS `EXIT:0`) and its default e2e
`PASS` + `EXIT:0`, but its inverted leg ran the generic `SELFTEST=1` (the
template rejects a FAIL line without the family marker), so it is not the
accepted run. Accepted run **`51427457991`** (dispatched by hand:
`gh workflow run test-pipeline.yml --ref test/github-actions-laserio -f
selftest_name=insertfiltercount` on the same branch head): ladder `EXIT:0`,
e2e `EXIT:0`, inverted leg `EXIT:1`. IFCOUNT lines from the default leg:

```
  after count 5: target dirt 5, source dirt 15
  after the second entry: target stone 20, target dirt 0
```

with the readouts `east filter count:minecraft:dirt:5` and
`east filter count:minecraft:dirt:5,item:minecraft:stone`. The inversion in
the same run:

```
FAIL: SELFTEST_INSERTFILTERCOUNT: target stayed at 18 dirt with count 5 below the pre-load 18 (source dirt 20), so the insert count-filter check is alive (selftest: must fail)
EXIT:1
```

**Package (hosted, deployed by `gh-slice.sh mirror`):** `laserio.hmod`
**139,245 B**, sha256
`ca48e1c188f9f5541c91655ce7da235935e83c8afee22ffe2b2f2f1f2f5091f9`, two
in-runner builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`,
`FITS_EXIT=0`, `SDK_PIN=c666da0ce8ba97d5542e9d321d40f9df10455e29`, version
inside 0.2.33.

Visual: screenshots read-open 14 frame(s), sha256 a874933a124b07037e19e7cf22a7791c05cfba936f9bd2ab5594e7dfd55e308d d22a1fc007b51742955b13876b4f21c68ba0e15183510e6571d3f6819a24793c fa84d865c94a0faeee306a3a2e4dd8360a28805f81a1d567cbb9f8016e37f8b4 363f30b789c846a2f70d7a54919439e27033925724be10a46767e4edb065d7d2 25cf1380f81cde0ab27eadc7451b75b55a61986aaa43d231ccd66cf241b2ecb8 7bdfdbacc07526df88e4d4dae40ce96172c184e54144984de4d7adf80958fb1e 61a643dada1ec6ff0355019972a85e06aa8b15a9d9ab296f6b5d83ba1eefacc5 6c1f38963e7533ae31093340f17d03744cfcb0cb28f912dc4cc5b3aac83f0b0e 0c50faf57c902411c75091dca83ad08feb94a75f74a9d2f823bdfb3b14314b73 d3da3f9f1c6cefe111a6b5f73520cf7f6553fb51eefccc3d1557cb5a179c492c 8696e6dc9c24fd738d9f1450df1c7d3bec7c6f3e6904436fceadab873fcb56d6 04e3b3e8c7846aef6b2fc722e69c5fc8a9e51c13cce7bc70c8ece3c7fa786672 dcddc4b5a03a75211db308dd6b93ddf8f6d145a9c3fbd8294294ce52604dd749 95a5b1c1396d23558cc1946e1dd150b980f0be3e509f5ca0fb9fc2d2d92dea73, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; run=51427457991 dispatched by hand with `gh workflow run -f selftest_name=insertfiltercount` after the push twin ran the generic SELFTEST=1 leg the template rejects); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

**The count filter's remaining readouts: the extract-side keep-at-count rule.**
Upstream `LaserNodeBE.java:967` (extractor) removes items only while the source
inventory holds **more than** the count entry's amount (`amtAllowedToRemove =
amtInInv - filterCount`, `min(extractStack.getCount(), amtAllowedToRemove)`),
the same keep rule the stocker reads at `:1372` and the sensor at `:759-779`.
Gate it against the landed `first_item`/`run_card` extract path and
`already_holding` (the pin's `ResourceHandler::amount`), then prove it on the
J rig: source 70 preloaded 20 dirt, extract card with `count:minecraft:dirt:5`:
the source keeps exactly 5 and the target receives 15 - asserted in both
chests - with a `SELFTEST_EXTRACTFILTERCOUNT` run that asserts the source
stayed at 20 and fails `EXIT:1` naming it. The stock level and sensor
threshold compositions follow the same entry; the energy rows stay
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Extract count-filter slice — the keep-at-count rule on the extract side, re-cut at ee172b7 (0.2.35, 2026-12-24)

Campaign pin **Horizon `ee172b7b26ebc080a62d0914363e5e3c4de68c84`** + mixins
`4b21053b491513f3991272cca1898e39889de06c`, launcher 0.2.123, game 26.4.1. Port
`laserio`, class **content**, tier **machines**, licence MIT rank 0, status `ported`.
The c666da0 → ee172b7 re-cut moved `horizon-mod.toml` 0.2.34 → **0.2.35**, `[native]`
game 26.3 → 26.4.1 and horizon c666da0 → ee172b7 (mixins unchanged), restaged
`.horizon/sdk/` (`build = ee172b7b26ebc080a62d0914363e5e3c4de68c84`), and synced
`Cargo.toml` 0.2.35; `tools/e2e.sh` CTL/RES defaults now name
`horizon-ee172b7` / `26.4.1`, and `README.md` fits the campaign pin.

**Changelog 0.2.35:** the extract card's count filter now keeps its amount in the
source. `runtime::keep_at_count(filter_count, amt_in_inv, per_op) = per_op.min(amt_in_inv.saturating_sub(filter_count))`
is upstream `LaserNodeBE.sendItems` (`amtAllowedToRemove = amtInInv - filterCount`,
`min(extractStack.getCount(), amtAllowedToRemove)`), called from `laser::run_card`
with the card's `filter.count_amt(&item_id)` and the source's `already_holding`.
Registry `main` newest `laserio` record is 0.2.33 (sha256
`ca48e1c188f9f5541c91655ce7da235935e83c8afee22ffe2b2f2f1f2f5091f9`, owners
`["AdLf0208"]`), no open PR/MR for the id, so 0.2.35 was unused at the bump and
at packaging.

**Gate (first):** `licence-gate.py laserio` exit 0 (`laserio: MIT  status=ported
-> dispatchable`); `dispatch-gate.py laserio` exit 0 (`registry -> OURS on main
(status=ported): publish an Update, never an Add`); `precheck-mod.py laserio`
exit 3 = the expected owned-entry continuation answer.

**Upstream cites:** `LaserNodeBE.java:967` extractor `amtAllowedToRemove =
amtInInv - filterCount`, `min(extractStack.getCount(), amtAllowedToRemove)`;
`BaseCardCache.java:111-128` `getFilterAmt` (count entry → its amount).
**Pin surface:** the stack count is `ResourceHandler::amount`; `SideFilter::count_amt`
and `already_holding` already shipped in 0.2.33, so the rule is one pure function plus
the one `budget = keep_at_count(...)` call in `run_card`.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| extract-side keep-at-count rule (`LaserNodeBE.java:967`) | **landed + proven in game** - EFCOUNT: source dirt 5, target dirt 15, readout `west filter count:minecraft:dirt:5`; pure `keep_at_count` unit test |
| `SELFTEST_EXTRACTFILTERCOUNT` inversion | **tested** - the accepted run failed EXIT:1 naming `source stayed at 5 dirt, not the asserted pre-load 20 (target dirt 15)` |
| stock level from the count entry (`LaserNodeBE.java:1372`) | **not ported** - the port's level is its own `/laserio stock` int |
| sensor threshold from a count entry (`LaserNodeBE.java:759-779`) | **not ported** - the sensor uses the port-owned `CountFilter` int |
| energy/fluid/chemical cards | `blocked(no ENERGY-capable source/sink block in upstream jar)` - unchanged |

**TDD (hosted, red first).** Red: run `51438339291` on `test/github-actions-laserio`
failed the ladder's unit step with 5 errors `cannot find function keep_at_count in this
scope` (fmt `EXIT:0`, 87 baseline tests intact); the e2e job was skipped by
`needs: ladder`. Green: **91 unit tests passed** (90 baseline + 1 new:
`a_count_entry_keeps_its_amount_in_the_extract_source`).

**Harness fixes at 26.4.1 (measured on the failing runs, product bytes unchanged):**
the c666da0 harness relied on client-only `ctl tp`; at ee172b7 the server re-syncs it
(run `51608956293`: phase F right-click out of reach), so all End teleports now go
through `tp_to` = server `execute in minecraft:the_end run tp @s …` with a 7×7 stone
floor laid at the destination after a high arrival loads the chunk (a stand over the
void fell and died in run `51617039567`; an oversized `/fill` was refused "That
position is not loaded" in `51619732059`); `shot_look` falls back to the block centre
when `look-at-block` is refused (run `51613964249`); `interact_retry` prints its last
reply. The `SELFTEST_EXTRACTFILTERCOUNT` inversion was corrected to the brief's form
(assert the source stayed at its pre-load 20 → fail EXIT:1 naming it; the first form
`!= 20` passed the inverted leg in run `51622152492`).

**Hosted proof (Tier G primary, accepted run `51627229733`, head `db94ae0`):**
dispatched by hand with `gh workflow run test-pipeline.yml -f selftest_name=extractfiltercount`
(the push twin `51626982030` was cancelled: the template runs the generic `SELFTEST=1`
leg the family marker rejects). Ladder `EXIT:0` (fmt, clippy 0 warnings, 91 tests,
package x2 byte-identical, CHECK/FITS `EXIT:0`). Default e2e `PASS` + `EXIT:0`. EFCOUNT
lines:

```
  Laser Node at 71,100,0: west filter count:minecraft:dirt:5
  Laser Node at 71,100,0: west extract channel 0, 8 item(s) every 20 ticks
  after count 5: source dirt 5, target dirt 15
```

Inverted leg in the same run:

```
FAIL: SELFTEST_EXTRACTFILTERCOUNT: source stayed at 5 dirt, not the asserted pre-load 20 (target dirt 15), so the extract count-filter check is alive (selftest: must fail)
EXIT:1
```

**Package (hosted, deployed by `gh-slice.sh mirror`):** `laserio.hmod` **139,840 B**,
sha256 `3879535f3c5627dd03927e0e989b046d226f3371121df063181c6a35b61a5e76`, two in-runner
builds byte-identical, `CHECK_EXIT=0` (`laserio 0.2.35 (native-mod, format native-1/ee172b7…/4b21053b…, for 26.4.1)`),
`FITS_EXIT=0` (`ee172b7  made for`), `SHOT_GATE=PASS frames=15`.

Visual: screenshots read-open 15 frame(s), sha256 77499a6daa613eafd3b202fe96b8246a4f57f488d3fe265e164048d38dc39ec4 61f0385b2c06817845f516f6f5e2da3e1374ba9813b47eaa25ea6fa7c7d3c3de 5c0ac73421ce7d48d39061b0ebdb5cfe8cf206a462b0ec718451e0d4d7dc1b05 f487d9d808ba49e679e1bca4e0198fab75abff8d8aca59008225029bb357ee58 e35bfa8bb5cb2b53c4a8040b29e3e8abc958989d931b79074a86554585dbf7ac 1d1bc2ceddc4ebd9c7318398956823ffe377ace97a43df0f48c7dcbde12b2bd3 f92c78dc813fb560e53ad72c902434172da4e1256d548eeb3ca8f0803bd6357c 8ee3323eab0ef3d7aaf2f7a03d2057594559749e74d7019197d921de4d47c6a0 dd8268e476d3b43ff47043d4cbc21fcea815158915085bbdc82d47f566ee7751 012742c3de721388e3ab6187017b3938d8494c0145a9a27ccd0ca2b626318ac2 43105fa9054a737ec43016d73f06a8cea61ac477c918a738202e1da41109ad2c b35f14ae1f3fd9bcf8923d90a976ddb1ecd4fb1f9542cad4f13b8e556d4d557f cbbc5bd106353cfe54a3ec902f52c967592ecb639b5c2bbe3bdbdd1d0c35d349 a2fc09aa86b2c0591d3c1db18835b5136c62316e005e070bebeec28769585395 6c4e9101a82c7280df7d8234a59657b5b41782810a5af5566124968117923f68, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; run=51627229733 dispatched by hand with `gh workflow run -f selftest_name=extractfiltercount` after the push twin 51626982030 was cancelled because the template runs the generic SELFTEST=1 leg the family marker rejects); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

**The count filter's remaining readouts: the stock level from a count entry.**
Upstream `LaserNodeBE.java:1372` (the stocker) reads the same count entry's amount as
the stock level to keep (`getFilterAmt`), where the port's stock card uses its own
`/laserio stock` int. Land the composition against the landed `stock_want` / `first_item`
stock path and prove it on the S rig: source chest (80) 20 dirt, stock card on node
(81, west STOCK) with `count:minecraft:dirt:20` (no explicit `/laserio stock`),
target chest (82,-1) preloaded 18 dirt -> the target holds exactly 20 and the source
keeps 18, asserted in both chests, with a `SELFTEST_STOCKFILTERCOUNT` run asserting
the target stayed at its pre-load 18 and failing `EXIT:1` naming it. The sensor
threshold from a count entry (`LaserNodeBE.java:759-779`) follows the same entry; the
energy rows stay `blocked(no ENERGY-capable source/sink block in upstream jar)`.

## Stock count-filter slice — the stock level from a count entry (0.2.36, 2026-12-25)

Campaign pin **Horizon `ee172b7b26ebc080a62d0914363e5e3c4de68c84`** + mixins
`4b21053b491513f3991272cca1898e39889de06c`, launcher 0.2.123, game 26.4.1.
Port `laserio`, class **content**, tier **machines**, licence MIT rank 0, status
`ported`. Manifest already at `ee172b7`/26.4.1 at the gate, so no re-cut.

**Changelog 0.2.36:** a stock card now takes its keep-at level from a count
filter entry when no explicit `/laserio stock` level was set — upstream
`LaserNodeBE.java:1372` reads `getFilterAmt` of the stocker's count filter.
`runtime::stock_level(explicit, filter, item_id) = explicit.or_else(|| filter.count_amt(item_id))`
is called in `laser::run_stock_card` after `first_item`, feeding the landed
`stock_want` / `first_item` stock path; an explicit level still wins.
Registry `main` newest `laserio` record at the gate was 0.2.35 (sha256
`3879535f3c5627dd03927e0e989b046d226f3371121df063181c6a35b61a5e76`, owners
`["AdLf0208"]`), no open PR for the id, so 0.2.36 was unused at the bump and
at packaging.

**Gate (first):** `licence-gate.py laserio` exit 0 (`laserio: MIT  status=ported
-> dispatchable`); `dispatch-gate.py laserio` exit 0 (`registry -> OURS on main
(status=ported): publish an Update, never an Add`); `precheck-mod.py laserio`
exit 3 = the expected owned-entry continuation answer. Delivered package at
the gate: 0.2.35, 139,840 B, sha256 `3879535f...`.

**Upstream cites (from the jar/source record in `FINDINGS.md` and the landed
0.2.33 cites):** `LaserNodeBE.java:1372` stocker `getFilterAmt` on the count
entry; `BaseCardCache.java:111-128` `getFilterAmt` (count entry → its amount);
`LaserNodeBE.findItemStackForStocker` `min(level - already, extractAmt)`.
**Pin surface:** `SideFilter::count_amt` and `stock_want` already shipped; the
composition is one pure function plus its call in `run_stock_card`. Nothing
blocked for the landed subset.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| stock level from a count entry (`LaserNodeBE.java:1372`) | **landed + proven in game** — SFCOUNT: target dirt 20, source dirt 18, readout `north filter count:minecraft:dirt:20` with no `/laserio stock`; pure `stock_level` unit test |
| `SELFTEST_STOCKFILTERCOUNT` inversion | **tested** — inverted leg failed `EXIT:1` naming the target at 20 vs the asserted pre-load 18 |
| sensor threshold from a count entry (`LaserNodeBE.java:759-779`) | **not ported** — the sensor uses the port-owned `CountFilter` int |
| energy/fluid/chemical cards | `blocked(no ENERGY-capable source/sink block in upstream jar)` — unchanged |

**TDD (hosted, red first).** Red: run `51667429404` on
`test/github-actions-laserio` (head `44a91b5`) failed the ladder's unit step
`EXIT:101` with 4 errors `cannot find function stock_level in this scope`; fmt
`EXIT:0`, 91 baseline tests intact in the bytes; the e2e job was skipped by
`needs: ladder`. Green: **92 unit tests passed** (91 baseline + 1 new:
`a_count_entry_supplies_the_stock_level_without_an_explicit_level`), fmt
`EXIT:0`, clippy `EXIT:0` with 0 warnings.

**Harness fixes at 26.4.1 (measured, product bytes unchanged):** the first
green ladder run `51668063660` failed SFCOUNT's preload check (target 19, not
18) because the new phase called `/laserio card` on a side that phase S had
already populated, adding a second INSERT card; removing the duplicate card
calls in run `51669903388` then gave `targets none` because the phase had
flipped node 81 west from INSERT (the S rig's stocker source) to EXTRACT.
Keeping node 81 west INSERT gave the accepted run `51672103572`.

**Hosted proof (Tier G primary, accepted run `51672103572`, head `17efa6b`):**
dispatched by hand with `gh workflow run test-pipeline.yml -f
selftest_name=stockfiltercount` after `gh-slice.sh prepare` with
`GHSLICE_PREPARE_SKIP_CI=1` (the template's push twin runs the generic
`SELFTEST=1` leg the family marker rejects). Ladder `EXIT:0` (fmt `EXIT:0`,
clippy `EXIT:0`, 92 tests, package x2 byte-identical, CHECK/FITS `EXIT:0`).
Default e2e `PASS` + `EXIT:0`; inverted leg `EXIT:1`. SFCOUNT lines:

```
  Laser Node at 82,100,0: north stock channel 0, 1 item(s) every 20 ticks
  Laser Node at 82,100,0: north filter count:minecraft:dirt:20
  after count 20 (no explicit stock level): source dirt 18, target dirt 20
  after 120+ ticks: source dirt 18, target dirt 20
```

Inverted leg in the same run:

```
FAIL: SELFTEST_STOCKFILTERCOUNT: target is 20 dirt, not the asserted pre-load 18 (source dirt 18), so the stock count-filter check is alive (selftest: must fail)
EXIT:1
```

**Package (hosted, deployed by `gh-slice.sh mirror`):** `laserio.hmod`
**140,266 B**, sha256
`895d92d70bcd7e635955507c1552c1f7dbf2383121367f0b39c96bacec889cba`, two
in-runner builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`
(`laserio 0.2.36 (native-mod, format native-1/ee172b7…/4b21053b…, for 26.4.1)`),
`FITS_EXIT=0` (`ee172b7  made for`), `SHOT_GATE=PASS frames=16`.

Visual: screenshots read-open 16 frame(s), sha256 de740e54d143a55e836d402755d6540a0d6268c73960c859568dcf3dfe415142 c8e68f0352d81af6ef55e5644fe9f90ecdc8b312142393939c1a25f4baf8ad9f 5c0ac73421ce7d48d39061b0ebdb5cfe8cf206a462b0ec718451e0d4d7dc1b05 f487d9d808ba49e679e1bca4e0198fab75abff8d8aca59008225029bb357ee58 f08a7171c0a55d5fd59e3fb35725205be5a6927fcff8b2144d667c46202d8abb 4d5ab803b5be14727f75a77f19ff48faf8f073d8ac3a931b0a3fd45d8633f4a8 a6c6c810681731c6aa76a0358795705f74ed9031dccaa7f656f802d0b883e86c 7d19688b97faa22accbf34531ce536a307c37a27984cef08decf38db56b1f7c7 30005e7eed99a3bb7895234499c09e6d212ff44f88ccb10c0a8621867c830df3 b617d29df9d1e1c465405f82aeb986955f78370dacce975933ed2cd6f42cf0cf ee6c612e0328dda3b98c862c2af91ad4e8251e6bf18a34b634d3666e744a291e b35f14ae1f3fd9bcf8923d90a976ddb1ecd4fb1f9542cad4f13b8e556d4d557f cbbc5bd106353cfe54a3ec902f52c967592ecb639b5c2bbe3bdbdd1d0c35d349 50d065802a02fdb324d6e97f5b5284ad014eac755c05e734c28276cee71f283d c8d452e34ce26777bb16e90ae94513f76d5ec797206ea22617379402f9cb75c6 fd18c1f49b244946b88be0bb0e549b069ded85125ff9d2d028aed379bc871374, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; run=51672103572 dispatched by hand with `gh workflow run -f selftest_name=stockfiltercount` after `gh-slice.sh prepare` with GHSLICE_PREPARE_SKIP_CI=1 because the push twin runs the generic SELFTEST=1 leg the family marker rejects); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

**The count filter's last readout: the sensor threshold from a count entry.**
Upstream `LaserNodeBE.java:759-779` reads `getFilterAmt` on a sensor card's
count entry as the threshold (at-least / exact), where the port's sensor uses
the port-owned `/laserio count` int (`CountFilter`). Compose the threshold from
the card's `count:<item-id>:<n>` entry against the landed `sensor_strength`
path and prove it on the W rig: sensed chest with 5 dirt dark, 10 dirt lit under
`count:minecraft:dirt:10`, 12 dirt dark again under exact mode and lit under
at-least, with a `SELFTEST_SENSORFILTERCOUNT` run asserting the 10-dirt leg
stayed dark and failing `EXIT:1` naming it. The energy rows stay
`blocked(no ENERGY-capable source/sink block in upstream jar)`.

CF: published 0.2.36 as PR 3961 (https://github.com/horizon-rust/horizon-mods/pull/3961), versions ['0.2.36', '0.2.35', ...]; then Cloudflare artefact validation:
ROUTE_DECISION backend=cloudflare kind=release_validation_result mod=laserio version=0.2.36 build=7a06fc6c-e00d-4c02-b83c-f0a5bf11b462 trigger=push_event outcome=success version_id=b3137ab5-488b-471d-b463-73599a012aae sha256=895d92d70bcd7e635955507c1552c1f7dbf2383121367f0b39c96bacec889cba size=140266
BUILD_UUID=7a06fc6c-e00d-4c02-b83c-f0a5bf11b462
VERSION_ID=b3137ab5-488b-471d-b463-73599a012aae
LIVE_VALIDATION=PASS mod=laserio version=0.2.36 sha256=895d92d70bcd7e635955507c1552c1f7dbf2383121367f0b39c96bacec889cba size_bytes=140266
EXIT:0

## Sensor count-filter slice — the sensor threshold from a count entry (0.2.37, 2026-12-25)

Campaign pin **Horizon `ee172b7b26ebc080a62d0914363e5e3c4de68c84`** + mixins
`4b21053b491513f3991272cca1898e39889de06c`, launcher 0.2.123, game 26.4.1.
Port `laserio`, class **content**, tier **machines**, licence MIT rank 0, status
`ported`. Manifest already at `ee172b7`/26.4.1 at the gate (no re-cut).

**Changelog 0.2.37:** a sensor card now takes its threshold from its count
filter entry (upstream's `getFilterAmt` read by `LaserNodeBE.java:759-779`):
`runtime::sensor_threshold(explicit, rule)` returns a `CountFilter` of the
`Count` entry's amount, at-least, or exactly when the port's card threshold
int is set exact (`/laserio countfilter ... -n`); other rules keep the
port-owned `CountFilter` int. `laser::sensor_matches` asks
`sensor_threshold(count, rule)` per rule, so a card with no filter entry
threshold still uses the explicit int, and a count entry supplies the amount.
Registry `main` newest `laserio` record at the gate is 0.2.36 (sha256
`895d92d7…cba`, owners `["AdLf0208"]`), PR #3961 merged 2026-12-24T22:13:52Z,
no open PR for the id - so 0.2.37 was unused at the bump and at packaging.

**Gate (first, logged in `ports/_shared/evidence/laserio-sensorfiltercount-gate/GATE.md`):**
the notes tail `## Next slice` quoted verbatim. Licence MIT rank 0
(`licence-gate` exit 0: `laserio: MIT  status=ported -> dispatchable`),
`dispatch-gate` exit 0 (`OURS on main (status=ported): publish an Update, never
an Add`), `precheck-mod` exit 3 (`already ported` -> continuation slice only),
registry head 0.2.36 / PR #3961 merged / no open PR, delivered 0.2.36 package
re-measured 140,266 B / `895d92d7…cba`. Upstream cites (jar/source record in
`FINDINGS.md` and the landed 0.2.33/0.2.36 cites): `LaserNodeBE.java:759-779`
`senseItems` FilterCount branch (`:764` `amtHad < count || (exact && amtHad >
count)`); `BaseCardCache.java:111-128` `getFilterAmt` (count entry -> its
amount); `BaseCardCache.java:240-248` identity compare. **Pin surface:** no
new symbol - the landed `SideFilter::count_amt`, `CountFilter::matches` and the
`network_strengths`/`sensor_matches` route carry it.

**TDD (hosted, red first).** Red: run **`51677688562`** on
`test/github-actions-laserio` @ `e1aa786` (workflow_dispatch
`selftest_name=1`): e2e skipped by `needs: ladder`, fmt `EXIT:0`, unit compile
**`EXIT:101`** with 5 x `error[E0425]: cannot find function sensor_threshold
in this scope`, all in the new test
`a_count_entry_supplies_the_sensor_threshold_and_its_exact_flag`, the 92
baseline tests intact in the bytes
(`ports/_shared/evidence/laserio/e2e-sensorfiltercount-red-hosted.log`).
Green: **93 unit tests passed** (92 baseline + 1 new), fmt/clippy `EXIT:0`,
0 warnings.

**Hosted proof (Tier G primary):** `gh-slice.sh route laserio --kind full`
chose `ROUTE_BACKEND=github` (`ROUTE_RUNNER_LABEL=ubuntu-24.04`; GH queued
backlog 21 >= 20, Sengi circuit-open, Groundbox quota-exhausted, Circle token
invalid); dispatched by hand with `gh workflow run test-pipeline.yml --ref
test/github-actions-laserio -f selftest_name=sensorfiltercount -f
runner_label=ubuntu-24.04` (the helper's admission refuses a full GH backlog).
Run **`51693710348` success** on `test/github-actions-laserio` @ `1b3c580`:
fmt/unit/clippy `EXIT:0` (93 tests), package build x2 byte-identical
(`BUILD_CMP=identical`), `CHECK_EXIT=0`, `FITS_EXIT=0` (`ee172b7  made for`),
default e2e `PASS:` + `EXIT:0`, inverted `SELFTEST_SENSORFILTERCOUNT` leg
`FAIL: SELFTEST_SENSORFILTERCOUNT: the lamp is {...lit=true} with the sensed
chest holding 10 dirt under count:minecraft:dirt:10, not the asserted dark
(selftest: must fail)` + `EXIT:1`, `SHOT_GATE=PASS frames=17`. Phase W2 quoted
from the mirrored human log:

```
  below the count entry: lamp ...redstone_lamp[lit=false], sensed dirt 5
  west sensor strength 0
  at the count entry: lamp ...redstone_lamp[lit=true], sensed dirt 10
  west sensor strength 15
  exact, above: lamp ...redstone_lamp[lit=false], sensed dirt 12
  west count 10 exact
  west sensor strength 0
  at-least again: lamp ...redstone_lamp[lit=true], sensed dirt 12
```

**Harness fixes this slice (measured bare-host races, product bytes untouched
after the green):** `51680198493` fmt diff on the import list; `51681155871`
ladder green, package deployed, default e2e failed at the pre-existing SFCOUNT
pre-load check (`FAIL: the SFCOUNT source was not primed with 20 dirt` - a
position-derived stock operation moved one item before the read), now allows
18..19 target / 18..20 source and asserts the conserved total of 38 primed
dirt; `51684116120` ladder green, default e2e `PASS:` + `EXIT:0` with W2 green
and 17 frames, but the inverted leg passed (`EXIT:0`) all three attempts
because the first inverted form asserted the lamp lit (the working state), so
it was corrected to assert the 10-dirt leg stayed dark, per the brief.

**Package (hosted, deployed by `gh-slice.sh mirror`):** `laserio.hmod`
**140,765 B**, sha256
`f2cca26bae85982b0b6b0def14fd3b572f3b744caaadfad6997467e29eae49db`, two
in-runner builds byte-identical (`BUILD_CMP=identical`), `CHECK_EXIT=0`
(`laserio 0.2.37 (native-mod, format native-1/ee172b7…/4b21053b…, for 26.4.1)`),
`FITS_EXIT=0` (`ee172b7  made for`), deployed at the port root
(`package-deployed.txt`); `verify-sdk-package.py laserio` 1/1.

**Per-part verdicts:**

| Part | Verdict |
|---|---|
| sensor threshold from a count entry (`LaserNodeBE.java:759-779`) | **landed + proven in game** — W2: 5 dirt dark, 10 lit (`west sensor strength 15`), exact mode 12 dirt dark (`west count 10 exact`, strength 0), at-least again 12 lit; pure `sensor_threshold` unit test |
| the explicit `/laserio countfilter` int still supplies the threshold without a count entry | **landed** — W (unchanged) and pure test (`sensor_threshold(Some(20), count entry) == Some(10)`, no-entry rule passes the explicit int) |
| `SELFTEST_SENSORFILTERCOUNT` inversion (10-dirt leg stayed dark) | **tested** — accepted run failed `EXIT:1` naming the sensed dirt 10 and the lit lamp |
| count filter family's remaining readouts | **complete** — 0.2.33 spec/insert cap; 0.2.35 extract keep-at-count; 0.2.36 stock level; 0.2.37 sensor threshold |
| energy/fluid/chemical cards | `blocked(no ENERGY-capable source/sink block in upstream jar)` — short re-quote only, unchanged |

**Coverage row updated:** the count filter's sensor threshold is now `tested`
(W2 + inversion); the count filter family has no unported readout left.

Visual: screenshots read-open 17 frame(s), sha256 12db1a382b4abd069782da298b1c5ddd89de57900b735d3414e8be37a754d3d5, 39213632f4bb994f20544a9a0ee18c3a3b03670dcdf8f323e1ddeee24c751366, 4d0b9523070125289a8ba72902212dcd5be64f7db7a04e7bd20a571685b03329, cbbc5bd106353cfe54a3ec902f52c967592ecb639b5c2bbe3bdbdd1d0c35d349, 127cea0e0bff213347cdcc1654184529a9330c2034777bb87c004efc9a25b573, b132ffd38b1fd7db128939194e40776e68f4b0fdd9b4b245f23e7923f54a1578, 614a1845c387f6e0d549dfeba67f092dd0fe7a1afcce685d2dc4c077c6f493ad, 68f5700ccb6948d405ba51f732a540ffd68f3bfb9781340a3bc946bf62547511, 4adfb2a83bcea7f1995675f1f63401f8234bc8b5f4d57761e8425ca5f298229e, 9fba53579157e887c6dd56b84e7a1d8cf3e7d28d410ab9e26cf81f71eb7324d8, a22214b4e217abe8f40ee043738a58b08d40acd1e4a22f39b327f0c39658d322, 17710665c52a491c0191a100828dc889917dd606e83c720be3813323aaac2d93, 5c0ac73421ce7d48d39061b0ebdb5cfe8cf206a462b0ec718451e0d4d7dc1b05, 71675076a3576134aa01627dd303c658f8287dbc5479ba328bb8b29254b43728, fd701ade24e43dd3269eeef412f0216e63412e5dddf55416e0938132bb09959b, 68783e2f79de837007d5b041f3e21ca0c30c25fa9cd5d64739a5909d52beaa08, 73bcb4844e5e7a58173958c0aabe23a0323626d79579a1b5805163c0c3cea5ff, verdict recorded (each rig/menu renders with its chat transcript; the new W2 frame shows the sensor node with `west filter count:minecraft:dirt:10` / `west sensor strength 0` at the exact leg; 20 residual PNGs from superseded runs swept into `ports/_shared/evidence/SCREENSHOT-HASHES.txt` and deleted), PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; manual `gh workflow run -f selftest_name=sensorfiltercount -f runner_label=ubuntu-24.04`, run=51693710348, because the helper admission refused the GH queue backlog 21>=20); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

**The redstone card item** (`laserio:card_redstone`, upstream's separate `CardRedstone` item the port
represents as a mode of `card_item`): the 0.2.7 sensor slice's per-part row records "upstream's
separate `CardRedstone` item is not ported, so output is a mode of the item card (the port's standing
settings-in-BE deviation), weak only", and the jar carries `card_redstone.png` plus its
`card_redstone_extract` model and recipe. Gate upstream first: `CardRedstone`'s item behaviour
(`CardRedstone.class`, its right-click install and its output/input modes) against the pin's
`RightClickBlockEvent`/`ItemPlace::PlayerHand` route the 0.2.24 node-overclocker item used. In-game
assertion: give `laserio:card_redstone`, right-click the east face of the 141-style node (a lamp
beside it), and assert `/laserio info` reads `east rsout channel 0` with the lamp
`minecraft:redstone_lamp[lit=true]` once a sensed card publishes 15 on that channel - while the
existing `laserio:card_item` rsout path still passes, and a `SELFTEST_REDSTONECARD` inversion
asserting the readout stayed `east insert channel 0` fails `EXIT:1` naming the card mode; the
recipe crafts `1 laserio:card_redstone` in phase R. The energy rows stay
`blocked(no ENERGY-capable source/sink block in upstream jar)`.
