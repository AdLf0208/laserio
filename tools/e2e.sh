#!/usr/bin/env bash
# In-game check for LaserIO slice 1: one laser node moving items through an
# adjacent laser connector, at the card/connector rate.
#
# The End arena (stone floor at y=99, everything at y=100): an empty level keeps
# ambient item entities out of the container counts.
#
#  A  chest (0) - node (1) - connector (2) - chest (3), an EXTRACT item card on
#     the node's west side and the connector facing east: the 20 stone of the
#     source chest move one item per 20-tick operation; after `/laserio rate …
#     4` the same card moves four per operation. Every sampled step is exactly
#     the declared amount.
#  B  chest (7) - node (8) - connector (9) - chest (10), NO card: nothing moves
#     (control: a node without a card is inert).
#  C  chest (13) - node (14) .. gap .. connector (16) - chest (17), an EXTRACT
#     card on the node: nothing moves (control: a connector outside the node's
#     network is not a destination).
#  D  chest (23) - node (24) - connector (25) - chest (26, full of dirt), a card
#     on the source side: nothing moves and the source keeps its items
#     (control: a refused item stays in its slot).
#  E  a relaunch keeps the card and its rate with the node.
#  F  right-clicking a node with an item card places it on the clicked side.
#  H  channels route: chest (50) - node (51, west EXTRACT channel 3) - node (52,
#     north INSERT channel 3) - connector (53) - node (54, north INSERT channel
#     0), with a chest north of each node. The channel-3 card receives all 20
#     stone and the channel-0 card nothing; then with the insert card moved to
#     channel 5 nothing is extracted at all (a channel with no destination moves
#     nothing), and giving that card channel 3 makes it the receiver.
#  I  filters: chest (60, 20 stone + 20 dirt) - node (61, west EXTRACT with a
#     basic filter `item:minecraft:dirt`) - connector (62) - chest (63): only
#     dirt moves (target stone stays 0, the source keeps all 20 stone), where
#     the unfiltered rig of I2 takes the stone in slot 0 first.
#  J  count cap: chest (70, 20 dirt) - node (71, west EXTRACT) - node (72,
#     north INSERT filtered `item:minecraft:dirt`, cap 20) - chest (72,-1,
#     pre-loaded 18 dirt): after 60+ ticks the target holds exactly 20 dirt
#     and the source keeps the other 18 — the inserter-side cap stops it.
#  EFCOUNT  extract-side count filter, on the J rig rebuilt: chest (70, 20
#     dirt) - node (71, west EXTRACT, filterlist `count:minecraft:dirt:5`,
#     rate 8) - node (72, north INSERT) - chest (72,-1). Upstream's extractor
#     (`LaserNodeBE.sendItems`) removes only `amtInInv - filterCount` per
#     operation, so the source keeps exactly 5 dirt and the target receives
#     the 15 above the count (asserted in both chests, and held after 40 more
#     ticks). SELFTEST_EXTRACTFILTERCOUNT=1 resets the same rig and asserts
#     the source stayed at its pre-load 20 (as if nothing were held back), so
#     the run must fail EXIT:1 naming the source count.
#  K  NBT filter: chest (74, slot0 20 stone + slot1 20 dirt carrying a
#     `minecraft:custom_name` component) - node (75, west EXTRACT filtered
#     `nbt:minecraft:custom_name`) - connector (76) - chest (77): only the
#     component-carrying dirt moves (target stone stays 0).
#  S  stock card: chest (80, 20 dirt) - node (81, west INSERT) - node (82,
#     north STOCK filtered `item:minecraft:dirt`, level 20) - chest (82,-1,
#     pre-loaded 18 dirt): after 60+ ticks the target holds exactly 20 dirt
#     and the source keeps the other 18 — the stocker pulls only the
#     missing two (upstream's `min(level - already, extractAmt)`).
#  T  sensor + redstone output + gate: sensed chest (90) - node (91, west
#     SENSOR filtered `item:minecraft:dirt` channel 1) - node (92, east RSOUT
#     channel 1) - lamp (93): with only stone in the sensed chest the lamp
#     stays dark and a high-gated extract card on node 91's south side (chest
#     91,1 -> insert north of 92, chest 92,-1) moves nothing; priming dirt in
#     the sensed chest lights the lamp (channel strength 15) and the gated
#     extract starts moving; clearing the dirt flips both back off.
#     SELFTEST_SENSOR=1 keeps the sensed chest stone-only and asserts the lit
#     lamp, so the run must fail naming the observed counts.
#  U  redstone input: lever (100) - node (101, west RSIN channel 1) - node
#     (102, east RSOUT channel 1) - lamp (103), with a high-gated extract on
#     node 101's south side (chest 101,1 -> insert north of 102, chest
#     102,-1): lever off keeps the lamp dark and the gate shut; lever on
#     folds strength 15 into channel 1 (lamp lit, gated extract moves);
#     lever off flips both back. SELFTEST_RSINPUT=1 keeps the lever off and
#     asserts the lit lamp, so the run must fail naming the observed lamp
#     state and counts.
#  V  strong output: lever (110) - node (111, west RSIN channel 1) - node
#     (112, east RSOUT channel 1) - stone (113) - far lamp (114), a lamp
#     above the stone (113,101) and a weak RSOUT north of 112 feeding a near
#     lamp (112,-1): with the lever on the near lamp proves the channel at
#     strength 15 while the far lamps stay dark under the weak answer;
#     switching the east card strong lights both far lamps through the
#     stone by direct power alone, and switching back weak darkens them.
#     SELFTEST_STRONG=1 keeps the east card weak and asserts the far lamp
#     lit, so the run must fail naming the observed lamp states.
#  W  sensor count filter: sensed chest (120) - node (121, west SENSOR
#     filtered `item:minecraft:dirt` channel 2, count threshold 10) - node
#     (122, east RSOUT channel 2) - lamp (123): below 10 sensed dirt the
#     strength stays 0 and the lamp dark, at 10 it publishes 15 and lights;
#     with the threshold exact (10) 15 sensed dirt falls dark again, and
#     at-least lights it once more.
#     SELFTEST_COUNTFILTER=1 keeps the sensed chest below the threshold and
#     asserts the lit lamp, so the run must fail naming the observed count.
#  X  deny filter: chest (130, 20 stone + 20 dirt) - node (131, west EXTRACT
#     filtered `item:minecraft:dirt`, deny mode) - connector (132) - chest
#     (133): deny inverts the rule, so the stone moves (target stone 20, dirt
#     0) while the source keeps its 20 dirt; clearing deny on the same rig
#     moves the dirt (the allow differential).
#     SELFTEST_DENY=1 leaves the filter in allow mode but keeps the deny
#     assertion, so the run must fail naming the observed target counts.
#  Y  overclockers: chest (140, 64 stone) - node (141, west EXTRACT) - connector
#     (142) - chest (143): over a fixed 80-tick window the default cadence
#     moves about four items; with three card overclockers (upstream's
#     `max(20 - n*5, 1)` = 5 ticks) the same window moves about sixteen, and
#     `/laserio info` prints both cadence lines.
#     SELFTEST_OVERCLOCK=1 keeps the count at 0 but asserts the fast window,
#     so the run must fail naming the observed counts. After Y's assertions
#     the run takes one frame (SHOT_DIR, when the caller sets it) for the
#     slice's read-open visual check.
#  REDSTONECARD  the separate redstone card item (upstream CardRedstone):
#     the 141-style node is rebuilt with an empty east neighbour, the player
#     holds `laserio:card_redstone` and right-clicks the node's east face;
#     `/laserio info` reads `east rsout channel 0`, and beside the node a
#     lamp stays dark until a sensor card on the west side senses dirt and
#     publishes 15 on channel 0, which lights the lamp (`lit=true`) and
#     reads `east rsout strength 15` (while the existing `laserio:card_item`
#     rsout phases T/U/V/W/W2 still pass in the same run).
#     SELFTEST_REDSTONECARD=1 asserts the readout stayed `east insert
#     channel 0` after the click, so the run must fail naming the card mode.
#  Z  multi-entry filter lists + sensor and-mode (upstream BaseFilter lists /
#     BaseCardCache.isStackValidForCard union; BaseCard.getAnd sensor and-mode):
#     chest (150, slot0 gravel, slot1 dirt, slot2 stone) - node (151, west
#     EXTRACT filterlist `item:minecraft:dirt item:minecraft:stone`) -
#     connector (152) - chest (153): both dirt and stone move (the union) and
#     the gravel stays. Then sensed chest (160, 5 dirt) - node (161, west
#     SENSOR channel 3 filterlist dirt+stone) - node (162, east RSOUT channel
#     3) - lamp (163): OR mode lights with dirt alone; `/laserio and … on`
#     darkens it (AND needs both entries); adding stone lights it again.
#     SELFTEST_FILTERLIST=1 installs only the first entry on 151 while still
#     asserting both moved, so the run must fail naming the observed counts.
#  FM  filter modes: chest (170, dirt 20 + 8 laserio logic chips) - node (171,
#     west EXTRACT) - connector (172) - chest (173): `mod:minecraft` moves the
#     vanilla dirt and leaves the laserio-namespace chips; `tag:c:stone` then
#     moves the primed stone only; deny mode refuses the tag's stone again
#     while the non-member chips pass. SELFTEST_FILTERMODE clears deny while
#     asserting the denied stone stayed out, so the run must fail naming the
#     counts.
#  IFM  insert-side filter modes: chest (186, primed per leg) - node (187, west
#     EXTRACT, east INSERT) - chest (188): the INSERT card's own filter judges
#     what may enter its target (upstream's inserter acceptance). With
#     `mod:minecraft` a vanilla dirt stack enters and the laserio-namespace
#     chips stay in the source; with `tag:c:stone` only the tag's stone enters
#     while the non-member dirt and chips stay; deny on that tag refuses the
#     stone and (the inversion is real, not just a refusal) lets a non-member
#     through. SELFTEST_INSERTFILTERMODE clears deny while asserting the
#     denied stone stayed out, so the run must fail naming the counts.
#  IFZ  insert-side filter list + NBT acceptance on the same rig: the east
#     INSERT card carries a two-entry list (`item:dirt item:stone`) and admits
#     both stacks while refusing the laserio chips; then a single
#     `nbt:minecraft:custom_name` filter admits only the component-carrying
#     dirt and leaves a plain stack behind. SELFTEST_INSERTFILTERLIST installs
#     only the first entry while asserting both moved, so the run must fail
#     naming the counts.
#  MENU  node menu: node (36) with a west EXTRACT card, amount 1; an empty-hand
#     right-click opens its menu; slot 4 shows the card, 9 the mode chip (2 =
#     extract), 10 the amount (1); clicking 10 raises it to 2 and
#     `/laserio info` prints `2 item(s) every 20 ticks`.
#     SELFTEST_MENU=1 asserts the pre-click readout after the click, so the
#     run must fail naming the observed readout.
#  CARDMENU  a side's card menu: node (38) with a west EXTRACT card, amount 1,
#     two filter entries, and a source chest (37) holding dirt and stone (the
#     palette an empty filter slot offers). `/laserio cardmenu` opens the
#     card's own two-row menu (upstream's CardItemContainer: the card at 0,
#     the overclocker at 1, 15 filter slots at 2..16, the amount at 17).
#     Clicking filter slot 2 takes its entry out (the next shifts in and the
#     readout follows), clicking empty slot 3 puts the first missing palette
#     item in, and clicking 17 raises the amount; `/laserio info` follows
#     each change. SELFTEST_CARDMENU=1 asserts the pre-click readout after
#     the amount click, so the run must fail naming the observed readout.
#  GUI  the custom GUI over those menus: the card menu draws an "A+" button
#     (a real widget of the screen) and a press on it raises the amount
#     exactly as a click on the amount slot does, with `/laserio info`
#     following; the node menu draws one side tab per side and a press on a
#     tab selects that side as its side slot does (the settings row empties for
#     a side with no card and comes back on the card's side).
#     SELFTEST_GUI=1 asserts the pre-click readout after the drawn press, so
#     the run must fail naming the observed readout.
#  ADVLINK  advanced connector pairing: node (58, west EXTRACT) with its source
#     chest (57); advanced A (58,11) touches it; advanced B (70,11) is twelve
#     blocks away (the plain wrench refuses past eight) and faces a chest
#     (69,11). Before pairing nothing moves; the wrench pairs A and B (no range
#     limit for two advanced connectors) and the far chest fills; a click on
#     the linked B clears both and the transfer stops. Then advanced C (59,10,
#     touching the node) is paired with D in the Nether (2,100,2): the link
#     saves the dimension key, the readout names it, the network lists the far
#     member, and the Nether chest stays empty (a level not in place answers no
#     container capability - recorded blocked). SELFTEST_LINK=1 asserts the
#     unlinked advanced readout after pairing, so the run must fail naming the
#     observed readout.
#  LINK  connector pairing: node (47, west EXTRACT) with its source chest (46)
#     and connector A (47,4) touching it; connector B (53,4) six blocks away,
#     facing a chest (54,4) the touching network cannot reach. Before pairing
#     nothing moves (no destination). The wrench pairs A and B: `/laserio info`
#     on A reads `linked to 53,100,4`, and the extract card then moves into the
#     far chest through the pair. A wrench click on the linked B removes the
#     link on both sides and the transfer stops. SELFTEST_LINK=1 asserts the
#     unlinked readout after pairing, so the run must fail naming the observed
#     readout.
#  CLIENT  the connector beam's render half (upstream's BaseLaserBE colour,
#     RenderUtils.drawLasersLast2, BlockOverlayRender and the item-flow
#     particle): advanced A (20,-4) and B (26,-4) are paired by the wrench while
#     the player stands beside them. Unpaired, `/laserio beam` reads no beam and
#     no rim; after the first wrench click the readout rims the pending block
#     green; after pairing it reads the centre-to-centre segment in the mod's
#     red, brighter while the wrench is held (upstream's wrench alpha). The
#     cross-level pair from ADVLINK reads no beam but names the partner's level.
#     Frames are taken in this same leg (SHOT_DIR) with the beam and the rim in
#     view. SELFTEST_BEAM=1 asserts the unpaired readout after pairing, so the
#     run must fail naming the observed readout.
#  MULTICARD  a side runs several cards, up to the node overclocker's limit:
#     node (181) with two EXTRACT cards on its west side (channels 0 and 1), an
#     INSERT card on the north (channel 0) and south (channel 1) side, each
#     facing a chest, and a source chest west. With no node overclocker only
#     the first extract card operates (north fills, south stays 0); with one
#     node overclocker both operate in the same tick (both targets grow), and
#     `/laserio info` lists both cards. SELFTEST_MULTICARD=1 asserts the second
#     card's target stayed empty after the overclocker was set, so the run must
#     fail naming the observed counts.
#  NODEOVERCLOCK  the node overclocker item installs by right-click: node
#     (211) with two EXTRACT cards on its west side (channels 0 and 1), an
#     INSERT card on the north (channel 0) and south (channel 1) side, each
#     facing a chest, and a source chest west. Without the item only the first
#     extract card operates (north fills, south stays 0); the item is given,
#     held and right-clicked on the west face (the source chest is broken first
#     so the face is reachable), `/laserio info` reads `west node overclockers
#     1`, and with the source refilled both cards operate in one window.
#     SELFTEST_NODEOVERCLOCK=1 asserts the readout stayed 0 after the click, so
#     the run must fail naming both cards' moved counts.
#  NODEOVERCLOCKMENU  the node menu's item-backed overclocker slot: the same
#     node shape as NODEOVERCLOCK at (221), with the menu opened by
#     `/laserio menu`. The slot (menu 15, screen 315) starts empty; a click
#     with the item carried inserts one (`/laserio info` reads `west node
#     overclockers 1`, the slot shows it, both cards operate in one window),
#     and a click with an empty hand takes it out (the readout lists none and
#     the second card idles again). SELFTEST_NODEOVERCLOCKMENU=1 asserts the
#     readout stayed 0 after the insert click, so the run must fail naming
#     both cards' moved counts.
#  NODEOVERCLOCKSHIFT  the node menu's whole-stack moves: the same node shape
#     as NODEOVERCLOCKMENU at (231), the menu opened by `/laserio menu`, the
#     west side selected. Two held overclockers and a shift-click (mode 1) on
#     the slot (menu 15, screen 315) install the whole stack (`/laserio info`
#     reads `west node overclockers 2`, the slot shows x2, both cards operate
#     in one window); then one more overclocker is given and the hotbar key 1
#     (mode 2) swaps the slot with hotbar 0, so the readout reads 1 again and
#     the hotbar holds the slot's 2. SELFTEST_NODEOVERCLOCKSHIFT=1 asserts the
#     readout stayed 0 after the shift-click, so the run must fail naming both
#     cards' moved counts.
#  CARDOVERCLOCK  the card menu's item-backed overclocker slot: node (241)
#     with a west EXTRACT card, a source chest (240) west of it, a connector
#     (242) east and a target chest (243). `/laserio cardmenu 241 100 0 west`
#     opens the card's menu; the slot (menu 1, screen 301) starts empty. Two
#     overclockers held and a shift-click (mode 1) install the whole stack
#     (`/laserio info` reads `every 10 ticks (2 overclocker(s))`, the slot x2)
#     and the card moves more than its 20-tick baseline in the same window;
#     the hotbar key 2 (mode 2, one overclocker there) swaps the slot down to
#     1 (`every 15 ticks (1 overclocker(s))`, the hotbar holds the slot's 2),
#     and a shift-click then empties the slot back to 20 ticks.
#     SELFTEST_CARDOVERCLOCK=1 asserts the readout stayed at 20 ticks after
#     the shift-click, so the run must fail naming the parsed count and the
#     moved count.
#  OVERCLOCKCAP  the overclocker count caps the extract amount: the 241 rig
#     rebuilt from scratch (source chest 240, west EXTRACT card on the node
#     241, connector 242 east, target chest 243) with `/laserio rate 241 100 0
#     west 64`. With no overclocker one operation moves at most 8 (upstream
#     `PacketUpdateCard`'s `max(overClockerCount * 16, 8)`), with two at most
#     32 and with four at most 64, asserted on the target chest's gain over one
#     window each and on the source's total consumption; the newest
#     `/laserio info` line follows (`8 item(s) every 20 ticks`, then `32
#     item(s) every 10 ticks (2 overclocker(s))`, then `64 item(s)`).
#     SELFTEST_OVERCLOCKCAP=1 asserts the zero-overclocker card moved a full
#     stack, so the run must fail naming the observed amount.
#  DRAG  the card menu's quick-craft drag: the 241 rig again. Four overclockers
#     are shift-clicked in, then a plain click takes the whole stack onto the
#     cursor (vanilla's pickup), and a left drag across slot 301 and the empty
#     filter slot 302 shares the four over two slots: two install in 301
#     (`/laserio info` reads `(2 overclocker(s))`, the slot x2) and the filter
#     slot stays empty (a drag is not a click per slot). SELFTEST_DRAG=1
#     asserts the readout stayed unchanged after the drag, so the run must
#     fail naming the parsed count.
#  NODEDRAG  the node menu's quick-craft drag: node (251) with two west EXTRACT
#     cards into north/south targets. Four node overclockers are shift-clicked
#     into slot 315, picked up whole, and dragged across 315 and the empty east
#     side slot 305: the slot takes two of the four (`/laserio info` reads
#     `west node overclockers 2`, the slot x2) and 305 stays empty, and both
#     cards move in the window. SELFTEST_NODEDRAG=1 asserts the readout stayed
#     unchanged after the drag, so the run must fail naming the parsed count.
#  PERCARD  each card on a side keeps its own settings: node (191) with two
#     EXTRACT cards on its west side (channels 0 and 1) and an INSERT card on
#     the north (channel 0) and south (channel 1) side, each facing a chest,
#     and a source chest west holding stone, dirt and gravel. Card 0 is
#     filtered `item:minecraft:dirt` and card 1 `item:minecraft:stone`, with one
#     node overclocker so both operate: the channel-0 chest receives only dirt
#     and the channel-1 chest only stone, the gravel never moves, and
#     `/laserio info` prints each card's own filter. The control sets card 1's
#     filter to dirt too and watches stone stop moving, then restores it.
#     SELFTEST_PERCARD=1 asserts the second card moved no stone, so the run
#     must fail naming the observed counts.
#  R  every carried recipe: the eight shaped ones in a real crafting table (the
#     result's id and count, the grid consumed) and the smelting one in a furnace
#     (100 ticks, input consumed).
#  L  the carried loot tables yield their block, and a table that does not exist
#     is refused (so the assertion means the table resolved).
#  G  one package: the delivered `.hmod` carries the node, the connector, the
#     cards and their assets/data beside the code, and nothing is written to a
#     `.horizon-cache` dev file any more.
#
# How it is launched (the SDK format, 2026-11-18): a native mod is compiled into
# the client by the launcher, so this script takes
#   GAME=<launcher-built horizon-client carrying laserio>
# and launches it with **no `--dev-mod`**: the content (`assets/`, `data/`) is
# inside the same package as the code. `CONTROL_GAME=<an unmodded client of the
# same build>` is the negative control — both ids must be unknown there, so the
# blocks and the transfer demonstrably come from this package. Without it the
# control is skipped and the log says so; SELFTEST=1 (which inverts A's first
# assertion, so the run must fail) is still the fail-capable check of the
# behaviour itself.
#
# The in-game run was NOT re-done in the SDK migration: `horizon-launcher` is not
# installed in this environment (see `notes.md`). The 0.1.0 run stands as the
# behaviour's evidence; this script keeps every assertion for the first run on a
# launcher-built game.
#
# SELFTEST=1 flips A's first assertion (the target must still be empty), so the
# scenario must FAIL; SELFTEST_CHANNELS=1 flips H's channel assertion (the card on
# channel 0 must have received something), so the routing check itself is proven
# fail-capable. SELFTEST_COUNTCAP=1 sets J's cap below its preload, so the target
# must stay put and the "grew to exactly 20" claim fails. SELFTEST_STOCK=1 sets
# S's stock level below its preload, so the target must stay put and the
# "grew to exactly 20" claim fails. SELFTEST_COUNTFILTER=1 keeps W's sensed
# chest below its count threshold and asserts the lit lamp, so the count-filter
# check is proven fail-capable. SELFTEST_OVERCLOCK=1 keeps Y's overclocker count
# at 0 but asserts the fast window, so the overclock check is proven
# fail-capable too. SELFTEST_FILTERLIST=1 installs only the first entry of Z's
# two-entry extract filter while asserting both dirt and stone moved, so the
# filter-list union check is proven fail-capable. SELFTEST_MENU=1 asserts the
# pre-click readout after the menu click (which really sets amount 2), so the
# menu check is proven fail-capable. SELFTEST_CARDMENU=1 asserts the pre-click
# readout after the card-menu amount click (which really sets amount 2), so the
# card-menu check is proven fail-capable. SELFTEST_LINK=1 asserts the unlinked
# readout after the wrench pairs two connectors, so the link check is proven
# fail-capable; the advanced phase (ADVLINK) runs before LINK and shares the
# flag, so an inverted run fails on the advanced pair's readout first.
# SELFTEST_BEAM=1 asserts the unpaired beam readout after the wrench pairs two
# advanced connectors, so the beam check is proven fail-capable; SELFTEST=beam
# (a family name instead of 1) selects it, so the hosted inverted leg can name
# the family. SELFTEST_MULTICARD=1 asserts the second card's target stayed empty
# after a node overclocker let both operate, so the multi-card check is proven
# fail-capable; SELFTEST=multicard selects it. SELFTEST_PERCARD=1 asserts the
# second card's stone target stayed empty while its own stone filter moved
# stone, so the per-card check is proven fail-capable; SELFTEST=percard selects
# it. SELFTEST_NODEMENUINDEX=1 asserts card 0 was overclocked by the node menu
# after the selector was moved to card 1, so the node-menu index check is
# proven fail-capable; SELFTEST=nodemenuindex selects it. SELFTEST_NODEMENURIGHT=1
# asserts the card menu a right-click opened belongs to card 0 instead of the
# selector's card 1, so the right-click routing is proven fail-capable;
# SELFTEST=nodemenu-right selects it. SELFTEST_NODEOVERCLOCK=1 asserts the node
# overclocker item did not install (the readout stayed 0) after the right-click,
# so the item's install check is proven fail-capable; SELFTEST=nodeoverclock
# selects it. SELFTEST_NODEOVERCLOCKMENU=1 asserts the node overclocker did not
# install (the readout stayed 0) after the node-menu slot click, so the
# item-backed slot is proven fail-capable; SELFTEST=nodeoverclockmenu selects
# it. SELFTEST_NODEOVERCLOCKSHIFT=1 asserts the node overclocker did not
# install (the readout stayed 0) after the shift-click, so the whole-stack
# move is proven fail-capable; SELFTEST=nodeoverclockshift selects it.
# SELFTEST_CARDOVERCLOCK=1 asserts the card overclocker did not install (the
# readout stayed at 20 ticks) after the shift-click, so the card slot's
# whole-stack move is proven fail-capable; SELFTEST=cardoverclock selects it.
# SELFTEST_OVERCLOCKCAP=1 asserts the zero-overclocker card at rate 64 moved a
# full stack in its window, so the extract-amount ceiling is proven
# fail-capable; SELFTEST=overclockcap selects it. SELFTEST_DRAG=1 asserts the
# readout stayed unchanged after the quick-craft drag, so the drag's share is
# proven fail-capable; SELFTEST=drag selects it. SELFTEST_NODEDRAG=1 asserts the
# node menu's readout stayed unchanged after its quick-craft drag, so the node
# slot's share is proven fail-capable; SELFTEST=nodedrag selects it.
# SELFTEST_REDSTONECARD=1 asserts the readout stayed `east insert channel 0`
# after the redstone card item's right-click install, so the item install is
# proven fail-capable; SELFTEST=redstonecard selects it.
# SELFTEST_FILTERMODE=1 clears deny while asserting the denied tag stone stayed
# out, so the filter-mode check is proven fail-capable; SELFTEST=filtermode
# selects it. SELFTEST_INSERTFILTERMODE=1 does the same on the insert side;
# SELFTEST=insertfiltermode selects it. SELFTEST_INSERTFILTERLIST=1 installs
# only the first entry of IFZ's two-entry insert filter while asserting both
# moved, so the insert-side union check is proven fail-capable;
# SELFTEST=insertfilterlist selects it. SELFTEST_INSERTFILTERCOUNT=1 pre-loads
# the insert target above the count filter's amount while asserting the target
# stayed unchanged, so the insert-side count cap is proven fail-capable;
# SELFTEST=insertfiltercount selects it. SELFTEST_EXTRACTFILTERCOUNT=1 resets
# the extract rig and asserts the source stayed at its pre-load 20, so the
# extract-side keep rule is proven fail-capable; SELFTEST=extractfiltercount
# selects it.
# Any such
# run must end non-zero; that
# proves the check can fail.
#
# Every mod command is typed with `ctl chat "/cmd"` because `ctl command` runs
# the console path and bypasses the mod's command hook.
set -euo pipefail
export LC_ALL=C

CLONE=${CLONE:-$PWD}
PORT=${PORT:-$CLONE}
CTL=${CTL:-$CLONE/ports/_shared/bin/horizon-ee172b7/horizon-ctl}
GAME=${GAME:-}
CONTROL_GAME=${CONTROL_GAME:-}
HMOD=${HMOD:-$PORT/laserio.hmod}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.4.1}}
SOCK=${SOCK:-/tmp/opencode/laserio-e2e.sock}
SELFTEST=${SELFTEST:-0}
SELFTEST_FILTERS=${SELFTEST_FILTERS:-0}
SELFTEST_COUNTCAP=${SELFTEST_COUNTCAP:-0}
SELFTEST_STOCK=${SELFTEST_STOCK:-0}
SELFTEST_STOCKFILTERCOUNT=${SELFTEST_STOCKFILTERCOUNT:-0}
SELFTEST_SENSOR=${SELFTEST_SENSOR:-0}
SELFTEST_RSINPUT=${SELFTEST_RSINPUT:-0}
SELFTEST_STRONG=${SELFTEST_STRONG:-0}
SELFTEST_COUNTFILTER=${SELFTEST_COUNTFILTER:-0}
SELFTEST_SENSORFILTERCOUNT=${SELFTEST_SENSORFILTERCOUNT:-0}
SELFTEST_DENY=${SELFTEST_DENY:-0}
SELFTEST_OVERCLOCK=${SELFTEST_OVERCLOCK:-0}
SELFTEST_FILTERLIST=${SELFTEST_FILTERLIST:-0}
SELFTEST_FILTERMODE=${SELFTEST_FILTERMODE:-0}
SELFTEST_INSERTFILTERMODE=${SELFTEST_INSERTFILTERMODE:-0}
SELFTEST_INSERTFILTERLIST=${SELFTEST_INSERTFILTERLIST:-0}
SELFTEST_INSERTFILTERCOUNT=${SELFTEST_INSERTFILTERCOUNT:-0}
SELFTEST_EXTRACTFILTERCOUNT=${SELFTEST_EXTRACTFILTERCOUNT:-0}
SELFTEST_MENU=${SELFTEST_MENU:-0}
SELFTEST_CARDMENU=${SELFTEST_CARDMENU:-0}
SELFTEST_GUI=${SELFTEST_GUI:-0}
SELFTEST_LINK=${SELFTEST_LINK:-0}
SELFTEST_BEAM=${SELFTEST_BEAM:-0}
SELFTEST_MULTICARD=${SELFTEST_MULTICARD:-0}
SELFTEST_PERCARD=${SELFTEST_PERCARD:-0}
SELFTEST_NODEMENUINDEX=${SELFTEST_NODEMENUINDEX:-0}
SELFTEST_NODEMENURIGHT=${SELFTEST_NODEMENURIGHT:-0}
SELFTEST_NODEOVERCLOCK=${SELFTEST_NODEOVERCLOCK:-0}
SELFTEST_NODEOVERCLOCKMENU=${SELFTEST_NODEOVERCLOCKMENU:-0}
SELFTEST_NODEOVERCLOCKSHIFT=${SELFTEST_NODEOVERCLOCKSHIFT:-0}
SELFTEST_CARDOVERCLOCK=${SELFTEST_CARDOVERCLOCK:-0}
SELFTEST_OVERCLOCKCAP=${SELFTEST_OVERCLOCKCAP:-0}
SELFTEST_DRAG=${SELFTEST_DRAG:-0}
SELFTEST_NODEDRAG=${SELFTEST_NODEDRAG:-0}
SELFTEST_REDSTONECARD=${SELFTEST_REDSTONECARD:-0}
# A family name in SELFTEST selects that family's inversion (the hosted
# inverted leg dispatches SELFTEST=<family>): `beam` inverts the CLIENT phase,
# `multicard` inverts MULTICARD's second-card assertion.
case "$SELFTEST" in
    beam) SELFTEST_BEAM=1 ;;
    multicard) SELFTEST_MULTICARD=1 ;;
    percard) SELFTEST_PERCARD=1 ;;
    nodemenuindex) SELFTEST_NODEMENUINDEX=1 ;;
    nodemenu-right) SELFTEST_NODEMENURIGHT=1 ;;
    nodeoverclock) SELFTEST_NODEOVERCLOCK=1 ;;
    nodeoverclockmenu) SELFTEST_NODEOVERCLOCKMENU=1 ;;
    nodeoverclockshift) SELFTEST_NODEOVERCLOCKSHIFT=1 ;;
    cardoverclock) SELFTEST_CARDOVERCLOCK=1 ;;
    overclockcap) SELFTEST_OVERCLOCKCAP=1 ;;
    drag) SELFTEST_DRAG=1 ;;
    nodedrag) SELFTEST_NODEDRAG=1 ;;
    filtermode) SELFTEST_FILTERMODE=1 ;;
    insertfiltermode) SELFTEST_INSERTFILTERMODE=1 ;;
    insertfilterlist) SELFTEST_INSERTFILTERLIST=1 ;;
    insertfiltercount) SELFTEST_INSERTFILTERCOUNT=1 ;;
    extractfiltercount) SELFTEST_EXTRACTFILTERCOUNT=1 ;;
    stockfiltercount) SELFTEST_STOCKFILTERCOUNT=1 ;;
    sensorfiltercount) SELFTEST_SENSORFILTERCOUNT=1 ;;
    redstonecard) SELFTEST_REDSTONECARD=1 ;;
esac
KEEP=${KEEP:-0}
WORLD=LaserIOE2E
CONTROL_WORLD=LaserIOControl

[ -x "$CTL" ] || { echo "missing horizon-ctl: $CTL" >&2; exit 1; }
[ -n "$GAME" ] || {
    echo "missing GAME: point it at a launcher-built horizon-client that carries laserio" >&2
    echo "  horizon-launcher native-build $PORT --instance <i> --trust-native-code" >&2
    exit 1
}
[ -x "$GAME" ] || { echo "missing horizon-client: $GAME" >&2; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES" >&2; exit 1; }

SCRATCH=$(mktemp -d /tmp/opencode/laserio-home.XXXXXX)
export HORIZON_HOME=$SCRATCH/game
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1
mkdir -p "$(dirname "$SOCK")" "$XDG_CONFIG_HOME"
rm -f "$SOCK"

ctl() { "$CTL" --socket "$SOCK" "$@"; }
say() { ctl chat "/$1" >/dev/null; }
fail() { echo "FAIL: $*" >&2; ctl logs --lines 80 >&2 || true; exit 1; }

# How many of ITEM the player carries.
inv_count() {
    ctl inventory \
        | jq -r --arg i "$1" '[((.hotbar // [])[]), ((.main // [])[])]
            | map(select(. != null and .item == $i)) | map(.count) | add // 0'
}

# count X Y Z ITEM: how many of ITEM the container at X,Y,Z holds.
count() {
    ctl container "$1" "$2" "$3" \
        | jq -r --arg i "$4" '[.slots[] | select(.item == $i) | .count] | add // 0'
}

# The `/laserio info` line for a node, echoed and matched by TEXT.
expect_info() { # expect_info X Y Z TEXT
    say "laserio info $1 $2 $3"
    ctl wait 3 >/dev/null
    lines=$(ctl messages 16 | jq -r '.chat[]' | grep "at $1,$2,$3:" | head -16)
    echo "$lines" | sed 's/^/  /'
    echo "$lines" | grep -q -- "$4" || fail "expected /laserio info to say '$4'"
}

# Sample the target chest's count every half second for SECONDS and return the
# number of changes, failing unless every change is exactly AMOUNT items.
sample_operations() { # sample_operations X Y Z ITEM SECONDS AMOUNT
    local before after step i steps=0
    before=$(count "$1" "$2" "$3" "$4")
    step=$(( $5 * 2 ))
    for i in $(seq 1 "$step"); do
        sleep 0.5
        after=$(count "$1" "$2" "$3" "$4")
        if [ "$after" != "$before" ]; then
            [ $(( after - before )) -eq "$6" ] \
                || fail "one operation moved $(( after - before )) items, not $6"
            steps=$(( steps + 1 ))
            before=$after
        fi
    done
    echo "$steps"
}

cleanup() {
    local status=$?
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    if [ "$KEEP" = 1 ]; then
        echo "kept scratch: $SCRATCH" >&2
    else
        rm -rf "$SCRATCH" 2>/dev/null || true
    fi
    echo "EXIT:$status"
}
trap cleanup EXIT

launch() { # launch [extra args]
    rm -f "$SOCK"
    cd "$SCRATCH"
    local game=${LAUNCH_GAME:-$GAME}
    # `--offscreen`, not `--headless`: the recipe leg opens a crafting-table menu,
    # and a headless client has no screen for `ctl screen` to answer from (it times
    # out). The offscreen renderer keeps the run unattended.
    local args=(--game "$game" --world "${WORLD_NAME:-$WORLD}" --seed 20261105 --creative
                --offscreen --wait --resources "$RES")
    echo "  launch: $(basename "$game"), no --dev-mod: the package carries its content" >&2
    "$CTL" --socket "$SOCK" launch "${args[@]}" "$@" >/dev/null
    ctl wait-ready 120 >/dev/null
    ctl wait 40
}

# A stone floor at y=99 in the End with clear air above, the player on it.
arena() {
    ctl command "execute in minecraft:the_end run tp @s 0.5 100 3.5"
    local loaded=false
    for _ in $(seq 1 120); do
        ctl wait 5
        if [ "$(ctl block 0 99 0 | jq -r '.loaded // false')" = true ]; then
            loaded=true
            break
        fi
    done
    [ "$loaded" = true ] || fail "the End arena chunk never loaded"
    ctl command "execute in minecraft:the_end run fill -8 99 -8 44 99 8 minecraft:stone"
    ctl command "execute in minecraft:the_end run fill -8 100 -8 44 108 8 minecraft:air"
    ctl command "execute in minecraft:the_end run kill @e[type=!player]"
    ctl wait 20
}

block_at() { # block_at X Z BLOCK
    ctl command "execute in minecraft:the_end run setblock $1 100 $2 $3"
}

# tp_to X Y Z: server-side teleport onto solid ground in the End. At 26.4.1 the
# client-only `ctl tp` is re-synced back by the server, so the move goes through
# the teleport command; the player first arrives above the target so its chunk
# loads, a small stone floor is laid at y=99 (a stand over the void would fall
# and die before a later interact), then the player lands at the requested y.
tp_to() { # X Y Z
    local x=$1 y=$2 z=$3 out bx bz
    bx=$(python3 -c "import math,sys; print(math.floor(float(sys.argv[1])))" "$x")
    bz=$(python3 -c "import math,sys; print(math.floor(float(sys.argv[1])))" "$z")
    ctl command "execute in minecraft:the_end run tp @s $x 115 $z" >/dev/null
    ctl wait 4 >/dev/null
    for _ in $(seq 1 20); do
        out=$(ctl command "execute in minecraft:the_end run fill $((bx-3)) 99 $((bz-3)) $((bx+3)) 99 $((bz+3)) minecraft:stone" 2>&1)
        case "$out" in
            *"not loaded"*|*"unknown"*|*"error"*|*"Error"*) ctl wait 2 >/dev/null ;;
            *) break ;;
        esac
    done
    ctl command "execute in minecraft:the_end run tp @s $x $y $z" >/dev/null
    ctl wait 4 >/dev/null
}

# shot_look X Y Z: aim the frame at a block. If the face-aim ray is refused
# (a neighbour grazing the sight line), turn to its centre so the frame is
# still taken, and log the refusal instead of aborting the run.
shot_look() { # X Y Z
    local out
    if out=$(ctl look-at-block "$1" "$2" "$3" 2>&1); then return 0; fi
    echo "  look-at-block $1,$2,$3 refused: $out; aiming at the centre" >&2
    out=$(ctl look-at "$1.5" "$2.5" "$3.5" 2>&1) || echo "  look-at centre refused: $out" >&2
    return 0
}

# interact_retry X Y Z FACE: a use-on-block right-click retried while the
# server-side aim/use is still catching up with a teleport or a slot select
# (the measured race hold_wrench documents). Fails after ten attempts,
# printing the last reply.
interact_retry() {
    local out
    for _ in $(seq 1 10); do
        out=$(ctl interact "$1" "$2" "$3" "$4" 2>&1) && return 0
        ctl wait 2 >/dev/null
    done
    echo "  last interact reply: $out" >&2
    return 1
}

# The negative control: an unmodded client of the same build. Both ids must be
# unknown there, so the blocks, the items and the transfer demonstrably come from
# this package and not from anything else on disk. Skipped (and said so) when no
# `CONTROL_GAME` is given.
control_leg() {
    if [ -z "$CONTROL_GAME" ]; then
        echo "== control: skipped (set CONTROL_GAME=<unmodded client> to run it) =="
        return
    fi
    [ -x "$CONTROL_GAME" ] || fail "missing CONTROL_GAME: $CONTROL_GAME"
    echo "== control: the same build with no laserio =="
    LAUNCH_GAME=$CONTROL_GAME WORLD_NAME=$CONTROL_WORLD launch
    arena
    setblock=$(ctl command "setblock 4 100 0 laserio:laser_node")
    echo "  setblock reply: $setblock"
    case "$setblock" in
        *"Unknown block"*|*"unknown block"*|*"error"*) ;;
        *) fail "the control game knew laserio:laser_node, so the content did not come from this package" ;;
    esac
    give=$(ctl command "give @s laserio:card_item 1")
    echo "  give reply: $give"
    case "$give" in
        *"Unknown item"*|*"unknown item"*|*"error"*|*"not found"*) ;;
        *) fail "the control game knew laserio:card_item, so the content did not come from this package" ;;
    esac
    name=$(ctl block 4 100 0 | jq -r '.state // .name // "unknown"')
    [ "$name" = "minecraft:air" ] || fail "the control game holds $name, so the block id was known"
    echo "  without the package: no block, no item (block 4,100,0 = $name)"
    ctl quit >/dev/null 2>&1 || true
}

echo "== launch (The End arena; one package, code and content together) =="
control_leg
launch
arena

echo "== build the nodes, connectors and chests =="
block_at 0 0 minecraft:chest
block_at 1 0 laserio:laser_node
block_at 2 0 laserio:laser_connector
block_at 3 0 minecraft:chest

block_at 7 0 minecraft:chest
block_at 8 0 laserio:laser_node
block_at 9 0 laserio:laser_connector
block_at 10 0 minecraft:chest

block_at 13 0 minecraft:chest
block_at 14 0 laserio:laser_node
block_at 16 0 laserio:laser_connector
block_at 17 0 minecraft:chest

block_at 23 0 minecraft:chest
block_at 24 0 laserio:laser_node
block_at 25 0 laserio:laser_connector
block_at 26 0 minecraft:chest

block_at 32 0 laserio:laser_node
ctl wait 6

node=$(ctl block 1 100 0 | jq -r '.state // .name // "unknown"')
echo "  node at 1,100,0: $node"
case "$node" in
    laserio:laser_node*) ;;
    *) fail "the laser node did not register: $node" ;;
esac
connector=$(ctl block 2 100 0 | jq -r '.state // .name // "unknown"')
echo "  connector at 2,100,0: $connector"
case "$connector" in
    laserio:laser_connector*) ;;
    *) fail "the laser connector did not register: $connector" ;;
esac

ctl container 0 100 0 minecraft:stone 20 >/dev/null
ctl container 7 100 0 minecraft:stone 4 >/dev/null
ctl container 13 100 0 minecraft:stone 4 >/dev/null
ctl container 23 100 0 minecraft:stone 4 >/dev/null
for _ in $(seq 1 27); do ctl container 26 100 0 minecraft:dirt 64 >/dev/null; done
[ "$(ctl container 26 100 0 | jq '[.slots[] | select(. == null)] | length')" = 0 ] \
    || fail "the full target chest is not full"
ctl wait 4

echo "== A: a card moves 20 stone through the connector =="
say "laserio card 1 100 0 west"
ctl wait 2 >/dev/null
say "laserio mode 1 100 0 west extract"
ctl wait 2 >/dev/null
say "laserio face 2 100 0 east"
ctl wait 2 >/dev/null
expect_info 1 100 0 "west extract channel 0"
expect_info 1 100 0 "1 item(s) every 20 ticks"
expect_info 1 100 0 "targets 2,100,0 east"
expect_info 2 100 0 "facing east"
echo "  source before: $(count 0 100 0 minecraft:stone), target before: $(count 3 100 0 minecraft:stone)"
# The move is extract -> insert inside one transaction, so a read that straddles the
# tick can see an item in neither chest. Poll for the settled total: nothing may be
# created or lost (a real loss never comes back).
total=0
for _ in $(seq 1 20); do
    total=$(( $(count 0 100 0 minecraft:stone) + $(count 3 100 0 minecraft:stone) ))
    [ "$total" = 20 ] && break
    sleep 0.25
done
[ "$total" = 20 ] || fail "the source and target chests together hold $total stone, not 20"

steps=$(sample_operations 3 100 0 minecraft:stone 8 1)
echo "  $steps operations in 8 s at 1 item each: source $(count 0 100 0 minecraft:stone), target $(count 3 100 0 minecraft:stone)"
if [ "$SELFTEST" = 1 ]; then
    [ "$(count 3 100 0 minecraft:stone)" = 0 ] \
        || fail "SELFTEST: the target chest holds $(count 3 100 0 minecraft:stone) stone, so the check is alive"
else
    [ "$steps" -ge 5 ] || fail "only $steps operation(s) in 8 s, expected 5 to 11"
    [ "$steps" -le 11 ] || fail "$steps operations in 8 s: the card is not one per 20 ticks"
fi
for _ in $(seq 1 60); do
    [ "$(count 3 100 0 minecraft:stone)" = 20 ] && break
    sleep 0.5
done
echo "  source after: $(count 0 100 0 minecraft:stone), target after: $(count 3 100 0 minecraft:stone)"
[ "$(count 0 100 0 minecraft:stone)" = 0 ] || fail "the source chest is not empty"
[ "$(count 3 100 0 minecraft:stone)" = 20 ] || fail "the target chest did not receive all 20 stone"

echo "== A2: /laserio rate 4 moves four items per operation =="
# Set the rate *before* the refill: the source then holds a multiple of four, so
# every operation the sample sees is a full four and the tail (which upstream also
# moves in part) is exactly the last one, not a 3-item step in the window.
say "laserio rate 1 100 0 west 4"
ctl wait 2 >/dev/null
expect_info 1 100 0 "4 item(s) every 20 ticks"
ctl container 0 100 0 minecraft:stone 20 >/dev/null
ctl wait 2
steps=$(sample_operations 3 100 0 minecraft:stone 6 4)
echo "  $steps operations in 6 s at 4 items each: target $(count 3 100 0 minecraft:stone)"
[ "$steps" -ge 3 ] || fail "only $steps operation(s) in 6 s, expected 3 to 8"
[ "$steps" -le 8 ] || fail "$steps operations in 6 s: the card is not one per 20 ticks"
for _ in $(seq 1 60); do
    [ "$(count 3 100 0 minecraft:stone)" = 40 ] && break
    sleep 0.5
done
[ "$(count 0 100 0 minecraft:stone)" = 0 ] || fail "the source chest is not empty at rate 4"
[ "$(count 3 100 0 minecraft:stone)" = 40 ] || fail "the target chest did not receive 40 stone at rate 4"

echo "== B: a node without a card moves nothing (control) =="
say "laserio face 9 100 0 east"
ctl wait 3 >/dev/null
ctl wait 80 >/dev/null
expect_info 8 100 0 "cards none"
echo "  source: $(count 7 100 0 minecraft:stone), target: $(count 10 100 0 minecraft:stone)"
[ "$(count 7 100 0 minecraft:stone)" = 4 ] || fail "the cardless source lost stone"
[ "$(count 10 100 0 minecraft:stone)" = 0 ] || fail "stone moved without a card"

echo "== C: a card whose network has no connector moves nothing (control) =="
say "laserio card 14 100 0 west"
say "laserio mode 14 100 0 west extract"
say "laserio face 16 100 0 east"
ctl wait 3 >/dev/null
expect_info 14 100 0 "targets none"
ctl wait 80 >/dev/null
echo "  source: $(count 13 100 0 minecraft:stone), target: $(count 17 100 0 minecraft:stone)"
[ "$(count 13 100 0 minecraft:stone)" = 4 ] || fail "the unlinked source lost stone"
[ "$(count 17 100 0 minecraft:stone)" = 0 ] || fail "stone moved to an unlinked connector"

echo "== D: a full target refuses the items (control) =="
say "laserio card 24 100 0 west"
say "laserio mode 24 100 0 west extract"
say "laserio face 25 100 0 east"
ctl wait 3 >/dev/null
expect_info 24 100 0 "targets 25,100,0 east"
ctl wait 80 >/dev/null
echo "  source: $(count 23 100 0 minecraft:stone), target stone: $(count 26 100 0 minecraft:stone), target dirt: $(count 26 100 0 minecraft:dirt)"
[ "$(count 23 100 0 minecraft:stone)" = 4 ] || fail "the source lost stone into a full target"
[ "$(count 26 100 0 minecraft:stone)" = 0 ] || fail "the full target took stone"
[ "$(count 26 100 0 minecraft:dirt)" = 1728 ] || fail "the full target lost its dirt"

echo "== D3: a full target cannot drain an extraction-only source (a furnace output) =="
# The finding on 0.2.0: an extract card took from the source first and put the
# refusal back, but a furnace's output slot is extraction-only, so the ingot was
# lost. The move now takes no more than the destination has room for.
block_at 43 0 minecraft:furnace
block_at 44 0 laserio:laser_node
block_at 45 0 laserio:laser_connector
block_at 46 0 minecraft:chest
ctl wait 6
ctl command "execute in minecraft:the_end run item replace block 43 100 0 container.2 with minecraft:iron_ingot 1" >/dev/null
for _ in $(seq 1 27); do ctl container 46 100 0 minecraft:dirt 64 >/dev/null; done
ctl wait 4
[ "$(count 43 100 0 minecraft:iron_ingot)" = 1 ] || fail "the furnace output was not primed"
say "laserio card 44 100 0 west"
say "laserio mode 44 100 0 west extract"
say "laserio face 45 100 0 east"
ctl wait 3 >/dev/null
expect_info 44 100 0 "targets 45,100,0 east"
ctl wait 90 >/dev/null
[ "$(count 43 100 0 minecraft:iron_ingot)" = 1 ] \
    || fail "the furnace output lost its iron ingot into a full target"
[ "$(count 46 100 0 minecraft:iron_ingot)" = 0 ] \
    || fail "the full target took the furnace's iron ingot"
echo "  furnace output kept its ingot; the full target took nothing"

echo "== D2: an empty earlier slot does not stall the network =="
# A source chest whose slot 0 is empty and slot 1 holds the stone: the first
# item type is in slot 1, so the transfer must still run.
block_at 33 0 minecraft:chest
block_at 34 0 laserio:laser_node
block_at 35 0 laserio:laser_connector
block_at 36 0 minecraft:chest
ctl wait 6
ctl container 33 100 0 minecraft:stone 4 >/dev/null
ctl command "execute in minecraft:the_end run item replace block 33 100 0 container.0 with minecraft:stone 4" >/dev/null
ctl command "execute in minecraft:the_end run item replace block 33 100 0 container.1 with minecraft:air" >/dev/null
ctl wait 4
[ "$(count 33 100 0 minecraft:stone)" = 4 ] || fail "the source chest's slot 0 was not filled"
# Move the four stone to slot 1, leaving slot 0 empty.
ctl command "execute in minecraft:the_end run item replace block 33 100 0 container.1 from block 33 100 0 container.0" >/dev/null
ctl command "execute in minecraft:the_end run item replace block 33 100 0 container.0 with minecraft:air" >/dev/null
ctl wait 4
say "laserio card 34 100 0 west"
say "laserio mode 34 100 0 west extract"
say "laserio face 35 100 0 east"
ctl wait 3 >/dev/null
expect_info 34 100 0 "targets 35,100,0 east"
for _ in $(seq 1 60); do
    [ "$(count 36 100 0 minecraft:stone)" = 4 ] && break
    sleep 0.5
done
echo "  source: $(count 33 100 0 minecraft:stone), target: $(count 36 100 0 minecraft:stone)"
[ "$(count 36 100 0 minecraft:stone)" = 4 ] \
    || fail "an empty first slot stalled the network: the target got $(count 36 100 0 minecraft:stone)"

echo "== E: the card, its mode and its rate survive a relaunch =="
ctl quit >/dev/null
sleep 2
launch
expect_info 1 100 0 "west extract channel 0"
expect_info 1 100 0 "4 item(s) every 20 ticks"
expect_info 1 100 0 "targets 2,100,0 east"

echo "== F: right-clicking a node with an item card places it (upstream's path) =="
tp_to 32.5 100 3.5
ctl give laserio:card_item 1 >/dev/null
ctl wait 4
slot=$(ctl inventory | jq -r '(.hotbar // []) | to_entries[] | select((.value.item // "") == "laserio:card_item") | (.key + 1)' | head -1)
[ -n "$slot" ] || fail "no item card in the player's hotbar"
ctl select "$slot" >/dev/null
# A select right before an interact can still send the old slot's use
# (measured race, the same one hold_wrench documents): wait until the
# server sees the card in the held slot before right-clicking the node.
ctl wait 4 >/dev/null
[ "$(ctl inventory | jq -r --argjson s "$slot" '.hotbar[$s - 1].item // empty')" = laserio:card_item ] \
    || fail "the item card is not the held item after select"
echo "  advanced connector known after the relaunch: $(ctl command 'setblock 30 100 5 laserio:laser_connector_advanced')"
interact_retry 32 100 0 south || fail "the right-click on the node at 32,100,0 failed"
ctl wait 3 >/dev/null
expect_info 32 100 0 "south insert channel 0"

echo "== H: channels route an extract card to the insert cards on its channel =="
# 50 chest | 51 node A (west extract, channel 3) | 52 node B (north insert,
# channel 3) | 53 connector | 54 node C (north insert, channel 0), one chest
# north of B and of C.
block_at 50 0 minecraft:chest
block_at 51 0 laserio:laser_node
block_at 52 0 laserio:laser_node
block_at 53 0 laserio:laser_connector
block_at 54 0 laserio:laser_node
block_at 52 -1 minecraft:chest
block_at 54 -1 minecraft:chest
ctl wait 6
ctl container 50 100 0 minecraft:stone 20 >/dev/null
say "laserio face 53 100 0 south"
say "laserio card 51 100 0 west"
say "laserio mode 51 100 0 west extract"
say "laserio channel 51 100 0 west 3"
say "laserio card 52 100 0 north"
say "laserio channel 52 100 0 north 3"
say "laserio card 54 100 0 north"
ctl wait 3 >/dev/null
expect_info 51 100 0 "west extract channel 3"
expect_info 51 100 0 "52,100,0 north channel 3"
expect_info 51 100 0 "54,100,0 north channel 0"
for _ in $(seq 1 80); do
    [ "$(count 52 100 -1 minecraft:stone)" = 20 ] && break
    sleep 0.5
done
echo "  channel 3: source $(count 50 100 0 minecraft:stone), target $(count 52 100 -1 minecraft:stone); channel 0: target $(count 54 100 -1 minecraft:stone)"
if [ "${SELFTEST_CHANNELS:-0}" = 1 ]; then
    # The inverse of the routing claim: the channel-0 card *must* have received
    # something for this run to pass, so a working package fails the selftest.
    [ "$(count 54 100 -1 minecraft:stone)" != 0 ] \
        || fail "SELFTEST: the channel-0 card received nothing, so the routing check is alive"
else
    [ "$(count 50 100 0 minecraft:stone)" = 0 ] || fail "the extract card left stone behind on its own channel"
    [ "$(count 52 100 -1 minecraft:stone)" = 20 ] \
        || fail "the insert card on channel 3 received $(count 52 100 -1 minecraft:stone) of 20 stone"
    [ "$(count 54 100 -1 minecraft:stone)" = 0 ] \
        || fail "the insert card on channel 0 took $(count 54 100 -1 minecraft:stone) stone from an extract card on channel 3"
fi

echo "== H2: a channel with no destination extracts nothing =="
ctl container 50 100 0 minecraft:stone 20 >/dev/null
say "laserio channel 52 100 0 north 5"
ctl wait 4 >/dev/null
expect_info 52 100 0 "north insert channel 5"
ctl wait 120 >/dev/null
echo "  source $(count 50 100 0 minecraft:stone), channel 3 card $(count 52 100 -1 minecraft:stone), channel 0 card $(count 54 100 -1 minecraft:stone)"
[ "$(count 50 100 0 minecraft:stone)" = 20 ] \
    || fail "an extract card on channel 3 moved stone with no destination on channel 3"
[ "$(count 54 100 -1 minecraft:stone)" = 0 ] \
    || fail "a channel-0 card took stone from an extract card on channel 3"

echo "== H3: the same card receives once it is on the extract card's channel =="
say "laserio channel 54 100 0 north 3"
ctl wait 4 >/dev/null
expect_info 54 100 0 "north insert channel 3"
for _ in $(seq 1 80); do
    [ "$(count 54 100 -1 minecraft:stone)" = 20 ] && break
    sleep 0.5
done
echo "  channel 3 target now $(count 54 100 -1 minecraft:stone), source $(count 50 100 0 minecraft:stone)"
[ "$(count 54 100 -1 minecraft:stone)" = 20 ] \
    || fail "the card moved to channel 3 received $(count 54 100 -1 minecraft:stone) of 20 stone"
[ "$(count 50 100 0 minecraft:stone)" = 0 ] || fail "stone stayed in the source after a matching channel appeared"

echo "== I: a basic filter moves only the filtered item =="
tp_to 58.5 100 3.5
block_at 60 0 minecraft:chest
block_at 61 0 laserio:laser_node
block_at 62 0 laserio:laser_connector
block_at 63 0 minecraft:chest
ctl wait 6
ctl container 60 100 0 minecraft:stone 20 >/dev/null
ctl command "execute in minecraft:the_end run item replace block 60 100 0 container.1 with minecraft:dirt 20" >/dev/null
ctl wait 4
echo "  source before: stone $(count 60 100 0 minecraft:stone), dirt $(count 60 100 0 minecraft:dirt)"
[ "$(count 60 100 0 minecraft:stone)" = 20 ] || fail "the filter rig's source stone was not primed"
[ "$(count 60 100 0 minecraft:dirt)" = 20 ] || fail "the filter rig's source dirt was not primed"
say "laserio card 61 100 0 west"
if [ "$SELFTEST_FILTERS" = 1 ]; then
    # Absent-item inversion: filter to gravel, which the source does not hold.
    # Nothing may move, so the "dirt moved" claim below must fail this run.
    say "laserio filter 61 100 0 west item minecraft gravel"
else
    say "laserio filter 61 100 0 west item minecraft dirt"
fi
# Filter before extract mode: an operation between the two would take the
# unfiltered first stack (the race that failed an inverted leg at I).
say "laserio mode 61 100 0 west extract"
say "laserio face 62 100 0 east"
ctl wait 3 >/dev/null
expect_info 61 100 0 "west filter item:minecraft:"
ctl wait 60 >/dev/null
for _ in $(seq 1 30); do
    [ "$(count 63 100 0 minecraft:dirt)" -ge 1 ] && break
    sleep 0.5
done
echo "  target container: $(ctl container 63 100 0)"
echo "  source container: $(ctl container 60 100 0)"
echo "  after 60+ ticks: source stone $(count 60 100 0 minecraft:stone), source dirt $(count 60 100 0 minecraft:dirt), target stone $(count 63 100 0 minecraft:stone), target dirt $(count 63 100 0 minecraft:dirt)"
if [ "$SELFTEST_FILTERS" = 1 ]; then
    [ "$(count 63 100 0 minecraft:dirt)" != 0 ] \
        || fail "SELFTEST_FILTERS: the absent-item filter moved nothing (source stone $(count 60 100 0 minecraft:stone), source dirt $(count 60 100 0 minecraft:dirt), target stone $(count 63 100 0 minecraft:stone), target dirt $(count 63 100 0 minecraft:dirt)), so the filter check is alive"
else
    [ "$(count 63 100 0 minecraft:stone)" = 0 ] \
        || fail "the filtered card took stone: target stone $(count 63 100 0 minecraft:stone)"
    [ "$(count 60 100 0 minecraft:stone)" = 20 ] \
        || fail "the filtered card took stone from the source: source stone $(count 60 100 0 minecraft:stone)"
    [ "$(count 63 100 0 minecraft:dirt)" -ge 1 ] \
        || fail "the filtered card moved no dirt in 60+ ticks"
    # Two chests cannot be read atomically: an operation can land between
    # the two `count` reads, so settle the total (a real loss never returns).
    total=0
    for _ in $(seq 1 20); do
        total=$(( $(count 60 100 0 minecraft:dirt) + $(count 63 100 0 minecraft:dirt) ))
        [ "$total" = 20 ] && break
        sleep 0.2
    done
    [ "$total" = 20 ] \
        || fail "dirt was created or lost across the filtered move: source $(count 60 100 0 minecraft:dirt), target $(count 63 100 0 minecraft:dirt), total $total"
fi

echo "== I2: the same rig unfiltered takes the first stack (differential) =="
tp_to 64.5 100 3.5
block_at 66 0 minecraft:chest
block_at 67 0 laserio:laser_node
block_at 68 0 laserio:laser_connector
block_at 69 0 minecraft:chest
ctl wait 6
ctl container 66 100 0 minecraft:stone 20 >/dev/null
ctl command "execute in minecraft:the_end run item replace block 66 100 0 container.1 with minecraft:dirt 20" >/dev/null
ctl wait 4
say "laserio card 67 100 0 west"
say "laserio mode 67 100 0 west extract"
say "laserio face 68 100 0 east"
ctl wait 60 >/dev/null
for _ in $(seq 1 30); do
    [ "$(count 69 100 0 minecraft:stone)" -ge 1 ] && break
    sleep 0.5
done
echo "  unfiltered: source stone $(count 66 100 0 minecraft:stone), target stone $(count 69 100 0 minecraft:stone), target dirt $(count 69 100 0 minecraft:dirt)"
[ "$(count 69 100 0 minecraft:stone)" -ge 1 ] \
    || fail "the unfiltered differential moved no stone"
[ "$(count 69 100 0 minecraft:dirt)" = 0 ] \
    || fail "the unfiltered differential took dirt before the stone in slot 0"

echo "== J: an insert card's count cap stops at exactly the cap =="
# Target pre-loaded with 18 dirt, insert card filtered to dirt with cap 20:
# only 2 more dirt may enter, however long the extract card keeps offering
# them (upstream's inserter-side `filterCount - alreadyInInv`).
tp_to 71.5 100 3.5
block_at 70 0 minecraft:chest
block_at 71 0 laserio:laser_node
block_at 72 0 laserio:laser_node
block_at 72 -1 minecraft:chest
ctl wait 6
ctl container 70 100 0 minecraft:dirt 20 >/dev/null
ctl container 72 100 -1 minecraft:dirt 18 >/dev/null
ctl wait 4
echo "  before: source dirt $(count 70 100 0 minecraft:dirt), target dirt (preload) $(count 72 100 -1 minecraft:dirt)"
[ "$(count 72 100 -1 minecraft:dirt)" = 18 ] || fail "the count-cap target was not pre-loaded with 18 dirt"
[ "$(count 70 100 0 minecraft:dirt)" = 20 ] || fail "the count-cap source was not primed with 20 dirt"
say "laserio card 71 100 0 west"
say "laserio mode 71 100 0 west extract"
say "laserio card 72 100 0 north"
say "laserio filter 72 100 0 north item minecraft dirt"
JCAP=20
if [ "$SELFTEST_COUNTCAP" = 1 ]; then
    # Cap below the preload: nothing may enter, so the "grew to exactly 20"
    # claim below must fail this run.
    JCAP=10
fi
say "laserio cap 72 100 0 north $JCAP"
ctl wait 3 >/dev/null
expect_info 72 100 0 "north filter item:minecraft:dirt"
expect_info 72 100 0 "north cap $JCAP"
ctl wait 80 >/dev/null
for _ in $(seq 1 30); do
    [ "$(count 72 100 -1 minecraft:dirt)" = 20 ] && break
    sleep 0.5
done
echo "  target container: $(ctl container 72 100 -1)"
echo "  after 80+ ticks (cap $JCAP): source dirt $(count 70 100 0 minecraft:dirt), target dirt $(count 72 100 -1 minecraft:dirt)"
if [ "$SELFTEST_COUNTCAP" = 1 ]; then
    [ "$(count 72 100 -1 minecraft:dirt)" != 18 ] \
        || fail "SELFTEST_COUNTCAP: target stayed at $(count 72 100 -1 minecraft:dirt) dirt with cap 10 below preload 18 (source dirt $(count 70 100 0 minecraft:dirt)), so the count-cap check is alive"
else
    [ "$(count 72 100 -1 minecraft:dirt)" = 20 ] \
        || fail "the count cap did not fill the target to exactly 20 dirt: target $(count 72 100 -1 minecraft:dirt), source $(count 70 100 0 minecraft:dirt)"
    ctl wait 60 >/dev/null
    echo "  after 140+ ticks: source dirt $(count 70 100 0 minecraft:dirt), target dirt $(count 72 100 -1 minecraft:dirt)"
    [ "$(count 72 100 -1 minecraft:dirt)" = 20 ] \
        || fail "the target grew past its cap of 20 dirt: $(count 72 100 -1 minecraft:dirt)"
    [ "$(count 70 100 0 minecraft:dirt)" = 18 ] \
        || fail "the source did not keep the rest exact: source dirt $(count 70 100 0 minecraft:dirt), expected 18 (20 primed, 2 accepted)"
fi

echo "== EFCOUNT: an extract card's count filter keeps the count in the source =="
# The J rig, rebuilt: chest (70) - node (71, west EXTRACT) - node (72) -
# chest (72,100,-1, north INSERT). Upstream's extractor
# (`LaserNodeBE.sendItems`, `amtAllowedToRemove = amtInInv - filterCount`)
# removes only what the source holds above the count entry, so a count of 5
# keeps 5 dirt in the source however much room the target has.
ctl command "execute in minecraft:the_end run fill 67 99 -3 76 99 6 minecraft:stone" >/dev/null
tp_to 71.5 100 3.5
efc_reset() { # efc_reset X Y Z: a fresh chest there (drops cleared)
    ctl command "execute in minecraft:the_end run setblock $1 $2 $3 minecraft:chest destroy" >/dev/null
    ctl command "execute in minecraft:the_end run kill @e[type=item]" >/dev/null
    ctl wait 4
}
efc_reset 70 100 0
efc_reset 72 100 -1
ctl wait 6
say "laserio mode 71 100 0 west extract"
say "laserio rate 71 100 0 west 8"
say "laserio filterlist 72 100 0 north none"
say "laserio cap 72 100 0 north -1"
say "laserio filterlist 71 100 0 west count:minecraft:dirt:5"
ctl wait 3 >/dev/null
expect_info 71 100 0 "west extract channel 0"
expect_info 71 100 0 "west filter count:minecraft:dirt:5"
ctl container 70 100 0 minecraft:dirt 20 >/dev/null
ctl wait 40 >/dev/null
for _ in $(seq 1 60); do
    [ "$(count 72 100 -1 minecraft:dirt)" -ge 15 ] && break
    sleep 0.5
done
ctl wait 40 >/dev/null
efc_source_dirt=$(count 70 100 0 minecraft:dirt)
efc_target_dirt=$(count 72 100 -1 minecraft:dirt)
echo "  after count 5: source dirt $efc_source_dirt, target dirt $efc_target_dirt"
echo "  source container: $(ctl container 70 100 0)"
[ "$efc_source_dirt" = 5 ] \
    || fail "the extract count filter did not keep 5 dirt in the source: source dirt $efc_source_dirt"
[ "$efc_target_dirt" = 15 ] \
    || fail "the extract count filter did not send the 15 above the count: target dirt $efc_target_dirt"
if [ -n "${SHOT_DIR:-}" ]; then
    echo "  looking at the node for the frame"
    shot_look 71 100 0
    ctl wait 2 >/dev/null
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/laserio-extractfiltercount.png" >/dev/null || fail "the EFCOUNT screenshot failed"
    echo "  screenshot: $SHOT_DIR/laserio-extractfiltercount.png"
fi
if [ "$SELFTEST_EXTRACTFILTERCOUNT" = 1 ]; then
    # The inversion: the same rig and the same count entry, asserting the
    # source stayed at its pre-load 20 (as if its count filter held nothing
    # back at all). The working package keeps 5 and sends the 15 above it, so
    # this assertion fails EXIT:1 naming the source count.
    efc_reset 70 100 0
    efc_reset 72 100 -1
    ctl container 70 100 0 minecraft:dirt 20 >/dev/null
    ctl wait 4
    ctl wait 60 >/dev/null
    [ "$(count 70 100 0 minecraft:dirt)" = 20 ] \
        || fail "SELFTEST_EXTRACTFILTERCOUNT: source stayed at $(count 70 100 0 minecraft:dirt) dirt, not the asserted pre-load 20 (target dirt $(count 72 100 -1 minecraft:dirt)), so the extract count-filter check is alive (selftest: must fail)"
    echo "SELFTEST_EXTRACTFILTERCOUNT: the source stayed at 20 (selftest: must fail)"
fi

echo "== K: an NBT filter moves only stacks carrying the component =="
# Slot 0 is plain stone, slot 1 is dirt carrying a custom_name component:
# an `nbt:minecraft:custom_name` filter must skip the stone (and any plain
# stack) and take only the component-carrying dirt.
tp_to 75.5 100 3.5
block_at 74 0 minecraft:chest
block_at 75 0 laserio:laser_node
block_at 76 0 laserio:laser_connector
block_at 77 0 minecraft:chest
ctl wait 6
ctl container 74 100 0 minecraft:stone 20 >/dev/null
prime=$(ctl command "execute in minecraft:the_end run item replace block 74 100 0 container.1 with minecraft:dirt[minecraft:custom_name='marked'] 20")
echo "  prime component stack reply: $prime"
ctl wait 4
echo "  source container: $(ctl container 74 100 0)"
[ "$(count 74 100 0 minecraft:stone)" = 20 ] || fail "the NBT rig's source stone was not primed"
[ "$(count 74 100 0 minecraft:dirt)" = 20 ] || fail "the NBT rig's component dirt was not primed"
say "laserio card 75 100 0 west"
say "laserio filter 75 100 0 west nbt minecraft custom_name"
say "laserio mode 75 100 0 west extract"
say "laserio face 76 100 0 east"
ctl wait 3 >/dev/null
expect_info 75 100 0 "west filter nbt:minecraft:custom_name"
ctl wait 80 >/dev/null
for _ in $(seq 1 30); do
    [ "$(count 77 100 0 minecraft:dirt)" -ge 1 ] && break
    sleep 0.5
done
echo "  target container: $(ctl container 77 100 0)"
echo "  after 80+ ticks: source stone $(count 74 100 0 minecraft:stone), source dirt $(count 74 100 0 minecraft:dirt), target stone $(count 77 100 0 minecraft:stone), target dirt $(count 77 100 0 minecraft:dirt)"
[ "$(count 77 100 0 minecraft:stone)" = 0 ] \
    || fail "the NBT filter took plain stone: target stone $(count 77 100 0 minecraft:stone)"
[ "$(count 74 100 0 minecraft:stone)" = 20 ] \
    || fail "the NBT filter took stone from the source: source stone $(count 74 100 0 minecraft:stone)"
[ "$(count 77 100 0 minecraft:dirt)" -ge 1 ] \
    || fail "the NBT filter moved no component-carrying dirt in 80+ ticks"
# The two counts are sampled in separate ctl round-trips, so one operation
# landing between them reads 19 or 21 for a sample; a real loss never comes
# back, so poll for the settled conservation sum (phase A's pattern).
DIRT_SUM=0
for _ in $(seq 1 20); do
    DIRT_SUM=$(( $(count 74 100 0 minecraft:dirt) + $(count 77 100 0 minecraft:dirt) ))
    [ "$DIRT_SUM" = 20 ] && break
    sleep 0.5
done
[ "$DIRT_SUM" = 20 ] \
    || fail "component dirt was created or lost across the NBT-filtered move (source dirt $(count 74 100 0 minecraft:dirt), target dirt $(count 77 100 0 minecraft:dirt))"

echo "== S: a stock card keeps its inventory at exactly the stock level =="
# Source chest (80) behind an INSERT card on node 81; node 82 touches it and
# carries a STOCK card on its north side, facing the target chest (82,-1),
# pre-loaded with 18 dirt. With the stock level at 20 the stocker pulls only
# the missing 2 dirt from the source: after 60+ ticks the target holds
# exactly 20 and the source keeps the other 18 (upstream's count stocker
# takes min(level - already, extractAmt) per operation).
tp_to 81.5 100 3.5
block_at 80 0 minecraft:chest
block_at 81 0 laserio:laser_node
block_at 82 0 laserio:laser_node
block_at 82 -1 minecraft:chest
ctl wait 6
ctl container 80 100 0 minecraft:dirt 20 >/dev/null
ctl container 82 100 -1 minecraft:dirt 18 >/dev/null
ctl wait 4
echo "  before: source dirt $(count 80 100 0 minecraft:dirt), target dirt (preload) $(count 82 100 -1 minecraft:dirt)"
[ "$(count 82 100 -1 minecraft:dirt)" = 18 ] || fail "the stock target was not pre-loaded with 18 dirt"
[ "$(count 80 100 0 minecraft:dirt)" = 20 ] || fail "the stock source was not primed with 20 dirt"
say "laserio card 81 100 0 west"
say "laserio card 82 100 0 north"
say "laserio filter 82 100 0 north item minecraft dirt"
say "laserio mode 82 100 0 north stock"
SLEVEL=20
if [ "$SELFTEST_STOCK" = 1 ]; then
    # Stock level below the preload: nothing may be pulled, so the "grew
    # to exactly 20" claim below must fail this run.
    SLEVEL=10
fi
say "laserio stock 82 100 0 north $SLEVEL"
ctl wait 3 >/dev/null
expect_info 82 100 0 "north stock channel 0"
expect_info 82 100 0 "north filter item:minecraft:dirt"
expect_info 82 100 0 "north stock level $SLEVEL"
ctl wait 60 >/dev/null
for _ in $(seq 1 30); do
    [ "$(count 82 100 -1 minecraft:dirt)" = 20 ] && break
    sleep 0.5
done
echo "  target container: $(ctl container 82 100 -1)"
echo "  after 60+ ticks (stock level $SLEVEL): source dirt $(count 80 100 0 minecraft:dirt), target dirt $(count 82 100 -1 minecraft:dirt)"
if [ "$SELFTEST_STOCK" = 1 ]; then
    [ "$(count 82 100 -1 minecraft:dirt)" != 18 ] \
        || fail "SELFTEST_STOCK: target stayed at $(count 82 100 -1 minecraft:dirt) dirt with stock level 10 below preload 18 (source dirt $(count 80 100 0 minecraft:dirt)), so the stock check is alive"
else
    [ "$(count 82 100 -1 minecraft:dirt)" = 20 ] \
        || fail "the stock card did not fill the target to exactly its level 20: target $(count 82 100 -1 minecraft:dirt), source $(count 80 100 0 minecraft:dirt)"
    ctl wait 60 >/dev/null
    echo "  after 120+ ticks: source dirt $(count 80 100 0 minecraft:dirt), target dirt $(count 82 100 -1 minecraft:dirt)"
    [ "$(count 82 100 -1 minecraft:dirt)" = 20 ] \
        || fail "the target grew past its stock level of 20 dirt: $(count 82 100 -1 minecraft:dirt)"
    [ "$(count 80 100 0 minecraft:dirt)" = 18 ] \
        || fail "the source did not keep the rest exact: source dirt $(count 80 100 0 minecraft:dirt), expected 18 (20 primed, 2 pulled)"
fi

echo "== SFCOUNT: a stock card's level comes from its count filter entry =="
# The S rig, rebuilt: source chest (80) - node (81, west EXTRACT) - node (82,
# north STOCK) - target chest (82,100,-1). Upstream's stocker
# (LaserNodeBE.java:1372) reads getFilterAmt of the card's count filter as the
# level to keep, so `count:minecraft:dirt:20` with no explicit /laserio stock
# pulls only the 2 missing dirt and leaves 18 in the source.
tp_to 81.5 100 3.5
sfc_reset() { # sfc_reset X Y Z: a fresh chest there (drops cleared)
    ctl command "execute in minecraft:the_end run setblock $1 $2 $3 minecraft:chest destroy" >/dev/null
    ctl command "execute in minecraft:the_end run kill @e[type=item]" >/dev/null
    ctl wait 4
}
sfc_reset 80 100 0
sfc_reset 82 100 -1
ctl wait 6
# Both cards already exist from phase S: setting them again would add a
# second card and change the topology of the stock path.
say "laserio mode 81 100 0 west insert"
say "laserio filterlist 81 100 0 west none"
say "laserio stock 82 100 0 north -1"
say "laserio filterlist 82 100 0 north count:minecraft:dirt:20"
ctl wait 3 >/dev/null
expect_info 82 100 0 "north stock channel 0"
expect_info 82 100 0 "north filter count:minecraft:dirt:20"
ctl container 80 100 0 minecraft:dirt 20 >/dev/null
ctl container 82 100 -1 minecraft:dirt 18 >/dev/null
ctl wait 4
sfc_src=$(count 80 100 0 minecraft:dirt)
sfc_tgt=$(count 82 100 -1 minecraft:dirt)
echo "  before: source dirt $sfc_src, target dirt (preload) $sfc_tgt"
# A stock operation can land during these reads (the cadence is position-derived,
# so one item may already be in flight): allow the pre-load to shift by one while
# conserving all 38 primed dirt.
[ "$sfc_tgt" -ge 18 ] && [ "$sfc_tgt" -le 19 ] \
    || fail "the SFCOUNT target was not pre-loaded with 18 dirt: $sfc_tgt"
[ "$sfc_src" -ge 18 ] && [ "$sfc_src" -le 20 ] \
    || fail "the SFCOUNT source was not primed with 20 dirt: $sfc_src"
[ $(( sfc_src + sfc_tgt )) -eq 38 ] \
    || fail "the SFCOUNT rig lost primed dirt: source $sfc_src, target $sfc_tgt"
ctl wait 60 >/dev/null
for _ in $(seq 1 30); do
    [ "$(count 82 100 -1 minecraft:dirt)" = 20 ] && break
    sleep 0.5
done
echo "  target container: $(ctl container 82 100 -1)"
echo "  after count 20 (no explicit stock level): source dirt $(count 80 100 0 minecraft:dirt), target dirt $(count 82 100 -1 minecraft:dirt)"
if [ "$SELFTEST_STOCKFILTERCOUNT" = 1 ]; then
    # The inversion: assert the target stayed at its pre-load 18 (as if the
    # count filter supplied no level at all). The working composition pulls 2
    # to reach exactly 20, so this assertion fails EXIT:1 naming the target.
    [ "$(count 82 100 -1 minecraft:dirt)" = 18 ] \
        || fail "SELFTEST_STOCKFILTERCOUNT: target is $(count 82 100 -1 minecraft:dirt) dirt, not the asserted pre-load 18 (source dirt $(count 80 100 0 minecraft:dirt)), so the stock count-filter check is alive (selftest: must fail)"
    echo "SELFTEST_STOCKFILTERCOUNT: target stayed at 18 (selftest: must fail)"
else
    [ "$(count 82 100 -1 minecraft:dirt)" = 20 ] \
        || fail "the count-filter stock card did not fill the target to exactly 20 dirt: target $(count 82 100 -1 minecraft:dirt), source $(count 80 100 0 minecraft:dirt)"
    ctl wait 60 >/dev/null
    echo "  after 120+ ticks: source dirt $(count 80 100 0 minecraft:dirt), target dirt $(count 82 100 -1 minecraft:dirt)"
    [ "$(count 82 100 -1 minecraft:dirt)" = 20 ] \
        || fail "the target grew past the count-filter level of 20 dirt: $(count 82 100 -1 minecraft:dirt)"
    [ "$(count 80 100 0 minecraft:dirt)" = 18 ] \
        || fail "the source did not keep the rest exact: source dirt $(count 80 100 0 minecraft:dirt), expected 18 (20 primed, 2 pulled)"
    if [ -n "${SHOT_DIR:-}" ]; then
        echo "  looking at the stock node for the frame"
        shot_look 82 100 0
        ctl wait 2 >/dev/null
        mkdir -p "$SHOT_DIR"
        ctl screenshot "$SHOT_DIR/laserio-stockfiltercount.png" >/dev/null || fail "the SFCOUNT screenshot failed"
        echo "  screenshot: $SHOT_DIR/laserio-stockfiltercount.png"
    fi
fi

echo "== T: a sensor publishes its channel, an rsout card emits it, a high gate follows it =="
# Sensed chest (90) - node (91) - node (92) - lamp (93). Node 91's west card
# is a SENSOR (filter: dirt, channel 1, gate high — sensors are always
# enabled upstream); node 92's east card is RSOUT on channel 1, emitting the
# network's channel strength onto the lamp. Node 91's south card is an EXTRACT
# gated high on channel 1 (chest 91,1 -> node 92's north INSERT, chest
# 92,-1): with no sensor match the strength is 0 and the gate holds it shut.
# The player parks over the filled floor (x<=44) for this long phase, or the
# void beyond it kills them before the recipe leg.
tp_to 41.5 100 3.5
block_at 90 0 minecraft:chest
block_at 91 0 laserio:laser_node
block_at 92 0 laserio:laser_node
block_at 93 0 minecraft:redstone_lamp
block_at 91 1 minecraft:chest
block_at 92 -1 minecraft:chest
ctl wait 6
ctl container 90 100 0 minecraft:stone 20 >/dev/null
ctl container 91 100 1 minecraft:dirt 20 >/dev/null
ctl wait 4
say "laserio card 91 100 0 west"
say "laserio card 91 100 0 south"
say "laserio card 92 100 0 east"
say "laserio card 92 100 0 north"
say "laserio filter 91 100 0 west item minecraft dirt"
say "laserio gate 91 100 0 west high"
say "laserio mode 91 100 0 west sensor"
say "laserio channel 91 100 0 west 1"
say "laserio mode 92 100 0 east rsout"
say "laserio channel 92 100 0 east 1"
# Gate before extract mode: an ungated extract card can slip one operation
# in before its gate lands (the stock slice's filter-before-mode lesson).
say "laserio gate 91 100 0 south high"
say "laserio channel 91 100 0 south 1"
say "laserio mode 91 100 0 south extract"
say "laserio mode 92 100 0 north insert"
say "laserio channel 92 100 0 north 1"
ctl wait 3 >/dev/null
expect_info 91 100 0 "west sensor channel 1"
expect_info 91 100 0 "west sensor strength 0"
expect_info 91 100 0 "south gate high"
expect_info 92 100 0 "east rsout channel 1"
ctl wait 60 >/dev/null
echo "  unmatched: lamp $(ctl block 93 100 0), sensed stone $(count 90 100 0 minecraft:stone) dirt $(count 90 100 0 minecraft:dirt), extract source dirt $(count 91 100 1 minecraft:dirt), target dirt $(count 92 100 -1 minecraft:dirt)"
ctl block 93 100 0 | grep -q 'lit=true' && fail "the lamp lit with no dirt sensed (strength must be 0)"
[ "$(count 91 100 1 minecraft:dirt)" = 20 ] || fail "the high-gated extract moved dirt while the channel strength was 0"
if [ "$SELFTEST_SENSOR" = 1 ]; then
    # Sensed chest stays stone-only: the lit-lamp claim below must fail.
    ctl wait 20 >/dev/null
    ctl block 93 100 0 | grep -q 'lit=true' \
        || fail "SELFTEST_SENSOR: the lamp stayed dark with the sensed chest holding stone $(count 90 100 0 minecraft:stone) and dirt $(count 90 100 0 minecraft:dirt) (extract source dirt $(count 91 100 1 minecraft:dirt), target dirt $(count 92 100 -1 minecraft:dirt)), so the sensor check is alive"
else
    ctl container 90 100 0 minecraft:dirt 5 >/dev/null
    for _ in $(seq 1 40); do
        ctl block 93 100 0 | grep -q 'lit=true' && break
        sleep 0.5
    done
    echo "  matched: lamp $(ctl block 93 100 0), sensed dirt $(count 90 100 0 minecraft:dirt)"
    ctl block 93 100 0 | grep -q 'lit=true' \
        || fail "the sensor did not light the lamp: lamp $(ctl block 93 100 0), sensed dirt $(count 90 100 0 minecraft:dirt), stone $(count 90 100 0 minecraft:stone)"
    expect_info 91 100 0 "west sensor strength 15"
    for _ in $(seq 1 40); do
        [ "$(count 92 100 -1 minecraft:dirt)" != 0 ] && break
        sleep 0.5
    done
    echo "  gated extract after match: source dirt $(count 91 100 1 minecraft:dirt), target dirt $(count 92 100 -1 minecraft:dirt)"
    [ "$(count 92 100 -1 minecraft:dirt)" != 0 ] \
        || fail "the high-gated extract did not move once the sensor published strength 15"
    # Clearing the sensed dirt flips the channel (and the gate) back off.
    # (Destroying and replacing the chest empties it — a plain setblock is
    # refused for a chest holding items, and `ctl container … stone` would
    # only add stone beside the dirt.)
    ctl command "execute in minecraft:the_end run setblock 90 100 0 minecraft:chest destroy" >/dev/null
    ctl wait 4 >/dev/null
    for _ in $(seq 1 40); do
        ctl block 93 100 0 | grep -q 'lit=true' || break
        sleep 0.5
    done
    echo "  flipped off: lamp $(ctl block 93 100 0), sensed dirt $(count 90 100 0 minecraft:dirt)"
    ctl block 93 100 0 | grep -q 'lit=true' \
        && fail "the lamp stayed lit after the sensed dirt was cleared"
    expect_info 91 100 0 "west sensor strength 0"
    # Snapshot only now that strength 0 is proven: an operation between the
    # flip command and the channel falling would otherwise read as a leak.
    SOURCE_AT_FLIP=$(count 91 100 1 minecraft:dirt)
    ctl wait 60 >/dev/null
    [ "$(count 91 100 1 minecraft:dirt)" = "$SOURCE_AT_FLIP" ] \
        || fail "the high-gated extract kept moving after the channel fell to 0: source $(count 91 100 1 minecraft:dirt), was $SOURCE_AT_FLIP at the flip"
fi

echo "== U: an rs-input card folds an external signal into its channel =="
# Lever (100, facing east into node 101) - node (101, west RSIN channel 1) -
# node (102, east RSOUT channel 1) - lamp (103). Node 101's south card is an
# EXTRACT gated high on channel 1 (its gate is set before its mode, per
# phase T's lesson). With the lever off the channel strength is 0: the lamp
# stays dark and the gate holds. Lever on folds 15 into channel 1.
tp_to 41.5 100 3.5
ctl command "execute in minecraft:the_end run setblock 100 99 0 minecraft:stone" >/dev/null
block_at 100 0 "minecraft:lever[facing=east,powered=false]"
block_at 101 0 laserio:laser_node
block_at 102 0 laserio:laser_node
block_at 103 0 minecraft:redstone_lamp
block_at 101 1 minecraft:chest
block_at 102 -1 minecraft:chest
ctl wait 6
ctl container 101 100 1 minecraft:dirt 20 >/dev/null
ctl wait 4
say "laserio card 101 100 0 west"
say "laserio card 101 100 0 south"
say "laserio card 102 100 0 east"
say "laserio card 102 100 0 north"
say "laserio gate 101 100 0 south high"
say "laserio mode 101 100 0 west rsin"
say "laserio channel 101 100 0 west 1"
say "laserio mode 102 100 0 east rsout"
say "laserio channel 102 100 0 east 1"
say "laserio channel 101 100 0 south 1"
say "laserio mode 101 100 0 south extract"
say "laserio mode 102 100 0 north insert"
say "laserio channel 102 100 0 north 1"
ctl wait 3 >/dev/null
expect_info 101 100 0 "west rsin channel 1"
expect_info 101 100 0 "west rsin strength 0"
expect_info 101 100 0 "south gate high"
expect_info 102 100 0 "east rsout channel 1"
ctl wait 60 >/dev/null
echo "  lever off: lamp $(ctl block 103 100 0), extract source dirt $(count 101 100 1 minecraft:dirt), target dirt $(count 102 100 -1 minecraft:dirt)"
ctl block 103 100 0 | grep -q 'lit=true' && fail "the lamp lit with the lever off (input strength must be 0)"
[ "$(count 101 100 1 minecraft:dirt)" = 20 ] || fail "the high-gated extract moved dirt while the lever-off channel strength was 0"
if [ "$SELFTEST_RSINPUT" = 1 ]; then
    ctl wait 20 >/dev/null
    ctl block 103 100 0 | grep -q 'lit=true' \
        || fail "SELFTEST_RSINPUT: the lamp stayed dark with the lever at 100 100 0 off (lamp $(ctl block 103 100 0), extract source dirt $(count 101 100 1 minecraft:dirt), target dirt $(count 102 100 -1 minecraft:dirt)), so the rs-input check is alive"
else
    ctl command "execute in minecraft:the_end run setblock 100 100 0 minecraft:lever[facing=east,powered=true]" >/dev/null
    for _ in $(seq 1 40); do
        ctl block 103 100 0 | grep -q 'lit=true' && break
        sleep 0.5
    done
    echo "  lever on: lamp $(ctl block 103 100 0), lever $(ctl block 100 100 0)"
    ctl block 103 100 0 | grep -q 'lit=true' \
        || fail "the rs-input did not light the lamp: lamp $(ctl block 103 100 0), lever $(ctl block 100 100 0)"
    expect_info 101 100 0 "west rsin strength 15"
    for _ in $(seq 1 40); do
        [ "$(count 102 100 -1 minecraft:dirt)" != 0 ] && break
        sleep 0.5
    done
    echo "  gated extract after input: source dirt $(count 101 100 1 minecraft:dirt), target dirt $(count 102 100 -1 minecraft:dirt)"
    [ "$(count 102 100 -1 minecraft:dirt)" != 0 ] \
        || fail "the high-gated extract did not move once the lever fed strength 15 into channel 1"
    ctl command "execute in minecraft:the_end run setblock 100 100 0 minecraft:lever[facing=east,powered=false]" >/dev/null
    for _ in $(seq 1 40); do
        ctl block 103 100 0 | grep -q 'lit=true' || break
        sleep 0.5
    done
    echo "  lever off again: lamp $(ctl block 103 100 0)"
    ctl block 103 100 0 | grep -q 'lit=true' \
        && fail "the lamp stayed lit after the lever was turned off"
    expect_info 101 100 0 "west rsin strength 0"
    # Snapshot only now that strength 0 is proven (phase T's pattern).
    SOURCE_AT_FLIP=$(count 101 100 1 minecraft:dirt)
    ctl wait 60 >/dev/null
    [ "$(count 101 100 1 minecraft:dirt)" = "$SOURCE_AT_FLIP" ] \
        || fail "the high-gated extract kept moving after the lever fell to 0: source $(count 101 100 1 minecraft:dirt), was $SOURCE_AT_FLIP at the flip"
fi

echo "== V: a strong rsout drives direct power through a solid block =="
# Lever (110) - node (111, west RSIN channel 1) - node (112): east RSOUT
# channel 1 faces the stone (113), with the far lamp (114) beyond it and a
# lamp above it (113,101); a second, always-weak RSOUT on 112's north side
# faces the near lamp (112,-1). Under the weak answer the stone is only
# weakly powered, so neither far lamp can light — while the near lamp
# proves the channel is at strength 15. Strong answers the direct query
# too, the stone becomes strongly powered, and both far lamps light.
tp_to 41.5 100 3.5
ctl command "execute in minecraft:the_end run setblock 110 99 0 minecraft:stone" >/dev/null
block_at 110 0 "minecraft:lever[facing=east,powered=false]"
block_at 111 0 laserio:laser_node
block_at 112 0 laserio:laser_node
block_at 113 0 minecraft:stone
block_at 114 0 minecraft:redstone_lamp
ctl command "execute in minecraft:the_end run setblock 113 101 0 minecraft:redstone_lamp" >/dev/null
block_at 112 -1 minecraft:redstone_lamp
ctl wait 6
say "laserio card 111 100 0 west"
say "laserio card 112 100 0 east"
say "laserio card 112 100 0 north"
say "laserio mode 111 100 0 west rsin"
say "laserio channel 111 100 0 west 1"
say "laserio mode 112 100 0 east rsout"
say "laserio channel 112 100 0 east 1"
say "laserio mode 112 100 0 north rsout"
say "laserio channel 112 100 0 north 1"
ctl wait 3 >/dev/null
ctl command "execute in minecraft:the_end run setblock 110 100 0 minecraft:lever[facing=east,powered=true]" >/dev/null
for _ in $(seq 1 40); do
    ctl block 112 100 -1 | grep -q 'lit=true' && break
    sleep 0.5
done
echo "  weak rig, lever on: near lamp $(ctl block 112 100 -1), far lamp $(ctl block 114 100 0), above-stone lamp $(ctl block 113 101 0)"
ctl block 112 100 -1 | grep -q 'lit=true' \
    || fail "the near (weak) lamp did not light with the lever on: near $(ctl block 112 100 -1), far $(ctl block 114 100 0)"
ctl block 114 100 0 | grep -q 'lit=true' \
    && fail "the far lamp lit under the weak answer (the stone must not conduct weak power)"
ctl block 113 101 0 | grep -q 'lit=true' \
    && fail "the above-stone lamp lit under the weak answer"
expect_info 112 100 0 "east rsout strength 15"
if [ "$SELFTEST_STRONG" = 1 ]; then
    ctl wait 20 >/dev/null
    ctl block 114 100 0 | grep -q 'lit=true' \
        || fail "SELFTEST_STRONG: the far lamp stayed dark on the weak rig (far $(ctl block 114 100 0), above-stone $(ctl block 113 101 0), near $(ctl block 112 100 -1)), so the strong check is alive"
else
    say "laserio strong 112 100 0 east on"
    for _ in $(seq 1 40); do
        ctl block 114 100 0 | grep -q 'lit=true' && break
        sleep 0.5
    done
    echo "  strong rig: far lamp $(ctl block 114 100 0), above-stone lamp $(ctl block 113 101 0), near lamp $(ctl block 112 100 -1)"
    ctl block 114 100 0 | grep -q 'lit=true' \
        || fail "the far lamp did not light through the stone under strong power: far $(ctl block 114 100 0), above-stone $(ctl block 113 101 0), near $(ctl block 112 100 -1)"
    ctl block 113 101 0 | grep -q 'lit=true' \
        || fail "the above-stone lamp did not light under strong power: above $(ctl block 113 101 0), far $(ctl block 114 100 0)"
    expect_info 112 100 0 "east rsout strength 15 strong"
    say "laserio strong 112 100 0 east off"
    for _ in $(seq 1 40); do
        ctl block 114 100 0 | grep -q 'lit=true' || break
        sleep 0.5
    done
    echo "  weak again: far lamp $(ctl block 114 100 0), above-stone lamp $(ctl block 113 101 0), near lamp $(ctl block 112 100 -1)"
    ctl block 114 100 0 | grep -q 'lit=true' \
        && fail "the far lamp stayed lit after the east card went weak again"
    ctl block 112 100 -1 | grep -q 'lit=true' \
        || fail "the near lamp went dark with the strong flag off (the channel itself must stay live)"
fi

echo "== W: a sensor count filter matches at its threshold, and only there when exact =="
# Sensed chest (120) - node (121) - node (122) - lamp (123). Node 121's west
# card is a SENSOR (filter: dirt, channel 2) with a count threshold of 10;
# node 122's east card is RSOUT on channel 2, emitting the network strength
# onto the lamp. Below 10 sensed dirt the strength is 0 and the lamp dark; at
# 10 it publishes 15 and lights; under an exact threshold 10, 15 sensed dirt
# falls dark again (upstream's FilterCount branch: amtHad >= count, and
# amtHad == count under the exact flag).
tp_to 41.5 100 3.5
block_at 120 0 minecraft:chest
block_at 121 0 laserio:laser_node
block_at 122 0 laserio:laser_node
block_at 123 0 minecraft:redstone_lamp
ctl wait 6
say "laserio card 121 100 0 west"
say "laserio card 122 100 0 east"
say "laserio filter 121 100 0 west item minecraft dirt"
say "laserio mode 121 100 0 west sensor"
say "laserio channel 121 100 0 west 2"
say "laserio countfilter 121 100 0 west 10"
say "laserio mode 122 100 0 east rsout"
say "laserio channel 122 100 0 east 2"
ctl container 120 100 0 minecraft:dirt 5 >/dev/null
ctl wait 20 >/dev/null
echo "  below the threshold: lamp $(ctl block 123 100 0), sensed dirt $(count 120 100 0 minecraft:dirt)"
ctl block 123 100 0 | grep -q 'lit=true' \
    && fail "the lamp lit below the count threshold (sensed dirt $(count 120 100 0 minecraft:dirt) of 10)"
expect_info 121 100 0 "west count 10"
expect_info 121 100 0 "west sensor strength 0"
if [ "$SELFTEST_COUNTFILTER" = 1 ]; then
    # The sensed chest stays below the threshold: the lit-lamp claim below
    # must fail.
    ctl wait 20 >/dev/null
    ctl block 123 100 0 | grep -q 'lit=true' \
        || fail "SELFTEST_COUNTFILTER: the lamp stayed dark with the sensed chest holding $(count 120 100 0 minecraft:dirt) dirt below the count threshold 10 (lamp $(ctl block 123 100 0)), so the count-filter check is alive"
else
    ctl container 120 100 0 minecraft:dirt 5 >/dev/null
    for _ in $(seq 1 40); do
        ctl block 123 100 0 | grep -q 'lit=true' && break
        sleep 0.5
    done
    echo "  at the threshold: lamp $(ctl block 123 100 0), sensed dirt $(count 120 100 0 minecraft:dirt)"
    ctl block 123 100 0 | grep -q 'lit=true' \
        || fail "the sensor did not light the lamp at the count threshold: lamp $(ctl block 123 100 0), sensed dirt $(count 120 100 0 minecraft:dirt)"
    expect_info 121 100 0 "west sensor strength 15"
    # Exact: one above the threshold must fall dark again.
    say "laserio countfilter 121 100 0 west -10"
    ctl container 120 100 0 minecraft:dirt 5 >/dev/null
    for _ in $(seq 1 40); do
        ctl block 123 100 0 | grep -q 'lit=true' || break
        sleep 0.5
    done
    echo "  exact, above: lamp $(ctl block 123 100 0), sensed dirt $(count 120 100 0 minecraft:dirt)"
    ctl block 123 100 0 | grep -q 'lit=true' \
        && fail "the exact count threshold kept the lamp lit above its count (sensed dirt $(count 120 100 0 minecraft:dirt), threshold exactly 10)"
    expect_info 121 100 0 "west count 10 exact"
    expect_info 121 100 0 "west sensor strength 0"
    # Back to at-least: the same inventory matches again.
    say "laserio countfilter 121 100 0 west 10"
    for _ in $(seq 1 40); do
        ctl block 123 100 0 | grep -q 'lit=true' && break
        sleep 0.5
    done
    echo "  at-least again: lamp $(ctl block 123 100 0), sensed dirt $(count 120 100 0 minecraft:dirt)"
    ctl block 123 100 0 | grep -q 'lit=true' \
        || fail "the sensor did not re-light the lamp after the threshold went back to at-least (sensed dirt $(count 120 100 0 minecraft:dirt))"
fi

echo "== W2: a sensor card's threshold comes from its count filter entry =="
# The W rig, rebuilt: sensed chest (120) - node (121, west SENSOR) - node (122,
# east RSOUT) - lamp (123). Upstream's senseItems (LaserNodeBE.java:759-779)
# reads getFilterAmt of the sensor's count filter entry as the threshold and
# the exact flag for at-least vs exactly. Here `count:minecraft:dirt:10`
# supplies the amount; /laserio countfilter supplies only the exact flag.
tp_to 41.5 100 3.5
sfc_reset 120 100 0
ctl wait 6
say "laserio countfilter 121 100 0 west 0"
say "laserio filterlist 121 100 0 west count:minecraft:dirt:10"
ctl wait 3 >/dev/null
expect_info 121 100 0 "west filter count:minecraft:dirt:10"
ctl container 120 100 0 minecraft:dirt 5 >/dev/null
ctl wait 20 >/dev/null
echo "  below the count entry: lamp $(ctl block 123 100 0), sensed dirt $(count 120 100 0 minecraft:dirt)"
ctl block 123 100 0 | grep -q 'lit=true' \
    && fail "the lamp lit below the count entry (sensed dirt $(count 120 100 0 minecraft:dirt) of 10)"
expect_info 121 100 0 "west sensor strength 0"
if [ "$SELFTEST_SENSORFILTERCOUNT" = 1 ]; then
    # Inversion: assert the 10-dirt leg stayed dark (as if the count entry
    # supplied no threshold). The working composition lights it, so this
    # assertion fails EXIT:1 naming the sensed dirt and the lamp.
    ctl container 120 100 0 minecraft:dirt 5 >/dev/null
    ctl wait 20 >/dev/null
    echo "  at the count entry (selftest): lamp $(ctl block 123 100 0), sensed dirt $(count 120 100 0 minecraft:dirt)"
    ctl block 123 100 0 | grep -q 'lit=false' \
        || fail "SELFTEST_SENSORFILTERCOUNT: the lamp is $(ctl block 123 100 0) with the sensed chest holding $(count 120 100 0 minecraft:dirt) dirt under count:minecraft:dirt:10, not the asserted dark (selftest: must fail)"
else
    ctl container 120 100 0 minecraft:dirt 5 >/dev/null
    for _ in $(seq 1 40); do
        ctl block 123 100 0 | grep -q 'lit=true' && break
        sleep 0.5
    done
    echo "  at the count entry: lamp $(ctl block 123 100 0), sensed dirt $(count 120 100 0 minecraft:dirt)"
    ctl block 123 100 0 | grep -q 'lit=true' \
        || fail "the sensor did not light the lamp at the count entry 10: lamp $(ctl block 123 100 0), sensed dirt $(count 120 100 0 minecraft:dirt)"
    expect_info 121 100 0 "west sensor strength 15"
    # Exact mode: one above the count entry falls dark again.
    say "laserio countfilter 121 100 0 west -10"
    ctl container 120 100 0 minecraft:dirt 2 >/dev/null
    for _ in $(seq 1 40); do
        ctl block 123 100 0 | grep -q 'lit=true' || break
        sleep 0.5
    done
    echo "  exact, above: lamp $(ctl block 123 100 0), sensed dirt $(count 120 100 0 minecraft:dirt)"
    ctl block 123 100 0 | grep -q 'lit=true' \
        && fail "the exact sensor kept the lamp lit above the count entry (sensed dirt $(count 120 100 0 minecraft:dirt), exactly 10)"
    expect_info 121 100 0 "west count 10 exact"
    expect_info 121 100 0 "west sensor strength 0"
    # Clear exact: the same inventory matches at-least again.
    say "laserio countfilter 121 100 0 west 0"
    for _ in $(seq 1 40); do
        ctl block 123 100 0 | grep -q 'lit=true' && break
        sleep 0.5
    done
    echo "  at-least again: lamp $(ctl block 123 100 0), sensed dirt $(count 120 100 0 minecraft:dirt)"
    ctl block 123 100 0 | grep -q 'lit=true' \
        || fail "the sensor did not re-light the lamp after exact was cleared (sensed dirt $(count 120 100 0 minecraft:dirt))"
    if [ -n "${SHOT_DIR:-}" ]; then
        echo "  looking at the sensor node for the frame"
        shot_look 121 100 0
        ctl wait 2 >/dev/null
        mkdir -p "$SHOT_DIR"
        ctl screenshot "$SHOT_DIR/laserio-sensorfiltercount.png" >/dev/null || fail "the W2 screenshot failed"
        echo "  screenshot: $SHOT_DIR/laserio-sensorfiltercount.png"
    fi
fi

echo "== X: a deny filter inverts the rule (dirt denied, stone taken) =="
# Chest (130, 20 stone + 20 dirt) - node (131, west EXTRACT filtered
# `item:minecraft:dirt`) - connector (132) - chest (133). Upstream
# BaseCardCache.isStackValidForCard answers a rule match by the allow-list
# mode itself and a non-match by its negation: in deny mode the dirt is
# refused and the stone taken, the mirror of phase I's allow filter.
tp_to 128.5 100 3.5
# The arena floor is filled only to x=44; without this patch the player falls
# out of the world here and dies before the recipe phase (measured run
# 4ad67312: "Player… fell out of the world", then "the carried recipes did
# not craft").
ctl command "execute in minecraft:the_end run fill 126 99 -1 134 99 5 minecraft:stone" >/dev/null
block_at 130 0 minecraft:chest
block_at 131 0 laserio:laser_node
block_at 132 0 laserio:laser_connector
block_at 133 0 minecraft:chest
ctl wait 6
ctl container 130 100 0 minecraft:stone 20 >/dev/null
ctl command "execute in minecraft:the_end run item replace block 130 100 0 container.1 with minecraft:dirt 20" >/dev/null
ctl wait 4
echo "  source before: stone $(count 130 100 0 minecraft:stone), dirt $(count 130 100 0 minecraft:dirt)"
[ "$(count 130 100 0 minecraft:stone)" = 20 ] || fail "the deny rig's source stone was not primed"
[ "$(count 130 100 0 minecraft:dirt)" = 20 ] || fail "the deny rig's source dirt was not primed"
say "laserio card 131 100 0 west"
say "laserio filter 131 100 0 west item minecraft dirt"
if [ "$SELFTEST_DENY" = 1 ]; then
    # Deny asserted as allow: the filter stays in allow mode, so dirt moves and
    # the deny assertion below must fail this run.
    say "laserio deny 131 100 0 west off"
    expect_info 131 100 0 "west filter item:minecraft:dirt"
else
    say "laserio deny 131 100 0 west on"
    expect_info 131 100 0 "west filter item:minecraft:dirt deny"
fi
say "laserio mode 131 100 0 west extract"
say "laserio face 132 100 0 east"
ctl wait 3 >/dev/null
ctl wait 40 >/dev/null
for _ in $(seq 1 90); do
    [ "$(count 133 100 0 minecraft:stone)" -ge 20 ] && break
    sleep 0.5
done
echo "  after deny: source stone $(count 130 100 0 minecraft:stone), source dirt $(count 130 100 0 minecraft:dirt), target stone $(count 133 100 0 minecraft:stone), target dirt $(count 133 100 0 minecraft:dirt)"
if [ "$SELFTEST_DENY" = 1 ]; then
    [ "$(count 133 100 0 minecraft:dirt)" = 0 ] \
        || fail "SELFTEST_DENY: the allow filter moved dirt (target stone $(count 133 100 0 minecraft:stone), target dirt $(count 133 100 0 minecraft:dirt)), so the deny assertion is not discriminating"
else
    [ "$(count 133 100 0 minecraft:stone)" = 20 ] \
        || fail "the deny filter did not take all the stone: target stone $(count 133 100 0 minecraft:stone), target dirt $(count 133 100 0 minecraft:dirt)"
    [ "$(count 133 100 0 minecraft:dirt)" = 0 ] \
        || fail "the deny filter took dirt: target dirt $(count 133 100 0 minecraft:dirt)"
    [ "$(count 130 100 0 minecraft:dirt)" = 20 ] \
        || fail "the deny filter took dirt from the source: source dirt $(count 130 100 0 minecraft:dirt)"
    # The allow differential on the same rig: clearing deny moves the dirt.
    say "laserio deny 131 100 0 west off"
    for _ in $(seq 1 40); do
        [ "$(count 133 100 0 minecraft:dirt)" -ge 1 ] && break
        sleep 0.5
    done
    echo "  after allow: target stone $(count 133 100 0 minecraft:stone), target dirt $(count 133 100 0 minecraft:dirt)"
    [ "$(count 133 100 0 minecraft:dirt)" -ge 1 ] \
        || fail "the allow filter moved no dirt after the deny was cleared (target dirt $(count 133 100 0 minecraft:dirt))"
    [ "$(count 133 100 0 minecraft:stone)" = 20 ] \
        || fail "the target stone changed after the mode flip: $(count 133 100 0 minecraft:stone)"
fi

echo "== Y: an overclocker shortens the operation cadence =="
# Chest (140, 64 stone) - node (141, west EXTRACT) - connector (142) - chest
# (143). Upstream `PacketUpdateCard` refuses a card's tick setting below
# `max(20 - overclockerCount * 5, 1)`, so three overclockers make the cadence
# 5 ticks: the same 80-tick window must move about four times the items.
tp_to 141.5 100 3.5
ctl command "execute in minecraft:the_end run fill 136 99 -1 146 99 5 minecraft:stone" >/dev/null
block_at 140 0 minecraft:chest
block_at 141 0 laserio:laser_node
block_at 142 0 laserio:laser_connector
block_at 143 0 minecraft:chest
ctl wait 6
ctl container 140 100 0 minecraft:stone 64 >/dev/null
say "laserio card 141 100 0 west"
ctl wait 2 >/dev/null
say "laserio mode 141 100 0 west extract"
ctl wait 2 >/dev/null
say "laserio face 142 100 0 east"
ctl wait 2 >/dev/null
expect_info 141 100 0 "west extract channel 0, 1 item(s) every 20 ticks"
ctl wait 25 >/dev/null
before=$(count 143 100 0 minecraft:stone)
ctl wait 80 >/dev/null
base=$(( $(count 143 100 0 minecraft:stone) - before ))
echo "  overclock 0: $base operation(s) in 80 ticks"
{ [ "$base" -ge 3 ] && [ "$base" -le 5 ]; } \
    || fail "the default cadence moved $base items in 80 ticks, expected 4 (one per 20 ticks)"
if [ "$SELFTEST_OVERCLOCK" = 1 ]; then
    say "laserio overclock 141 100 0 west 0"
    expect_info 141 100 0 "west extract channel 0, 1 item(s) every 20 ticks"
else
    say "laserio overclock 141 100 0 west 3"
    expect_info 141 100 0 "west extract channel 0, 1 item(s) every 5 ticks"
    expect_info 141 100 0 "(3 overclocker(s))"
fi
ctl wait 25 >/dev/null
before=$(count 143 100 0 minecraft:stone)
ctl wait 80 >/dev/null
fast=$(( $(count 143 100 0 minecraft:stone) - before ))
echo "  overclock 3: $fast operation(s) in 80 ticks (baseline $base)"
if [ "$SELFTEST_OVERCLOCK" = 1 ]; then
    { [ "$fast" -ge 12 ] && [ "$fast" -ge $(( base + 8 )) ]; } \
        || fail "SELFTEST_OVERCLOCK: the card at the default cadence moved $fast items in 80 ticks against a baseline of $base, so the overclock check is alive"
else
    { [ "$fast" -ge 12 ] && [ "$fast" -ge $(( base + 8 )) ]; } \
        || fail "the overclocker did not speed the card: $fast items in 80 ticks against a baseline of $base"
fi
if [ -n "${SHOT_DIR:-}" ]; then
    # The frame for this slice's visual check: the overclock rig from the south,
    # taken in this same leg after the assertions above passed. Read-open it in
    # the evidence tree against these lines, record verdict + sha256, delete it.
    shot_look 141 100 0
    ctl wait 2 >/dev/null
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/laserio-overclock.png" >/dev/null
    echo "  screenshot: $SHOT_DIR/laserio-overclock.png"
fi

echo "== REDSTONECARD: the separate redstone card item installs by right-click and emits rsout =="
# The 141-style node rebuilt from Y's rig: node (141, west SENSOR, east
# RSOUT) - sensed chest (140) west, lamp (142) east. Upstream's separate
# CardRedstone item is a BaseCard that LaserNode.useWithoutItem puts on the
# clicked side; here the player holds `laserio:card_redstone`, right-clicks
# the node's east face while that face is reachable, and `/laserio info`
# reads `east rsout channel 0`. A sensor card on the west side then publishes
# 15 on channel 0 once it senses dirt in the chest, which lights the lamp
# beside the node. The existing `laserio:card_item` rsout path still runs in
# phases T/U/V/W/W2 above.
tp_to 143.5 100 0.5
ctl command "execute in minecraft:the_end run setblock 140 100 0 minecraft:air" >/dev/null
ctl command "execute in minecraft:the_end run setblock 141 100 0 minecraft:air" >/dev/null
ctl command "execute in minecraft:the_end run setblock 142 100 0 minecraft:air" >/dev/null
ctl command "execute in minecraft:the_end run setblock 143 100 0 minecraft:air" >/dev/null
ctl command "execute in minecraft:the_end run kill @e[type=item]" >/dev/null
ctl wait 4
block_at 140 0 minecraft:chest
block_at 141 0 laserio:laser_node
ctl wait 6
ctl give laserio:card_redstone 1 >/dev/null
ctl wait 4
rsc_slot=$(ctl inventory | jq -r '(.hotbar // []) | to_entries[] | select((.value.item // "") == "laserio:card_redstone") | (.key + 1)' | head -1)
[ -n "$rsc_slot" ] || fail "no redstone card in the player's hotbar"
ctl select "$rsc_slot" >/dev/null
ctl wait 4 >/dev/null
[ "$(ctl inventory | jq -r --argjson s "$rsc_slot" '.hotbar[$s - 1].item // empty')" = laserio:card_redstone ] \
    || fail "the redstone card is not the held item after select"
interact_retry 141 100 0 east || fail "the right-click on the node at 141,100,0 failed"
ctl wait 4 >/dev/null
ctl command "clear @s laserio:card_redstone" >/dev/null
rsc_card=$(info_lines 141 100 0 | grep -o 'east [a-z]* channel [0-9]*' | head -1 || true)
rsc_mode=$(printf '%s' "$rsc_card" | awk '{print $2}')
echo "  redstone card readout after the right-click: ${rsc_card:-none}"
if [ "$SELFTEST_REDSTONECARD" = 1 ]; then
    # The inversion: assert the item did not install as a redstone card (the
    # readout stayed an insert item card). A working item installed rsout, so
    # this fails naming the installed card mode.
    [ "$rsc_card" = "east insert channel 0" ] \
        || fail "SELFTEST_REDSTONECARD: the readout is '${rsc_card:-none}' with card mode '${rsc_mode:-none}', not the asserted 'east insert channel 0', so the redstone-card item check is alive (selftest: must fail)"
else
    [ "$rsc_card" = "east rsout channel 0" ] \
        || fail "the redstone card item did not install as rsout channel 0: readout '${rsc_card:-none}'"
    block_at 142 0 minecraft:redstone_lamp
    say "laserio card 141 100 0 west"
    say "laserio filter 141 100 0 west item minecraft dirt"
    say "laserio mode 141 100 0 west sensor"
    ctl wait 20 >/dev/null
    echo "  sensed chest empty: lamp $(ctl block 142 100 0)"
    ctl block 142 100 0 | grep -q 'lit=false' \
        || fail "the lamp lit with the sensed chest empty (lamp $(ctl block 142 100 0))"
    expect_info 141 100 0 "east rsout channel 0"
    ctl container 140 100 0 minecraft:dirt 5 >/dev/null
    for _ in $(seq 1 40); do
        ctl block 142 100 0 | grep -q 'lit=true' && break
        sleep 0.5
    done
    echo "  sensed dirt $(count 140 100 0 minecraft:dirt): lamp $(ctl block 142 100 0), $(info_lines 141 100 0 | grep -o 'west sensor strength [0-9]*' | head -1)"
    ctl block 142 100 0 | grep -q 'lit=true' \
        || fail "the redstone card did not light the lamp once the sensor published 15: lamp $(ctl block 142 100 0), sensed dirt $(count 140 100 0 minecraft:dirt)"
    expect_info 141 100 0 "west sensor strength 15"
    expect_info 141 100 0 "east rsout strength 15"
    if [ -n "${SHOT_DIR:-}" ]; then
        shot_look 142 100 0
        ctl wait 2 >/dev/null
        mkdir -p "$SHOT_DIR"
        ctl screenshot "$SHOT_DIR/laserio-redstonecard.png" >/dev/null || fail "the REDSTONECARD screenshot failed"
        echo "  screenshot: $SHOT_DIR/laserio-redstonecard.png"
    fi
fi

echo "== Z: a two-entry filter list accepts the union, and sensor and-mode needs both =="
# Extract union: slot0 gravel is refused by the list, slot1 dirt and slot2
# stone are both accepted (upstream isStackValidForCard loops every entry).
tp_to 148.5 100 3.5
ctl command "execute in minecraft:the_end run fill 146 99 -1 158 99 5 minecraft:stone" >/dev/null
block_at 150 0 minecraft:chest
block_at 151 0 laserio:laser_node
block_at 152 0 laserio:laser_connector
block_at 153 0 minecraft:chest
ctl wait 6
ctl container 150 100 0 minecraft:gravel 20 >/dev/null
ctl command "execute in minecraft:the_end run item replace block 150 100 0 container.1 with minecraft:dirt 20" >/dev/null
ctl command "execute in minecraft:the_end run item replace block 150 100 0 container.2 with minecraft:stone 20" >/dev/null
ctl wait 4
echo "  source before: gravel $(count 150 100 0 minecraft:gravel), dirt $(count 150 100 0 minecraft:dirt), stone $(count 150 100 0 minecraft:stone)"
[ "$(count 150 100 0 minecraft:gravel)" = 20 ] || fail "the filter-list rig's source gravel was not primed"
[ "$(count 150 100 0 minecraft:dirt)" = 20 ] || fail "the filter-list rig's source dirt was not primed"
[ "$(count 150 100 0 minecraft:stone)" = 20 ] || fail "the filter-list rig's source stone was not primed"
say "laserio card 151 100 0 west"
ctl wait 2 >/dev/null
# The filter is installed before the card becomes an extractor: set after, one
# 20-tick operation can take the unfiltered first stack (the race this phase
# measured on 0.2.15's first hosted run; I/K/S were fixed the same way).
if [ "$SELFTEST_FILTERLIST" = 1 ]; then
    # Only the first entry is installed; the union assertion below must fail.
    say "laserio filterlist 151 100 0 west item:minecraft:dirt"
    expect_info 151 100 0 "west filter item:minecraft:dirt"
else
    say "laserio filterlist 151 100 0 west item:minecraft:dirt item:minecraft:stone"
    expect_info 151 100 0 "west filter item:minecraft:dirt,item:minecraft:stone"
fi
say "laserio mode 151 100 0 west extract"
ctl wait 2 >/dev/null
say "laserio face 152 100 0 east"
ctl wait 2 >/dev/null
say "laserio rate 151 100 0 west 4"
ctl wait 2 >/dev/null
ctl wait 3 >/dev/null
ctl wait 40 >/dev/null
for _ in $(seq 1 120); do
    if [ "$(count 153 100 0 minecraft:dirt)" -ge 20 ] && [ "$(count 153 100 0 minecraft:stone)" -ge 20 ]; then
        break
    fi
    sleep 0.5
done
echo "  after list: source gravel $(count 150 100 0 minecraft:gravel), source dirt $(count 150 100 0 minecraft:dirt), source stone $(count 150 100 0 minecraft:stone), target gravel $(count 153 100 0 minecraft:gravel), target dirt $(count 153 100 0 minecraft:dirt), target stone $(count 153 100 0 minecraft:stone)"
if [ "$SELFTEST_FILTERLIST" = 1 ]; then
    if [ "$(count 153 100 0 minecraft:dirt)" -lt 20 ] || [ "$(count 153 100 0 minecraft:stone)" -lt 1 ]; then
        fail "SELFTEST_FILTERLIST: the one-entry filter did not move both dirt and stone (target dirt $(count 153 100 0 minecraft:dirt), target stone $(count 153 100 0 minecraft:stone), target gravel $(count 153 100 0 minecraft:gravel), source stone $(count 150 100 0 minecraft:stone)), so the filter-list check is alive"
    fi
else
    [ "$(count 153 100 0 minecraft:dirt)" = 20 ] \
        || fail "the two-entry filter list did not move the dirt: target dirt $(count 153 100 0 minecraft:dirt), target stone $(count 153 100 0 minecraft:stone)"
    [ "$(count 153 100 0 minecraft:stone)" = 20 ] \
        || fail "the two-entry filter list did not move the stone (union failed): target dirt $(count 153 100 0 minecraft:dirt), target stone $(count 153 100 0 minecraft:stone), source stone $(count 150 100 0 minecraft:stone)"
    [ "$(count 153 100 0 minecraft:gravel)" = 0 ] \
        || fail "the two-entry filter list moved the third stack (gravel): target gravel $(count 153 100 0 minecraft:gravel)"
    [ "$(count 150 100 0 minecraft:gravel)" = 20 ] \
        || fail "the third stack (gravel) left the source: source gravel $(count 150 100 0 minecraft:gravel)"
fi

if [ "$SELFTEST_FILTERLIST" != 1 ]; then
    # Sensor and-mode: upstream CardItemScreen shows AND/OR only for SENSOR;
    # LaserNodeBE.senseItems requires every filter entry in and-mode, any in
    # or-mode. Two entries (dirt, stone) with only dirt sensed: OR=15, AND=0;
    # adding stone turns AND back to 15.
    tp_to 158.5 100 3.5
    ctl command "execute in minecraft:the_end run fill 156 99 -1 168 99 5 minecraft:stone" >/dev/null
    block_at 160 0 minecraft:chest
    block_at 161 0 laserio:laser_node
    block_at 162 0 laserio:laser_node
    block_at 163 0 minecraft:redstone_lamp
    ctl wait 6
    ctl container 160 100 0 minecraft:dirt 5 >/dev/null
    ctl wait 4
    say "laserio card 161 100 0 west"
    ctl wait 2 >/dev/null
    say "laserio mode 161 100 0 west sensor"
    ctl wait 2 >/dev/null
    say "laserio channel 161 100 0 west 3"
    ctl wait 2 >/dev/null
    say "laserio filterlist 161 100 0 west item:minecraft:dirt item:minecraft:stone"
    ctl wait 2 >/dev/null
    say "laserio card 162 100 0 east"
    ctl wait 2 >/dev/null
    say "laserio mode 162 100 0 east rsout"
    ctl wait 2 >/dev/null
    say "laserio channel 162 100 0 east 3"
    ctl wait 2 >/dev/null
    for _ in $(seq 1 80); do
        ctl block 163 100 0 | grep -q 'lit=true' && break
        sleep 0.5
    done
    echo "  sensor OR with dirt only: lamp $(ctl block 163 100 0), sensed dirt $(count 160 100 0 minecraft:dirt), sensed stone $(count 160 100 0 minecraft:stone)"
    ctl block 163 100 0 | grep -q 'lit=true' \
        || fail "the sensor did not light the lamp in OR mode with dirt present (lamp $(ctl block 163 100 0))"
    expect_info 161 100 0 "west filter item:minecraft:dirt,item:minecraft:stone"
    expect_info 161 100 0 "west sensor strength 15"
    say "laserio and 161 100 0 west on"
    ctl wait 3 >/dev/null
    expect_info 161 100 0 "west filter item:minecraft:dirt,item:minecraft:stone and"
    expect_info 161 100 0 "west sensor strength 0"
    for _ in $(seq 1 80); do
        ctl block 163 100 0 | grep -q 'lit=false' && break
        sleep 0.5
    done
    echo "  sensor AND with dirt only: lamp $(ctl block 163 100 0), sensed dirt $(count 160 100 0 minecraft:dirt), sensed stone $(count 160 100 0 minecraft:stone)"
    ctl block 163 100 0 | grep -q 'lit=false' \
        || fail "the sensor stayed lit in AND mode with only one of its two filter entries present (lamp $(ctl block 163 100 0))"
    ctl command "execute in minecraft:the_end run item replace block 160 100 0 container.1 with minecraft:stone 5" >/dev/null
    ctl wait 4 >/dev/null
    for _ in $(seq 1 80); do
        ctl block 163 100 0 | grep -q 'lit=true' && break
        sleep 0.5
    done
    echo "  sensor AND with dirt and stone: lamp $(ctl block 163 100 0), sensed dirt $(count 160 100 0 minecraft:dirt), sensed stone $(count 160 100 0 minecraft:stone)"
    ctl block 163 100 0 | grep -q 'lit=true' \
        || fail "the sensor did not light the lamp in AND mode once both filter entries were present (lamp $(ctl block 163 100 0))"
    expect_info 161 100 0 "west sensor strength 15"
    say "laserio and 161 100 0 west off"
    ctl wait 3 >/dev/null
    expect_info 161 100 0 "west filter item:minecraft:dirt,item:minecraft:stone"
fi

echo "== FM: a mod filter matches by namespace, a tag filter by membership, deny inverts =="
# Chest (170: dirt 20, logic chips 8) - node (171, west EXTRACT) -
# connector (172) - chest (173). `mod:minecraft` moves the vanilla dirt and
# leaves the laserio-namespace chips (a filter that took everything would move
# them too); `tag:c:stone` then moves the primed stone only (the tag is
# declared in this package's data); deny mode refuses the tag's stone again
# while the non-member chips pass. SELFTEST_FILTERMODE clears deny while
# asserting the denied stone stayed out, so the run must fail naming the counts.
tp_to 168.5 100 3.5
ctl command "execute in minecraft:the_end run fill 166 99 -1 190 99 5 minecraft:stone" >/dev/null
block_at 170 0 minecraft:chest
block_at 171 0 laserio:laser_node
block_at 172 0 laserio:laser_connector
block_at 173 0 minecraft:chest
ctl wait 6
ctl container 170 100 0 minecraft:dirt 20 >/dev/null
ctl container 170 100 0 laserio:logic_chip 8 >/dev/null
ctl wait 4
echo "  source before: dirt $(count 170 100 0 minecraft:dirt), stone $(count 170 100 0 minecraft:stone), chips $(count 170 100 0 laserio:logic_chip)"
[ "$(count 170 100 0 minecraft:dirt)" = 20 ] || fail "the filter-mode rig's source dirt was not primed"
[ "$(count 170 100 0 laserio:logic_chip)" = 8 ] || fail "the filter-mode rig's control chips were not primed"
say "laserio card 171 100 0 west"
ctl wait 2 >/dev/null
say "laserio filter 171 100 0 west mod minecraft stone"
ctl wait 2 >/dev/null
expect_info 171 100 0 "west filter mod:minecraft"
say "laserio mode 171 100 0 west extract"
ctl wait 2 >/dev/null
say "laserio face 172 100 0 east"
ctl wait 2 >/dev/null
say "laserio rate 171 100 0 west 64"
ctl wait 2 >/dev/null
ctl wait 40 >/dev/null
for _ in $(seq 1 60); do
    [ "$(count 173 100 0 minecraft:dirt)" -ge 20 ] && break
    sleep 0.5
done
fm_target_dirt=$(count 173 100 0 minecraft:dirt)
fm_target_stone=$(count 173 100 0 minecraft:stone)
fm_target_chips=$(count 173 100 0 laserio:logic_chip)
fm_source_chips=$(count 170 100 0 laserio:logic_chip)
echo "  after mod:minecraft: target dirt $fm_target_dirt, target stone $fm_target_stone, target chips $fm_target_chips, source chips $fm_source_chips"
[ "$fm_target_dirt" = 20 ] || fail "the mod filter did not move the minecraft dirt: target dirt $fm_target_dirt"
[ "$fm_target_stone" = 0 ] || fail "the mod filter took stone from a dirt-only source: target stone $fm_target_stone"
[ "$fm_target_chips" = 0 ] || fail "the mod filter took the laserio-namespace chips: target chips $fm_target_chips"
[ "$fm_source_chips" = 8 ] || fail "the mod filter drained the control chips: source chips $fm_source_chips"
say "laserio filter 171 100 0 west tag c stone"
ctl wait 2 >/dev/null
expect_info 171 100 0 "west filter tag:c:stone"
# Prime the stone only after the tag filter is in force: primed under the mod
# filter, one operation could move it before the tag is ever read.
ctl container 170 100 0 minecraft:stone 20 >/dev/null
ctl wait 4
ctl wait 40 >/dev/null
for _ in $(seq 1 60); do
    [ "$(count 173 100 0 minecraft:stone)" -ge 20 ] && break
    sleep 0.5
done
fm_target_stone=$(count 173 100 0 minecraft:stone)
fm_target_dirt=$(count 173 100 0 minecraft:dirt)
fm_target_chips=$(count 173 100 0 laserio:logic_chip)
fm_source_chips=$(count 170 100 0 laserio:logic_chip)
echo "  after tag:c:stone: target stone $fm_target_stone, target dirt $fm_target_dirt, target chips $fm_target_chips, source chips $fm_source_chips"
[ "$fm_target_stone" = 20 ] || fail "the tag filter did not move the tag's stone: target stone $fm_target_stone"
[ "$fm_target_dirt" = 20 ] || fail "the tag filter moved a non-tag stack (dirt): target dirt $fm_target_dirt"
[ "$fm_target_chips" = 0 ] || fail "the tag filter took the non-member chips: target chips $fm_target_chips"
[ "$fm_source_chips" = 8 ] || fail "the tag filter drained the control chips: source chips $fm_source_chips"
# Empty the target for an exact zero read: a plain setblock is refused on a
# loaded chest, so replace it in destroy mode and clear the dropped stacks.
ctl command "execute in minecraft:the_end run setblock 173 100 0 minecraft:chest destroy" >/dev/null
ctl command "execute in minecraft:the_end run kill @e[type=item]" >/dev/null
block_at 173 0 minecraft:chest
ctl wait 4
say "laserio deny 171 100 0 west on"
ctl wait 2 >/dev/null
expect_info 171 100 0 "west filter tag:c:stone deny"
# Prime after deny is in force, for the same race as the tag leg.
ctl container 170 100 0 minecraft:stone 20 >/dev/null
ctl wait 4
ctl wait 40 >/dev/null
for _ in $(seq 1 60); do
    [ "$(count 173 100 0 laserio:logic_chip)" -ge 8 ] && break
    sleep 0.5
done
fm_target_stone=$(count 173 100 0 minecraft:stone)
fm_target_chips=$(count 173 100 0 laserio:logic_chip)
fm_source_stone=$(count 170 100 0 minecraft:stone)
echo "  after deny on: target stone $fm_target_stone, target chips $fm_target_chips, source stone $fm_source_stone"
[ "$fm_target_stone" = 0 ] || fail "the deny filter took the tag's stone: target stone $fm_target_stone"
[ "$fm_source_stone" = 20 ] || fail "the deny filter drained the source stone: source stone $fm_source_stone"
[ "$fm_target_chips" = 8 ] || fail "the deny filter did not let the non-member chips through: target chips $fm_target_chips"
if [ -n "${SHOT_DIR:-}" ]; then
    shot_look 171 100 0
    ctl wait 2 >/dev/null
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/laserio-filtermode.png" >/dev/null
    echo "  screenshot: $SHOT_DIR/laserio-filtermode.png"
fi
if [ "$SELFTEST_FILTERMODE" = 1 ]; then
    # The inversion: clear deny while asserting the denied stone stayed out.
    # A working package moves it, so this fails naming the counts.
    say "laserio deny 171 100 0 west off"
    for _ in $(seq 1 60); do
        [ "$(count 173 100 0 minecraft:stone)" -ge 1 ] && break
        sleep 0.5
    done
    fm_target_stone=$(count 173 100 0 minecraft:stone)
    fm_source_stone=$(count 170 100 0 minecraft:stone)
    [ "$fm_target_stone" = 0 ] \
        || fail "SELFTEST_FILTERMODE: with deny cleared the tag filter moved $fm_target_stone stone (source stone $fm_source_stone, target chips $(count 173 100 0 laserio:logic_chip)), so the deny-mode check is alive (selftest: must fail)"
    echo "SELFTEST_FILTERMODE: with deny cleared the stone stayed out (selftest: must fail)"
    exit 0
fi

echo "== IFM: an insert card's mod/tag filter admits by namespace/tag, deny inverts =="
# Chest (186: primed per leg) - node (187, west EXTRACT, east INSERT) - chest
# (188). The INSERT card's own filter judges what may enter its target
# (upstream's inserter acceptance, the same predicate as the extract scan):
# `mod:minecraft` lets a vanilla stack through and refuses a laserio-namespace
# one; `tag:c:stone` accepts the tag's stone and leaves the non-member dirt and
# chips in the source; deny on the tag refuses the stone and still passes a
# non-member. Each leg starts from fresh chests, and every count is read after
# a settle poll, not a single sample, so an operation landing between samples
# cannot make an assertion flaky.
tp_to 184.5 100 3.5
ctl command "execute in minecraft:the_end run fill 182 99 -1 192 99 5 minecraft:stone" >/dev/null
block_at 186 0 minecraft:chest
block_at 187 0 laserio:laser_node
block_at 188 0 minecraft:chest
ctl wait 6
ifm_reset() { # ifm_reset X: a fresh chest at X,100,0 (drops cleared)
    ctl command "execute in minecraft:the_end run setblock $1 100 0 minecraft:chest destroy" >/dev/null
    ctl command "execute in minecraft:the_end run kill @e[type=item]" >/dev/null
    block_at "$1" 0 minecraft:chest
    ctl wait 4
}
say "laserio card 187 100 0 west"
ctl wait 2 >/dev/null
say "laserio mode 187 100 0 west extract"
ctl wait 2 >/dev/null
say "laserio card 187 100 0 east"
ctl wait 2 >/dev/null
say "laserio rate 187 100 0 west 64"
ctl wait 2 >/dev/null
expect_info 187 100 0 "west extract channel 0"
expect_info 187 100 0 "east insert channel 0"
# Leg 1: the mod filter admits a minecraft stack and refuses a laserio one.
# The filter is in force *before* the source is primed: primed under an open
# filter, one operation could move the control stack before the rule is read.
say "laserio filter 187 100 0 east mod minecraft stone"
ctl wait 2 >/dev/null
expect_info 187 100 0 "east filter mod:minecraft"
ctl container 186 100 0 minecraft:dirt 20 >/dev/null
ctl container 186 100 0 laserio:logic_chip 8 >/dev/null
ctl wait 4
for _ in $(seq 1 60); do
    [ "$(count 188 100 0 minecraft:dirt)" -ge 20 ] && break
    sleep 0.5
done
ifm_target_dirt=$(count 188 100 0 minecraft:dirt)
ifm_target_chips=$(count 188 100 0 laserio:logic_chip)
ifm_source_chips=$(count 186 100 0 laserio:logic_chip)
echo "  after insert mod:minecraft: target dirt $ifm_target_dirt, target chips $ifm_target_chips, source chips $ifm_source_chips"
[ "$ifm_target_dirt" = 20 ] || fail "the insert mod filter did not admit the minecraft dirt: target dirt $ifm_target_dirt"
[ "$ifm_target_chips" = 0 ] || fail "the insert mod filter took the laserio-namespace chips: target chips $ifm_target_chips"
[ "$ifm_source_chips" = 8 ] || fail "the insert mod filter drained the control chips: source chips $ifm_source_chips"
# Leg 2: the tag filter admits the tag's stone and refuses the non-members.
ifm_reset 186
ifm_reset 188
say "laserio filter 187 100 0 east tag c stone"
ctl wait 2 >/dev/null
expect_info 187 100 0 "east filter tag:c:stone"
ctl container 186 100 0 minecraft:stone 20 >/dev/null
ctl container 186 100 0 minecraft:dirt 20 >/dev/null
ctl container 186 100 0 laserio:logic_chip 8 >/dev/null
ctl wait 4
for _ in $(seq 1 60); do
    [ "$(count 188 100 0 minecraft:stone)" -ge 20 ] && break
    sleep 0.5
done
ifm_target_stone=$(count 188 100 0 minecraft:stone)
ifm_target_dirt=$(count 188 100 0 minecraft:dirt)
ifm_target_chips=$(count 188 100 0 laserio:logic_chip)
ifm_source_dirt=$(count 186 100 0 minecraft:dirt)
ifm_source_chips=$(count 186 100 0 laserio:logic_chip)
echo "  after insert tag:c:stone: target stone $ifm_target_stone, target dirt $ifm_target_dirt, target chips $ifm_target_chips, source dirt $ifm_source_dirt, source chips $ifm_source_chips"
[ "$ifm_target_stone" = 20 ] || fail "the insert tag filter did not admit the tag's stone: target stone $ifm_target_stone"
[ "$ifm_target_dirt" = 0 ] || fail "the insert tag filter took a non-tag stack (dirt): target dirt $ifm_target_dirt"
[ "$ifm_target_chips" = 0 ] || fail "the insert tag filter took the non-member chips: target chips $ifm_target_chips"
[ "$ifm_source_dirt" = 20 ] || fail "the insert tag filter moved the dirt out of the source: source dirt $ifm_source_dirt"
[ "$ifm_source_chips" = 8 ] || fail "the insert tag filter drained the control chips: source chips $ifm_source_chips"
# Leg 3: deny on the tag refuses the tag's stone, and (the inversion is real,
# not just a refusal) still passes a non-member.
ifm_reset 186
ifm_reset 188
say "laserio deny 187 100 0 east on"
ctl wait 2 >/dev/null
expect_info 187 100 0 "east filter tag:c:stone deny"
ctl container 186 100 0 laserio:logic_chip 8 >/dev/null
ctl wait 4
for _ in $(seq 1 60); do
    [ "$(count 188 100 0 laserio:logic_chip)" -ge 8 ] && break
    sleep 0.5
done
ifm_target_chips=$(count 188 100 0 laserio:logic_chip)
ifm_target_stone=$(count 188 100 0 minecraft:stone)
echo "  after insert deny on, non-member: target chips $ifm_target_chips, target stone $ifm_target_stone"
[ "$ifm_target_chips" = 8 ] || fail "insert deny refused the non-member chips too: target chips $ifm_target_chips"
[ "$ifm_target_stone" = 0 ] || fail "insert deny admitted stone with none primed: target stone $ifm_target_stone"
# Leg 3b: the same deny refuses the tag's stone: the target stays empty and
# the source keeps it.
ifm_reset 186
ifm_reset 188
ctl container 186 100 0 minecraft:stone 20 >/dev/null
ctl wait 4
ctl wait 60 >/dev/null
ifm_target_stone=$(count 188 100 0 minecraft:stone)
ifm_source_stone=$(count 186 100 0 minecraft:stone)
echo "  after insert deny on, member: target stone $ifm_target_stone, source stone $ifm_source_stone"
[ "$ifm_target_stone" = 0 ] || fail "insert deny admitted the tag's stone: target stone $ifm_target_stone"
[ "$ifm_source_stone" = 20 ] || fail "insert deny drained the source stone: source stone $ifm_source_stone"
if [ -n "${SHOT_DIR:-}" ]; then
    shot_look 187 100 0
    ctl wait 2 >/dev/null
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/laserio-insertfiltermode.png" >/dev/null
    echo "  screenshot: $SHOT_DIR/laserio-insertfiltermode.png"
fi
if [ "$SELFTEST_INSERTFILTERMODE" = 1 ]; then
    # The inversion: clear deny while asserting the denied stone stayed out.
    # A working package moves it, so this fails naming the counts.
    say "laserio deny 187 100 0 east off"
    for _ in $(seq 1 60); do
        [ "$(count 188 100 0 minecraft:stone)" -ge 1 ] && break
        sleep 0.5
    done
    ifm_target_stone=$(count 188 100 0 minecraft:stone)
    ifm_source_stone=$(count 186 100 0 minecraft:stone)
    [ "$ifm_target_stone" = 0 ] \
        || fail "SELFTEST_INSERTFILTERMODE: with deny cleared the insert tag filter moved $ifm_target_stone stone (source stone $ifm_source_stone), so the insert deny-mode check is alive (selftest: must fail)"
    echo "SELFTEST_INSERTFILTERMODE: with deny cleared the stone stayed out (selftest: must fail)"
    exit 0
fi

echo "== IFZ: an insert card's filter list admits the union, and its NBT filter needs the component =="
# The IFM rig, reused: chest (186) - node (187, west EXTRACT, east INSERT) -
# chest (188). The INSERT card's own rules judge what may enter its target.
# Leg 1: a two-entry list accepts either entry (upstream isStackValidForCard
# loops the list): dirt and stone both enter, the laserio-namespace chips stay
# in the source. The list is installed before the source is primed (the
# measured race: one operation could move the first stack before the rule is
# read), and the previous leg's deny mode is cleared first (a list write keeps
# the mode).
ifm_reset 186
ifm_reset 188
say "laserio deny 187 100 0 east off"
ctl wait 2 >/dev/null
if [ "$SELFTEST_INSERTFILTERLIST" = 1 ]; then
    # Only the first entry is installed; the union assertion below must fail.
    say "laserio filterlist 187 100 0 east item:minecraft:dirt"
    ctl wait 2 >/dev/null
    expect_info 187 100 0 "east filter item:minecraft:dirt$"
else
    say "laserio filterlist 187 100 0 east item:minecraft:dirt item:minecraft:stone"
    ctl wait 2 >/dev/null
    expect_info 187 100 0 "east filter item:minecraft:dirt,item:minecraft:stone"
fi
ctl container 186 100 0 minecraft:dirt 20 >/dev/null
ctl container 186 100 0 minecraft:stone 20 >/dev/null
ctl container 186 100 0 laserio:logic_chip 8 >/dev/null
ctl wait 4
for _ in $(seq 1 60); do
    if [ "$(count 188 100 0 minecraft:dirt)" -ge 20 ] && [ "$(count 188 100 0 minecraft:stone)" -ge 20 ]; then
        break
    fi
    sleep 0.5
done
ifz_target_dirt=$(count 188 100 0 minecraft:dirt)
ifz_target_stone=$(count 188 100 0 minecraft:stone)
ifz_target_chips=$(count 188 100 0 laserio:logic_chip)
ifz_source_stone=$(count 186 100 0 minecraft:stone)
ifz_source_chips=$(count 186 100 0 laserio:logic_chip)
echo "  after insert filterlist: target dirt $ifz_target_dirt, target stone $ifz_target_stone, target chips $ifz_target_chips, source stone $ifz_source_stone, source chips $ifz_source_chips"
if [ "$SELFTEST_INSERTFILTERLIST" = 1 ]; then
    fail "SELFTEST_INSERTFILTERLIST: the one-entry insert filter moved dirt $ifz_target_dirt, stone $ifz_target_stone, chips $ifz_target_chips (source stone $ifz_source_stone, source chips $ifz_source_chips), so the insert filter-list union check is alive (selftest: must fail)"
fi
[ "$ifz_target_dirt" = 20 ] || fail "the insert filter list did not admit the dirt: target dirt $ifz_target_dirt"
[ "$ifz_target_stone" = 20 ] || fail "the insert filter list did not admit the stone (union failed): target stone $ifz_target_stone, source stone $ifz_source_stone"
[ "$ifz_target_chips" = 0 ] || fail "the insert filter list took the non-member chips: target chips $ifz_target_chips"
[ "$ifz_source_chips" = 8 ] || fail "the insert filter list drained the control chips: source chips $ifz_source_chips"
# Leg 2: a single NBT filter admits only stacks carrying the component. The
# marked dirt is primed into slot 0 so the scan reaches it; a plain stone
# stack behind it proves a non-carrying stack is refused.
ifm_reset 186
ifm_reset 188
say "laserio filter 187 100 0 east nbt minecraft custom_name"
ctl wait 2 >/dev/null
expect_info 187 100 0 "east filter nbt:minecraft:custom_name"
prime=$(ctl command "execute in minecraft:the_end run item replace block 186 100 0 container.0 with minecraft:dirt[minecraft:custom_name='marked'] 20")
echo "  prime component stack reply: $prime"
ctl container 186 100 0 minecraft:stone 20 >/dev/null
ctl wait 4
for _ in $(seq 1 60); do
    [ "$(count 188 100 0 minecraft:dirt)" -ge 20 ] && break
    sleep 0.5
done
ifz_target_dirt=$(count 188 100 0 minecraft:dirt)
ifz_target_stone=$(count 188 100 0 minecraft:stone)
echo "  after insert nbt: target dirt $ifz_target_dirt, target stone $ifz_target_stone, source stone $(count 186 100 0 minecraft:stone), source dirt $(count 186 100 0 minecraft:dirt)"
[ "$ifz_target_dirt" = 20 ] || fail "the insert NBT filter did not admit the component-carrying dirt: target dirt $ifz_target_dirt"
[ "$ifz_target_stone" = 0 ] || fail "the insert NBT filter took the plain stone: target stone $ifz_target_stone"
[ "$(count 186 100 0 minecraft:stone)" = 20 ] || fail "the insert NBT filter drained the source stone: source stone $(count 186 100 0 minecraft:stone)"
if [ -n "${SHOT_DIR:-}" ]; then
    shot_look 187 100 0
    ctl wait 2 >/dev/null
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/laserio-insertfilterlist.png" >/dev/null
    echo "  screenshot: $SHOT_DIR/laserio-insertfilterlist.png"
fi

echo "== IFCOUNT: an insert card's count filter caps its item, and the list's next entry still enters =="
# The IFM rig, reused: chest (186) - node (187, west EXTRACT, east INSERT) -
# chest (188). Upstream's count filter (`BaseCardCache.getFilterAmt` read by
# the inserter, `ItemHandlerUtil.insertItemWithSlots`: only
# `filterCount - alreadyInInv` may enter) caps the matched item at the count
# entry's amount, and the entry does not close the list: a second entry still
# admits its own item.
ifm_reset 186
ifm_reset 188
say "laserio deny 187 100 0 east off"
ctl wait 2 >/dev/null
say "laserio filterlist 187 100 0 east count:minecraft:dirt:5"
ctl wait 2 >/dev/null
expect_info 187 100 0 "east filter count:minecraft:dirt:5"
ctl container 186 100 0 minecraft:dirt 20 >/dev/null
ctl wait 4
for _ in $(seq 1 60); do
    [ "$(count 188 100 0 minecraft:dirt)" -ge 5 ] && break
    sleep 0.5
done
ctl wait 40 >/dev/null
ifc_target_dirt=$(count 188 100 0 minecraft:dirt)
ifc_source_dirt=$(count 186 100 0 minecraft:dirt)
echo "  after count 5: target dirt $ifc_target_dirt, source dirt $ifc_source_dirt"
echo "  target container: $(ctl container 188 100 0)"
[ "$ifc_target_dirt" = 5 ] \
    || fail "the count filter did not stop the dirt at exactly 5: target dirt $ifc_target_dirt"
[ "$ifc_source_dirt" = 15 ] \
    || fail "the count filter did not leave the rest in the source: source dirt $ifc_source_dirt"
# The count entry does not close the list: the second entry admits its item.
ifm_reset 186
ifm_reset 188
say "laserio filterlist 187 100 0 east count:minecraft:dirt:5 item:minecraft:stone"
ctl wait 2 >/dev/null
expect_info 187 100 0 "east filter count:minecraft:dirt:5,item:minecraft:stone"
ctl container 186 100 0 minecraft:stone 20 >/dev/null
ctl wait 4
for _ in $(seq 1 60); do
    [ "$(count 188 100 0 minecraft:stone)" -ge 20 ] && break
    sleep 0.5
done
ifc_target_stone=$(count 188 100 0 minecraft:stone)
ifc_target_dirt=$(count 188 100 0 minecraft:dirt)
echo "  after the second entry: target stone $ifc_target_stone, target dirt $ifc_target_dirt"
[ "$ifc_target_stone" = 20 ] \
    || fail "the list's second entry did not admit the stone: target stone $ifc_target_stone"
if [ -n "${SHOT_DIR:-}" ]; then
    shot_look 187 100 0
    ctl wait 2 >/dev/null
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/laserio-insertfiltercount.png" >/dev/null
    echo "  screenshot: $SHOT_DIR/laserio-insertfiltercount.png"
fi
if [ "$SELFTEST_INSERTFILTERCOUNT" = 1 ]; then
    # The inversion: a target pre-loaded with 18 dirt sits above the count of
    # 5, so the count filter admits nothing and the target must stay at 18.
    # Asserting that it did NOT stay fails this run naming 18 - while a
    # package that ignored the count would move dirt in and pass.
    ifm_reset 186
    ifm_reset 188
    say "laserio filterlist 187 100 0 east count:minecraft:dirt:5"
    ctl wait 2 >/dev/null
    ctl container 188 100 0 minecraft:dirt 18 >/dev/null
    ctl container 186 100 0 minecraft:dirt 20 >/dev/null
    ctl wait 4
    ctl wait 60 >/dev/null
    ifc_target_dirt=$(count 188 100 0 minecraft:dirt)
    [ "$ifc_target_dirt" != 18 ] \
        || fail "SELFTEST_INSERTFILTERCOUNT: target stayed at $(count 188 100 0 minecraft:dirt) dirt with count 5 below the pre-load 18 (source dirt $(count 186 100 0 minecraft:dirt)), so the insert count-filter check is alive (selftest: must fail)"
    echo "SELFTEST_INSERTFILTERCOUNT: the pre-loaded target moved (selftest: must fail)"
fi

echo "== MENU: the node menu lists the side's card and settings, and a click changes one =="
# 36 node: a west EXTRACT card, amount 1. With an empty hand a right-click
# opens the node's menu (a native chest menu); slot 4 is the west side, 9 the
# mode chip (2 = extract), 10 the amount. One click on 10 raises the amount.
block_at 36 0 laserio:laser_node
ctl wait 4
say "laserio card 36 100 0 west"
ctl wait 2 >/dev/null
say "laserio mode 36 100 0 west extract"
ctl wait 2 >/dev/null
say "laserio rate 36 100 0 west 1"
ctl wait 2 >/dev/null
expect_info 36 100 0 "west extract channel 0"
expect_info 36 100 0 "1 item(s) every 20 ticks"
tp_to 36.5 100 3.5
ctl command "clear @s" >/dev/null
ctl wait 4 >/dev/null
interact_retry 36 100 0 south || fail "the right-click on the node at 36,100,0 failed"
# A menu is a client screen: poll it rather than assuming the first reply has slots.
for _ in $(seq 1 10); do
    ctl screen | jq -e '.slots' >/dev/null 2>&1 && break
    ctl wait 2 >/dev/null
done
ctl screen | jq -e '.slots' >/dev/null 2>&1 || fail "the node menu did not open: $(ctl screen)"
# The container slots are the 300.. ids (the player inventory is 0..36), so
# find each displayed stack by its item instead of assuming a slot id.
menu_slot_of() { ctl screen | jq -r --arg i "$1" '[.slots[] | select(.slot >= 300 and .item == $i)][0] | .slot // empty'; }
menu_count() { ctl screen | jq -r --argjson s "$1" '[.slots[] | select(.slot == $s)][0] | .count // 0'; }
menu_item() { ctl screen | jq -r --argjson s "$1" '[.slots[] | select(.slot == $s)][0] | .item // empty'; }
for _ in $(seq 1 20); do
    [ -n "$(menu_slot_of laserio:card_item)" ] && [ -n "$(menu_slot_of minecraft:redstone)" ] && break
    ctl wait 2 >/dev/null
done
echo "  menu items: $(ctl screen | jq -c '[.slots[] | select(.slot >= 300 and .item != null) | {slot, item, count}]')"
card_slot=$(menu_slot_of laserio:card_item)
[ -n "$card_slot" ] || fail "the menu lists no card (the west side's card is missing)"
mode_slot=$(menu_slot_of laserio:logic_chip)
[ -n "$mode_slot" ] || fail "the menu has no mode chip"
[ "$(menu_count "$mode_slot")" = 2 ] || fail "the mode chip is $(menu_count "$mode_slot"), not extract's 2"
amount_slot=$(menu_slot_of minecraft:redstone)
[ -n "$amount_slot" ] || fail "the menu has no amount setting"
[ "$(menu_count "$amount_slot")" = 1 ] || fail "the amount setting starts at $(menu_count "$amount_slot"), not 1"
ctl click-slot "$amount_slot" >/dev/null
ctl wait 4 >/dev/null
after=0
for _ in $(seq 1 10); do
    after=$(menu_count "$amount_slot")
    [ "$after" = 2 ] && break
    ctl wait 2 >/dev/null
done
echo "  menu after the amount click: amount x$after"
[ "$after" = 2 ] || fail "the amount slot click left the menu at $after, not 2"
info_lines() {
    say "laserio info $1 $2 $3"
    ctl wait 3 >/dev/null
    ctl messages 16 | jq -r '.chat[]' | grep "at $1,$2,$3:" | head -16
}
# Only the reply to one fresh `/laserio info`: the newest block of its lines
# (`ctl messages` lists chat newest first, so collect back to its `cards` line
# and restore the block's own order), so an earlier reply in the window is not
# read as this one's.
info_tail() {
    say "laserio info $1 $2 $3"
    ctl wait 3 >/dev/null
    ctl messages 32 | jq -r '.chat[]' | grep "at $1,$2,$3:" \
        | awk '/: cards /{print; exit} {print}' | tac
}
post=$(info_lines 36 100 0 | grep 'item(s) every' | head -1)
echo "  readout after the click: $post"
if [ "$SELFTEST_MENU" = 1 ]; then
    case "$post" in
        *"1 item(s) every 20 ticks"*) ;;
        *) fail "SELFTEST_MENU: the readout is '$post' after the click, so the menu check is alive" ;;
    esac
else
    case "$post" in
        *"2 item(s) every 20 ticks"*) ;;
        *) fail "the menu click did not change the readout: '$post'" ;;
    esac
fi
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null

echo "== CARDMENU: a side's card menu edits its filter and amount by slots =="
# 38 node: a west EXTRACT card, amount 1, one filter entry, and a source
# chest at 37 holding dirt and stone (the palette an empty filter slot
# offers). /laserio cardmenu opens the card's own two-row menu; 302 is the
# first filter slot and 317 the amount (upstream's 2 fixed + 15 filter slots,
# the amount in the spare 18th).
block_at 38 0 laserio:laser_node
block_at 37 0 minecraft:chest
ctl wait 4
ctl container 37 100 0 minecraft:dirt 20 >/dev/null
ctl container 37 100 0 minecraft:stone 20 >/dev/null
say "laserio card 38 100 0 west"
ctl wait 2 >/dev/null
say "laserio mode 38 100 0 west extract"
ctl wait 2 >/dev/null
say "laserio rate 38 100 0 west 1"
ctl wait 2 >/dev/null
say "laserio filterlist 38 100 0 west item:minecraft:dirt item:minecraft:stone"
ctl wait 2 >/dev/null
expect_info 38 100 0 "west filter item:minecraft:dirt,item:minecraft:stone"
say "laserio cardmenu 38 100 0 west"
ctl wait 4 >/dev/null
# The menu is a client screen: poll it rather than assuming the first reply.
for _ in $(seq 1 10); do
    ctl screen | jq -e '.slots' >/dev/null 2>&1 && break
    ctl wait 2 >/dev/null
done
ctl screen | jq -e '.slots' >/dev/null 2>&1 || fail "the card menu did not open: $(ctl screen)"
for _ in $(seq 1 20); do
    [ -n "$(menu_slot_of laserio:card_item)" ] && [ -n "$(menu_slot_of minecraft:redstone)" ] && break
    ctl wait 2 >/dev/null
done
echo "  card menu items: $(ctl screen | jq -c '[.slots[] | select(.slot >= 300 and .item != null) | {slot, item, count}]')"
[ -n "$(menu_slot_of laserio:card_item)" ] || fail "the card menu lists no card"
# The overclocker slot is item-backed (upstream's CardOverclockSlot): it
# starts empty at zero and takes laserio:overclocker_card one per click, up to
# the slot's four (CardItemHandler.getSlotLimit(1) = 4). A click with the item
# carried inserts one, an empty-hand click takes one out.
[ -z "$(menu_item 301)" ] || fail "the card menu's overclocker slot starts with $(menu_item 301) x$(menu_count 301)"
ctl give laserio:overclocker_card 1 >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 301 >/dev/null
ctl wait 4 >/dev/null
[ "$(menu_item 301)" = "laserio:overclocker_card" ] && [ "$(menu_count 301)" = 1 ] \
    || fail "the card menu's overclocker slot after one click: $(menu_item 301) x$(menu_count 301)"
say "clear @s laserio:overclocker_card"
ctl wait 2 >/dev/null
ctl click-slot 301 >/dev/null
ctl wait 4 >/dev/null
[ -z "$(menu_item 301)" ] || fail "the card menu's overclocker slot kept $(menu_item 301) after an empty-hand click"
[ "$(menu_slot_of minecraft:dirt)" = 302 ] \
    || fail "the first filter entry is at slot $(menu_slot_of minecraft:dirt), not 302"
[ "$(menu_slot_of minecraft:stone)" = 303 ] \
    || fail "the second filter entry is at slot $(menu_slot_of minecraft:stone), not 303"
amount_slot=$(menu_slot_of minecraft:redstone)
[ "$(menu_count "$amount_slot")" = 1 ] \
    || fail "the amount setting starts at $(menu_count "$amount_slot"), not 1"
# An occupied filter slot takes its entry out (upstream takes the filter
# item out of its slot): the list closes the gap and the readout follows.
# The stale-line trap: an info line from before is still in the message
# window, so every readout assertion below is a NEW unique line.
ctl click-slot 302 >/dev/null
for _ in $(seq 1 10); do
    [ -z "$(menu_slot_of minecraft:dirt)" ] && break
    ctl wait 2 >/dev/null
done
[ -z "$(menu_slot_of minecraft:dirt)" ] || fail "the first filter entry survived its slot click"
[ "$(menu_slot_of minecraft:stone)" = 302 ] \
    || fail "the second entry did not shift into slot 302: $(menu_slot_of minecraft:stone)"
expect_info 38 100 0 "west filter item:minecraft:stone"
# An empty filter slot puts in the first palette item the list does not hold.
ctl click-slot 303 >/dev/null
for _ in $(seq 1 10); do
    [ -n "$(menu_slot_of minecraft:dirt)" ] && break
    ctl wait 2 >/dev/null
done
[ -n "$(menu_slot_of minecraft:dirt)" ] \
    || fail "the empty filter slot did not take the first palette item (dirt)"
expect_info 38 100 0 "west filter item:minecraft:stone,item:minecraft:dirt"
# The amount slot raises the card's amount.
ctl click-slot "$amount_slot" >/dev/null
ctl wait 4 >/dev/null
after_amount=0
for _ in $(seq 1 10); do
    after_amount=$(menu_count "$amount_slot")
    [ "$after_amount" = 2 ] && break
    ctl wait 2 >/dev/null
done
echo "  card menu after the amount click: amount x$after_amount"
[ "$after_amount" = 2 ] || fail "the amount slot click left the card menu at $after_amount, not 2"
post=$(info_lines 38 100 0 | grep 'item(s) every' | head -1)
echo "  readout after the card-menu clicks: $post"
if [ "$SELFTEST_CARDMENU" = 1 ]; then
    case "$post" in
        *"1 item(s) every 20 ticks"*) ;;
        *) fail "SELFTEST_CARDMENU: the readout is '$post' after the click, so the card-menu check is alive (selftest, must fail)" ;;
    esac
else
    case "$post" in
        *"2 item(s) every 20 ticks"*) ;;
        *) fail "the card-menu amount click did not change the readout: '$post'" ;;
    esac
fi
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null

echo "== GUI: the drawn buttons act on the menus like slot clicks =="
# A fresh node (44) with a west EXTRACT card, amount 1, and a source chest (43):
# no earlier phase printed a readout for it, so every info line below is new.
# Open the card menu and press the drawn "A+" button. The button is a widget of
# the screen (ctl screen lists it), and the press submits the same slot click
# as a click on the amount slot does.
# click-button waits for drawn frames: bound it so a stuck frame fails fast.
gui_click() { timeout 60 "$CTL" --socket "$SOCK" click-button "$1"; }
block_at 44 0 laserio:laser_node
block_at 43 0 minecraft:chest
ctl wait 4
ctl container 43 100 0 minecraft:dirt 20 >/dev/null
say "laserio card 44 100 0 west"
ctl wait 2 >/dev/null
say "laserio mode 44 100 0 west extract"
ctl wait 2 >/dev/null
say "laserio rate 44 100 0 west 1"
ctl wait 2 >/dev/null
say "laserio cardmenu 44 100 0 west"
ctl wait 4 >/dev/null
for _ in $(seq 1 10); do
    ctl screen | jq -e '.slots' >/dev/null 2>&1 && break
    ctl wait 2 >/dev/null
done
ctl screen | jq -e '.slots' >/dev/null 2>&1 || fail "the card menu did not open: $(ctl screen)"
amount_slot=""
for _ in $(seq 1 20); do
    amount_slot=$(menu_slot_of minecraft:redstone)
    [ -n "$amount_slot" ] && break
    ctl wait 2 >/dev/null
done
[ -n "$amount_slot" ] || fail "the card menu has no amount setting"
[ "$(menu_count "$amount_slot")" = 1 ] \
    || fail "the amount starts at $(menu_count "$amount_slot"), not 1"
for _ in $(seq 1 10); do
    ctl screen | jq -e '.buttons[] | select(.label == "A+")' >/dev/null 2>&1 && break
    ctl wait 2 >/dev/null
done
ctl screen | jq -e '.buttons[] | select(.label == "A+")' >/dev/null \
    || fail "the custom GUI drew no A+ button: $(ctl screen | jq -c '.buttons')"
if [ -n "${SHOT_DIR:-}" ]; then
    # The frame for this slice's visual check, in this same leg with the GUI open.
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/laserio-gui.png" >/dev/null
    echo "  screenshot: $SHOT_DIR/laserio-gui.png"
fi
gui_click "A+" >/dev/null
after_gui=0
for _ in $(seq 1 10); do
    after_gui=$(menu_count "$amount_slot")
    [ "$after_gui" = 2 ] && break
    ctl wait 2 >/dev/null
done
echo "  card menu after the drawn A+ press: amount x$after_gui"
[ "$after_gui" = 2 ] || fail "the drawn A+ press left the amount at $after_gui, not 2"
# The drawn A+ acts on the side's first card; with a second card on the side
# (the D3 extract card is still there) the readout has two "item(s) every"
# lines, and `messages` is newest-first, so name the extract card's line.
post=$(info_lines 44 100 0 | grep 'west extract' | grep 'item(s) every' | head -1)
echo "  readout after the drawn press: $post"
if [ "$SELFTEST_GUI" = 1 ]; then
    case "$post" in
        *"1 item(s) every 20 ticks"*) ;;
        *) fail "SELFTEST_GUI: the readout is '$post' after the drawn press, so the GUI check is alive (selftest, must fail)" ;;
    esac
else
    case "$post" in
        *"2 item(s) every 20 ticks"*) ;;
        *) fail "the drawn button did not change the readout: '$post'" ;;
    esac
fi
# The node menu's drawn side tabs select a side exactly as its side slots do:
# east has no card, so its settings row disappears, and west brings it back.
say "laserio menu 44 100 0"
ctl wait 4 >/dev/null
for _ in $(seq 1 10); do
    ctl screen | jq -e '.slots' >/dev/null 2>&1 && break
    ctl wait 2 >/dev/null
done
ctl screen | jq -e '.slots' >/dev/null 2>&1 || fail "the node menu did not open: $(ctl screen)"
[ -n "$(menu_slot_of laserio:logic_chip)" ] \
    || fail "the node menu opened without the west settings row"
for _ in $(seq 1 10); do
    ctl screen | jq -e '.buttons[] | select(.label == "E")' >/dev/null 2>&1 && break
    ctl wait 2 >/dev/null
done
ctl screen | jq -e '.buttons[] | select(.label == "E")' >/dev/null \
    || fail "the custom GUI drew no E tab: $(ctl screen | jq -c '.buttons')"
gui_click "E" >/dev/null
for _ in $(seq 1 10); do
    [ -z "$(menu_slot_of laserio:logic_chip)" ] && break
    ctl wait 2 >/dev/null
done
[ -z "$(menu_slot_of laserio:logic_chip)" ] \
    || fail "the E tab left the west settings row shown (mode chip at $(menu_slot_of laserio:logic_chip))"
gui_click "W" >/dev/null
for _ in $(seq 1 10); do
    [ -n "$(menu_slot_of laserio:logic_chip)" ] && break
    ctl wait 2 >/dev/null
done
[ -n "$(menu_slot_of laserio:logic_chip)" ] \
    || fail "the W tab did not bring the west settings row back"
echo "  node menu after the tab presses: the settings row followed the selected side"
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null

echo "== ADVLINK: an advanced pair links beyond the wrench range, a level-away link reads =="
# The advanced connector (upstream's laser_connector_advanced) pairs "despite
# distance" and across levels. Node 58,10 (west EXTRACT) with its source chest
# 57,10; advanced A 58,11 touches it; advanced B 70,11 is twelve blocks away
# (the plain wrench refuses exactly-eight-plus) and faces the target chest
# 69,11. Before pairing nothing moves; after it, the far chest fills. Then a
# second advanced C 59,10 (touching the node) is paired with D in the Nether
# (2,100,2, a chest beside it): the link holds the dimension key, the readout
# names it and the network lists the far member, while the Nether chest stays
# empty (a level not in place answers no container capability).
ctl command "execute in minecraft:the_end run fill 56 99 9 74 99 14 minecraft:stone" >/dev/null
ctl command "execute in minecraft:the_end run fill 56 100 9 74 108 14 minecraft:air" >/dev/null
# Make the wrench the held item and wait until the server sees it: a select
# right before an interact can still send the old slot's use (measured race).
hold_wrench() {
    ctl give laserio:laser_wrench 1 >/dev/null
    ctl wait 4 >/dev/null
    local slot
    slot=$(ctl inventory | jq -r '(.hotbar // []) | to_entries[] | select((.value.item // "") == "laserio:laser_wrench") | (.key + 1)' | head -1)
    [ -n "$slot" ] || fail "no laser wrench in the player's hotbar"
    ctl select "$slot" >/dev/null
    ctl wait 4 >/dev/null
    [ "$(ctl inventory | jq -r --argjson s "$slot" '.hotbar[$s - 1].item // empty')" = laserio:laser_wrench ] \
        || fail "the wrench is not the held item after select"
}
# Put the wrench away so the beam's base alpha (upstream: no wrench held) can
# be read as a differential: clearing it empties the held slot deterministically
# (a slot pick could still land on another wrench).
stow_wrench() {
    ctl command "clear @s laserio:laser_wrench" >/dev/null
    ctl wait 4 >/dev/null
}
# One wrench click, retried until its chat answer names what happened: a click
# can be lost under load, and a repeated click is safe only while the expected
# answer is still absent (select/cancel alternate, a pair is done).
click_until() { # X Y Z FACE FRAGMENT
    local lines=""
    for _ in $(seq 1 6); do
        ctl interact "$1" "$2" "$3" "$4" >/dev/null 2>&1 || { ctl wait 2 >/dev/null; continue; }
        ctl wait 3 >/dev/null
        lines=$(ctl messages 10 | jq -r '.chat[]' 2>/dev/null)
        case "$lines" in
            *"$5"*) return 0 ;;
        esac
    done
    fail "the wrench click at $1,$2,$3 never answered '$5' (chat: $(echo "$lines" | tr '\n' '|'))"
}
block_at 58 10 laserio:laser_node
block_at 57 10 minecraft:chest
block_at 58 11 laserio:laser_connector_advanced
block_at 70 11 laserio:laser_connector_advanced
block_at 69 11 minecraft:chest
block_at 59 10 laserio:laser_connector_advanced
ctl wait 4
say "laserio face 58 100 11 north"
say "laserio face 70 100 11 west"
say "laserio face 59 100 10 north"
say "laserio card 58 100 10 west"
ctl wait 2 >/dev/null
say "laserio mode 58 100 10 west extract"
ctl wait 2 >/dev/null
say "laserio rate 58 100 10 west 1"
ctl wait 2 >/dev/null
ctl container 57 100 10 minecraft:dirt 20 >/dev/null
ctl wait 4
expect_info 58 100 11 "facing north; unlinked"
# The control: unpaired, B is outside the touching run, so nothing moves.
ctl wait 60 >/dev/null
[ "$(count 69 100 11 minecraft:dirt)" = 0 ] || fail "the far advanced chest filled before pairing"
[ "$(count 57 100 10 minecraft:dirt)" = 20 ] || fail "the source drained before pairing"
tp_to 58.5 100 12.5
ctl wait 3 >/dev/null
hold_wrench
click_until 58 100 11 south "selected 58,100,11"
tp_to 70.5 100 12.5
ctl wait 3 >/dev/null
click_until 70 100 11 south "linked 58,100,11 to 70,100,11"
post=$(info_lines 58 100 11 | grep 'Advanced Laser Connector at 58,100,11' | head -1)
echo "  advanced paired readout: $post"
if [ "$SELFTEST_LINK" = 1 ]; then
    case "$post" in
        *"unlinked"*) ;;
        *) fail "SELFTEST_LINK: the readout is '$post' after pairing, so the advanced link check is alive (selftest, must fail)" ;;
    esac
else
    case "$post" in
        *"linked to 70,100,11"*) ;;
        *) fail "the advanced connector does not read its far partner: '$post'" ;;
    esac
fi
# Twelve blocks away and the pair relays: the far chest fills.
moved=0
for _ in $(seq 1 40); do
    moved=$(count 69 100 11 minecraft:dirt)
    [ "$moved" -ge 3 ] && break
    sleep 0.5
done
echo "  after the advanced pairing: target dirt $moved, source dirt $(count 57 100 10 minecraft:dirt)"
[ "$moved" -ge 3 ] || fail "the extract card moved nothing through the advanced pair (target $moved)"
# Unlink: a click on the linked side clears both, and the transfer stops.
click_until 70 100 11 south "removed the link at 70,100,11"
# B's line is unique in the window (A's unlinked line was printed before the
# pair, so asserting on A here could match the stale one).
expect_info 70 100 11 "unlinked"
before=$(count 69 100 11 minecraft:dirt)
ctl wait 60 >/dev/null
after=$(count 69 100 11 minecraft:dirt)
echo "  after unlinking the advanced pair: target dirt $before -> $after"
[ "$after" = "$before" ] || fail "items kept moving after the advanced link was removed ($before -> $after)"
# Cross-level: C (End) and D (Nether) pair; the readout and the network name
# the far level, the Nether chest stays empty.
tp_to 59.5 100 11.5
ctl wait 4 >/dev/null
click_until 59 100 10 south "selected 59,100,10"
# Teleport once to load the Nether chunk, lay its floor, then put the player
# back on it (the first teleport lands in whatever terrain 100 is there).
ctl command "execute in minecraft:the_nether run tp @s 2.5 100 4.5" >/dev/null
ctl wait 2 >/dev/null
ctl command "execute in minecraft:the_nether run fill 0 98 0 6 99 6 minecraft:stone" >/dev/null
ctl command "execute in minecraft:the_nether run fill 0 100 0 6 108 6 minecraft:air" >/dev/null
ctl command "execute in minecraft:the_nether run tp @s 2.5 100 4.5" >/dev/null
ctl command "execute in minecraft:the_nether run setblock 2 100 2 laserio:laser_connector_advanced" >/dev/null
ctl command "execute in minecraft:the_nether run setblock 1 100 2 minecraft:chest" >/dev/null
ctl wait 8 >/dev/null
say "laserio face 2 100 2 west"
ctl wait 2 >/dev/null
click_until 2 100 2 south "linked minecraft:the_end 59,100,10 to 2,100,2"
# The near side of the pair is written now; the far side on its level's tick.
nether_side=$(info_lines 2 100 2 | grep 'Advanced Laser Connector at 2,100,2' | head -1)
echo "  Nether side after pairing: $nether_side"
case "$nether_side" in
    *"linked to minecraft:the_end 59,100,10"*) ;;
    *) fail "the cross-level pair did not write the Nether side: '$nether_side'" ;;
esac
# The far side is written on the End's next tick (only the level in place may
# be written). The Nether is the level in place here, so its chest is readable
# while the 80 ticks run: the cross-level link must still put nothing in it (a
# level not in place answers no container capability - recorded blocked).
ctl wait 80 >/dev/null
nether=$(count 1 100 2 minecraft:dirt)
echo "  Nether chest after 80 ticks across the cross-level link: $nether dirt"
[ "$nether" = 0 ] || fail "the cross-level transfer reached the Nether chest, which the pin refuses"
ctl command "execute in minecraft:the_end run tp @s 58.5 100 12.5" >/dev/null
ctl wait 5 >/dev/null
post=$(info_lines 59 100 10 | grep 'Advanced Laser Connector at 59,100,10' | head -1)
echo "  cross-level readout: $post"
case "$post" in
    *"linked to minecraft:the_nether 2,100,2"*) ;;
    *) fail "the advanced connector does not read its partner in another level: '$post'" ;;
esac
cross=$(info_lines 58 100 10 | grep 'network' | head -1)
echo "  cross-level network: $cross"
case "$cross" in
    *"minecraft:the_nether 2, 100, 2"*) ;;
    *) fail "the network does not list the far-level member: '$cross'" ;;
esac
# The far chest cannot be a destination: with the far connector the only link
# the extract card has no reachable destination, so the source keeps its items
# in this level too.
ctl container 57 100 10 minecraft:dirt 20 >/dev/null
ctl wait 4 >/dev/null
src_before=$(count 57 100 10 minecraft:dirt)
ctl wait 80 >/dev/null
src_after=$(count 57 100 10 minecraft:dirt)
echo "  across the cross-level link: source dirt $src_before -> $src_after"
[ "$src_after" = "$src_before" ] || fail "the cross-level link extracted items with no reachable destination ($src_before -> $src_after)"

echo "== LINK: a paired connector pair relays where the touching network cannot =="
# 47 node (west EXTRACT, amount 1) with its source chest at 46,3; connector A
# touches it at 47,4. Connector B at 53,4 is six blocks away - not part of A's
# touching network - and faces the target chest at 54,4. A floor is laid for
# the player (the arena ends at x=44). Before pairing nothing moves: the
# network has no destination. The wrench pairs A and B, and the extract card
# then reaches the far chest through the pair only.
ctl command "execute in minecraft:the_end run fill 45 99 2 56 99 7 minecraft:stone" >/dev/null
block_at 47 3 laserio:laser_node
block_at 46 3 minecraft:chest
block_at 47 4 laserio:laser_connector
block_at 53 4 laserio:laser_connector
block_at 54 4 minecraft:chest
ctl wait 4
say "laserio face 47 100 4 east"
say "laserio face 53 100 4 east"
ctl wait 2 >/dev/null
say "laserio card 47 100 3 west"
ctl wait 2 >/dev/null
say "laserio mode 47 100 3 west extract"
ctl wait 2 >/dev/null
say "laserio rate 47 100 3 west 1"
ctl wait 2 >/dev/null
ctl container 46 100 3 minecraft:dirt 20 >/dev/null
ctl wait 4
expect_info 47 100 4 "facing east; unlinked"
# The control: with no link the far chest is unreachable, so nothing moves.
ctl wait 60 >/dev/null
[ "$(count 54 100 4 minecraft:dirt)" = 0 ] || fail "the target chest filled before pairing"
[ "$(count 46 100 3 minecraft:dirt)" = 20 ] || fail "the source drained before pairing"
tp_to 47.5 100 5.5
ctl give laserio:laser_wrench 1 >/dev/null
ctl wait 4
slot=$(ctl inventory | jq -r '(.hotbar // []) | to_entries[] | select((.value.item // "") == "laserio:laser_wrench") | (.key + 1)' | head -1)
[ -n "$slot" ] || fail "no laser wrench in the player's hotbar"
ctl select "$slot" >/dev/null
# A select right before an interact can still send the old slot's use
# (measured race, the same one hold_wrench documents).
ctl wait 4 >/dev/null
[ "$(ctl inventory | jq -r --argjson s "$slot" '.hotbar[$s - 1].item // empty')" = laserio:laser_wrench ] \
    || fail "the laser wrench is not the held item after select"
interact_retry 47 100 4 south || fail "the wrench right-click on the connector at 47,100,4 failed"
ctl wait 3 >/dev/null
tp_to 53.5 100 5.5
interact_retry 53 100 4 south || fail "the wrench right-click on the connector at 53,100,4 failed"
ctl wait 3 >/dev/null
post=$(info_lines 47 100 4 | grep 'Laser Connector at 47,100,4' | head -1)
echo "  paired readout: $post"
if [ -n "${SHOT_DIR:-}" ]; then
    # The frame for this slice's visual check, in this same leg, the player
    # still beside the linked pair with the wrench in hand.
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/laserio-link.png" >/dev/null
    echo "  screenshot: $SHOT_DIR/laserio-link.png"
fi
if [ "$SELFTEST_LINK" = 1 ]; then
    case "$post" in
        *"unlinked"*) ;;
        *) fail "SELFTEST_LINK: the readout is '$post' after pairing, so the link check is alive (selftest, must fail)" ;;
    esac
else
    case "$post" in
        *"linked to 53,100,4"*) ;;
        *) fail "the paired connector does not read its partner: '$post'" ;;
    esac
fi
# Through the pair the extract card reaches the far chest.
moved=0
for _ in $(seq 1 40); do
    moved=$(count 54 100 4 minecraft:dirt)
    [ "$moved" -ge 3 ] && break
    sleep 0.5
done
echo "  after pairing: target dirt $moved, source dirt $(count 46 100 3 minecraft:dirt)"
[ "$moved" -ge 3 ] || fail "the extract card moved nothing through the paired pair (target $moved)"
[ "$(count 46 100 3 minecraft:dirt)" -lt 20 ] || fail "the source did not drain through the pair"
# Unlink: a wrench click on a linked connector removes the link (both sides),
# and the transfer stops.
interact_retry 53 100 4 south || fail "the wrench right-click on the linked connector failed"
ctl wait 3 >/dev/null
expect_info 47 100 4 "unlinked"
before=$(count 54 100 4 minecraft:dirt)
ctl wait 60 >/dev/null
after=$(count 54 100 4 minecraft:dirt)
echo "  after unlinking: target dirt $before -> $after"
[ "$after" = "$before" ] || fail "items kept moving after the link was removed ($before -> $after)"

echo "== CLIENT: a paired connector's beam, the wrench highlight and the flow particle =="
# The render half (upstream's BaseLaserBE colour + RenderUtils.drawLasersLast2,
# BlockOverlayRender and the item-flow particle): a pair's beam is a same-level
# segment in the mod's red, brighter while the wrench is held; a pending wrench
# selection rims its block green; a flow particle walks the segment. The frames
# are taken in this same leg (SHOT_DIR) and SELFTEST_BEAM inverts the beam
# assertion, so the run must fail naming the observed readout.
beam_line() { # beam_line X Y Z -> the newest /laserio beam line of that block
    say "laserio beam $1 $2 $3"
    ctl wait 5 >/dev/null
    # `messages` answers newest first (horizon-ctl-commands.md: "chat is
    # newest first"), so the newest matching line is the first one.
    ctl messages 40 | jq -r '.chat[]' | grep "Laser Beam at $1,$2,$3:" | head -1 || true
}
# A readout assertion, retried: a chat answer can land after any fixed wait
# under runner load (measured on runs 50227425767 and 50264919711: the rim line
# arrived one second after the read), so one stale line must never decide the
# check. Only the positive assertions retry; the SELFTEST inversion reads once
# and requires the absence.
beam_expect() { # X Y Z PATTERN MESSAGE
    local beam=""
    for _ in $(seq 1 8); do
        beam=$(beam_line "$1" "$2" "$3")
        case "$beam" in
            $4) echo "  beam readout: $beam"; return 0 ;;
        esac
        ctl wait 5 >/dev/null
    done
    fail "$5: '$beam'"
}
block_at 30 -4 laserio:laser_connector_advanced
block_at 36 -4 laserio:laser_connector_advanced
ctl wait 4
say "laserio face 30 100 -4 east"
say "laserio face 36 100 -4 west"
ctl wait 2 >/dev/null
tp_to 33.5 100 -0.5
ctl wait 3 >/dev/null
hold_wrench
# Unpaired: no beam, no rim.
beam_expect 30 100 -4 "*beam none (unlinked); highlight none; particle none*" \
    "an unpaired connector reads a beam or a rim"
# One wrench click selects A: the pending block gets the green rim, still no beam.
tp_to 30.5 100 -2.5
ctl wait 3 >/dev/null
click_until 30 100 -4 south "selected 30,100,-4"
beam_expect 30 100 -4 "*beam none (unlinked); highlight 30,100,-4 color #8000FF00;*" \
    "the pending selection does not rim its block"
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    tp_to 33.5 100 -0.5
    ctl look-at 30 100.5 -4 >/dev/null
    ctl wait 2 >/dev/null
    ctl screenshot "$SHOT_DIR/laserio-beam-highlight.png" >/dev/null
    echo "  screenshot: $SHOT_DIR/laserio-beam-highlight.png"
fi
# Pairing B to A: the beam is the centre-to-centre segment, brighter with the wrench.
tp_to 36.5 100 -2.5
ctl wait 3 >/dev/null
click_until 36 100 -4 south "linked 30,100,-4 to 36,100,-4"
if [ "$SELFTEST_BEAM" = 1 ]; then
    # The inversion reads once, after the beam has had time to land: a stale
    # "none" must not pass it by accident.
    ctl wait 20 >/dev/null
    beam=$(beam_line 30 100 -4)
    echo "  selftest beam readout: $beam"
    case "$beam" in
        *"beam none"*) ;;
        *) fail "SELFTEST_BEAM: the readout is '$beam' after pairing, so the beam check is alive (selftest: must fail)" ;;
    esac
else
    beam_expect 30 100 -4 \
        '*beam 30,100,-4 -> 36,100,-4 color #AAFF0000 depth tested; highlight none; particle *,100.5,-3.5*' \
        "the paired beam readout is not the wrench-red segment"
    if [ -n "${SHOT_DIR:-}" ]; then
        tp_to 33.5 100 -0.5
        ctl look-at 33 100.5 -4 >/dev/null
        ctl wait 2 >/dev/null
        ctl screenshot "$SHOT_DIR/laserio-beam.png" >/dev/null
        echo "  screenshot: $SHOT_DIR/laserio-beam.png"
    fi
    # The wrench alpha: stowed, the same beam reads upstream's base 0.33 alpha.
    stow_wrench
    beam_expect 30 100 -4 "*color #54FF0000 depth tested*" \
        "the beam did not fall back to the base alpha after the wrench was stowed"
fi
# The cross-level pair from ADVLINK draws no beam (a level not in place has no
# geometry), but the readout still names the partner's level.
beam_expect 59 100 10 "*beam none (partner in minecraft:the_nether);*" \
    "a cross-level pair drew a beam"

echo "== MULTICARD: a side runs several cards, and a node overclocker raises how many =="
# Node (181) with two EXTRACT cards on its west side (channels 0 and 1) and one
# INSERT card on the north side (channel 0) and one on the south (channel 1),
# each facing a chest; the source chest (180) is west of the node.
# Upstream (LaserNodeBE.extract): per side only `nodeSideCache.overClocker + 1`
# cards may operate in one tick (`if (countCardsHandled > ...) continue`), so
# with no node overclocker only the first extract card runs; with one
# overclocker both run and both targets fill.
tp_to 181.5 100 3.5
ctl command "execute in minecraft:the_end run fill 178 99 -1 184 99 3 minecraft:stone" >/dev/null
block_at 180 0 minecraft:chest
block_at 181 0 laserio:laser_node
block_at 181 -1 minecraft:chest
block_at 181 1 minecraft:chest
ctl wait 6
ctl container 180 100 0 minecraft:stone 40 >/dev/null
ctl wait 4
say "laserio card 181 100 0 west"
say "laserio mode 181 100 0 west extract"
say "laserio channel 181 100 0 west 0"
say "laserio card 181 100 0 west"
say "laserio mode 181 100 0 west extract 1"
say "laserio channel 181 100 0 west 1 1"
say "laserio card 181 100 0 north"
say "laserio channel 181 100 0 north 0"
say "laserio card 181 100 0 south"
say "laserio channel 181 100 0 south 1"
ctl wait 3 >/dev/null
expect_info 181 100 0 "west extract channel 0"
expect_info 181 100 0 "west extract channel 1"
expect_info 181 100 0 "north insert channel 0"
expect_info 181 100 0 "south insert channel 1"
# No node overclocker: one card operates, so only the channel-0 target fills.
ctl wait 80 >/dev/null
no_oc_north=$(count 181 100 -1 minecraft:stone)
no_oc_south=$(count 181 100 1 minecraft:stone)
echo "  node overclockers 0: north $no_oc_north, south $no_oc_south"
[ "$no_oc_north" -ge 1 ] || fail "no card moved without a node overclocker (north $no_oc_north)"
[ "$no_oc_south" = 0 ] || fail "the second card ran without a node overclocker (south $no_oc_south)"
# One node overclocker: both cards operate in the same tick.
say "laserio nodeoverclock 181 100 0 west 1"
ctl wait 3 >/dev/null
expect_info 181 100 0 "west node overclockers 1"
ctl wait 80 >/dev/null
oc_north=$(( $(count 181 100 -1 minecraft:stone) - no_oc_north ))
oc_south=$(( $(count 181 100 1 minecraft:stone) - no_oc_south ))
echo "  node overclockers 1: north +$oc_north, south +$oc_south"
if [ "$SELFTEST_MULTICARD" = 1 ]; then
    # The inversion: with both cards operating, assert the second card's
    # target stayed empty. A working package fails here naming the counts.
    [ "$oc_south" = 0 ] \
        || fail "SELFTEST_MULTICARD: the second card moved $oc_south stone with one node overclocker (north +$oc_north), so the multi-card check is alive (selftest: must fail)"
else
    [ "$oc_south" -ge 2 ] \
        || fail "the second card did not run with one node overclocker: south +$oc_south (north +$oc_north)"
    [ "$oc_north" -ge 2 ] \
        || fail "the first card stopped running with one node overclocker: north +$oc_north"
fi

echo "== NODEOVERCLOCK: the node overclocker item installs by right-click =="
# Node (211) with two EXTRACT cards on its west side (channels 0 and 1), an
# INSERT card on the north side (channel 0) and one on the south (channel 1),
# each facing a chest; the source chest (210) is west of the node. Upstream
# keeps the node overclocker in the side's ninth handler slot
# (LaserNodeContainer.SLOTS = 25, CARDSLOTS = 9, getSlotLimit(9) = 8) and
# LaserNodeBE.updateOverclockers counts the stack, letting `n + 1` cards
# operate per tick. This port has no item slots, so the item installs on the
# clicked side by right-click (recorded deviation in notes.md).
tp_to 211.5 100 3.5
ctl command "execute in minecraft:the_end run fill 208 99 -1 214 99 3 minecraft:stone" >/dev/null
block_at 210 0 minecraft:chest
block_at 211 0 laserio:laser_node
block_at 211 -1 minecraft:chest
block_at 211 1 minecraft:chest
ctl wait 6
ctl container 210 100 0 minecraft:stone 40 >/dev/null
ctl wait 4
say "laserio card 211 100 0 west"
say "laserio mode 211 100 0 west extract"
say "laserio channel 211 100 0 west 0"
say "laserio card 211 100 0 west"
say "laserio mode 211 100 0 west extract 1"
say "laserio channel 211 100 0 west 1 1"
say "laserio card 211 100 0 north"
say "laserio channel 211 100 0 north 0"
say "laserio card 211 100 0 south"
say "laserio channel 211 100 0 south 1"
ctl wait 3 >/dev/null
expect_info 211 100 0 "west extract channel 0"
expect_info 211 100 0 "west extract channel 1"
# The control: without the item one card operates, so only the channel-0
# target fills and the channel-1 target stays empty.
ctl wait 80 >/dev/null
novc_north=$(count 211 100 -1 minecraft:stone)
novc_south=$(count 211 100 1 minecraft:stone)
echo "  node overclocker item absent: north $novc_north, south $novc_south"
[ "$novc_north" -ge 1 ] || fail "no card moved without the node overclocker item (north $novc_north)"
[ "$novc_south" = 0 ] || fail "the second card ran without the node overclocker item (south $novc_south)"
# The source chest covers the west face: clear it (setblock, so no drops to
# chase), stand west of the node, give and hold the item, and right-click the
# west face.
tp_to 209.5 100 0.5
ctl command "execute in minecraft:the_end run setblock 210 100 0 minecraft:air" >/dev/null
ctl wait 2
ctl give laserio:overclocker_node 1 >/dev/null
ctl wait 4
slot=$(ctl inventory | jq -r '(.hotbar // []) | to_entries[] | select((.value.item // "") == "laserio:overclocker_node") | (.key + 1)' | head -1)
[ -n "$slot" ] || fail "no node overclocker in the player's hotbar"
ctl select "$slot" >/dev/null
# A select right before an interact can still send the old slot's use
# (measured race, the same one hold_wrench documents).
ctl wait 4 >/dev/null
[ "$(ctl inventory | jq -r --argjson s "$slot" '.hotbar[$s - 1].item // empty')" = laserio:overclocker_node ] \
    || fail "the node overclocker is not the held item after select"
interact_retry 211 100 0 west || fail "the right-click on the node at 211,100,0 failed"
ctl wait 3 >/dev/null
novc_info=$(info_lines 211 100 0 | grep -o 'west node overclockers [0-9]*' | head -1 || true)
novc_oc=$(printf '%s' "$novc_info" | grep -o '[0-9]*' | head -1 || true)
novc_oc=${novc_oc:-0}
echo "  node overclocker readout after the item click: ${novc_info:-none}"
ctl command "clear @s laserio:overclocker_node" >/dev/null
# The source comes back (the old chest's drops were cleared), refilled: the two
# cards' next window runs with the installed overclocker.
block_at 210 0 minecraft:chest
ctl container 210 100 0 minecraft:stone 40 >/dev/null
ctl wait 80 >/dev/null
novc_north=$(( $(count 211 100 -1 minecraft:stone) - novc_north ))
novc_south=$(( $(count 211 100 1 minecraft:stone) - novc_south ))
echo "  node overclocker item installed: north +$novc_north, south +$novc_south"
if [ "$SELFTEST_NODEOVERCLOCK" = 1 ]; then
    # The inversion: assert the item did not install (the readout stayed 0).
    # A working package installed it, so this fails naming both moved counts.
    if [ "$novc_oc" = 0 ]; then
        # The bug is present: the inverted assertion held, so say so in the
        # marker wording and let the workflow flag a passing inverted leg.
        echo "SELFTEST_NODEOVERCLOCK: the readout stayed 0 and the cards moved north +$novc_north, south +$novc_south (selftest: must fail)"
        exit 0
    fi
    fail "SELFTEST_NODEOVERCLOCK: the readout is '$novc_info' after the item click and the cards moved north +$novc_north, south +$novc_south, so the node-overclocker item check is alive (selftest: must fail)"
else
    [ "$novc_oc" = 1 ] || fail "the node overclocker item did not install: readout '${novc_info:-none}'"
    [ "$novc_south" -ge 2 ] || fail "the second card did not run with the installed node overclocker: south +$novc_south (north +$novc_north)"
    [ "$novc_north" -ge 2 ] || fail "the first card stopped running with the installed node overclocker: north +$novc_north"
fi

echo "== NODEOVERCLOCKMENU: the node menu's overclocker slot inserts and removes the item =="
# Node (221) with two EXTRACT cards on its west side (channels 0 and 1), an
# INSERT card on the north side (channel 0) and one on the south (channel 1),
# each facing a chest; the source chest (220) is west of the node. Upstream
# keeps the node overclocker in the side's ninth handler slot of the node menu
# (LaserNodeContainer.SLOTS = 25, CARDSLOTS = 9, getSlotLimit(9) = 8); the
# port's node menu now has the item-backed slot (menu slot 15, screen 315): a
# click with the item carried inserts one, an empty-hand click takes one out.
tp_to 221.5 100 3.5
ctl command "execute in minecraft:the_end run fill 218 99 -1 224 99 3 minecraft:stone" >/dev/null
block_at 220 0 minecraft:chest
block_at 221 0 laserio:laser_node
block_at 221 -1 minecraft:chest
block_at 221 1 minecraft:chest
ctl wait 6
ctl container 220 100 0 minecraft:stone 40 >/dev/null
ctl wait 4
say "laserio card 221 100 0 west"
say "laserio mode 221 100 0 west extract"
say "laserio channel 221 100 0 west 0"
say "laserio card 221 100 0 west"
say "laserio mode 221 100 0 west extract 1"
say "laserio channel 221 100 0 west 1 1"
say "laserio card 221 100 0 north"
say "laserio channel 221 100 0 north 0"
say "laserio card 221 100 0 south"
say "laserio channel 221 100 0 south 1"
ctl wait 3 >/dev/null
expect_info 221 100 0 "west extract channel 0"
expect_info 221 100 0 "west extract channel 1"
# The control: without the node overclocker one card operates, so only the
# channel-0 target fills and the channel-1 target stays empty.
ctl wait 80 >/dev/null
nm_control_north=$(count 221 100 -1 minecraft:stone)
nm_control_south=$(count 221 100 1 minecraft:stone)
echo "  node overclocker item absent: north $nm_control_north, south $nm_control_south"
[ "$nm_control_north" -ge 1 ] || fail "no card moved without the node overclocker item (north $nm_control_north)"
[ "$nm_control_south" = 0 ] || fail "the second card ran without the node overclocker item (south $nm_control_south)"
# The menu's slot starts empty; give the item (a mod menu's clicks move
# nothing, so the carried stack is found in the inventory) and click it.
say "laserio menu 221 100 0"
ctl wait 4 >/dev/null
for _ in $(seq 1 10); do
    ctl screen | jq -e '.slots' >/dev/null 2>&1 && break
    ctl wait 2 >/dev/null
done
ctl screen | jq -e '.slots' >/dev/null 2>&1 || fail "the node menu did not open: $(ctl screen)"
[ -z "$(menu_item 315)" ] || fail "the node menu's overclocker slot starts with $(menu_item 315)"
# The menu opens on the first side holding a card (north here): select west, the
# side whose two extract cards the overclocker budget applies to.
ctl click-slot 304 >/dev/null
ctl wait 4 >/dev/null
ctl give laserio:overclocker_node 2 >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 315 >/dev/null
ctl wait 4 >/dev/null
# The readout is retried (the chat line can arrive a tick late): the last value
# is the one the assertions and the inversion decide on.
nm_info=
nm_oc=0
for _ in $(seq 1 10); do
    nm_info=$(info_tail 221 100 0 | grep -o 'west node overclockers [0-9]*' | head -1 || true)
    nm_oc=$(printf '%s' "$nm_info" | grep -o '[0-9]*' | head -1 || true)
    nm_oc=${nm_oc:-0}
    [ "$nm_oc" = 1 ] && break
    ctl wait 2 >/dev/null
done
echo "  node overclocker readout after the menu click: ${nm_info:-none}"
echo "  node overclocker menu slot: $(menu_item 315) x$(menu_count 315)"
# The same window: both cards operate with one installed.
ctl container 220 100 0 minecraft:stone 40 >/dev/null
ctl wait 80 >/dev/null
nm_north=$(( $(count 221 100 -1 minecraft:stone) - nm_control_north ))
nm_south=$(( $(count 221 100 1 minecraft:stone) - nm_control_south ))
echo "  node overclocker item installed: north +$nm_north, south +$nm_south"
if [ "$SELFTEST_NODEOVERCLOCKMENU" = 1 ]; then
    # The inversion: assert the click did not install (the readout stayed 0).
    # A working package installed it, so this fails naming both moved counts.
    if [ "$nm_oc" = 0 ]; then
        echo "SELFTEST_NODEOVERCLOCKMENU: the readout stayed 0 and the cards moved north +$nm_north, south +$nm_south (selftest: must fail)"
        exit 0
    fi
    fail "SELFTEST_NODEOVERCLOCKMENU: the readout is '$nm_info' after the menu click and the cards moved north +$nm_north, south +$nm_south, so the node-menu overclocker slot check is alive (selftest: must fail)"
else
    [ "$nm_oc" = 1 ] || fail "the node overclocker menu click did not install: readout '${nm_info:-none}'"
    [ "$(menu_item 315)" = laserio:overclocker_node ] \
        || fail "the node menu's overclocker slot shows '$(menu_item 315)' after the click"
    [ "$(menu_count 315)" = 1 ] || fail "the node menu's overclocker slot shows x$(menu_count 315), not 1"
    [ "$nm_south" -ge 1 ] || fail "the second card did not run with the installed node overclocker: south +$nm_south (north +$nm_north)"
    [ "$nm_north" -ge 1 ] || fail "the first card stopped running with the installed node overclocker: north +$nm_north"
fi
# Removal: clear the carried item and click the slot with an empty hand; the
# readout lists no node overclocker and the second card stops operating.
ctl command "clear @s laserio:overclocker_node" >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 315 >/dev/null
ctl wait 4 >/dev/null
# The item-backed slot empties by the container sync; the readout is retried
# until a fresh reply lists no node overclocker (a reply still in flight would
# otherwise be read as the previous, pre-removal one).
for _ in $(seq 1 10); do
    [ -z "$(menu_item 315)" ] && break
    ctl wait 2 >/dev/null
done
nm_zero=1
for _ in $(seq 1 10); do
    nm_zero=$(info_tail 221 100 0 | grep -c 'node overclockers' || true)
    [ "$nm_zero" = 0 ] && break
    ctl wait 2 >/dev/null
done
echo "  node overclocker lines after the removal click: $nm_zero"
nm_before_north=$(count 221 100 -1 minecraft:stone)
nm_before_south=$(count 221 100 1 minecraft:stone)
ctl container 220 100 0 minecraft:stone 40 >/dev/null
ctl wait 80 >/dev/null
nm_after_north=$(( $(count 221 100 -1 minecraft:stone) - nm_before_north ))
nm_after_south=$(( $(count 221 100 1 minecraft:stone) - nm_before_south ))
echo "  after the removal: north +$nm_after_north, south +$nm_after_south"
[ "$nm_zero" = 0 ] \
    || fail "the readout still lists a node overclocker after the removal click: $(info_tail 221 100 0 | grep 'node overclockers')"
[ -z "$(menu_item 315)" ] || fail "the node menu's overclocker slot still shows $(menu_item 315) after the removal"
[ "$nm_after_north" -ge 1 ] || fail "the first card stopped after the removal: north +$nm_after_north"
[ "$nm_after_south" = 0 ] || fail "the second card still ran after the removal: south +$nm_after_south"
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null

echo "== NODEOVERCLOCKSHIFT: shift-click and number-key move the whole overclocker stack =="
# Node (231) with two EXTRACT cards on its west side (channels 0 and 1), an
# INSERT card on the north side (channel 0) and one on the south (channel 1),
# each facing a chest; the source chest (230) is west of the node. Upstream's
# quickMoveStack moves the ninth slot's overclocker stack to the inventory and
# an inventory stack into it (up to getSlotLimit(9) = 8), and a hotbar key
# swaps the slot with that hotbar slot (Slot.swap). The pin hands both clicks
# (`mode` 1 and 2) to the mod and moves nothing itself, so the port does the
# whole-stack moves through ItemPlace::MenuSlot.
tp_to 231.5 100 3.5
ctl command "execute in minecraft:the_end run fill 228 99 -1 234 99 3 minecraft:stone" >/dev/null
block_at 230 0 minecraft:chest
block_at 231 0 laserio:laser_node
block_at 231 -1 minecraft:chest
block_at 231 1 minecraft:chest
ctl wait 6
# `ctl command` is the console path, where @s is not the player; the player's
# own chat clears the inventory, so the phase starts with exactly what it gives.
say "clear @s"
ctl wait 4 >/dev/null
ctl container 230 100 0 minecraft:stone 40 >/dev/null
say "laserio card 231 100 0 west"
say "laserio mode 231 100 0 west extract"
say "laserio channel 231 100 0 west 0"
say "laserio card 231 100 0 west"
say "laserio mode 231 100 0 west extract 1"
say "laserio channel 231 100 0 west 1 1"
say "laserio card 231 100 0 north"
say "laserio channel 231 100 0 north 0"
say "laserio card 231 100 0 south"
say "laserio channel 231 100 0 south 1"
ctl wait 3 >/dev/null
expect_info 231 100 0 "west extract channel 0"
expect_info 231 100 0 "west extract channel 1"
say "laserio menu 231 100 0"
ctl wait 4 >/dev/null
for _ in $(seq 1 10); do
    ctl screen | jq -e '.slots' >/dev/null 2>&1 && break
    ctl wait 2 >/dev/null
done
ctl screen | jq -e '.slots' >/dev/null 2>&1 || fail "the node menu did not open: $(ctl screen)"
[ -z "$(menu_item 315)" ] || fail "the node menu's overclocker slot starts with $(menu_item 315)"
ctl click-slot 304 >/dev/null
ctl wait 4 >/dev/null
# Exactly two overclockers in the main hand, the shift-click's source (the
# player's chat path: `item replace` needs the player for @s).
say "item replace entity @s weapon.mainhand with laserio:overclocker_node 2"
ctl wait 4 >/dev/null
[ "$(inv_count laserio:overclocker_node)" = 2 ] \
    || fail "the hand does not hold exactly 2 overclockers: $(ctl inventory | jq -c '[.hotbar, .main]')"
# Shift-click (mode 1): the whole carried stack moves in.
ctl click-slot 315 shift >/dev/null
ctl wait 4 >/dev/null
ns_info=
ns_oc=0
for _ in $(seq 1 10); do
    ns_info=$(info_tail 231 100 0 | grep -o 'west node overclockers [0-9]*' | head -1 || true)
    ns_oc=$(printf '%s' "$ns_info" | grep -o '[0-9]*' | head -1 || true)
    ns_oc=${ns_oc:-0}
    [ "$ns_oc" = 2 ] && break
    ctl wait 2 >/dev/null
done
echo "  node overclocker readout after the shift-click: ${ns_info:-none}"
echo "  node overclocker menu slot after the shift-click: $(menu_item 315) x$(menu_count 315)"
# The same window: both cards operate with two installed.
ns_before_north=$(count 231 100 -1 minecraft:stone)
ns_before_south=$(count 231 100 1 minecraft:stone)
ctl container 230 100 0 minecraft:stone 40 >/dev/null
ctl wait 80 >/dev/null
ns_north=$(( $(count 231 100 -1 minecraft:stone) - ns_before_north ))
ns_south=$(( $(count 231 100 1 minecraft:stone) - ns_before_south ))
echo "  shift-click installed window: north +$ns_north, south +$ns_south"
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/laserio-nodeoverclockshift.png" >/dev/null
    echo "  screenshot: $SHOT_DIR/laserio-nodeoverclockshift.png"
fi
if [ "$SELFTEST_NODEOVERCLOCKSHIFT" = 1 ]; then
    # The inversion: assert the shift-click installed nothing (the readout
    # stayed 0). A working package installed two, so this fails naming both
    # cards' moved counts.
    if [ "$ns_oc" = 0 ]; then
        echo "SELFTEST_NODEOVERCLOCKSHIFT: the readout stayed 0 and the cards moved north +$ns_north, south +$ns_south (selftest: must fail)"
        exit 0
    fi
    fail "SELFTEST_NODEOVERCLOCKSHIFT: the readout is '$ns_info' after the shift-click and the cards moved north +$ns_north, south +$ns_south, so the shift-click whole-stack move is alive (selftest: must fail)"
fi
[ "$ns_oc" = 2 ] || fail "the shift-click did not install the whole stack: readout '${ns_info:-none}'"
[ "$(menu_count 315)" = 2 ] || fail "the node menu's overclocker slot shows x$(menu_count 315), not 2"
[ "$ns_north" -ge 1 ] || fail "the first card did not run after the shift-click: north +$ns_north"
[ "$ns_south" -ge 1 ] || fail "the second card did not run after the shift-click: south +$ns_south"
# A hotbar key (mode 2) swaps the slot with that hotbar slot: one overclocker
# in hotbar slot 2 (index 1), the cursor parked on the menu slot, then key 2.
ns_key=1
say "item replace entity @s hotbar.1 with laserio:overclocker_node 1"
ctl wait 4 >/dev/null
[ "$(ctl inventory | jq -r '.hotbar[1].count // 0')" = 1 ] \
    || fail "hotbar slot 2 does not hold the one overclocker: $(ctl inventory | jq -c '.hotbar')"
ui=$(ctl ui)
# Park the cursor on the slot before the hotbar key: the screen swaps the slot
# the mouse hovers. A menu that lists its slots has slot-315 itself; a native
# menu whose slots are not in `ui` is located from the custom GUI's M> button,
# which sits one GUI_GAP right of the 176-wide panel and GUI_GAP below its top
# (gui_controls): the panel origin is (x-180, y-4), and slot 15 is row 1,
# column 6 of the 9x3 grid, so its centre is origin + (124, 44).
ns_bounds=$(printf '%s' "$ui" | jq -r '[.widgets[] | select(.id=="slot-315")][0].bounds // empty' 2>/dev/null)
if [ -n "$ns_bounds" ]; then
    read -r ns_x ns_y <<<"$(printf '%s' "$ns_bounds" | jq -r '"\(.[0]+.[2]/2) \(.[1]+.[3]/2)"')"
else
    ns_button=$(printf '%s' "$ui" | jq -r '[.widgets[] | select(.label=="M>")][0].bounds // empty' 2>/dev/null)
    [ -n "$ns_button" ] || fail "ctl ui lists neither slot-315 nor the M> button: $(printf '%s' "$ui" | head -c 400)"
    read -r ns_x ns_y <<<"$(printf '%s' "$ns_button" | jq -r '"\(.[0]-56) \(.[1]+40)"')"
fi
[ -n "$ns_x" ] && [ "$ns_x" != null ] || fail "could not locate the node-menu overclocker slot: $(printf '%s' "$ui" | head -c 400)"
ctl scroll-at "$ns_x" "$ns_y" 0 >/dev/null
ctl wait 2 >/dev/null
ctl key $((ns_key + 1)) tap >/dev/null
ctl wait 4 >/dev/null
ns_swap_info=
ns_swap=0
for _ in $(seq 1 10); do
    ns_swap_info=$(info_tail 231 100 0 | grep -o 'west node overclockers [0-9]*' | head -1 || true)
    ns_swap=$(printf '%s' "$ns_swap_info" | grep -o '[0-9]*' | head -1 || true)
    ns_swap=${ns_swap:-0}
    [ "$ns_swap" = 1 ] && break
    ctl wait 2 >/dev/null
done
ns_hotbar=$(ctl inventory | jq -r --argjson k "$ns_key" '.hotbar[$k].count // 0')
echo "  after the number key: ${ns_swap_info:-none}, menu x$(menu_count 315), hotbar $((ns_key + 1)) x$ns_hotbar"
[ "$ns_swap" = 1 ] || fail "the number key did not swap the slot down to 1: readout '${ns_swap_info:-none}'"
[ "$(menu_count 315)" = 1 ] || fail "the node menu's overclocker slot shows x$(menu_count 315) after the swap, not 1"
[ "$ns_hotbar" = 2 ] || fail "the hotbar slot got $ns_hotbar after the swap, not the slot's 2"
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null

echo "== CARDOVERCLOCK: the card menu's overclocker slot moves the item stack =="
# Node (241) with a west EXTRACT card, a source chest (240) west of it, a
# connector (242) east and a target chest (243): the card's cadence is what
# both the info line and the moved count measure. Upstream's card menu second
# fixed slot is a CardOverclockSlot over the card's own handler
# (CardItemHandler.getSlotLimit(1) = 4); the port keeps the count on the
# card's settings and shows it in menu slot 1 (screen 301).
tp_to 241.5 100 3.5
ctl command "execute in minecraft:the_end run fill 238 99 -1 246 99 3 minecraft:stone" >/dev/null
block_at 240 0 minecraft:chest
block_at 241 0 laserio:laser_node
block_at 242 0 laserio:laser_connector
block_at 243 0 minecraft:chest
ctl wait 6
say "clear @s"
ctl wait 4 >/dev/null
ctl container 240 100 0 minecraft:stone 64 >/dev/null
say "laserio card 241 100 0 west"
ctl wait 2 >/dev/null
say "laserio mode 241 100 0 west extract"
ctl wait 2 >/dev/null
say "laserio rate 241 100 0 west 1"
ctl wait 2 >/dev/null
say "laserio face 242 100 0 east"
ctl wait 2 >/dev/null
expect_info 241 100 0 "west extract channel 0, 1 item(s) every 20 ticks"
say "laserio cardmenu 241 100 0 west"
ctl wait 4 >/dev/null
for _ in $(seq 1 10); do
    ctl screen | jq -e '.slots' >/dev/null 2>&1 && break
    ctl wait 2 >/dev/null
done
ctl screen | jq -e '.slots' >/dev/null 2>&1 || fail "the card menu did not open: $(ctl screen)"
[ -z "$(menu_item 301)" ] || fail "the card menu's overclocker slot starts with $(menu_item 301) x$(menu_count 301)"
# Two overclockers in the main hand, the shift-click's source (the player's
# chat path: `item replace` needs the player for @s).
say "item replace entity @s weapon.mainhand with laserio:overclocker_card 2"
ctl wait 4 >/dev/null
[ "$(inv_count laserio:overclocker_card)" = 2 ] \
    || fail "the hand does not hold exactly 2 card overclockers: $(ctl inventory | jq -c '[.hotbar, .main]')"
# Shift-click (mode 1): the whole carried stack moves in.
ctl click-slot 301 shift >/dev/null
ctl wait 4 >/dev/null
co_info=
co_oc=0
co_delay=20
for _ in $(seq 1 10); do
    co_info=$(info_tail 241 100 0 | grep 'item(s) every' | head -1 || true)
    co_oc=$(printf '%s' "$co_info" | grep -o '([0-9]* overclocker' | tr -dc '0-9' || true)
    co_oc=${co_oc:-0}
    co_delay=$(printf '%s' "$co_info" | sed -n 's/.*every \([0-9]*\) ticks.*/\1/p')
    co_delay=${co_delay:-20}
    [ "$co_oc" = 2 ] && break
    ctl wait 2 >/dev/null
done
echo "  card overclocker readout after the shift-click: ${co_info:-none}"
echo "  card overclocker menu slot after the shift-click: $(menu_item 301) x$(menu_count 301)"
# The same window: the card moves at the faster cadence.
co_before=$(count 243 100 0 minecraft:stone)
ctl wait 80 >/dev/null
co_moved=$(( $(count 243 100 0 minecraft:stone) - co_before ))
echo "  shift-click installed window: $co_moved operation(s) in 80 ticks"
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/laserio-cardoverclock.png" >/dev/null
    echo "  screenshot: $SHOT_DIR/laserio-cardoverclock.png"
fi
if [ "$SELFTEST_CARDOVERCLOCK" = 1 ]; then
    # The inversion: assert the shift-click installed nothing (the line stayed
    # at 20 ticks). A working package installed two, so this fails naming the
    # parsed count and the moved count.
    if [ "$co_oc" = 0 ] && [ "$co_delay" = 20 ]; then
        echo "SELFTEST_CARDOVERCLOCK: the readout stayed at 20 ticks (0 overclocker(s)) and the card moved $co_moved item(s) in 80 ticks (selftest: must fail)"
        exit 0
    fi
    fail "SELFTEST_CARDOVERCLOCK: the readout is '$co_info' after the shift-click (parsed $co_oc overclocker(s), $co_delay ticks) and the card moved $co_moved item(s), so the card-overclocker slot check is alive (selftest: must fail)"
fi
[ "$co_oc" = 2 ] || fail "the shift-click did not install the whole stack: readout '${co_info:-none}'"
[ "$co_delay" = 10 ] || fail "the two installed overclockers left the cadence at $co_delay ticks, not 10"
[ "$(menu_item 301)" = laserio:overclocker_card ] \
    || fail "the card menu's overclocker slot shows '$(menu_item 301)' after the shift-click"
[ "$(menu_count 301)" = 2 ] || fail "the card menu's overclocker slot shows x$(menu_count 301), not 2"
[ "$co_moved" -ge 6 ] || fail "the overclocked card moved only $co_moved items in 80 ticks (expected about 8, at least 6)"
# A hotbar key (mode 2) swaps the slot with that hotbar slot: one overclocker
# in hotbar slot 2 (index 1), the cursor parked on the menu slot, then key 2.
co_key=1
say "item replace entity @s hotbar.1 with laserio:overclocker_card 1"
ctl wait 4 >/dev/null
[ "$(ctl inventory | jq -r '.hotbar[1].count // 0')" = 1 ] \
    || fail "hotbar slot 2 does not hold the one overclocker: $(ctl inventory | jq -c '.hotbar')"
ui=$(ctl ui)
# Park the cursor on the slot before the hotbar key: the screen swaps the slot
# the mouse hovers. A menu that lists its slots has slot-301 itself; a native
# menu whose slots are not in `ui` is located from the custom GUI's O+ button,
# which sits one GUI_GAP right of the 176-wide panel and GUI_GAP below its top
# (gui_controls): the panel origin is (x-180, y-4), and slot 1 is row 0,
# column 1 of the 9x2 grid, so its centre is origin + (26, 8).
co_bounds=$(printf '%s' "$ui" | jq -r '[.widgets[] | select(.id=="slot-301")][0].bounds // empty' 2>/dev/null)
if [ -n "$co_bounds" ]; then
    read -r co_x co_y <<<"$(printf '%s' "$co_bounds" | jq -r '"\(.[0]+.[2]/2) \(.[1]+.[3]/2)"')"
else
    co_button=$(printf '%s' "$ui" | jq -r '[.widgets[] | select(.label=="O+")][0].bounds // empty' 2>/dev/null)
    [ -n "$co_button" ] || fail "ctl ui lists neither slot-301 nor the O+ button: $(printf '%s' "$ui" | head -c 400)"
    read -r co_x co_y <<<"$(printf '%s' "$co_button" | jq -r '"\(.[0]-146) \(.[1]+22)"')"
fi
[ -n "$co_x" ] && [ "$co_x" != null ] || fail "could not locate the card-menu overclocker slot: $(printf '%s' "$ui" | head -c 400)"
ctl scroll-at "$co_x" "$co_y" 0 >/dev/null
ctl wait 2 >/dev/null
ctl key $((co_key + 1)) tap >/dev/null
ctl wait 4 >/dev/null
co_swap_info=
co_swap=0
for _ in $(seq 1 10); do
    co_swap_info=$(info_tail 241 100 0 | grep 'item(s) every' | head -1 || true)
    co_swap=$(printf '%s' "$co_swap_info" | grep -o '([0-9]* overclocker' | tr -dc '0-9' || true)
    co_swap=${co_swap:-0}
    [ "$co_swap" = 1 ] && break
    ctl wait 2 >/dev/null
done
co_hotbar=$(ctl inventory | jq -r --argjson k "$co_key" '.hotbar[$k].count // 0')
echo "  after the number key: ${co_swap_info:-none}, menu x$(menu_count 301), hotbar $((co_key + 1)) x$co_hotbar"
[ "$co_swap" = 1 ] || fail "the number key did not swap the slot down to 1: readout '${co_swap_info:-none}'"
[ "$(menu_count 301)" = 1 ] || fail "the card menu's overclocker slot shows x$(menu_count 301) after the swap, not 1"
[ "$co_hotbar" = 2 ] || fail "the hotbar slot got $co_hotbar after the swap, not the slot's 2"
# A shift-click on the non-empty slot moves it back out: the slot empties and
# the card returns to the 20-tick cadence.
ctl click-slot 301 shift >/dev/null
ctl wait 4 >/dev/null
co_out=
co_out_oc=0
for _ in $(seq 1 10); do
    co_out=$(info_tail 241 100 0 | grep 'item(s) every' | head -1 || true)
    co_out_oc=$(printf '%s' "$co_out" | grep -o '([0-9]* overclocker' | tr -dc '0-9' || true)
    co_out_oc=${co_out_oc:-0}
    [ "$co_out_oc" = 0 ] && break
    ctl wait 2 >/dev/null
done
echo "  after the shift-click out: ${co_out:-none}, menu '$(menu_item 301)'"
[ -z "$(menu_item 301)" ] || fail "the card menu's overclocker slot kept $(menu_item 301) after the shift-click out"
[ "$co_out_oc" = 0 ] || fail "the readout still lists an overclocker after the stack moved out: $co_out"
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null

echo "== OVERCLOCKCAP: the overclocker count caps the extract amount =="
# Upstream `PacketUpdateCard` clamps a card's extract amount to
# `max(overClockerCount * 16, 8)`: at a full-stack rate (64) the card moves at
# most 8 per operation with no overclocker, 32 with two and 64 with four. The
# 241 rig is rebuilt from scratch (source chest 240, west EXTRACT card on the
# node 241, connector 242 east, target chest 243) so no menu state of the
# CARDOVERCLOCK phase can linger in the node.
tp_to 241.5 100 3.5
ctl command "execute in minecraft:the_end run setblock 240 100 0 minecraft:chest" >/dev/null
ctl command "execute in minecraft:the_end run setblock 241 100 0 laserio:laser_node" >/dev/null
ctl command "execute in minecraft:the_end run setblock 242 100 0 laserio:laser_connector" >/dev/null
ctl command "execute in minecraft:the_end run setblock 243 100 0 minecraft:chest" >/dev/null
say "laserio card 241 100 0 west"
say "laserio mode 241 100 0 west extract"
say "laserio face 242 100 0 east"
say "laserio rate 241 100 0 west 64"
ctl wait 4 >/dev/null
ocap_readout() { info_tail 241 100 0 | grep 'item(s) every' | head -1 || true; }
ocap_line=$(ocap_readout)
echo "  readout at rate 64, no overclocker: ${ocap_line:-none}"
printf '%s' "$ocap_line" | grep -q '8 item(s) every 20 ticks' \
    || fail "rate 64 with no overclocker reads '${ocap_line:-none}', not 8 item(s) every 20 ticks"
# Plenty of source stock: the three windows together move under 1,000 items,
# and the card keeps extracting during the setup commands too. A full chest is
# fine (the add is then refused and the chest stays full).
ocap_fill() {
    for _ in $(seq 1 18); do ctl container 240 100 0 minecraft:stone 64 >/dev/null 2>&1 || true; done
}
ocap_window() { # ocap_window OVERCLOCKERS TICKS -> "target-gained source-consumed"
    local dst_before dst_after src_before src_after
    ocap_fill
    say "laserio rate 241 100 0 west 64" || fail "overclockcap: the rate command failed"
    say "laserio overclock 241 100 0 west $1" || fail "overclockcap: the overclock command failed"
    ctl wait 2 >/dev/null || fail "overclockcap: the settle wait failed"
    ctl command "execute in minecraft:the_end run setblock 243 100 0 minecraft:chest" >/dev/null \
        || fail "overclockcap: the target reset failed"
    # The source read brackets the target read, so its window covers the move.
    src_before=$(count 240 100 0 minecraft:stone)
    dst_before=$(count 243 100 0 minecraft:stone)
    ctl wait "$2" >/dev/null || fail "overclockcap: the $2-tick window failed"
    dst_after=$(count 243 100 0 minecraft:stone)
    src_after=$(count 240 100 0 minecraft:stone)
    echo "  readout in the window: $(info_tail 241 100 0 | grep 'item(s) every' | head -1 || true)" >&2
    echo "$(( ${dst_after:-0} - ${dst_before:-0} )) $(( ${src_before:-0} - ${src_after:-0} ))"
}
# One window's cross-check: the target can only gain what the source lost, and
# the two reads cost a few ticks, so the source may lose up to four more
# operations than the target gained.
ocap_check() { # ocap_check OVERCLOCKERS MOVED SRC CEILING
    [ "$3" -ge "$2" ] \
        || fail "overclock $1: the target gained $2 but the source lost only $3"
    [ $(( $3 - $2 )) -le $(( 4 * $4 )) ] \
        || fail "overclock $1: the source lost $3 for $2 moved (more than the reads can explain)"
}
read -r ocap_moved0 ocap_src0 <<<"$(ocap_window 0 80)" || fail "overclockcap: the zero-overclocker window aborted"
ocap_check 0 "$ocap_moved0" "$ocap_src0" 8
echo "  overclock 0: $ocap_moved0 item(s) in 80 ticks; readout: $(info_tail 241 100 0 | grep 'item(s) every' | head -1 || true)"
if [ "$SELFTEST_OVERCLOCKCAP" = 1 ]; then
    # The inversion: assert the zero-overclocker card really moved a full
    # stack in the window. A correct package moves at most 8 per operation,
    # so this fails naming the observed amount.
    if [ "$ocap_moved0" -ge 64 ]; then
        echo "SELFTEST_OVERCLOCKCAP: the zero-overclocker card moved $ocap_moved0 item(s) (selftest: must fail)"
        exit 0
    fi
    fail "SELFTEST_OVERCLOCKCAP: the zero-overclocker card moved only $ocap_moved0 item(s), not 64, so the amount-ceiling check is alive (selftest: must fail)"
fi
read -r ocap_moved2 ocap_src2 <<<"$(ocap_window 2 80)" || fail "overclockcap: the two-overclocker window aborted"
ocap_check 2 "$ocap_moved2" "$ocap_src2" 32
echo "  overclock 2: $ocap_moved2 item(s) in 80 ticks; readout: $(info_tail 241 100 0 | grep 'item(s) every' | head -1 || true)"
read -r ocap_moved4 ocap_src4 <<<"$(ocap_window 4 5)" || fail "overclockcap: the four-overclocker window aborted"
ocap_check 4 "$ocap_moved4" "$ocap_src4" 64
echo "  overclock 4: $ocap_moved4 item(s) in 5 ticks; readout: $(info_tail 241 100 0 | grep 'item(s) every' | head -1 || true)"
if [ -n "${SHOT_DIR:-}" ]; then
    shot_look 241 100 0
    ctl wait 2 >/dev/null
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/laserio-overclockcap.png" >/dev/null
    echo "  screenshot: $SHOT_DIR/laserio-overclockcap.png"
fi
# The ceiling per operation, in both directions: a window of W ticks holds
# between W/delay - 1 and W/delay + 2 operations (the reads cost a few ticks).
{ [ "$ocap_moved0" -ge 16 ] && [ "$ocap_moved0" -le 64 ]; } \
    || fail "with no overclocker and rate 64 the card moved $ocap_moved0 in 80 ticks, not about 4 operations of 8"
{ [ "$ocap_moved2" -ge 192 ] && [ "$ocap_moved2" -le 384 ]; } \
    || fail "with two overclockers and rate 64 the card moved $ocap_moved2 in 80 ticks, not about 8 operations of 32"
{ [ "$ocap_moved4" -ge 128 ] && [ "$ocap_moved4" -le 640 ]; } \
    || fail "with four overclockers and rate 64 the card moved $ocap_moved4 in 5 ticks, not operations of 64"

echo "== DRAG: a quick-craft drag places each slot's share =="
# The 241 rig again, rebuilt from scratch: node (241) with a west EXTRACT
# card, source chest (240), connector (242) east, target chest (243). A drag
# needs a carried stack; the port's menu can only put the overclocker slot's
# own stack on the cursor, so the phase installs four, picks them up whole
# (vanilla's pickup) and drags the four-stack across the overclocker slot (301)
# and the empty filter slot (302): a left drag shares four over two slots, two
# each, so the overclocker slot takes two and the filter slot none. A drag the
# game turns into a single-slot one would give the slot one, so the assertion
# tells the two apart.
tp_to 241.5 100 3.5
ctl command "execute in minecraft:the_end run fill 238 99 -1 246 99 3 minecraft:stone" >/dev/null
block_at 240 0 minecraft:chest
block_at 241 0 laserio:laser_node
block_at 242 0 laserio:laser_connector
block_at 243 0 minecraft:chest
ctl wait 6
say "clear @s"
ctl wait 4 >/dev/null
ctl container 240 100 0 minecraft:stone 64 >/dev/null
say "laserio card 241 100 0 west"
ctl wait 2 >/dev/null
# The node keeps the previous phase's saved settings (a setblock of the same
# block state keeps its block entity), so the overclocker count is reset
# before the empty-slot assertion below.
say "laserio overclock 241 100 0 west 0"
ctl wait 2 >/dev/null
say "laserio mode 241 100 0 west extract"
ctl wait 2 >/dev/null
say "laserio rate 241 100 0 west 1"
ctl wait 2 >/dev/null
say "laserio face 242 100 0 east"
ctl wait 2 >/dev/null
say "laserio cardmenu 241 100 0 west"
ctl wait 4 >/dev/null
for _ in $(seq 1 10); do
    ctl screen | jq -e '.slots' >/dev/null 2>&1 && break
    ctl wait 2 >/dev/null
done
ctl screen | jq -e '.slots' >/dev/null 2>&1 || fail "the card menu did not open: $(ctl screen)"
[ -z "$(menu_item 301)" ] || fail "the drag phase's overclocker slot starts with $(menu_item 301) x$(menu_count 301)"
# The two GUI points: the centres of slot 301 and of the empty filter slot 302
# beside it. The screen lists its slots when it can; otherwise the O+ button
# locates the panel (slot 1 is row 0 column 1 of the 9-wide grid, one column
# 18 px apart).
ui=$(ctl ui)
dr_bounds() { printf '%s' "$ui" | jq -r --arg id "slot-$1" '[.widgets[] | select(.id==$id)][0].bounds // empty' 2>/dev/null; }
dr_centre() { printf '%s' "$1" | jq -r '"\(.[0]+.[2]/2) \(.[1]+.[3]/2)"'; }
dr_a=$(dr_bounds 301)
dr_b=$(dr_bounds 302)
if [ -n "$dr_a" ] && [ -n "$dr_b" ]; then
    read -r dr_x1 dr_y1 <<<"$(dr_centre "$dr_a")"
    read -r dr_x2 dr_y2 <<<"$(dr_centre "$dr_b")"
else
    dr_button=$(printf '%s' "$ui" | jq -r '[.widgets[] | select(.label=="O+")][0].bounds // empty' 2>/dev/null)
    [ -n "$dr_button" ] || fail "ctl ui lists neither slot-301 nor the O+ button: $(printf '%s' "$ui" | head -c 400)"
    read -r dr_x1 dr_y1 <<<"$(printf '%s' "$dr_button" | jq -r '"\(.[0]-146) \(.[1]+22)"')"
    dr_x2=$((dr_x1 + 18))
    dr_y2=$dr_y1
fi
[ -n "$dr_x1" ] && [ "$dr_x1" != null ] || fail "could not locate the card-menu overclocker slot: $(printf '%s' "$ui" | head -c 400)"
echo "  drag points: ($dr_x1, $dr_y1) -> ($dr_x2, $dr_y2)"
say "item replace entity @s weapon.mainhand with laserio:overclocker_card 4"
ctl wait 4 >/dev/null
[ "$(inv_count laserio:overclocker_card)" = 4 ] \
    || fail "the hand does not hold exactly 4 card overclockers: $(ctl inventory | jq -c '[.hotbar, .main]')"
ctl click-slot 301 shift >/dev/null
ctl wait 4 >/dev/null
dr_four=$(menu_count 301)
[ "$dr_four" = 4 ] || fail "the shift-click installed x$dr_four, not 4"
# The pickup: the hand emptied, an empty-cursor click takes the slot's whole
# stack (vanilla's pickup) onto the cursor.
say "clear @s laserio:overclocker_card"
ctl wait 2 >/dev/null
ctl click-slot 301 >/dev/null
for _ in $(seq 1 10); do
    [ -z "$(menu_item 301)" ] && break
    ctl wait 2 >/dev/null
done
dr_carried=$(ctl inventory | jq -r '.carried.count // 0')
dr_hand=$(inv_count laserio:overclocker_card)
echo "  after the pickup: carried x$dr_carried, hand $dr_hand, menu '$(menu_item 301)'"
[ "$dr_carried" = 4 ] || fail "the pickup left $dr_carried on the cursor, not the slot's whole 4"
[ -z "$(menu_item 301)" ] || fail "the overclocker slot kept $(menu_item 301) after the pickup"
# A double click is the same slot twice within 250 ms: wait past it so the
# drag's press is not one.
ctl wait 8 >/dev/null
ctl drag-at "$dr_x1" "$dr_y1" "$dr_x2" "$dr_y2" >/dev/null
ctl wait 4 >/dev/null
dr_info=
dr_oc=0
for _ in $(seq 1 10); do
    dr_info=$(info_tail 241 100 0 | grep 'item(s) every' | head -1 || true)
    dr_oc=$(printf '%s' "$dr_info" | grep -o '([0-9]* overclocker' | tr -dc '0-9' || true)
    dr_oc=${dr_oc:-0}
    [ "$dr_oc" = 2 ] && break
    ctl wait 2 >/dev/null
done
echo "  after the left drag over 301 and 302: ${dr_info:-none}, menu x$(menu_count 301), 302 '$(menu_item 302)'"
for _ in $(seq 1 10); do
    [ "$(menu_count 301)" = 2 ] && break
    ctl wait 2 >/dev/null
done
echo "  after the left drag over 301 and 302: ${dr_info:-none}, menu x$(menu_count 301), 302 '$(menu_item 302)'"
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/laserio-drag.png" >/dev/null
    echo "  screenshot: $SHOT_DIR/laserio-drag.png"
fi
if [ "$SELFTEST_DRAG" = 1 ]; then
    # The inversion: assert the drag changed nothing. A working package
    # installed its share, so this fails naming the parsed count.
    if [ "$dr_oc" = 0 ]; then
        echo "SELFTEST_DRAG: the readout stayed unchanged (0 overclocker(s)) after the drag (selftest: must fail)"
        exit 0
    fi
    fail "SELFTEST_DRAG: the readout is '$dr_info' after the drag (parsed $dr_oc overclocker(s)), so the drag check is alive (selftest: must fail)"
fi
[ "$dr_oc" = 2 ] || fail "the drag did not install its two-item share: '${dr_info:-none}'"
[ "$(menu_count 301)" = 2 ] || fail "the drag left the overclocker slot at x$(menu_count 301), not 2"
[ -z "$(menu_item 302)" ] || fail "the drag put $(menu_item 302) into the filter slot 302"
# Close (the cursor goes back to the inventory) and clear the leftovers so no
# later phase finds a stray overclocker in the player's slots.
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
say "clear @s laserio:overclocker_card"
ctl wait 2 >/dev/null

echo "== NODEDRAG: a quick-craft drag stages on the node menu's overclocker slot =="
# Node (251) with two EXTRACT cards on its west side (channels 0 and 1), an
# INSERT card on the north side (channel 0) and one on the south (channel 1),
# each facing a chest; the source chest (250) is west of the node. The node
# menu's overclocker slot (menu 15, screen 315) is upstream's ninth handler
# slot, a plain Slot, so vanilla's quick-craft applies to it exactly as the
# 0.2.29 record proved for the card menu's slot: four installed, picked up
# whole (vanilla's pickup), then dragged across the overclocker slot and the
# empty east side slot - four over two slots shares two each, so the
# overclocker slot takes two and the side slot none. A drag the game turns
# into a single-slot one would give the slot one, so the assertion tells the
# two apart.
tp_to 251.5 100 3.5
ctl command "execute in minecraft:the_end run fill 248 99 -1 254 99 3 minecraft:stone" >/dev/null
block_at 250 0 minecraft:chest
block_at 251 0 laserio:laser_node
block_at 251 -1 minecraft:chest
block_at 251 1 minecraft:chest
ctl wait 6
say "clear @s"
ctl wait 4 >/dev/null
ctl container 250 100 0 minecraft:stone 60 >/dev/null
say "laserio card 251 100 0 west"
say "laserio mode 251 100 0 west extract"
say "laserio channel 251 100 0 west 0"
say "laserio card 251 100 0 west"
say "laserio mode 251 100 0 west extract 1"
say "laserio channel 251 100 0 west 1 1"
say "laserio card 251 100 0 north"
say "laserio channel 251 100 0 north 0"
say "laserio card 251 100 0 south"
say "laserio channel 251 100 0 south 1"
ctl wait 3 >/dev/null
expect_info 251 100 0 "west extract channel 0"
expect_info 251 100 0 "west extract channel 1"
say "laserio menu 251 100 0"
ctl wait 4 >/dev/null
for _ in $(seq 1 10); do
    ctl screen | jq -e '.slots' >/dev/null 2>&1 && break
    ctl wait 2 >/dev/null
done
ctl screen | jq -e '.slots' >/dev/null 2>&1 || fail "the node menu did not open: $(ctl screen)"
[ -z "$(menu_item 315)" ] || fail "the nodedrag phase's overclocker slot starts with $(menu_item 315) x$(menu_count 315)"
# Select west (menu slot 4, screen 304): the side whose two extract cards the
# overclocker budget applies to.
ctl click-slot 304 >/dev/null
ctl wait 4 >/dev/null
# Four overclockers in the main hand, the shift-click's source, moved in whole.
say "item replace entity @s weapon.mainhand with laserio:overclocker_node 4"
ctl wait 4 >/dev/null
[ "$(inv_count laserio:overclocker_node)" = 4 ] \
    || fail "the hand does not hold exactly 4 node overclockers: $(ctl inventory | jq -c '[.hotbar, .main]')"
ctl click-slot 315 shift >/dev/null
ctl wait 4 >/dev/null
nd_four=$(menu_count 315)
[ "$nd_four" = 4 ] || fail "the shift-click installed x$nd_four, not 4"
# Clear the hand's leftovers first (the proven DRAG sequence does the same):
# the pickup below asserts the slot's whole stack lands on an empty cursor.
say "clear @s laserio:overclocker_node"
ctl wait 2 >/dev/null
# The pickup: the hand emptied, an empty-cursor click takes the slot's whole
# stack (vanilla's pickup) onto the cursor.
ctl click-slot 315 >/dev/null
for _ in $(seq 1 10); do
    [ -z "$(menu_item 315)" ] && break
    ctl wait 2 >/dev/null
done
nd_carried=$(ctl inventory | jq -r '.carried.count // 0')
nd_hand=$(inv_count laserio:overclocker_node)
echo "  after the pickup: carried x$nd_carried, hand $nd_hand, menu '$(menu_item 315)'"
[ "$nd_carried" = 4 ] || fail "the pickup left $nd_carried on the cursor, not the slot's whole 4"
[ -z "$(menu_item 315)" ] || fail "the overclocker slot kept $(menu_item 315) after the pickup"
# The two GUI points: the centres of slot 315 and of the empty east side slot
# 305 (east holds no card). The screen lists its slots when it can; otherwise
# the M> button locates the panel (slot 15 is row 1, column 6 of the 9-wide
# grid; slot 5 row 0, column 5).
ui=$(ctl ui)
nd_bounds() { printf '%s' "$ui" | jq -r --arg id "slot-$1" '[.widgets[] | select(.id==$id)][0].bounds // empty' 2>/dev/null; }
nd_centre() { printf '%s' "$1" | jq -r '"\(.[0]+.[2]/2) \(.[1]+.[3]/2)"'; }
nd_a=$(nd_bounds 315)
nd_b=$(nd_bounds 305)
if [ -n "$nd_a" ] && [ -n "$nd_b" ]; then
    read -r nd_x1 nd_y1 <<<"$(nd_centre "$nd_a")"
    read -r nd_x2 nd_y2 <<<"$(nd_centre "$nd_b")"
else
    nd_button=$(printf '%s' "$ui" | jq -r '[.widgets[] | select(.label=="M>")][0].bounds // empty' 2>/dev/null)
    [ -n "$nd_button" ] || fail "ctl ui lists neither slot-315 nor the M> button: $(printf '%s' "$ui" | head -c 400)"
    read -r nd_ox nd_oy <<<"$(printf '%s' "$nd_button" | jq -r '"\(.[0]-180) \(.[1]-4)"')"
    nd_x1=$((nd_ox + 124)); nd_y1=$((nd_oy + 44))
    nd_x2=$((nd_ox + 106)); nd_y2=$((nd_oy + 26))
fi
[ -n "$nd_x1" ] && [ "$nd_x1" != null ] || fail "could not locate the node-menu overclocker slot: $(printf '%s' "$ui" | head -c 400)"
echo "  drag points: ($nd_x1, $nd_y1) -> ($nd_x2, $nd_y2)"
# A double click is the same slot twice within 250 ms: wait past it so the
# drag's press is not one.
ctl wait 8 >/dev/null
ctl drag-at "$nd_x1" "$nd_y1" "$nd_x2" "$nd_y2" >/dev/null
ctl wait 4 >/dev/null
nd_info=
nd_oc=0
for _ in $(seq 1 10); do
    nd_info=$(info_tail 251 100 0 | grep -o 'west node overclockers [0-9]*' | head -1 || true)
    nd_oc=$(printf '%s' "$nd_info" | grep -o '[0-9]*' | head -1 || true)
    nd_oc=${nd_oc:-0}
    [ "$nd_oc" = 2 ] && break
    ctl wait 2 >/dev/null
done
echo "  after the left drag over 315 and 305: ${nd_info:-none}, menu x$(menu_count 315), 305 '$(menu_item 305)'"
# The same window: both cards operate with two installed.
nd_before_north=$(count 251 100 -1 minecraft:stone)
nd_before_south=$(count 251 100 1 minecraft:stone)
ctl container 250 100 0 minecraft:stone 40 >/dev/null
ctl wait 80 >/dev/null
nd_north=$(( $(count 251 100 -1 minecraft:stone) - nd_before_north ))
nd_south=$(( $(count 251 100 1 minecraft:stone) - nd_before_south ))
echo "  drag installed window: north +$nd_north, south +$nd_south"
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/laserio-nodedrag.png" >/dev/null
    echo "  screenshot: $SHOT_DIR/laserio-nodedrag.png"
fi
if [ "$SELFTEST_NODEDRAG" = 1 ]; then
    # The inversion: assert the drag changed nothing. A working package
    # installed its share, so this fails naming the parsed count.
    if [ "$nd_oc" = 0 ]; then
        echo "SELFTEST_NODEDRAG: the readout stayed unchanged (0 overclocker(s)) after the drag (selftest: must fail)"
        exit 0
    fi
    fail "SELFTEST_NODEDRAG: the readout is '$nd_info' after the drag (parsed $nd_oc overclocker(s)), so the node drag check is alive (selftest: must fail)"
fi
[ "$nd_oc" = 2 ] || fail "the drag did not install its two-item share: '${nd_info:-none}'"
[ "$(menu_count 315)" = 2 ] || fail "the drag left the node overclocker slot at x$(menu_count 315), not 2"
[ -z "$(menu_item 305)" ] || fail "the drag put $(menu_item 305) into the east side slot 305"
[ "$nd_north" -ge 1 ] || fail "the first card did not run after the drag: north +$nd_north"
[ "$nd_south" -ge 1 ] || fail "the second card did not run after the drag: south +$nd_south"
# Close and clear the leftovers so no later phase finds a stray overclocker.
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
say "clear @s laserio:overclocker_node"
ctl wait 2 >/dev/null

echo "== PERCARD: each card on a side keeps its own settings =="
# Node (191) with two EXTRACT cards on its west side (channels 0 and 1), an
# INSERT card on the north side (channel 0) and one on the south (channel 1),
# each facing a chest; the source chest (190) is west of the node. Upstream
# keeps the filter, cap, stock level, count threshold and overclockers on each
# card item (BaseCard/BaseCardCache), so card 0 filtered to dirt may move only
# dirt into the channel-0 chest while card 1 filtered to stone moves only
# stone into the channel-1 chest. One node overclocker lets both cards operate
# in the same tick (the MULTICARD rule).
tp_to 191.5 100 3.5
ctl command "execute in minecraft:the_end run fill 188 99 -1 196 99 3 minecraft:stone" >/dev/null
block_at 190 0 minecraft:chest
block_at 191 0 laserio:laser_node
block_at 191 -1 minecraft:chest
block_at 191 1 minecraft:chest
ctl wait 6
ctl container 190 100 0 minecraft:stone 20 >/dev/null
ctl container 190 100 0 minecraft:dirt 20 >/dev/null
ctl container 190 100 0 minecraft:gravel 20 >/dev/null
ctl wait 4
say "laserio card 191 100 0 west"
say "laserio mode 191 100 0 west extract"
say "laserio channel 191 100 0 west 0"
say "laserio filter 191 100 0 west item minecraft dirt"
say "laserio card 191 100 0 west"
say "laserio mode 191 100 0 west extract 1"
say "laserio channel 191 100 0 west 1 1"
say "laserio filter 191 100 0 west item minecraft stone 1"
say "laserio card 191 100 0 north"
say "laserio channel 191 100 0 north 0"
say "laserio card 191 100 0 south"
say "laserio channel 191 100 0 south 1"
say "laserio nodeoverclock 191 100 0 west 1"
ctl wait 3 >/dev/null
expect_info 191 100 0 "west filter item:minecraft:dirt"
expect_info 191 100 0 "west filter item:minecraft:stone (card 1)"
expect_info 191 100 0 "west node overclockers 1"
ctl wait 100 >/dev/null
pc_north_dirt=$(count 191 100 -1 minecraft:dirt)
pc_north_stone=$(count 191 100 -1 minecraft:stone)
pc_south_stone=$(count 191 100 1 minecraft:stone)
pc_south_dirt=$(count 191 100 1 minecraft:dirt)
pc_gravel=$(count 190 100 0 minecraft:gravel)
echo "  per-card filters: north dirt $pc_north_dirt stone $pc_north_stone; south stone $pc_south_stone dirt $pc_south_dirt; source gravel $pc_gravel"
if [ "$SELFTEST_PERCARD" = 1 ]; then
    # The inversion: assert the second card, with its own stone filter, moved
    # no stone. A working package fails here naming the counts.
    [ "$pc_south_stone" = 0 ] \
        || fail "SELFTEST_PERCARD: the second card moved $pc_south_stone stone with its own stone filter (north dirt $pc_north_dirt, south dirt $pc_south_dirt), so the per-card check is alive (selftest: must fail)"
else
    [ "$pc_north_dirt" -ge 2 ] || fail "the dirt-filtered card moved no dirt (north dirt $pc_north_dirt)"
    [ "$pc_north_stone" = 0 ] || fail "the dirt card moved stone into its channel-0 chest (north stone $pc_north_stone)"
    [ "$pc_south_stone" -ge 2 ] || fail "the stone-filtered card moved no stone (south stone $pc_south_stone)"
    [ "$pc_south_dirt" = 0 ] || fail "the stone card moved dirt into its channel-1 chest (south dirt $pc_south_dirt)"
    [ "$pc_gravel" = 20 ] || fail "the source's unfiltered gravel moved (gravel $pc_gravel)"
fi
# Wait until card 1's saved filter lists ITEM (the command is applied on a
# later tick than it is sent), so the control window measures a settled card.
wait_card1_filter() { # wait_card1_filter ITEM
    for _ in $(seq 1 20); do
        if info_tail 191 100 0 | grep 'west filter' | grep '(card 1)' | grep -q "$1"; then
            return 0
        fi
        ctl wait 2 >/dev/null
    done
    return 1
}
# The control: filtering both cards to dirt leaves one moving type - the
# channel-1 chest's stone stops growing while its dirt does. One full operation
# period settles a card whose operation was decided before the change.
say "laserio filter 191 100 0 west item minecraft dirt 1"
wait_card1_filter dirt || fail "the control filter was not saved"
ctl wait 20 >/dev/null
pc_control_base_stone=$(count 191 100 1 minecraft:stone)
ctl wait 60 >/dev/null
pc_control_stone=$(count 191 100 1 minecraft:stone)
pc_control_dirt=$(count 191 100 1 minecraft:dirt)
echo "  one filter on both cards: south stone $pc_control_base_stone -> $pc_control_stone dirt $pc_control_dirt"
[ "$pc_control_stone" = "$pc_control_base_stone" ] \
    || fail "the second card moved stone under the one-filter control (south stone $pc_control_base_stone -> $pc_control_stone)"
[ "$pc_control_dirt" -gt "$pc_south_dirt" ] \
    || fail "the one-filter control moved no dirt (south dirt $pc_south_dirt -> $pc_control_dirt)"
# Restored: the second card's own stone filter moves stone again.
say "laserio filter 191 100 0 west item minecraft stone 1"
wait_card1_filter stone || fail "the restored filter was not saved"
ctl wait 20 >/dev/null
pc_restored_base_stone=$(count 191 100 1 minecraft:stone)
ctl wait 60 >/dev/null
pc_restored_stone=$(count 191 100 1 minecraft:stone)
echo "  restored: south stone $pc_restored_base_stone -> $pc_restored_stone"
[ "$pc_restored_stone" -gt "$pc_restored_base_stone" ] \
    || fail "the restored stone filter moved no stone (south stone $pc_restored_base_stone -> $pc_restored_stone)"

echo "== NODEMENUINDEX: the node menu addresses any card of a side =="
# Node (201) with two EXTRACT cards on its west side and a source chest (200).
# Upstream addresses each card through its own node slot (LaserNodeContainer's
# nine card slots; a right-click on a LaserNodeSlot opens that card's screen);
# this port's node menu keeps one slot per side, so a card selector slot
# addresses them: its count is index + 1, and a click wraps at the side's card
# count. Selecting card 1 and clicking the overclocker slot must change only
# card 1's saved overclocker count, which `/laserio info` prints per card.
tp_to 201.5 100 3.5
ctl command "execute in minecraft:the_end run fill 198 99 -1 204 99 3 minecraft:stone" >/dev/null
block_at 200 0 minecraft:chest
block_at 201 0 laserio:laser_node
ctl wait 6
ctl container 200 100 0 minecraft:stone 20 >/dev/null
ctl wait 4
say "laserio card 201 100 0 west"
say "laserio mode 201 100 0 west extract"
say "laserio card 201 100 0 west"
say "laserio mode 201 100 0 west extract 1"
say "laserio menu 201 100 0"
ctl wait 4 >/dev/null
for _ in $(seq 1 10); do
    ctl screen | jq -e '.slots' >/dev/null 2>&1 && break
    ctl wait 2 >/dev/null
done
ctl screen | jq -e '.slots' >/dev/null 2>&1 || fail "the node menu did not open: $(ctl screen)"
idx_slot=$(menu_slot_of minecraft:paper)
[ -n "$idx_slot" ] || fail "the node menu has no card selector"
[ "$(menu_count "$idx_slot")" = 1 ] \
    || fail "the card selector starts at $(menu_count "$idx_slot"), not 1 (card 0)"
ctl click-slot "$idx_slot" >/dev/null
ctl wait 4 >/dev/null
idx_after=0
for _ in $(seq 1 10); do
    idx_after=$(menu_count "$idx_slot")
    [ "$idx_after" = 2 ] && break
    ctl wait 2 >/dev/null
done
echo "  card selector after the click: x$idx_after"
[ "$idx_after" = 2 ] || fail "the card selector is x$idx_after after one click, not 2 (card 1)"
sugar_slot=$(menu_slot_of minecraft:sugar)
[ -n "$sugar_slot" ] || fail "the node menu has no overclocker setting"
[ "$(menu_count "$sugar_slot")" = 1 ] \
    || fail "card 1 starts with overclocker display $(menu_count "$sugar_slot"), not 1"
ctl click-slot "$sugar_slot" >/dev/null
ctl wait 4 >/dev/null
sugar_after=0
for _ in $(seq 1 10); do
    sugar_after=$(menu_count "$sugar_slot")
    [ "$sugar_after" = 2 ] && break
    ctl wait 2 >/dev/null
done
echo "  overclocker setting after the click: x$sugar_after"
[ "$sugar_after" = 2 ] || fail "the overclocker slot click left the menu at x$sugar_after, not 2"
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
# Read each card's own overclocker count back from the readout: card 0's line
# has no "(card N)" suffix, card 1's has "(card 1)".
noc_count() { printf '%s' "$1" | grep -o '([0-9]* overclocker' | tr -dc '0-9' || true; }
noc_lines=$(info_lines 201 100 0 | grep 'item(s) every' || true)
noc_line0=$(printf '%s\n' "$noc_lines" | grep -v '(card 1)' | head -1 || true)
noc_line1=$(printf '%s\n' "$noc_lines" | grep '(card 1)' | head -1 || true)
noc_card0=$(noc_count "$noc_line0"); noc_card0=${noc_card0:-0}
noc_card1=$(noc_count "$noc_line1"); noc_card1=${noc_card1:-0}
echo "  info card 0: $noc_line0"
echo "  info card 1: $noc_line1"
echo "  overclockers after the menu clicks: card 0 $noc_card0, card 1 $noc_card1"
if [ "$SELFTEST_NODEMENUINDEX" = 1 ]; then
    # The inversion: assert card 0 changed instead. A working package fails
    # here naming both counts.
    [ "$noc_card0" = 1 ] \
        || fail "SELFTEST_NODEMENUINDEX: card 0 has $noc_card0 overclocker(s) and card 1 has $noc_card1, so the node-menu index check is alive (selftest: must fail)"
else
    [ "$noc_card1" = 1 ] \
        || fail "the node menu did not overclock card 1: card 0 $noc_card0, card 1 $noc_card1"
    [ "$noc_card0" = 0 ] \
        || fail "the node menu changed card 0 too: card 0 $noc_card0, card 1 $noc_card1"
fi

echo "== NODEMENURIGHT: a right-click on a side slot opens the addressed card's menu =="
# Upstream's LaserNodeScreen.mouseClicked sends OpenCardPayload for the
# right-clicked LaserNodeSlot, so a right click opens that card's own menu.
# This port's node menu keeps one slot per side, so the right click opens the
# selector's addressed card of that side. The two west cards are made to read
# differently in their card menus first: card 0 keeps amount 1, card 1 gets
# amount 5 (the card menu's amount slot shows the card's own amount), and both
# overclocker counts are reset so the overclocker click below is unambiguous.
tp_to 201.5 100 3.5
say "laserio overclock 201 100 0 west 0 0"
say "laserio overclock 201 100 0 west 0 1"
say "laserio rate 201 100 0 west 5 1"
ctl wait 4 >/dev/null
say "laserio menu 201 100 0"
ctl wait 4 >/dev/null
for _ in $(seq 1 10); do
    ctl screen | jq -e '.slots' >/dev/null 2>&1 && break
    ctl wait 2 >/dev/null
done
nmr_idx_slot=$(menu_slot_of minecraft:paper)
[ -n "$nmr_idx_slot" ] || fail "the node menu has no card selector"
ctl click-slot "$nmr_idx_slot" >/dev/null
ctl wait 4 >/dev/null
nmr_idx=0
for _ in $(seq 1 10); do
    nmr_idx=$(menu_count "$nmr_idx_slot")
    [ "$nmr_idx" = 2 ] && break
    ctl wait 2 >/dev/null
done
[ "$nmr_idx" = 2 ] || fail "the card selector is x$nmr_idx after one click, not 2 (card 1)"
# Right-click the west side slot: in FACE_NAMES order west is menu slot 4,
# i.e. screen slot 304 (container slots are 300+).
ctl click-slot 304 right >/dev/null
ctl wait 4 >/dev/null
nmr_title=
for _ in $(seq 1 10); do
    nmr_title=$(ctl screen | jq -r '[.title[].text] | join("")' 2>/dev/null || true)
    case "$nmr_title" in "LaserIO Card at"*) break ;; esac
    ctl wait 2 >/dev/null
done
nmr_amt_slot=$(menu_slot_of minecraft:redstone)
nmr_amt=$(menu_count "${nmr_amt_slot:-0}")
echo "  right-clicked card menu: title '$nmr_title', amount x$nmr_amt"
if [ "$SELFTEST_NODEMENURIGHT" = 1 ]; then
    # The inversion: assert the menu belongs to card 0 (amount 1). A working
    # package opened card 1 (amount 5), so this fails naming both indices.
    case "$nmr_title" in
        "LaserIO Card at"*) ;;
        *) fail "SELFTEST_NODEMENURIGHT: the right click opened no card menu ('$nmr_title') (selftest: must fail)" ;;
    esac
    if [ "$nmr_amt" = 1 ]; then
        # The bug is present: the inverted assertion held, so say so in the
        # marker wording and let the workflow flag a passing inverted leg.
        echo "SELFTEST_NODEMENURIGHT: the card menu opened for card 0, not card 1 (selftest: must fail)"
        exit 0
    fi
    fail "SELFTEST_NODEMENURIGHT: the card menu shows amount $nmr_amt, card 0 has 1 and card 1 has 5 (selftest: must fail)"
fi
case "$nmr_title" in
    "LaserIO Card at"*) ;;
    *) fail "the right click on the west side slot did not open a card menu: '$nmr_title'" ;;
esac
[ "$nmr_amt" = 5 ] || fail "the right-clicked card menu is not card 1's: amount $nmr_amt, card 0 1, card 1 5"
# Click the card menu's overclocker slot, then read the count of each card.
# The card menu's overclocker slot is item-backed: give one and click it, and
# the addressed card (card 1) gains it while card 0 keeps none.
ctl give laserio:overclocker_card 1 >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 301 >/dev/null
ctl wait 4 >/dev/null
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
nmr_count() { printf '%s' "$1" | grep -o '([0-9]* overclocker' | tr -dc '0-9' || true; }
nmr_lines=$(info_lines 201 100 0 | grep 'item(s) every' || true)
nmr_line0=$(printf '%s\n' "$nmr_lines" | grep -v '(card 1)' | head -1 || true)
nmr_line1=$(printf '%s\n' "$nmr_lines" | grep '(card 1)' | head -1 || true)
nmr_card0=$(nmr_count "$nmr_line0"); nmr_card0=${nmr_card0:-0}
nmr_card1=$(nmr_count "$nmr_line1"); nmr_card1=${nmr_card1:-0}
echo "  info card 0: $nmr_line0"
echo "  info card 1: $nmr_line1"
echo "  overclockers after the right-click menu click: card 0 $nmr_card0, card 1 $nmr_card1"
[ "$nmr_card1" = 1 ] || fail "the right-clicked card menu did not overclock card 1: card 0 $nmr_card0, card 1 $nmr_card1"
[ "$nmr_card0" = 0 ] || fail "the right-clicked card menu changed card 0 too: card 0 $nmr_card0, card 1 $nmr_card1"

echo "== R: every carried recipe crafts its declared result and consumes its ingredients =="
# The table is reached by `ctl interact`, so the player must stand beside it:
# the phase before this one may have left them anywhere on the arena.
tp_to 40.5 100 3.5
ctl command "execute in minecraft:the_end run setblock 40 100 0 minecraft:crafting_table" >/dev/null
ctl wait 3
python3 "$PORT/tools/craft_check.py" "$SOCK" "$CTL" 40 100 0 || fail "the carried recipes did not craft"
# The smelting recipe (`logic_chip.json`, 100 ticks): one raw chip + one coal in a
# furnace makes one logic chip and consumes the input.
block_at 42 0 minecraft:furnace
ctl wait 4
ctl command "execute in minecraft:the_end run item replace block 42 100 0 container.0 with laserio:logic_chip_raw 1" >/dev/null
ctl command "execute in minecraft:the_end run item replace block 42 100 0 container.1 with minecraft:coal 1" >/dev/null
ctl wait 4
[ "$(count 42 100 0 laserio:logic_chip_raw)" = 1 ] || fail "the furnace input was not primed"
for _ in $(seq 1 40); do
    [ "$(count 42 100 0 laserio:logic_chip)" = 1 ] && break
    sleep 0.5
done
echo "  furnace: input $(count 42 100 0 laserio:logic_chip_raw), output $(count 42 100 0 laserio:logic_chip)"
[ "$(count 42 100 0 laserio:logic_chip)" = 1 ] \
    || fail "the carried smelting recipe did not make a logic chip (100 ticks)"
[ "$(count 42 100 0 laserio:logic_chip_raw)" = 0 ] || fail "the smelted input was not consumed"

echo "== L: the carried loot tables yield the block, and only a real table does =="
# `/loot … loot <table>` evaluates the table itself, so a table the game refused
# (the 1.21.1 `"conditions": [...]` shape is the known failure) yields nothing.
ctl command "clear @s" >/dev/null
ctl wait 3
reply=$(ctl command "loot give @s loot laserio:blocks/laser_node")
echo "  node table reply: $reply"
case "$reply" in
    *"Unknown"*|*"unknown"*|*"error"*|*"no such"*|*"Incorrect"*) fail "the game refused the node loot table: $reply" ;;
esac
ctl wait 4
[ "$(inv_count laserio:laser_node)" = 1 ] || fail "the node loot table did not yield one laser node ($(inv_count laserio:laser_node))"
ctl command "loot give @s loot laserio:blocks/laser_connector" >/dev/null
ctl wait 4
[ "$(inv_count laserio:laser_connector)" = 1 ] || fail "the connector loot table did not yield one laser connector"
ctl command "loot give @s loot laserio:blocks/laser_connector_advanced" >/dev/null
ctl wait 4
[ "$(inv_count laserio:laser_connector_advanced)" = 1 ] || fail "the advanced connector loot table did not yield one advanced connector"
# The control: a table that does not exist is refused, so the two lines above
# mean the tables resolved rather than the command giving anything it is asked.
missing=$(ctl command "loot give @s loot laserio:blocks/not_a_block")
echo "  missing table reply: $missing"
case "$missing" in
    *"Unknown"*|*"unknown"*|*"error"*|*"no such"*|*"Incorrect"*|*"cannot"*|*"Can't"*) ;;
    *) fail "a missing loot table was accepted, so the loot assertion proves nothing: $missing" ;;
esac

echo "== G: one package — the .hmod carries the content and the code =="
# The hosted workflow builds this package in-runner when the port root holds
# none (author repos carry no binary); the check below is what tells it so.
[ -f "$HMOD" ] || [ -f "$PORT/laserio.hmod" ] || fail "missing delivered package at $HMOD (laserio.hmod)"
python3 - "$HMOD" "$PORT/src/runtime.rs" <<'PY'
import hashlib
import sys
import zipfile

package, runtime = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(package) as archive:
    names = archive.namelist()
    assets = [n for n in names if n.startswith('assets/laserio/')]
    data = [n for n in names if n.startswith('data/laserio/')]
    for wanted in ('horizon-mod.toml', 'Cargo.toml', 'src/lib.rs', 'src/laser.rs',
                   'src/beam.rs', 'src/runtime.rs', 'LICENSE', 'LICENSE-NOTICE.md'):
        if wanted not in names:
            raise SystemExit(f'  FAIL: {package} does not carry {wanted}')
    for carried, kind in ((assets, 'assets'), (data, 'data')):
        if not carried:
            raise SystemExit(f'  FAIL: {package} carries no {kind}/laserio entries')
    packed = hashlib.sha256(archive.read('src/runtime.rs')).hexdigest()
    on_disk = hashlib.sha256(open(runtime, 'rb').read()).hexdigest()
    if packed != on_disk:
        raise SystemExit(f'  FAIL: the packed runtime.rs is {packed}, the port holds {on_disk}')
    print(f'  {package}: {len(names)} entries, {len(assets)} assets, {len(data)} data, '
          f'src/runtime.rs sha256 {packed}')
PY
if find "$SCRATCH" -name '*.hmod' -print -quit | grep -q .; then
    fail "the run's home holds a stray .hmod; this package's content must come from the installed mod"
fi
echo "  the run's home holds no dev-mod content file"

echo "PASS: an extract card moved 20 stone through a connector to a chest, an empty earlier source slot did not stall it, exactly one item at each 20-tick operation and exactly four after /laserio rate 4, channels routed it to the insert card on its own channel and not to the one on channel 0, a channel with no destination extracted nothing and the same card received once it moved onto the channel, a basic filter on an extract card moved only the filtered dirt (0 stone taken, the source kept its 20 stone) where the unfiltered rig took the first stack, an insert card's count cap filled a target pre-loaded with 18 dirt to exactly 20 and no further (the source kept the other 18), a stock card filled a target pre-loaded with 18 dirt to exactly its stock level 20 and no further (the source kept the other 18), an NBT filter moved only the component-carrying dirt, a sensor card published strength 15 only while its filtered dirt was sensed (the rsout lamp lit and a high-gated extract moved, and clearing the dirt flipped both off), an rs-input card folded a lever's strength 15 into its channel (the rsout lamp lit and a high-gated extract moved, and switching the lever off flipped both back), a strong rsout drove direct power through a solid block to the lamps beyond it while the weak rig left them dark with the near lamp lit, a sensor count filter published strength 15 only at its threshold (dark below it, lit at 10, dark again above 10 under exact, lit once more at-least), an overclocker shortened the card's cadence (the same 80-tick window moved about four times the items and the readout printed the 5-tick line), every carried shaped recipe crafted its declared result and consumed its ingredients (and the smelting recipe made a logic chip in 100 ticks), both carried loot tables yielded their block while a table that does not exist was refused, the readout showed the card, the rate, the channel and the target, the card survived a relaunch, a right-click placed a card, a cardless node / an unlinked connector / a full target moved nothing, and the one delivered .hmod carries the content beside the code (an unmodded client of the same build knows neither id), and the node menu listed the west card and its settings and a click on the amount slot raised it from 1 to 2 with the readout following, and the card menu listed a side's card and edited its filter entries and amount by slot clicks with the readout following, and a right-click on a side slot opened the selector's card menu and overclocked that card only, and the node overclocker item installed by right-click raised the side's operating count (the second card ran in the same window) with the readout at 1, and the overclocker count capped a full-stack rate (8 moved with none, 32 with two and 64 with four, the source consumption matching each), and a mod filter moved only the minecraft-namespace stacks (the laserio chips stayed) while a tag filter moved its tag's stone and deny mode refused that stone again with the non-member chips passing, and an insert card's mod filter admitted the minecraft dirt while refusing the laserio chips, its tag filter admitted the tag's stone while the dirt and chips stayed in the source, and deny on that tag refused the stone while passing a non-member chip stack, and an insert card's two-entry filter list admitted both listed stacks while refusing a non-member stack (the source kept its chips) and its NBT filter admitted only the component-carrying dirt while a plain stack stayed behind, and a sensor card took its threshold from a count filter entry (dark at 5 dirt, lit at 10, dark above 10 under exact and lit again at-least), and the separate redstone card item installed on the node's east face by right-click as `east rsout channel 0` with its lamp dark until a sensor card published 15 on that channel and lit once it sensed the dirt"
