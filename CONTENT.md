# Carried content

> **SDK layout (2026-11-18):** the carried files live at the port root as
> `assets/laserio/` and `data/`, and are **inside the one `.hmod`** with the
> code. `horizon-mod.toml` is the only manifest.

Everything here comes from the ATM10 jar `laserio-1.9.11.jar` (MIT; SHA-256
`03e8537d75bc2f4ced2fc214d3409753e684d1056ee63b26db7a2b9e199ef4df`, kept at
`ports/_shared/licence-cache/`; provenance in
`ports/_shared/carry-work/laserio/SOURCE.md`), upgraded to 26.3's data-pack and
resource-pack shapes. Nothing is generated: the files are the mod's own
declared content, carried and repaired where 26.3 needs another dialect
(the recipes, and the `c:` tags they name - see `notes.md`).

Counts at 0.2.32 (71 files):

| where | files | what |
|---|---:|---|
| `assets/laserio/` | 38 | blockstates (node, both connectors), item definitions (node, both connectors, card, both chips, the wrench, both overclockers), block/item models, textures (the node's two-frame animated one, both overclockers), `lang/en_us.json` |
| `data/laserio/` | 22 | `horizon/` declarations (3 blocks, 6 items, the creative tab), 3 loot tables, 9 recipes |
| `data/c/tags/item/` | 11 | convention tags 26.3 does not ship (declared by this package): `nuggets/gold`, `gems/lapis`, `gems/quartz`, `gems/diamond`, `dusts/redstone`, `ingots/iron`, `ingots/gold`, `ender_pearls`, `glass_blocks`, `glass_panes`, `stone` |

## What is carried

- **Blocks:** `laserio:laser_node`, `laserio:laser_connector`,
  `laserio:laser_connector_advanced` - the node's `horizon/block` declaration
  names its block entity type and the carried models; each connector carries a
  `facing` state.
- **Items:** `laserio:card_item`, `laserio:logic_chip`, `laserio:logic_chip_raw`,
  `laserio:laser_wrench` (stack size 1, the pairing tool), `laserio:overclocker_node`
  (the node upgrade: right-clicking a node side installs it), `laserio:overclocker_card`
  (the card upgrade: the card menu's overclocker slot takes it, upstream's
  `OverclockerCard`) - the card's texture
  has the insert/extract/channel layers the port's models reference.
- **Recipes:** the node, both connectors, the card, the wrench, both
  overclockers, and both logic chips (one smelting) - rewritten in 26.3's
  ingredient dialect with the same patterns, keys, counts and cooking time.
- **Loot:** one table per block, in 26.3's singular-condition shape.
- **Tags:** the eleven `c:` tags the recipes and the filter proof name, each
  declared against the vanilla item it means, so a pack's own members still
  match (`c:stone` is what the tag-filter in-game leg proves).

The code half (`src/`) is not content: see `README.md` and `notes.md` for what
the port implements.
