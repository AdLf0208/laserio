//! Game glue for LaserIO's laser node, its connector and the item card: the
//! per-side cards, the network a node and its connectors form, the 20-tick
//! operation that moves items, and the `/laserio` readout.
//!
//! Upstream a laser node keeps nine card slots per side and discovers its
//! network through wrench links; an extract card hands a stack's worth of items
//! to an insert card in the same channel. This slice keeps **one card per side**
//! in the node's block entity (encoded as [`Card::saved`]), treats the
//! contiguous run of touching laser blocks as the network, and after the level's
//! tick runs each extract card's operation into the inventories the network
//! reaches.
//!
//! A node's block entity ticks, and its tick only **queues** the node; the
//! network's moves run once at `level_tick_post`, in one transaction, so a
//! network of many lasers moves items once per tick and not once per block. The
//! rules — which face, which cadence, how a budget spills — are [`crate::runtime`]'s;
//! this file reads the world, calls those rules and writes the result back.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use mod_api::{
    BlockEntityPart, BlockEntityTickEvent, BlockEntityTicksEvent, BlockFace, BlockKey, BlockPart,
    BlockSignalEvent, Capability, ClientHost, CommandArgumentValue, CommandInvocation, ComponentId,
    Compound, ContainerMouseInput, ContainerMouseInputPreEvent, Direction, DrawContext, Hand, Host,
    HostTransaction, ITEMS, Identifier, IsSignalSourceEvent, ItemKey, ItemPlace, ItemResource,
    ItemStack, LevelHost, LevelRef, MenuClick, MenuClickedEvent, MenuClosedEvent, MenuRef,
    MenuReplace, MouseButton, NeighbourUpdate, ResourceHandler, ScreenView, ServerHost, Tag, Text,
    Transaction,
};

use crate::runtime::CARD_MENU_OVERCLOCK_SLOT;
use crate::runtime::MENU_NODE_OVERCLOCK_SLOT;
use crate::runtime::extract_amount;
use crate::runtime::{
    CARD_MENU_ROWS, CARD_MENU_SIZE, Card, CardMenuAction, Cards, CountFilter, Destination,
    Endpoint, FACE_COUNT, FACE_NAMES, Face, FilterMode, GlobalPos, GuiScreen, ItemFilter,
    LINK_RANGE, LinkAction, LinkReach, MAX_CARD_OVERCLOCKERS, MAX_CARDS_PER_SIDE,
    MAX_NODE_OVERCLOCKERS, MENU_ROWS, MenuAction, NORTH, Pos, Service, SideFilter, TransferMode,
    bump_amount, bump_channel, bump_overclock, capped_insert, card_menu_action, card_menu_entries,
    card_menu_index, cards_from_saved, clamp_cap, clamp_node_overclock, clamp_overclock,
    destination_order, face_named, face_normal, fold_channel, gui_control_at, gui_controls,
    gui_screen, install_overclocker, is_operation_tick, link_click, link_line, menu_click,
    menu_entries, next_card_index, next_gate, next_mode, operation_delay, opposite, output_signal,
    parse_filter_list, phase_of, rs_enabled, sensor_strength, sensor_threshold, spend_budget, step,
    stock_level, stock_want, toggle_filter,
};
use crate::runtime::{CardSettings, keep_at_count, settings_for_cards};
use crate::runtime::{DRAG_MODE, QUICK_MOVE_MODE, SWAP_MODE, overclock_swap};
use crate::runtime::{
    Drag, OverclockAction, drag_stage, node_drag_install, overclock_click, pickup_count,
};
use crate::runtime::{OverclockQuickMove, overclock_quick_move};

/// The laser node block (and its item): the block that carries the cards.
pub(crate) const NODE: &str = "laserio:laser_node";
/// The connector block (and its item).
pub(crate) const CONNECTOR: &str = "laserio:laser_connector";
/// The advanced connector block (and its item): a connector whose partner link
/// carries the partner's dimension, so a pair can span distance and levels
/// (upstream's `LaserConnectorAdvBE`).
pub(crate) const ADVANCED: &str = "laserio:laser_connector_advanced";
/// The laser wrench: pairs two connectors.
pub(crate) const WRENCH: &str = "laserio:laser_wrench";
/// The node overclocker item: raises how many of a side's cards operate.
pub(crate) const OVERCLOCKER_NODE: &str = "laserio:overclocker_node";
/// The card overclocker item: shortens one card's operation cadence (upstream
/// `OverclockerCard`, taken only by the card menu's second fixed slot).
pub(crate) const OVERCLOCKER_CARD: &str = "laserio:overclocker_card";

/// The settings key one side saves its card under (the shape 0.1.0 wrote).
fn card_key(face: Face) -> String {
    format!("card_{}", FACE_NAMES[face])
}

/// The settings key one side saves its whole card list under, beside
/// `card_<face>`: a list of the cards' saved ints in slot order (upstream's
/// nine card slots). The list is the authority when present; `card_<face>` is
/// kept for older readers and for saves written before lists existed.
fn cards_key(face: Face) -> String {
    format!("cards_{}", FACE_NAMES[face])
}

/// The settings key one side saves its node-overclocker count under, beside
/// the card and card-overclocker keys: upstream keeps the node overclocker in
/// the side's ninth slot and lets `overClocker + 1` cards operate per tick.
fn node_overclock_key(face: Face) -> String {
    format!("node_overclock_{}", FACE_NAMES[face])
}

/// One settings key of one card: the side's own key for the first card (the
/// shape every save before per-card settings wrote) and a `_<index>` suffix
/// for the rest. That naming *is* the old-save migration: a save with only
/// side-wide keys reads them as card 0's, the slot the side-wide commands
/// addressed, and the other cards start empty.
fn setting_key(prefix: &str, face: Face, index: usize) -> String {
    if index == 0 {
        format!("{prefix}_{}", FACE_NAMES[face])
    } else {
        format!("{prefix}_{}_{index}", FACE_NAMES[face])
    }
}

/// The settings key one card saves its first filter entry under (the spec
/// string `item:…`, `mod:…`, `tag:…`).
fn filter_key(face: Face, index: usize) -> String {
    setting_key("filter", face, index)
}

/// The settings key one card saves its whole comma-separated filter list
/// under: upstream's filter items hold up to 15 entries
/// (FilterBasicContainer.SLOTS), so the list is the authority when present
/// and a single-entry save falls back to the first-entry key.
fn filters_key(face: Face, index: usize) -> String {
    setting_key("filters", face, index)
}

/// The settings key one card saves its filter's deny mode under: a byte
/// (1 = deny); absent means allow, upstream's default
/// (`BaseFilter.getAllowList` reads the filter stack's component, default true).
fn deny_key(face: Face, index: usize) -> String {
    setting_key("deny", face, index)
}

/// The settings key one card saves its sensor and-mode under: a byte
/// (1 = and-mode, upstream `BaseCard.getAnd`'s CARD_AND_MODE); absent means
/// or-mode.
fn and_key(face: Face, index: usize) -> String {
    setting_key("and", face, index)
}

/// The settings key one card saves its insert count cap under (upstream's
/// `filterCount`); absent (or negative in a damaged save) means no cap.
fn cap_key(face: Face, index: usize) -> String {
    setting_key("cap", face, index)
}

/// The settings key one card saves its stock level under (upstream's
/// count-filter count); absent (or negative in a damaged save) means no level.
fn stock_key(face: Face, index: usize) -> String {
    setting_key("stock", face, index)
}

/// The settings key one card saves its sensor count-filter threshold under:
/// one signed int (positive = at least, negative = exactly, absent = none),
/// upstream's count filter's count and exact flag together.
fn count_key(face: Face, index: usize) -> String {
    setting_key("count", face, index)
}

/// The settings key one card saves its card-overclocker count under (upstream
/// keeps the overclocker stack in the card's own menu inventory); absent
/// means none.
fn overclock_key(face: Face, index: usize) -> String {
    setting_key("overclock", face, index)
}

/// A safety cap on one network's laser count (upstream has no limit; a runaway
/// build must not stall the level tick).
const MAX_NETWORK: usize = 1024;

/// Nodes whose block entity ticked this tick, per level, drained at the end of
/// that level's tick.
#[derive(Default)]
pub(crate) struct Queue {
    pending: std::collections::HashMap<LevelRef, BTreeSet<Pos>>,
}

impl Queue {
    /// Queue `pos` for the level the node's tick ran in.
    fn push(&mut self, level: LevelRef, pos: Pos) {
        self.pending.entry(level).or_default().insert(pos);
    }

    /// Everything queued for `level`, in position order (empty afterwards).
    pub(crate) fn take(&mut self, level: LevelRef) -> BTreeSet<Pos> {
        self.pending.remove(&level).unwrap_or_default()
    }
}

/// The redstone strengths the level tick publishes, keyed by dimension,
/// node position and output face. `BlockPart::block_signal` receives only a
/// `LevelHost`, which cannot read a block entity by position, so the tick
/// pass mirrors each rsout face's strength here and the part answers from
/// the mirror (the pattern ironfurnaces uses for its comparators).
pub(crate) type Signals = Arc<Mutex<HashMap<(&'static str, Pos, Face), (i32, bool)>>>;

/// The part this mod attaches to the laser node's block entity type: it makes a
/// placed node tick, and its tick only queues the node for the level tick's end.
pub(crate) struct Node {
    queue: Arc<Mutex<Queue>>,
    signals: Signals,
}

impl Node {
    pub(crate) fn new(queue: Arc<Mutex<Queue>>, signals: Signals) -> Node {
        Node { queue, signals }
    }

    /// The (strength, strong) mirrored for one output face, (0, false) when
    /// none was published.
    fn signal_at(&self, dimension: &'static str, pos: Pos, face: Face) -> (i32, bool) {
        let (strength, strong) = self
            .signals
            .lock()
            .expect("the signal mirror lock is held for one read")
            .get(&(dimension, pos, face))
            .copied()
            .unwrap_or((0, false));
        (strength.clamp(0, 15), strong)
    }
}

#[mod_api::horizon_part]
impl BlockPart for Node {
    /// `isSignalSource`: a node may emit (weak) signal from an rsout face.
    fn is_signal_source(&self, _level: &dyn LevelHost, event: &mut IsSignalSourceEvent) {
        event.source = true;
    }

    /// `getSignal` / `getDirectSignal`: the mirrored strength for the
    /// queried face, decoded by upstream's two answers — the weak answer
    /// is the strength either way; the direct answer is the strength only
    /// for a strong card, 0 for a weak one (`output_signal`).
    fn block_signal(&self, _level: &dyn LevelHost, event: &mut BlockSignalEvent) {
        let Some(face) = Direction::ALL
            .iter()
            .position(|direction| *direction == event.face)
        else {
            return;
        };
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let (strength, strong) = self.signal_at(event.dimension.key().id(), pos, face);
        event.signal = output_signal(strength, strong, event.direct);
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for Node {
    /// A node ticks on the server. The part is attached to the node's type only,
    /// so every block it is asked about is a laser node.
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    /// One node tick: queue it for the level tick's end.
    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let Some(level) = level_in_place(host) else {
            return;
        };
        // Only this expression runs under the lock: one insert on the port's own
        // state, which cannot panic and so cannot poison it.
        self.queue
            .lock()
            .expect("the laser node queue lock is held for one insert")
            .push(level, event.pos);
    }
}

/// The level the server is ticking now: the one a block-entity tick runs in.
fn level_in_place(host: &dyn ServerHost) -> Option<LevelRef> {
    host.levels()
        .list_levels()
        .into_iter()
        .find(|&level| level.in_place(host))
}

/// The level a click or a command acts in: the acting player's own.
fn acting_level(host: &dyn ServerHost) -> Option<LevelRef> {
    let player = host.players().acting_player()?;
    player.level(host)
}

/// The three block keys this mod owns, resolved once per pass (`BlockKey` is
/// the engine's own identity: comparing it costs no string).
#[derive(Clone, Copy)]
struct Lasers {
    node: BlockKey,
    connector: BlockKey,
    advanced: BlockKey,
}

impl Lasers {
    fn resolve(host: &dyn Host) -> Option<Lasers> {
        Some(Lasers {
            node: host.block_key(NODE)?,
            connector: host.block_key(CONNECTOR)?,
            advanced: host.block_key(ADVANCED)?,
        })
    }
}

/// Whether the block at `pos` is `key`.
fn is_block(host: &dyn Host, key: BlockKey, level: LevelRef, pos: Pos) -> bool {
    level.block(host, pos) == Some(key)
}

/// Whether the block at `pos` is either connector (the plain one or the
/// advanced one, which is a connector with a dimension-qualified partner).
fn is_connector(host: &dyn Host, lasers: Lasers, level: LevelRef, pos: Pos) -> bool {
    is_block(host, lasers.connector, level, pos) || is_block(host, lasers.advanced, level, pos)
}

/// Whether the block at `pos` is a node or a connector of either kind.
fn is_laser(host: &dyn Host, lasers: Lasers, level: LevelRef, pos: Pos) -> bool {
    is_block(host, lasers.node, level, pos) || is_connector(host, lasers, level, pos)
}

/// A node's cards; a fresh node has none. The card list is the authority; a
/// save carrying only `card_<face>` (every version before this slice) reads as
/// a one-card list.
fn cards_at(host: &dyn Host, level: LevelRef, pos: Pos) -> Cards {
    let Some(entity) = host.block_entity(level, pos) else {
        return Cards::new();
    };
    let Some(data) = entity.data(host) else {
        return Cards::new();
    };
    let mut cards = Cards::new();
    for face in 0..FACE_COUNT {
        let single = match data.get(&card_key(face).as_str().into()) {
            Some(Tag::Int(saved)) => Some(*saved),
            _ => None,
        };
        let list: Option<Vec<i32>> = match data.get(&cards_key(face).as_str().into()) {
            Some(Tag::List(entries)) => {
                let mut saved = Vec::new();
                for entry in entries {
                    if let Tag::Int(value) = entry {
                        saved.push(*value);
                    }
                }
                Some(saved)
            }
            _ => None,
        };
        cards = cards.with_list(face, cards_from_saved(single, list.as_deref()));
    }
    cards
}

/// One card's saved settings from a node's data: its filter list (with the
/// allow/deny mode and sensor and-mode), insert cap, stock level, sensor count
/// threshold and overclocker count, each absent when its key is.
fn card_settings_at(data: &Compound, face: Face, index: usize) -> CardSettings {
    let specs = match data.get(&filters_key(face, index).as_str().into()) {
        Some(Tag::String(spec)) => spec.to_string_lossy(),
        _ => match data.get(&filter_key(face, index).as_str().into()) {
            Some(Tag::String(spec)) => spec.to_string_lossy(),
            _ => String::new(),
        },
    };
    let rules = parse_filter_list(&specs).unwrap_or_default();
    let mode = match data.get(&deny_key(face, index).as_str().into()) {
        Some(Tag::Byte(1)) => FilterMode::Deny,
        _ => FilterMode::Allow,
    };
    let and_mode = matches!(
        data.get(&and_key(face, index).as_str().into()),
        Some(Tag::Byte(1))
    );
    let cap = match data.get(&cap_key(face, index).as_str().into()) {
        Some(Tag::Int(saved)) => clamp_cap(*saved),
        _ => None,
    };
    let stock = match data.get(&stock_key(face, index).as_str().into()) {
        Some(Tag::Int(saved)) => clamp_cap(*saved),
        _ => None,
    };
    let count = match data.get(&count_key(face, index).as_str().into()) {
        Some(Tag::Int(saved)) => CountFilter::from_saved(*saved),
        _ => None,
    };
    let overclocks = match data.get(&overclock_key(face, index).as_str().into()) {
        Some(Tag::Int(saved)) => clamp_overclock(*saved),
        _ => 0,
    };
    CardSettings::new()
        .with_filter(SideFilter::with_rules(rules, mode).with_and(and_mode))
        .with_cap(cap)
        .with_stock(stock)
        .with_count(count)
        .with_overclocks(overclocks)
}

/// A node's per-card settings, one list per side in slot order, shaped to the
/// side's card list: each card reads its own keys, and a save from before this
/// slice (side-wide keys only) migrates through [`settings_for_cards`] to the
/// first card. A missing block entity reads empty.
fn settings_at(
    host: &dyn Host,
    level: LevelRef,
    pos: Pos,
    cards: &Cards,
) -> [Vec<CardSettings>; FACE_COUNT] {
    let mut settings: [Vec<CardSettings>; FACE_COUNT] = std::array::from_fn(|_| Vec::new());
    let Some(entity) = host.block_entity(level, pos) else {
        return settings;
    };
    let Some(data) = entity.data(host) else {
        return settings;
    };
    for (face, list) in settings.iter_mut().enumerate() {
        let held = cards.list(face).len();
        let saved: Vec<CardSettings> = (0..held)
            .map(|index| card_settings_at(&data, face, index))
            .collect();
        *list = settings_for_cards(saved, held);
    }
    settings
}

/// A node's per-side node-overclocker counts; a side with none saved (or an
/// unreadable one) lets one card operate per tick.
fn node_overclocks_at(host: &dyn Host, level: LevelRef, pos: Pos) -> [u8; FACE_COUNT] {
    let mut overclocks: [u8; FACE_COUNT] = [0; FACE_COUNT];
    let Some(entity) = host.block_entity(level, pos) else {
        return overclocks;
    };
    let Some(data) = entity.data(host) else {
        return overclocks;
    };
    for (face, overclock) in overclocks.iter_mut().enumerate() {
        let key = node_overclock_key(face);
        if let Some(Tag::Int(saved)) = data.get(&key.as_str().into()) {
            *overclock = clamp_node_overclock(*saved);
        }
    }
    overclocks
}

/// Everything one node's sides save, read and written together: one
/// `replace_data` payload keeps an edit of one setting from erasing another
/// (and one value keeps the write callable as the settings grow).
struct NodeData {
    cards: Cards,
    /// One settings list per side, in slot order, always as long as that
    /// side's card list ([`NodeData::fit`] keeps the invariant).
    settings: [Vec<CardSettings>; FACE_COUNT],
    node_overclocks: [u8; FACE_COUNT],
}

impl NodeData {
    /// Read every side's saved settings (a missing block entity reads empty).
    fn read(host: &dyn Host, level: LevelRef, pos: Pos) -> NodeData {
        let cards = cards_at(host, level, pos);
        NodeData {
            settings: settings_at(host, level, pos, &cards),
            cards,
            node_overclocks: node_overclocks_at(host, level, pos),
        }
    }

    /// Shape each side's settings to its card list: a pushed card gets a
    /// fresh set, and a removed card's set is dropped from the end.
    fn fit(&mut self) {
        for face in 0..FACE_COUNT {
            let list = std::mem::take(&mut self.settings[face]);
            self.settings[face] = settings_for_cards(list, self.cards.list(face).len());
        }
    }

    /// Write every side's settings as one compound, as `/data merge block`
    /// does: the payload is replaced, so a removed card's, cleared filter's,
    /// cleared cap's, level's or threshold's key is gone rather than left
    /// behind.
    fn write(&self, host: &mut dyn ServerHost, level: LevelRef, pos: Pos) -> bool {
        let Some(entity) = host.block_entity(level, pos) else {
            return false;
        };
        let mut data = Compound::new();
        for face in 0..FACE_COUNT {
            let held = self.cards.list(face);
            if let Some(first) = held.first() {
                // Older readers see one card; the list below is the authority.
                data.insert(card_key(face).as_str().into(), Tag::Int(first.saved()));
            }
            if !held.is_empty() {
                let saved: Vec<Tag> = held.iter().map(|card| Tag::Int(card.saved())).collect();
                data.insert(cards_key(face).as_str().into(), Tag::List(saved));
            }
            if self.node_overclocks[face] > 0 {
                data.insert(
                    node_overclock_key(face).as_str().into(),
                    Tag::Int(i32::from(self.node_overclocks[face])),
                );
            }
            for (index, settings) in self.settings[face].iter().enumerate() {
                write_card_settings(&mut data, face, index, settings);
            }
        }
        // `Ok(false)` is "no change": this compound holds ints and short
        // strings only, so the other causes `replace_data` names (too deep,
        // cannot load) cannot apply to it.
        entity.replace_data(host, data).is_ok()
    }
}

/// Write one card's settings into a node's payload under its own keys.
fn write_card_settings(data: &mut Compound, face: Face, index: usize, settings: &CardSettings) {
    let filter = settings.filter();
    if filter.has_rule() {
        if let Some(first) = filter.rules().first() {
            data.insert(
                filter_key(face, index).as_str().into(),
                Tag::String(first.saved().as_str().into()),
            );
        }
        data.insert(
            filters_key(face, index).as_str().into(),
            Tag::String(filter.saved().as_str().into()),
        );
        if filter.mode() == FilterMode::Deny {
            data.insert(deny_key(face, index).as_str().into(), Tag::Byte(1));
        }
    }
    if filter.and_mode() {
        data.insert(and_key(face, index).as_str().into(), Tag::Byte(1));
    }
    if let Some(cap) = settings.cap() {
        data.insert(
            cap_key(face, index).as_str().into(),
            Tag::Int(i32::try_from(cap).unwrap_or(i32::MAX)),
        );
    }
    if let Some(stock) = settings.stock() {
        data.insert(
            stock_key(face, index).as_str().into(),
            Tag::Int(i32::try_from(stock).unwrap_or(i32::MAX)),
        );
    }
    if let Some(count) = settings.count() {
        data.insert(
            count_key(face, index).as_str().into(),
            Tag::Int(count.saved()),
        );
    }
    if settings.overclocks() > 0 {
        data.insert(
            overclock_key(face, index).as_str().into(),
            Tag::Int(i32::from(settings.overclocks())),
        );
    }
}

/// Save a node's cards, keeping every card's settings and trimming the list
/// to the cards that remain.
fn set_cards(host: &mut dyn ServerHost, level: LevelRef, pos: Pos, cards: Cards) -> bool {
    let mut data = NodeData::read(host, level, pos);
    data.cards = cards;
    data.fit();
    data.write(host, level, pos)
}

/// Save one card's filter list, keeping its allow/deny mode, and-mode and
/// every other card's settings.
fn set_filter(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: Pos,
    slot: CardSlot,
    rules: Vec<ItemFilter>,
) -> bool {
    let mut data = NodeData::read(host, level, pos);
    let Some(current) = data.settings[slot.face].get(slot.index).cloned() else {
        return false;
    };
    let filter = current.filter();
    let next = SideFilter::with_rules(rules, filter.mode()).with_and(filter.and_mode());
    data.settings[slot.face][slot.index] = current.with_filter(next);
    data.write(host, level, pos)
}

/// Save one card's allow/deny mode, keeping its filter list, and-mode and
/// every other card's settings.
fn set_filter_mode(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: Pos,
    slot: CardSlot,
    mode: FilterMode,
) -> bool {
    let mut data = NodeData::read(host, level, pos);
    let Some(current) = data.settings[slot.face].get(slot.index).cloned() else {
        return false;
    };
    let next = current.filter().clone().with_mode(mode);
    data.settings[slot.face][slot.index] = current.with_filter(next);
    data.write(host, level, pos)
}

/// Save one card's sensor and-mode, keeping its filter list, allow/deny mode
/// and every other card's settings.
fn set_and_mode(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: Pos,
    slot: CardSlot,
    and_mode: bool,
) -> bool {
    let mut data = NodeData::read(host, level, pos);
    let Some(current) = data.settings[slot.face].get(slot.index).cloned() else {
        return false;
    };
    let next = current.filter().clone().with_and(and_mode);
    data.settings[slot.face][slot.index] = current.with_filter(next);
    data.write(host, level, pos)
}

/// Save one card's insert count cap (`None` clears it), keeping every other
/// card's settings.
fn set_cap(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: Pos,
    slot: CardSlot,
    cap: Option<u32>,
) -> bool {
    let mut data = NodeData::read(host, level, pos);
    let Some(current) = data.settings[slot.face].get(slot.index).cloned() else {
        return false;
    };
    data.settings[slot.face][slot.index] = current.with_cap(cap);
    data.write(host, level, pos)
}

/// Save one card's stock level (`None` clears it), keeping every other
/// card's settings.
fn set_stock(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: Pos,
    slot: CardSlot,
    stock: Option<u32>,
) -> bool {
    let mut data = NodeData::read(host, level, pos);
    let Some(current) = data.settings[slot.face].get(slot.index).cloned() else {
        return false;
    };
    data.settings[slot.face][slot.index] = current.with_stock(stock);
    data.write(host, level, pos)
}

/// Save one card's overclocker count, keeping every other card's settings.
fn set_overclock(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: Pos,
    slot: CardSlot,
    overclockers: u8,
) -> bool {
    let mut data = NodeData::read(host, level, pos);
    let Some(current) = data.settings[slot.face].get(slot.index).cloned() else {
        return false;
    };
    data.settings[slot.face][slot.index] = current.with_overclocks(overclockers);
    data.write(host, level, pos)
}

/// Save one side's node-overclocker count, keeping every card's settings and
/// the other sides'.
fn set_node_overclock(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: Pos,
    face: Face,
    overclockers: u8,
) -> bool {
    let mut data = NodeData::read(host, level, pos);
    data.node_overclocks[face] = overclockers;
    data.write(host, level, pos)
}

/// Save one card's sensor count-filter threshold (`None` clears it), keeping
/// every other card's settings.
fn set_count(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: Pos,
    slot: CardSlot,
    count: Option<CountFilter>,
) -> bool {
    let mut data = NodeData::read(host, level, pos);
    let Some(current) = data.settings[slot.face].get(slot.index).cloned() else {
        return false;
    };
    data.settings[slot.face][slot.index] = current.with_count(count);
    data.write(host, level, pos)
}

/// The network a laser block belongs to: every node and connector reachable
/// through touching laser blocks, and through the link a paired connector
/// saved (upstream's `discoverAllNodes` walks wrench links, and an advanced
/// connector's partner, which may be in another level; touching blocks are the
/// port's other edge). Dimension-qualified, because an advanced link can leave
/// the level: a caller that moves items filters to the level it may move them
/// in.
fn network_of(
    host: &mut dyn ServerHost,
    lasers: Lasers,
    level: LevelRef,
    start: Pos,
) -> Vec<GlobalPos> {
    let mut seen: BTreeSet<GlobalPos> = BTreeSet::new();
    let mut queue = vec![GlobalPos::new(level.dimension_id(), start)];
    seen.insert(queue[0].clone());
    while let Some(site) = queue.pop() {
        if seen.len() >= MAX_NETWORK {
            break;
        }
        let Some(at) = level_for(host, &site.dimension) else {
            continue;
        };
        // A paired connector joins its partner's run to this one; a stale
        // partner (broken or in a level the server does not have open) simply
        // does not, and an unreadable far site is trusted from the link.
        if is_connector(host, lasers, at, site.pos)
            && let Some(partner) = link_at(host, at, site.pos)
            && let Some(partner_level) = level_for(host, &partner.dimension)
            && partner_joins(host, lasers, partner_level, partner.pos)
            && seen.insert(partner.clone())
        {
            queue.push(partner);
        }
        for face in 0..FACE_COUNT {
            let beside = GlobalPos::new(site.dimension.clone(), step(site.pos, face));
            if is_laser(host, lasers, at, beside.pos) && seen.insert(beside.clone()) {
                queue.push(beside);
            }
        }
    }
    seen.into_iter().collect()
}

/// Whether the far end of a saved link joins the network walk: a laser block
/// there when the level can answer, and the link itself when it cannot (a far
/// chunk is unloaded while the player is elsewhere - a parked level resolves
/// only its loaded chunks). The link is the port's own saved data, the member
/// the player paired, so an unreadable site is listed rather than dropped; a
/// readable site that is not a laser is still refused.
fn partner_joins(host: &dyn Host, lasers: Lasers, level: LevelRef, pos: Pos) -> bool {
    match level.block(host, pos) {
        Some(key) => key == lasers.node || key == lasers.connector || key == lasers.advanced,
        None => true,
    }
}

/// The loaded level a dimension id names, if the server has it open: the
/// handle a cross-level read takes. A parked level resolves its blocks and
/// block entities; its containers and its block-entity writes do not.
fn level_for(host: &mut dyn ServerHost, dimension: &str) -> Option<LevelRef> {
    host.levels()
        .list_levels()
        .into_iter()
        .find(|level| level.dimension_id() == dimension)
}

/// The side of the neighbouring block that touches a laser's `face`.
fn touching_side(face: Face) -> Direction {
    Direction::ALL[opposite(face)]
}

/// The container at `pos` reached through `face`, as the engine's side-filtered
/// item handler.
fn container(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: Pos,
    face: Face,
) -> Option<Capability<dyn ResourceHandler<ItemResource>>> {
    level.capability(host, &ITEMS, pos, Some(touching_side(face)))
}

/// Whether the block at `pos` reaches an item container through `face`.
fn has_container(host: &mut dyn ServerHost, level: LevelRef, pos: Pos, face: Face) -> bool {
    container(host, level, pos, face).is_some_and(|handler| handler.size(host) > 0)
}

/// The side a connector points at, from its `facing` state.
fn connector_face(host: &dyn Host, level: LevelRef, pos: Pos) -> Option<Face> {
    level
        .block_property(host, pos, "facing")
        .and_then(|value| face_named(&value))
}

/// The settings keys a connector saves its one link under: three ints, the
/// partner block position (upstream keeps a set of relative positions per
/// block entity; one link is this port's shape), and for an advanced
/// connector the partner's dimension key (upstream's `partnerDimPos`
/// `GlobalPos`).
const LINK_KEYS: [&str; 3] = ["link_x", "link_y", "link_z"];
const LINK_DIM_KEY: &str = "link_dim";

/// A position as the readouts print it: `x,y,z`.
fn pos_line(pos: Pos) -> String {
    format!("{},{},{}", pos[0], pos[1], pos[2])
}

/// A dimension-qualified site as a line: `x,y,z` when it is in `here`, the
/// dimension and the position when it is elsewhere.
fn global_line(here: &str, at: &GlobalPos) -> String {
    if at.dimension == here {
        pos_line(at.pos)
    } else {
        format!("{} {}", at.dimension, pos_line(at.pos))
    }
}

/// The block a connector is linked to, from its saved data: a connector with
/// no block entity (or no complete link in it) reads unlinked. A plain
/// connector saves no dimension, so its link reads as this level's; an
/// advanced connector's saved dimension is its partner's level.
fn link_at(host: &dyn Host, level: LevelRef, pos: Pos) -> Option<GlobalPos> {
    let entity = host.block_entity(level, pos)?;
    let data = entity.data(host)?;
    let mut target = [0; 3];
    for (axis, out) in target.iter_mut().enumerate() {
        match data.get(&LINK_KEYS[axis].into()) {
            Some(Tag::Int(saved)) => *out = *saved,
            _ => return None,
        }
    }
    let dimension = match data.get(&LINK_DIM_KEY.into()) {
        Some(Tag::String(saved)) => saved.to_string_lossy(),
        _ => level.dimension_id().to_string(),
    };
    Some(GlobalPos::new(dimension, target))
}

/// Write (or clear) a connector's link; false when there is no block entity.
/// The connector's saved payload is only this link, so a replace is exact.
/// An advanced connector also saves the partner's dimension key; a plain
/// connector keeps 0.2.17's three ints.
fn write_link(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: Pos,
    target: Option<&GlobalPos>,
) -> bool {
    let Some(entity) = host.block_entity(level, pos) else {
        return false;
    };
    let advanced =
        Lasers::resolve(host).is_some_and(|lasers| is_block(host, lasers.advanced, level, pos));
    let mut data = Compound::new();
    if let Some(target) = target {
        for (axis, value) in target.pos.into_iter().enumerate() {
            data.insert(LINK_KEYS[axis].into(), Tag::Int(value));
        }
        if advanced {
            data.insert(
                LINK_DIM_KEY.into(),
                Tag::String(target.dimension.as_str().into()),
            );
        }
    }
    entity.replace_data(host, data).is_ok()
}

/// A link write owed to a level that was not in place when it was decided
/// (an advanced pair can span levels, and only the level in place may be
/// written): drained at the end of that level's own tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LinkWrite {
    pub dimension: String,
    pub pos: Pos,
    pub target: Option<GlobalPos>,
}

/// The link writes waiting for their level's tick.
pub(crate) type Deferred = Vec<LinkWrite>;

/// Run the deferred link writes whose level is the one now ticking; the
/// others wait for their own level. A write that does not land (the far chunk
/// unloaded, or the far level parked so its block-entity writes are refused at
/// the pin) stays owed and is retried on the next tick of its level, instead of
/// being dropped after one refused attempt.
fn drain_deferred(host: &mut dyn ServerHost, level: LevelRef, deferred: &mut Deferred) {
    let here = level.dimension_id();
    deferred.retain(|write| {
        if write.dimension != here {
            return true;
        }
        !write_link(host, level, write.pos, write.target.as_ref())
    });
}

/// The wrench's pending site per player, with the connector kind read at
/// selection time: a far level is not readable from another level at this pin,
/// so the pairing decision must not re-read the selected block. Upstream keeps
/// the pending site on the wrench stack; the pin hands `right_click_block` that
/// stack read-only, with no write path, so the pending choice lives in the
/// session instead (recorded deviation: it does not survive a relog).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Selected {
    pub at: GlobalPos,
    /// Whether the selected block was an advanced connector when clicked.
    pub advanced: bool,
}

pub(crate) type Pending = std::collections::BTreeMap<u128, Selected>;

/// One wrench right-click on a connector: select it, pair it with the pending
/// one, or remove its link. Returns the line to tell the player; None when the
/// clicked block is not a connector, so the click is left to the game.
pub(crate) fn wrench_click(
    host: &mut dyn ServerHost,
    pos: Pos,
    player: u128,
    pending: &mut Pending,
    deferred: &mut Deferred,
    pairs: &mut crate::runtime::Pairs,
) -> Option<String> {
    let level = acting_level(host)?;
    let lasers = Lasers::resolve(host)?;
    if !is_connector(host, lasers, level, pos) {
        return None;
    }
    let here = level.dimension_id();
    let clicked = GlobalPos::new(here, pos);
    let linked = link_at(host, level, pos);
    let selected = pending.get(&player).cloned();
    let clicked_advanced = is_block(host, lasers.advanced, level, pos);
    // Upstream `LaserWrench.use`: two advanced connectors pair "despite
    // distance" and across levels; every other pair is the ordinary wrench's,
    // one level and within eight blocks. The selected block's kind was read
    // when it was clicked: reading it again from this level is refused at the
    // pin (only the level in place answers), and a plain connector must not
    // gain the advanced by the pair being unreadable.
    let both_advanced = clicked_advanced && selected.as_ref().is_some_and(|site| site.advanced);
    // A first click on an advanced connector announces its own reach; the
    // pairing answer above still needs both ends advanced.
    let reach = if both_advanced || (clicked_advanced && selected.is_none()) {
        LinkReach::Advanced
    } else {
        LinkReach::Wrench
    };
    let (next, action) = link_click(
        selected.map(|site| site.at),
        clicked,
        linked.is_some(),
        reach,
    );
    match next {
        Some(at) => {
            pending.insert(
                player,
                Selected {
                    at,
                    advanced: clicked_advanced,
                },
            );
        }
        None => {
            pending.remove(&player);
        }
    }
    let line = match action {
        LinkAction::Pending { at } => match reach {
            LinkReach::Advanced => format!(
                "LaserIO: selected {}; right-click another advanced connector (no range limit)",
                global_line(here, &at)
            ),
            LinkReach::Wrench => format!(
                "LaserIO: selected {}; right-click another connector within {LINK_RANGE} blocks",
                global_line(here, &at)
            ),
        },
        LinkAction::Cancelled { at } => {
            format!(
                "LaserIO: cleared the selection at {}",
                global_line(here, &at)
            )
        }
        LinkAction::Refused { from, to } => format!(
            "LaserIO: {} is out of reach of {} (max {LINK_RANGE} blocks, one level)",
            global_line(here, &to),
            global_line(here, &from)
        ),
        LinkAction::Paired { from, to } => {
            // The far level is not readable from this one at the pin (only the
            // level in place answers), so the decision uses only this level:
            // same level - the selected block may have been broken or linked
            // meanwhile; another level - write this side now and defer the far
            // side to its own tick.
            if from.dimension == here {
                if link_at(host, level, from.pos).is_some() {
                    "LaserIO: the selected connector is already linked; nothing changed".to_string()
                } else if write_link(host, level, from.pos, Some(&to))
                    && write_link(host, level, to.pos, Some(&from))
                {
                    pairs.add(&from, &to);
                    format!(
                        "LaserIO: linked {} to {}",
                        global_line(here, &from),
                        global_line(here, &to)
                    )
                } else {
                    "LaserIO: no connector block entity to link".to_string()
                }
            } else if write_link(host, level, to.pos, Some(&from)) {
                // The far end is not in place here: this side is written now,
                // the other when its own level ticks.
                pairs.add(&from, &to);
                deferred.push(LinkWrite {
                    dimension: from.dimension.clone(),
                    pos: from.pos,
                    target: Some(to.clone()),
                });
                format!(
                    "LaserIO: linked {} to {}; the far side is written on its level's next tick",
                    global_line(here, &from),
                    global_line(here, &to)
                )
            } else {
                "LaserIO: no connector block entity to link".to_string()
            }
        }
        LinkAction::Unlinked { at } => {
            // Upstream's removeConnection clears both sides; only a partner
            // that still points back is cleared, so a stale save cannot cut
            // somebody else's link.
            if let Some(partner) = link_at(host, level, at.pos)
                && let Some(partner_level) = level_for(host, &partner.dimension)
                && link_at(host, partner_level, partner.pos).as_ref() == Some(&at)
            {
                if partner.dimension == here {
                    write_link(host, level, partner.pos, None);
                } else {
                    deferred.push(LinkWrite {
                        dimension: partner.dimension.clone(),
                        pos: partner.pos,
                        target: None,
                    });
                }
            }
            write_link(host, level, at.pos, None);
            pairs.remove(&at);
            format!("LaserIO: removed the link at {}", global_line(here, &at))
        }
    };
    Some(line)
}

/// `/laserio beam <pos>`: one block's client-half readout - its beam (or
/// none), the pending selection's rim and the flow particle's site, as the
/// client would draw them.
pub(crate) fn beam_command(
    host: &mut dyn ServerHost,
    command: &CommandInvocation,
    pairs: &crate::runtime::Pairs,
    holding_wrench: bool,
    pending: &Pending,
) {
    let Some(pos) = command_pos(command) else {
        feedback(host, "Usage: /laserio beam <x> <y> <z>");
        return;
    };
    let here = host.dimension().to_string();
    let at = GlobalPos::new(here.as_str(), pos);
    let partner = pairs.partner_of(&at).cloned();
    let player = host.players().acting_player();
    let selected = player
        .and_then(|player| pending.get(&player.uuid()))
        .map(|site| &site.at);
    let player_pos = player
        .and_then(|player| player.entity().block_position(host))
        .unwrap_or(pos);
    let levels = host.levels().list_levels();
    let here_level = levels
        .into_iter()
        .find(|level| level.dimension_id() == here);
    let game_time = here_level
        .and_then(|level| level.game_time(host))
        .map_or(0, |time| time.max(0) as u64);
    let line = crate::runtime::beam_readout(
        &at,
        partner.as_ref(),
        &here,
        holding_wrench,
        selected,
        player_pos,
        game_time,
    );
    feedback(host, &format!("Laser Beam at {}: {line}", pos_line(pos)));
}

/// The inventories a network can insert into, and which cards each serves: a node's
/// INSERT cards (serving their own channel) and a connector's `facing` side (a relay,
/// serving every channel), when that side reaches a container.
fn destinations(
    host: &mut dyn ServerHost,
    lasers: Lasers,
    level: LevelRef,
    network: &[Pos],
) -> Vec<Destination> {
    let mut destinations = Vec::new();
    for &laser in network {
        let mut faces: Vec<(Face, Service, Option<usize>)> = Vec::new();
        if is_connector(host, lasers, level, laser) {
            if let Some(face) = connector_face(host, level, laser) {
                faces.push((face, Service::AnyChannel, None));
            }
        } else {
            for (face, list) in cards_at(host, level, laser).sides() {
                for (index, card) in list.iter().enumerate() {
                    if card.mode() == TransferMode::Insert {
                        faces.push((face, Service::Channel(card.channel()), Some(index)));
                    }
                }
            }
        }
        for (face, service, card) in faces {
            if has_container(host, level, step(laser, face), opposite(face)) {
                destinations.push(Destination {
                    at: Endpoint { laser, face },
                    service,
                    card,
                });
            }
        }
    }
    destinations
}

/// Whether `item` is in the world's merged item tag `tag`; an unknown or
/// unparseable tag answers false, as the tag read does for unknown tags.
fn item_in_tag(host: &dyn Host, item: ItemKey, tag: &str) -> bool {
    let Ok(tag) = Identifier::parse(tag) else {
        return false;
    };
    let Some(key) = host.tags().key(&tag) else {
        return false;
    };
    host.tags().is_in_tag(item, key).unwrap_or(false)
}

/// Whether `filter` accepts one concrete stack: the glue resolves the facts
/// the pure rule needs — tag membership for a tag filter, and own-patch
/// component presence for an NBT filter (`ItemResource::component` answers
/// the stack's own value of that component) — then asks the stack predicate.
/// Used for both sides of a move: upstream judges an extract scan and an
/// inserter's acceptance by the same predicate.
fn stack_accepted(host: &dyn Host, resource: &ItemResource, filter: &SideFilter) -> bool {
    if !filter.has_rule() {
        return true;
    }
    let id = resource.as_stack().item().id(host);
    let matched = filter.rules().iter().any(|rule| {
        let in_tag = match rule {
            ItemFilter::Tag(tag) => item_in_tag(host, resource.item(), tag),
            _ => false,
        };
        let has_component = match rule {
            ItemFilter::Nbt(component_id) => ComponentId::new(component_id)
                .is_some_and(|component| resource.component(&component).is_some()),
            _ => false,
        };
        rule.accepts_stack(&id, in_tag, has_component)
    });
    filter.accepts_match(matched)
}

/// The first slot the source side offers that holds something the extract
/// card's filter accepts: one item type per operation, as upstream's
/// `sendItems` takes the first valid stack (a stack the filter refuses does
/// not stop the scan, and an empty earlier slot must not hide the items
/// behind it).
fn first_item(
    host: &mut dyn ServerHost,
    source: &Capability<dyn ResourceHandler<ItemResource>>,
    filter: &SideFilter,
) -> Option<(usize, ItemResource)> {
    let size = source.size(host);
    for slot in 0..size {
        let Some(resource) = source.resource(host, slot) else {
            continue;
        };
        if stack_accepted(&*host, &resource, filter) {
            return Some((slot, resource));
        }
    }
    None
}

/// How much of `item` (by id) in `handler` already sits in its slots: the
/// inserter-side count cap's `alreadyInInv`, read slot by slot through the
/// handler's amounts.
fn already_holding(
    host: &mut dyn ServerHost,
    handler: &Capability<dyn ResourceHandler<ItemResource>>,
    item_id: &str,
) -> u32 {
    let mut already = 0u32;
    for slot in 0..handler.size(host) {
        let Some(held) = handler.resource(host, slot) else {
            continue;
        };
        if held.as_stack().item().id(&*host) == item_id {
            already = already.saturating_add(handler.amount(host, slot));
        }
    }
    already
}

/// Whether a sensor card on `face` of the node at `laser` currently matches:
/// upstream's `senseItems` needs a filter (a sensor with none never matches,
/// and answers `None` here so it does not consume the side's overclocker
/// budget) and judges each filter entry against the sensed inventory. OR mode
/// matches any entry; and-mode (`BaseCard.getAnd`, `LaserNodeBE.java:703,720-801`)
/// requires every entry. With a count entry or a `/laserio countfilter`
/// threshold, the sensed amounts of the stacks that rule accepts are summed
/// and matched by [`CountFilter::matches`] (upstream's `FilterCount` branch);
/// without one, the rule needs any accepted stack present. The allow/deny mode
/// then inverts the whole-list answer.
fn sensor_matches(
    host: &mut dyn ServerHost,
    level: LevelRef,
    laser: Pos,
    face: Face,
    settings: &CardSettings,
) -> Option<bool> {
    let filter = settings.filter().clone();
    if !filter.has_rule() {
        return None;
    }
    let count = settings.count();
    let Some(source) = container(host, level, step(laser, face), opposite(face)) else {
        return Some(false);
    };
    let rules = filter.rules().to_vec();
    let mut present = vec![false; rules.len()];
    let mut have = vec![0u32; rules.len()];
    for slot in 0..source.size(host) {
        let Some(resource) = source.resource(host, slot) else {
            continue;
        };
        let id = resource.as_stack().item().id(&*host);
        for (index, rule) in rules.iter().enumerate() {
            let in_tag = match rule {
                ItemFilter::Tag(tag) => item_in_tag(&*host, resource.item(), tag),
                _ => false,
            };
            let has_component = match rule {
                ItemFilter::Nbt(component_id) => ComponentId::new(component_id)
                    .is_some_and(|component| resource.component(&component).is_some()),
                _ => false,
            };
            if rule.accepts_stack(&id, in_tag, has_component) {
                present[index] = true;
                have[index] = have[index].saturating_add(source.amount(host, slot));
            }
        }
    }
    let mut index = 0usize;
    let accepted = filter.sensor_accepts(|rule| {
        let matched = match sensor_threshold(count, rule) {
            None => present[index],
            Some(threshold) => threshold.matches(have[index]),
        };
        index += 1;
        matched
    });
    Some(accepted)
}

/// The external redstone strength an rs-input card on `face` of the node at
/// `laser` reads this tick: upstream's input read is
/// `level.getSignal(pos.relative(direction), direction)` with direction the
/// card's side, which the pin's `LevelRef::signal` mirrors exactly (its own
/// neighbour-signal scan queries each neighbour with that same direction).
/// A level that is not in place answers 0. The read includes other mods'
/// (and this network's mirrored rsout) emission, as vanilla's does.
fn input_at(host: &dyn Host, level: LevelRef, laser: Pos, face: Face) -> i32 {
    level
        .signal(host, step(laser, face), Direction::ALL[face])
        .unwrap_or(0)
        .clamp(0, 15)
}

/// The redstone strength of every channel in one network: each sensor card
/// publishes `sensor_strength(matched)` on its channel and each rs-input
/// card folds in the external strength on its side, and a channel's
/// strength is the strongest of its publishers (upstream's per-network
/// redstone map: sensors and input cards feed it, outputs and gates read it).
/// Sensors obey the side's node-overclocker limit, as `sense()` does upstream.
fn network_strengths(
    host: &mut dyn ServerHost,
    lasers: Lasers,
    level: LevelRef,
    network: &[Pos],
) -> [i32; 16] {
    let mut strengths = [0; 16];
    for &laser in network {
        if !is_block(&*host, lasers.node, level, laser) {
            continue;
        }
        let cards = cards_at(&*host, level, laser);
        let settings = settings_at(&*host, level, laser, &cards);
        let node_overclocks = node_overclocks_at(&*host, level, laser);
        for (face, node_overclock) in node_overclocks.iter().enumerate() {
            let mut sensed = 0usize;
            for (index, card) in cards.list(face).iter().enumerate() {
                let own = settings[face].get(index).cloned().unwrap_or_default();
                match card.mode() {
                    TransferMode::Sensor => {
                        if sensed >= cards.operating(face, *node_overclock) {
                            continue;
                        }
                        if let Some(matched) = sensor_matches(host, level, laser, face, &own) {
                            fold_channel(&mut strengths, card.channel(), sensor_strength(matched));
                            sensed += 1;
                        }
                    }
                    TransferMode::RsIn => fold_channel(
                        &mut strengths,
                        card.channel(),
                        input_at(&*host, level, laser, face),
                    ),
                    _ => {}
                }
            }
        }
    }
    strengths
}

/// Publish one network's rsout strengths into the signal mirror, waking the
/// neighbours of every face whose strength changed (so a lamp beside it
/// re-reads `block_signal` now, not at the next block update). A face that
/// changed into or out of strong also wakes the block it touches, so that
/// block re-reads its strong neighbour and re-emits beyond itself
/// (modularrouters' detector publish does the same).
fn publish_rsout(
    host: &mut dyn ServerHost,
    lasers: Lasers,
    level: LevelRef,
    network: &[Pos],
    strengths: &[i32; 16],
    signals: &Signals,
) {
    let dimension = level.dimension_id();
    let mut changed: Vec<Pos> = Vec::new();
    let mut strong_beyond: Vec<Pos> = Vec::new();
    {
        let mut mirror = signals
            .lock()
            .expect("the signal mirror lock is held for one publish");
        for &laser in network {
            if !is_block(&*host, lasers.node, level, laser) {
                continue;
            }
            let cards = cards_at(&*host, level, laser);
            // Two output cards on one face publish one answer: the strongest
            // channel value, strong if either card is.
            for face in 0..FACE_COUNT {
                let mut value: Option<(i32, bool)> = None;
                for card in cards.list(face) {
                    if card.mode() != TransferMode::RsOut {
                        continue;
                    }
                    let next = (strengths[usize::from(card.channel())], card.rs_strong());
                    value = Some(match value {
                        None => next,
                        Some((strength, strong)) => (strength.max(next.0), strong || next.1),
                    });
                }
                let Some(value) = value else {
                    continue;
                };
                let previous = mirror.insert((dimension, laser, face), value);
                if previous != Some(value) {
                    changed.push(laser);
                    if value.1 || previous.is_some_and(|(_, was_strong)| was_strong) {
                        strong_beyond.push(step(laser, face));
                    }
                }
            }
        }
    }
    for pos in changed {
        if let Some(state) = level.block_state(&*host, pos) {
            // `BlockPart::block_signal`'s contract: when the answer changes,
            // tell the neighbours to read it again.
            let _ = level.update_neighbors(host, pos, state, NeighbourUpdate::Neighbours);
        }
    }
    for pos in strong_beyond {
        if let Some(state) = level.block_state(&*host, pos) {
            let _ = level.update_neighbors(host, pos, state, NeighbourUpdate::Neighbours);
        }
    }
}

/// What one pass needs to know that is the same for every card of a network.
#[derive(Clone, Copy)]
struct Pass<'a> {
    lasers: Lasers,
    level: LevelRef,
    network: &'a [Pos],
}

/// Run one extract card of `pass.network` for this tick: move up to its amount
/// into the network's inventories, and nothing at all when there is no
/// destination (upstream extracts only what an inserter accepts). Answers how
/// much moved (the side's node-overclocker budget counts only a card that
/// moved, as upstream's `sendItems` success does).
///
/// What a destination refuses is put back into the source in the same
/// transaction, so a full target cannot lose an item. A move that cannot be put
/// back at all (an extraction-only source, a destination whose capacity lied)
/// returns `Err(())`, and the caller aborts the transaction: the whole
/// network's moves then roll back rather than any item being lost.
fn run_card(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    pass: Pass<'_>,
    laser: Pos,
    face: Face,
    card: Card,
    settings: &CardSettings,
) -> Result<u32, ()> {
    let Pass { lasers, level, .. } = pass;
    let from = step(laser, face);
    let from_face = opposite(face);
    let Some(source) = container(host, level, from, from_face) else {
        return Ok(0);
    };
    let filter = settings.filter().clone();
    let Some((slot, resource)) = first_item(host, &source, &filter) else {
        return Ok(0);
    };
    let item_id = resource.as_stack().item().id(&*host);
    // The readout and the move agree on the destination set: the same
    // destinations, in the same order, the source never among them, and only the
    // ones that serve this card's channel.
    let all = destinations(host, lasers, level, pass.network);
    let order = destination_order(&all, Endpoint { laser, face }, card.channel());
    if order.is_empty() {
        return Ok(0);
    }
    let mut settled = true;
    // The overclocker ceiling caps what one operation may move (upstream's
    // `PacketUpdateCard` clamp of the card's extract amount).
    let mut budget = extract_amount(card.amount(), settings.overclocks());
    // The extract-side count rule (upstream `LaserNodeBE.sendItems`): a count
    // entry keeps its amount in the source, so this operation removes only
    // what the source holds above it. The source is counted by item id (the
    // standing count-cap deviation), not by the NBT-aware stack key.
    if let Some(filter_count) = filter.count_amt(&item_id) {
        let held = already_holding(host, &source, &item_id);
        budget = keep_at_count(filter_count, held, budget);
        if budget == 0 {
            return Ok(0);
        }
    }
    let spent = spend_budget(budget, &order, |index, remaining| {
        let destination = all[index];
        let to_pos = step(destination.at.laser, destination.at.face);
        let Some(target) = container(host, level, to_pos, opposite(destination.at.face)) else {
            return 0;
        };
        // An insert card judges the stack by its own filter (upstream's
        // inserter acceptance is the same predicate as the extract scan),
        // and a count cap on that card stops the insertion at the cap:
        // only what is still missing up to `filterCount` may go in, counted
        // against what the destination already holds of this item. A
        // connector carries no card, so neither rule applies to its relay.
        let mut want = remaining;
        if let Some(card_index) = destination.card {
            let dest_cards = cards_at(host, level, destination.at.laser);
            let dest_all = settings_at(host, level, destination.at.laser, &dest_cards);
            let dest_settings = dest_all[destination.at.face]
                .get(card_index)
                .cloned()
                .unwrap_or_default();
            let dest_filter = dest_settings.filter().clone();
            if dest_filter.has_rule() && !stack_accepted(&*host, &resource, &dest_filter) {
                return 0;
            }
            // Upstream's count filter is the other cap source
            // (`getFilterAmt`): the amount of the matching count entry, read
            // when the card carries no explicit `/laserio cap`.
            let cap = dest_settings
                .cap()
                .or_else(|| dest_filter.count_amt(&item_id));
            if let Some(cap) = cap {
                let already = already_holding(host, &target, &item_id);
                want = capped_insert(cap, already, remaining);
                if want == 0 {
                    return 0;
                }
            }
        }
        let took = source.extract(host, tx, slot, &resource, want);
        if took == 0 {
            return 0;
        }
        let put = target.insert_any(host, tx, &resource, took);
        if put < took {
            // Give the refused part back: the slot it came from has room for it
            // again, and the whole move is inside one transaction.
            let missing = took - put;
            let restored = source.insert_any(host, tx, &resource, missing);
            if restored < missing {
                // The source cannot take it back. Abort the network's transaction
                // so nothing of this tick moved, instead of losing the remainder.
                settled = false;
                return 0;
            }
        }
        put
    });
    if settled { Ok(spent) } else { Err(()) }
}

/// Run one stock card of `pass.network` for this tick: keep the inventory on
/// its side at its stock level by pulling only what is missing from the
/// network's insert-side inventories on its channel (upstream's stocker:
/// `findItemStackForStocker` prunes items already at their count and takes
/// `min(level - already, extractAmt)` per operation, simulated from
/// channel-matched inserters). The source keeps the rest, because only the
/// wanted amount is ever extracted, and what the stocked inventory refuses
/// is put back into the source in the same transaction, as in [`run_card`].
///
/// Upstream requires a filter on the stock card (`stockItems` returns
/// false with none) and pulls only stacks that filter accepts; an insert
/// card source likewise judges the stack by its own filter. A stock card
/// from its own `/laserio stock` level or, when none was set, from the count
/// entry matching the stocked item (`LaserNodeBE.java:1372`); a card with
/// neither, or no filter, does nothing. Removing an excess above the level
/// (upstream's regulate flag) is not ported in this slice.
fn run_stock_card(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    pass: Pass<'_>,
    laser: Pos,
    face: Face,
    card: Card,
    settings: &CardSettings,
) -> Result<u32, ()> {
    let Pass { lasers, level, .. } = pass;
    let filter = settings.filter().clone();
    if !filter.has_rule() {
        return Ok(0);
    }
    // Upstream's stocker refuses deny mode outright
    // (`LaserNodeBE.java:1456`: `filter.isEmpty() || !stockerCardCache.isAllowList`):
    // keeping a level is an allow-list operation.
    if filter.mode() == FilterMode::Deny {
        return Ok(0);
    }
    let to_pos = step(laser, face);
    let Some(target) = container(host, level, to_pos, opposite(face)) else {
        return Ok(0);
    };
    let all = destinations(host, lasers, level, pass.network);
    let order = destination_order(&all, Endpoint { laser, face }, card.channel());
    let mut moved = 0u32;
    let mut remaining = extract_amount(card.amount(), settings.overclocks());
    for &index in &order {
        if remaining == 0 {
            break;
        }
        let source_endpoint = all[index];
        let from_pos = step(source_endpoint.at.laser, source_endpoint.at.face);
        let Some(source) = container(host, level, from_pos, opposite(source_endpoint.at.face))
        else {
            continue;
        };
        let Some((slot, resource)) = first_item(host, &source, &filter) else {
            continue;
        };
        if let Some(card_index) = source_endpoint.card {
            let source_cards = cards_at(host, level, source_endpoint.at.laser);
            let source_all = settings_at(host, level, source_endpoint.at.laser, &source_cards);
            let source_filter = source_all[source_endpoint.at.face]
                .get(card_index)
                .map(|own| own.filter().clone())
                .unwrap_or_default();
            if source_filter.has_rule() && !stack_accepted(&*host, &resource, &source_filter) {
                continue;
            }
        }
        let item_id = resource.as_stack().item().id(&*host);
        let Some(level_to_keep) = stock_level(settings.stock(), &filter, &item_id) else {
            continue;
        };
        let already = already_holding(host, &target, &item_id);
        let want = stock_want(level_to_keep, already, remaining);
        if want == 0 {
            // At or above the level: no source needs asking.
            continue;
        }
        let took = source.extract(host, tx, slot, &resource, want);
        if took == 0 {
            continue;
        }
        let put = target.insert_any(host, tx, &resource, took);
        if put < took {
            let missing = took - put;
            let restored = source.insert_any(host, tx, &resource, missing);
            if restored < missing {
                return Err(());
            }
        }
        remaining -= put;
        moved += put;
    }
    Ok(moved)
}

/// Run every queued node's network at the end of the level's tick: each extract
/// card whose 20-tick operation falls on this tick moves its items, once per
/// network, in one transaction. Link writes owed to this level from a decision
/// made in another one run first.
pub(crate) fn run_pass(
    host: &mut dyn ServerHost,
    level: LevelRef,
    queued: BTreeSet<Pos>,
    signals: &Signals,
    deferred: &mut Deferred,
) {
    drain_deferred(host, level, deferred);
    if queued.is_empty() {
        return;
    }
    let Some(lasers) = Lasers::resolve(host) else {
        return;
    };
    // The cadence is the level's own game time, as 0.1.0 read it.
    let Some(game_time) = level.game_time(host) else {
        return;
    };
    let game_time = game_time.max(0) as u64;
    let here = level.dimension_id();
    let mut done: BTreeSet<GlobalPos> = BTreeSet::new();
    for start in queued {
        if done.contains(&GlobalPos::new(here, start)) || !is_block(host, lasers.node, level, start)
        {
            continue;
        }
        let members = network_of(host, lasers, level, start);
        done.extend(members.iter().cloned());
        // Only this level's members can be moved through: a container in a
        // level the server is not ticking has no capability
        // (blocked(level.capability refuses a level not in place)). A far
        // member is still read, so the link is known to be alive.
        let network: Vec<Pos> = members
            .iter()
            .filter(|member| member.dimension == here)
            .map(|member| member.pos)
            .collect();
        let pass = Pass {
            lasers,
            level,
            network: &network,
        };
        // Sensors publish this network's channel strengths before any card
        // runs (upstream senses before it extracts), rsout faces mirror
        // theirs, and gated cards read the same strengths.
        let strengths = network_strengths(host, lasers, level, &network);
        publish_rsout(host, lasers, level, &network, &strengths, signals);
        // One transaction per network per tick: the cards of one network move
        // together, and a refused move never leaves an item in flight. A card whose
        // extraction cannot be undone aborts the transaction, so the whole network
        // retries next tick instead of losing an item.
        let _ = host.transaction(|host, tx| {
            for &laser in &network {
                if !is_block(host, lasers.node, level, laser) {
                    continue;
                }
                let node_overclocks = node_overclocks_at(host, level, laser);
                let cards = cards_at(host, level, laser);
                let settings = settings_at(host, level, laser, &cards);
                for (face, node_overclock) in node_overclocks.iter().enumerate() {
                    let mut handled = 0u32;
                    for (index, card) in cards.list(face).iter().enumerate() {
                        let own = settings[face].get(index).cloned().unwrap_or_default();
                        // The cadence is the card's own: its overclockers
                        // shorten it (upstream's card speed floor) and its
                        // phase spreads it over the period.
                        let delay = operation_delay(own.overclocks());
                        if !is_operation_tick(game_time, phase_of(laser, face, delay), delay) {
                            continue;
                        }
                        // Sensors, rsout and rsin cards move no items (upstream's
                        // extract() skips sensors; outputs and inputs were folded
                        // into the channel strengths above).
                        let moving = !matches!(
                            card.mode(),
                            TransferMode::Insert
                                | TransferMode::Sensor
                                | TransferMode::RsOut
                                | TransferMode::RsIn
                        );
                        // A gated card runs only when its channel strength
                        // enables it (upstream's setEnabled, on its own channel).
                        let enabled =
                            rs_enabled(card.rs_gate(), strengths[usize::from(card.channel())]);
                        if !moving || !enabled {
                            continue;
                        }
                        // Only `node overclocker + 1` cards of one side may
                        // operate per tick, and only a card that moved counts
                        // (upstream's countCardsHandled).
                        if handled > u32::from(*node_overclock) {
                            continue;
                        }
                        let moved = match card.mode() {
                            TransferMode::Extract => {
                                run_card(host, tx, pass, laser, face, *card, &own)
                            }
                            TransferMode::Stock => {
                                run_stock_card(host, tx, pass, laser, face, *card, &own)
                            }
                            TransferMode::Insert
                            | TransferMode::Sensor
                            | TransferMode::RsOut
                            | TransferMode::RsIn => Ok(0),
                        };
                        match moved {
                            Ok(0) => {}
                            Ok(_) => handled += 1,
                            Err(()) => return Err(()),
                        }
                    }
                }
            }
            Ok::<(), ()>(())
        });
    }
}

/// The face a clicked normal names, if it names one.
fn face_of_normal(normal: [i32; 3]) -> Option<Face> {
    (0..FACE_COUNT).find(|&face| face_normal(face) == normal)
}

/// What a right click with an item card did.
pub(crate) enum Placement {
    /// The click was not this mod's business.
    NotMine,
    /// The card went onto `face`.
    Placed { face: Face },
    /// The node's `face` already holds a card; the (unported) screen would open.
    Taken { face: Face },
}

/// Put a fresh card on one side of the node at `pos`, beside the cards it
/// already holds (upstream's nine slots; the click fills the next free one).
/// Answers `None` when the block is not a node or the write was refused, and
/// `Some(false)` when the side is full.
fn put_card(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: Pos,
    face: Face,
    card: Card,
) -> Option<bool> {
    if !is_block(host, Lasers::resolve(host)?.node, level, pos) {
        return None;
    }
    let current = cards_at(host, level, pos);
    if current.list(face).len() >= MAX_CARDS_PER_SIDE {
        return Some(false);
    }
    set_cards(host, level, pos, current.push(face, card)).then_some(true)
}

/// Whether a right-click may install a card at the clicked block: a spectator may
/// not (the hook still fires for them at this pin), and neither may a player the
/// game refuses to use the held item at that position (adventure without a matching
/// `can_place_on`).
fn may_install(spectator: bool, may_use: Option<bool>) -> bool {
    !spectator && may_use != Some(false)
}

/// The `BlockFace` a click normal names, for the host's own use check.
fn block_face(normal: [i32; 3]) -> Option<BlockFace> {
    Some(match normal {
        [0, -1, 0] => BlockFace::Down,
        [0, 1, 0] => BlockFace::Up,
        [0, 0, -1] => BlockFace::North,
        [0, 0, 1] => BlockFace::South,
        [-1, 0, 0] => BlockFace::West,
        [1, 0, 0] => BlockFace::East,
        _ => return None,
    })
}

/// Right-clicking a node with an item card places it on the clicked side, as
/// upstream's `LaserNode.useWithoutItem` does; the item is consumed outside
/// creative. A side that already carries a card is left for the (unported) menu.
pub(crate) fn place_card_from_item(
    host: &mut dyn ServerHost,
    pos: Pos,
    normal: [i32; 3],
    held: &mod_api::ItemStack,
    player: u128,
    hand: Hand,
) -> Placement {
    let Some(face) = face_of_normal(normal) else {
        return Placement::NotMine;
    };
    let Some(card) = crate::runtime::card_from_item(&held.item().id(host)) else {
        return Placement::NotMine;
    };
    // A spectator's click is still delivered to this hook at this pin; installing a
    // card for them would be a write no game mode allows.
    let Some(player_ref) = host.player(player) else {
        return Placement::NotMine;
    };
    let spectator = player_ref.is_spectator(&*host) == Some(true);
    let may_use =
        block_face(normal).and_then(|face| player_ref.may_use_item_at(&*host, pos, face, held));
    if !may_install(spectator, may_use) {
        return Placement::NotMine;
    }
    let Some(level) = acting_level(host) else {
        return Placement::NotMine;
    };
    match put_card(host, level, pos, face, card) {
        None => Placement::NotMine,
        Some(false) => Placement::Taken { face },
        Some(true) => {
            // `ItemPlace::extract` on a creative player's hand gives without
            // losing any, which is the rule this replaces (`game_mode != 1`).
            let resource = ItemResource::of(held);
            let place = ItemPlace::PlayerHand { player, hand };
            let _ = host.transaction(|host, tx| Ok::<_, ()>(place.extract(host, tx, &resource, 1)));
            Placement::Placed { face }
        }
    }
}

/// Right-clicking a node with a node overclocker installs one on the clicked
/// side: upstream keeps the stack in the side's ninth handler slot
/// (`LaserNodeContainer.SLOTS = 25`, `CARDSLOTS = 9`,
/// `LaserNodeItemHandler.getSlotLimit(9) = 8`) and `LaserNodeBE.updateOverclockers`
/// counts it, letting `n + 1` cards operate per tick. This port has no item
/// slots, so the click is the install path (recorded deviation); the item is
/// consumed outside creative, as the card's placement is.
pub(crate) fn install_node_overclocker_from_item(
    host: &mut dyn ServerHost,
    pos: Pos,
    normal: [i32; 3],
    held: &mod_api::ItemStack,
    player: u128,
    hand: Hand,
) -> Placement {
    let Some(face) = face_of_normal(normal) else {
        return Placement::NotMine;
    };
    if held.item().id(host) != OVERCLOCKER_NODE {
        return Placement::NotMine;
    }
    let Some(lasers) = Lasers::resolve(host) else {
        return Placement::NotMine;
    };
    let Some(level) = acting_level(host) else {
        return Placement::NotMine;
    };
    if !is_block(host, lasers.node, level, pos) {
        return Placement::NotMine;
    }
    // A spectator's click is still delivered to this hook at this pin; installing
    // an overclocker for them would be a write no game mode allows.
    let Some(player_ref) = host.player(player) else {
        return Placement::NotMine;
    };
    let spectator = player_ref.is_spectator(&*host) == Some(true);
    let may_use =
        block_face(normal).and_then(|face| player_ref.may_use_item_at(&*host, pos, face, held));
    if !may_install(spectator, may_use) {
        return Placement::NotMine;
    }
    let mut data = NodeData::read(host, level, pos);
    if data.node_overclocks[face] >= MAX_NODE_OVERCLOCKERS {
        return Placement::Taken { face };
    }
    data.node_overclocks[face] =
        install_overclocker(data.node_overclocks[face], MAX_NODE_OVERCLOCKERS);
    if !data.write(host, level, pos) {
        return Placement::NotMine;
    }
    // `ItemPlace::extract` on a creative player's hand gives without losing any,
    // which is the rule this replaces (`game_mode != 1`).
    let resource = ItemResource::of(held);
    let place = ItemPlace::PlayerHand { player, hand };
    let _ = host.transaction(|host, tx| Ok::<_, ()>(place.extract(host, tx, &resource, 1)));
    Placement::Placed { face }
}

/// One card's place on a node: the side and its index in that side's list
/// (upstream addresses a card by its slot in the side's handler).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CardSlot {
    pub face: Face,
    pub index: usize,
}
/// Replace the card at `slot` with an edited copy; false when the block is not
/// a node, the side has no card there, or the write was refused.
fn edit_card(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: Pos,
    slot: CardSlot,
    edit: impl FnOnce(Card) -> Card,
) -> bool {
    let Some(lasers) = Lasers::resolve(host) else {
        return false;
    };
    if !is_block(host, lasers.node, level, pos) {
        return false;
    }
    let current = cards_at(host, level, pos);
    let Some(card) = current.at(slot.face, slot.index) else {
        return false;
    };
    set_cards(
        host,
        level,
        pos,
        current.replace_at(slot.face, slot.index, edit(card)),
    )
}

/// The index a card-editing command names: the optional `index` argument,
/// defaulting to the side's first card (upstream edits one card slot at a
/// time). A negative or huge index names no card, so the edit is refused.
fn command_index(command: &CommandInvocation) -> usize {
    usize::try_from(command_integer(command, "index").unwrap_or(0)).unwrap_or(usize::MAX)
}

/// The cards a node holds, as `west extract channel 0, 1 item every 20 ticks`
/// or `none`; a side holding several cards prints each, the second and later
/// marked with their index.
fn card_list(cards: &Cards) -> String {
    if cards.is_empty() {
        return "none".to_string();
    }
    let mut names: Vec<String> = Vec::new();
    for (face, list) in cards.sides() {
        for (index, card) in list.iter().enumerate() {
            let suffix = if index > 0 {
                format!(" (card {index})")
            } else {
                String::new()
            };
            names.push(format!(
                "{} {} channel {}{suffix}",
                FACE_NAMES[face],
                card.mode().name(),
                card.channel()
            ));
        }
    }
    names.join("; ")
}

/// The inventories a network reaches, as `2,100,0 east` for a connector's relay or
/// `2,100,0 east channel 3` for a node's insert card.
fn target_list(destinations: &[Destination]) -> String {
    let names: Vec<String> = destinations
        .iter()
        .map(|destination| {
            let endpoint = destination.at;
            let mut name = format!(
                "{},{},{} {}",
                endpoint.laser[0], endpoint.laser[1], endpoint.laser[2], FACE_NAMES[endpoint.face]
            );
            if let Some(channel) = destination.service.channel() {
                name.push_str(&format!(" channel {channel}"));
            }
            name
        })
        .collect();
    if names.is_empty() {
        "none".to_string()
    } else {
        names.join("; ")
    }
}

/// `/laserio info <pos>`: the cards, the network members, the targets and each
/// card's amount and cadence.
pub(crate) fn info(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let Some(pos) = command_pos(command) else {
        feedback(host, "Usage: /laserio info <x> <y> <z>");
        return;
    };
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to read.");
        return;
    };
    let Some(lasers) = Lasers::resolve(host) else {
        return;
    };
    let here = level.dimension_id();
    let connector = is_connector(host, lasers, level, pos);
    if !connector && !is_block(host, lasers.node, level, pos) {
        feedback(host, "LaserIO: no laser node or connector there.");
        return;
    }
    let advanced = is_block(host, lasers.advanced, level, pos);
    let cards = if connector {
        Cards::new()
    } else {
        cards_at(host, level, pos)
    };
    if connector {
        let facing = connector_face(host, level, pos)
            .map(|face| FACE_NAMES[face])
            .unwrap_or("none");
        let link = link_line(link_at(host, level, pos).as_ref(), here);
        let name = if advanced {
            "Advanced Laser Connector"
        } else {
            "Laser Connector"
        };
        feedback(
            host,
            &format!(
                "{name} at {},{},{}: facing {facing}; {link}",
                pos[0], pos[1], pos[2]
            ),
        );
    } else {
        feedback(
            host,
            &format!(
                "Laser Node at {},{},{}: cards {}",
                pos[0],
                pos[1],
                pos[2],
                card_list(&cards)
            ),
        );
    }
    let members = network_of(host, lasers, level, pos);
    // The transfer network is this level's members: a far level's containers
    // answer no capability from here (blocked(level.capability refuses a level
    // not in place)), but its blocks are still read for the member list.
    let network: Vec<Pos> = members
        .iter()
        .filter(|member| member.dimension == here)
        .map(|member| member.pos)
        .collect();
    let member_names: Vec<String> = members
        .iter()
        .map(|member| {
            let at = format!("{}, {}, {}", member.pos[0], member.pos[1], member.pos[2]);
            if member.dimension == here {
                at
            } else {
                format!("{} {at}", member.dimension)
            }
        })
        .collect();
    feedback(
        host,
        &format!(
            "Laser Node at {},{},{}: network {}",
            pos[0],
            pos[1],
            pos[2],
            if member_names.is_empty() {
                "none".to_string()
            } else {
                member_names.join(" ")
            }
        ),
    );
    let targets = target_list(&destinations(host, lasers, level, &network));
    feedback(
        host,
        &format!(
            "Laser Node at {},{},{}: targets {targets}",
            pos[0], pos[1], pos[2]
        ),
    );
    let settings = settings_at(host, level, pos, &cards);
    let node_overclocks = node_overclocks_at(host, level, pos);
    let strengths = network_strengths(host, lasers, level, &network);
    for (face, node_overclock) in node_overclocks.iter().enumerate() {
        let list = cards.list(face);
        if list.is_empty() {
            continue;
        }
        for (index, card) in list.iter().enumerate() {
            let own = settings[face].get(index).cloned().unwrap_or_default();
            let suffix = if index > 0 {
                format!(" (card {index})")
            } else {
                String::new()
            };
            let delay = operation_delay(own.overclocks());
            let overclockers = if own.overclocks() > 0 {
                format!(" ({} overclocker(s))", own.overclocks())
            } else {
                String::new()
            };
            feedback(
                host,
                &format!(
                    "Laser Node at {},{},{}: {} {} channel {}, {} item(s) every {} ticks{}{}",
                    pos[0],
                    pos[1],
                    pos[2],
                    FACE_NAMES[face],
                    card.mode().name(),
                    card.channel(),
                    extract_amount(card.amount(), own.overclocks()),
                    delay,
                    overclockers,
                    suffix
                ),
            );
            match card.rs_gate() {
                1 => feedback(
                    host,
                    &format!(
                        "Laser Node at {},{},{}: {} gate low",
                        pos[0], pos[1], pos[2], FACE_NAMES[face]
                    ),
                ),
                2 => feedback(
                    host,
                    &format!(
                        "Laser Node at {},{},{}: {} gate high",
                        pos[0], pos[1], pos[2], FACE_NAMES[face]
                    ),
                ),
                _ => {}
            }
            if card.mode() == TransferMode::Sensor {
                feedback(
                    host,
                    &format!(
                        "Laser Node at {},{},{}: {} sensor strength {}",
                        pos[0],
                        pos[1],
                        pos[2],
                        FACE_NAMES[face],
                        strengths[usize::from(card.channel())]
                    ),
                );
            }
            if card.mode() == TransferMode::RsOut {
                let strong = if card.rs_strong() { " strong" } else { "" };
                feedback(
                    host,
                    &format!(
                        "Laser Node at {},{},{}: {} rsout strength {}{}",
                        pos[0],
                        pos[1],
                        pos[2],
                        FACE_NAMES[face],
                        strengths[usize::from(card.channel())],
                        strong
                    ),
                );
            }
            if card.mode() == TransferMode::RsIn {
                let input = input_at(&*host, level, pos, face);
                feedback(
                    host,
                    &format!(
                        "Laser Node at {},{},{}: {} rsin strength {}",
                        pos[0], pos[1], pos[2], FACE_NAMES[face], input
                    ),
                );
            }
            if own.filter().has_rule() {
                feedback(
                    host,
                    &format!(
                        "Laser Node at {},{},{}: {} filter {}{}{}{}",
                        pos[0],
                        pos[1],
                        pos[2],
                        FACE_NAMES[face],
                        own.filter().saved(),
                        if own.filter().mode() == FilterMode::Deny {
                            " deny"
                        } else {
                            ""
                        },
                        if own.filter().and_mode() { " and" } else { "" },
                        suffix
                    ),
                );
            }
            if let Some(cap) = own.cap() {
                feedback(
                    host,
                    &format!(
                        "Laser Node at {},{},{}: {} cap {}{}",
                        pos[0], pos[1], pos[2], FACE_NAMES[face], cap, suffix
                    ),
                );
            }
            if let Some(stock) = own.stock() {
                feedback(
                    host,
                    &format!(
                        "Laser Node at {},{},{}: {} stock level {}{}",
                        pos[0], pos[1], pos[2], FACE_NAMES[face], stock, suffix
                    ),
                );
            }
            if let Some(count) = own.count() {
                feedback(
                    host,
                    &format!(
                        "Laser Node at {},{},{}: {} count {}{}{}",
                        pos[0],
                        pos[1],
                        pos[2],
                        FACE_NAMES[face],
                        count.want(),
                        if count.exact() { " exact" } else { "" },
                        suffix
                    ),
                );
            }
        }
        if *node_overclock > 0 {
            feedback(
                host,
                &format!(
                    "Laser Node at {},{},{}: {} node overclockers {}",
                    pos[0], pos[1], pos[2], FACE_NAMES[face], node_overclock
                ),
            );
        }
    }
}

/// `/laserio card|remove <pos> <side> [index]`: the harness path for a card on
/// an occluded side (`ctl interact` only reaches a visible face). `card` adds
/// one card to the side (upstream's next free slot); `remove` takes the card at
/// `index` (default the first).
pub(crate) fn set_card_command(
    host: &mut dyn ServerHost,
    command: &CommandInvocation,
    place: bool,
) {
    let usage = if place {
        "Usage: /laserio card <x> <y> <z> <side>"
    } else {
        "Usage: /laserio remove <x> <y> <z> <side> [index]"
    };
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) = command_target(host, command, usage) else {
        return;
    };
    if !is_node(host, level, pos) {
        feedback(host, "LaserIO: no laser node there.");
        return;
    }
    let index = command_index(command);
    let current = cards_at(host, level, pos);
    if place {
        if current.list(face).len() >= MAX_CARDS_PER_SIDE {
            feedback(
                host,
                &format!(
                    "LaserIO: the {} side already holds {MAX_CARDS_PER_SIDE} cards.",
                    FACE_NAMES[face]
                ),
            );
            return;
        }
    } else if current.at(face, index).is_none() {
        feedback(
            host,
            &format!("LaserIO: the {} side has no card.", FACE_NAMES[face]),
        );
        return;
    }
    let mut data = NodeData::read(host, level, pos);
    if place {
        data.cards = data.cards.push(face, Card::new());
        data.settings[face].push(CardSettings::default());
    } else {
        // A removed card takes its own settings with it and the cards after
        // it shift down, so the next card never inherits its filter, cap,
        // stock level, threshold or overclockers (upstream keeps them in the
        // card's own stack).
        data.cards = data.cards.remove(face, index);
        if index < data.settings[face].len() {
            data.settings[face].remove(index);
        }
    }
    data.fit();
    if !data.write(host, level, pos) {
        feedback(host, "LaserIO: the node refused that card.");
        return;
    }
    feedback(
        host,
        &format!(
            "LaserIO: card on the {} side {}",
            FACE_NAMES[face],
            if place { "placed" } else { "removed" }
        ),
    );
}

/// Whether `pos` holds a laser node.
fn is_node(host: &dyn Host, level: LevelRef, pos: Pos) -> bool {
    Lasers::resolve(host).is_some_and(|lasers| is_block(host, lasers.node, level, pos))
}

/// `/laserio mode <pos> <side> <mode>`: switch one card between insert and extract.
pub(crate) fn set_mode_command(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) = command_target(
        host,
        command,
        "Usage: /laserio mode <x> <y> <z> <side> <mode>",
    ) else {
        return;
    };
    let Some(name) = command_word(command, "mode") else {
        feedback(host, "Usage: /laserio mode <x> <y> <z> <side> <mode>");
        return;
    };
    let Some(mode) = TransferMode::named(&name.to_lowercase()) else {
        feedback(
            host,
            "Unknown mode: insert, extract, stock, sensor, rsout or rsin.",
        );
        return;
    };
    let slot = CardSlot {
        face,
        index: command_index(command),
    };
    if !edit_card(host, level, pos, slot, |card| card.with_mode(mode)) {
        feedback(host, "LaserIO: no card on that side.");
        return;
    }
    feedback(
        host,
        &format!("LaserIO: {} side is now {}", FACE_NAMES[face], mode.name()),
    );
}

/// `/laserio rate <pos> <side> <amount>`: how many items one operation moves.
pub(crate) fn set_rate_command(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) = command_target(
        host,
        command,
        "Usage: /laserio rate <x> <y> <z> <side> <amount>",
    ) else {
        return;
    };
    let Some(amount) = command_integer(command, "amount") else {
        feedback(host, "The amount must be a whole number.");
        return;
    };
    let slot = CardSlot {
        face,
        index: command_index(command),
    };
    if !edit_card(host, level, pos, slot, |card| {
        card.with_extract(card.channel().into(), amount)
    }) {
        feedback(host, "LaserIO: no card on that side.");
        return;
    }
    let shown = cards_at(host, level, pos)
        .at(slot.face, slot.index)
        .map_or(0, |card| card.amount());
    let own = settings_at(host, level, pos, &cards_at(host, level, pos))[face]
        .get(slot.index)
        .cloned()
        .unwrap_or_default();
    let delay = operation_delay(own.overclocks());
    feedback(
        host,
        &format!(
            "LaserIO: {} side moves {} item(s) every {delay} ticks",
            FACE_NAMES[face],
            extract_amount(shown, own.overclocks())
        ),
    );
}

/// `/laserio channel <pos> <side> <channel>`: which cards this one routes to. An
/// extract card reaches the network's insert cards on the same channel; a
/// connector relays for every channel.
pub(crate) fn set_channel_command(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) = command_target(
        host,
        command,
        "Usage: /laserio channel <x> <y> <z> <side> <channel>",
    ) else {
        return;
    };
    let Some(channel) = command_integer(command, "channel") else {
        feedback(host, "The channel must be a whole number.");
        return;
    };
    let slot = CardSlot {
        face,
        index: command_index(command),
    };
    if !edit_card(host, level, pos, slot, |card| card.with_channel(channel)) {
        feedback(host, "LaserIO: no card on that side.");
        return;
    }
    let shown = cards_at(host, level, pos)
        .at(slot.face, slot.index)
        .map_or(0, |card| card.channel());
    feedback(
        host,
        &format!(
            "LaserIO: the {} side is on channel {shown}",
            FACE_NAMES[face]
        ),
    );
}

/// `/laserio cap <pos> <side> <amount>`: an insert card's count cap
/// (upstream's count-filter `filterCount`): the card stops inserting once
/// its destination already holds that many of the item being moved. A
/// negative amount clears the cap. The harness path for the count filter
/// card (upstream's filter screens are a gap).
/// `/laserio overclock <pos> <side> <n>`: how many card overclockers the side
/// runs with - upstream's overclocker stack in the card's own inventory, here a
/// saved count because the port has no card screen. Each one takes five ticks
/// off the operation delay, down to one tick.
pub(crate) fn set_overclock_command(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) = command_target(
        host,
        command,
        "Usage: /laserio overclock <x> <y> <z> <side> <count>",
    ) else {
        return;
    };
    let Some(count) = command_integer(command, "amount") else {
        feedback(host, "The overclocker count must be a whole number.");
        return;
    };
    let slot = CardSlot {
        face,
        index: command_index(command),
    };
    if cards_at(host, level, pos).at(face, slot.index).is_none() {
        feedback(host, "LaserIO: no card on that side.");
        return;
    }
    let overclockers = clamp_overclock(count);
    if !set_overclock(host, level, pos, slot, overclockers) {
        feedback(host, "LaserIO: the node refused that overclocker count.");
        return;
    }
    let delay = operation_delay(overclockers);
    feedback(
        host,
        &format!(
            "LaserIO: the {} side has {overclockers} overclocker(s): {delay} tick(s) between operations",
            FACE_NAMES[face]
        ),
    );
}

/// `/laserio nodeoverclock <pos> <side> <n>`: how many node overclockers the
/// side runs with (upstream's node-overclocker stack in the side's ninth slot):
/// `n + 1` of the side's cards may operate per tick. A negative count clears
/// it. The harness path for the node-overclocker item.
pub(crate) fn set_node_overclock_command(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) = command_target(
        host,
        command,
        "Usage: /laserio nodeoverclock <x> <y> <z> <side> <count>",
    ) else {
        return;
    };
    let Some(count) = command_integer(command, "amount") else {
        feedback(host, "The node overclocker count must be a whole number.");
        return;
    };
    if cards_at(host, level, pos).list(face).is_empty() {
        feedback(host, "LaserIO: no card on that side.");
        return;
    }
    let overclockers = clamp_node_overclock(count);
    if !set_node_overclock(host, level, pos, face, overclockers) {
        feedback(host, "LaserIO: the node refused that overclocker count.");
        return;
    }
    let operating = cards_at(host, level, pos).operating(face, overclockers);
    feedback(
        host,
        &format!(
            "LaserIO: the {} side has {overclockers} node overclocker(s): up to {operating} card(s) operate per tick",
            FACE_NAMES[face]
        ),
    );
}

pub(crate) fn set_cap_command(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) = command_target(
        host,
        command,
        "Usage: /laserio cap <x> <y> <z> <side> <amount>",
    ) else {
        return;
    };
    let Some(amount) = command_integer(command, "amount") else {
        feedback(host, "The amount must be a whole number.");
        return;
    };
    let slot = CardSlot {
        face,
        index: command_index(command),
    };
    if cards_at(host, level, pos).at(face, slot.index).is_none() {
        feedback(host, "LaserIO: no card on that side.");
        return;
    }
    let cap = clamp_cap(amount);
    if !set_cap(host, level, pos, slot, cap) {
        feedback(host, "LaserIO: the node refused that cap.");
        return;
    }
    match cap {
        Some(cap) => feedback(
            host,
            &format!("LaserIO: the {} side caps at {cap}", FACE_NAMES[face]),
        ),
        None => feedback(
            host,
            &format!("LaserIO: the {} side has no cap.", FACE_NAMES[face]),
        ),
    }
}

/// `/laserio stock <pos> <side> <amount>`: a stock card's level (upstream's
/// count-filter count for a stocker): the card keeps the inventory on its
/// side stocked at that many of the item its filter accepts, pulling only
/// what is missing. A negative amount clears the level. The harness path
/// for the stocker's count filter (upstream's card screens are a gap).
pub(crate) fn set_stock_command(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) = command_target(
        host,
        command,
        "Usage: /laserio stock <x> <y> <z> <side> <amount>",
    ) else {
        return;
    };
    let Some(amount) = command_integer(command, "amount") else {
        feedback(host, "The amount must be a whole number.");
        return;
    };
    let slot = CardSlot {
        face,
        index: command_index(command),
    };
    if cards_at(host, level, pos).at(face, slot.index).is_none() {
        feedback(host, "LaserIO: no card on that side.");
        return;
    }
    let stock = clamp_cap(amount);
    if !set_stock(host, level, pos, slot, stock) {
        feedback(host, "LaserIO: the node refused that stock level.");
        return;
    }
    match stock {
        Some(stock) => feedback(
            host,
            &format!("LaserIO: the {} side stocks at {stock}", FACE_NAMES[face]),
        ),
        None => feedback(
            host,
            &format!("LaserIO: the {} side has no stock level.", FACE_NAMES[face]),
        ),
    }
}

/// `/laserio countfilter <pos> <side> <amount>`: a sensor card's count-filter
/// threshold (upstream's `FilterCount` branch): the sensor matches only while
/// the sensed inventory holds at least that many of the item its filter
/// accepts, or exactly that many when the amount is negative (upstream's
/// exact flag). Zero clears it. The harness path for the count filter's card
/// screen (upstream's screens are a gap).
pub(crate) fn set_count_command(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) = command_target(
        host,
        command,
        "Usage: /laserio countfilter <x> <y> <z> <side> <amount>",
    ) else {
        return;
    };
    let Some(amount) = command_integer(command, "amount") else {
        feedback(host, "The amount must be a whole number.");
        return;
    };
    let slot = CardSlot {
        face,
        index: command_index(command),
    };
    if cards_at(host, level, pos).at(face, slot.index).is_none() {
        feedback(host, "LaserIO: no card on that side.");
        return;
    }
    let count = CountFilter::from_saved(amount);
    if !set_count(host, level, pos, slot, count) {
        feedback(host, "LaserIO: the node refused that count threshold.");
        return;
    }
    match count {
        Some(count) => feedback(
            host,
            &format!(
                "LaserIO: the {} side counts {}{}",
                FACE_NAMES[face],
                count.want(),
                if count.exact() {
                    " exactly"
                } else {
                    " at least"
                }
            ),
        ),
        None => feedback(
            host,
            &format!(
                "LaserIO: the {} side has no count filter.",
                FACE_NAMES[face]
            ),
        ),
    }
}

/// `/laserio gate <pos> <side> <off|low|high>`: a card's redstone mode
/// (upstream's `redstoneMode` on its redstone channel — here the card's own
/// channel): off always runs, low runs only while the channel strength is
/// 0, high only while it is above 0. The harness path for the card screen's
/// redstone buttons (a sensor publishes the strength; sensors themselves
/// are always enabled upstream and ignore their gate).
pub(crate) fn set_gate_command(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) = command_target(
        host,
        command,
        "Usage: /laserio gate <x> <y> <z> <side> <off|low|high>",
    ) else {
        return;
    };
    let Some(word) = command_word(command, "gate") else {
        feedback(
            host,
            "Usage: /laserio gate <x> <y> <z> <side> <off|low|high>",
        );
        return;
    };
    let gate = match word.to_lowercase().as_str() {
        "off" => 0,
        "low" => 1,
        "high" => 2,
        _ => {
            feedback(host, "Unknown gate: off, low or high.");
            return;
        }
    };
    let slot = CardSlot {
        face,
        index: command_index(command),
    };
    if !edit_card(host, level, pos, slot, |card| card.with_rs_gate(gate)) {
        feedback(host, "LaserIO: no card on that side.");
        return;
    }
    let name = match gate {
        1 => "low",
        2 => "high",
        _ => "off",
    };
    feedback(
        host,
        &format!(
            "LaserIO: the {} side's redstone gate is {name}",
            FACE_NAMES[face]
        ),
    );
}

/// `/laserio strong <pos> <side> <on|off>`: an rsout card's strong flag
/// (upstream's `CardRedstone.getStrong`): on makes the face answer direct
/// reads with its strength, so a solid neighbour becomes strongly powered
/// and carries the signal beyond; off is the weak answer only. The harness
/// path for the redstone card screen's strong toggle.
pub(crate) fn set_strong_command(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) = command_target(
        host,
        command,
        "Usage: /laserio strong <x> <y> <z> <side> <on|off>",
    ) else {
        return;
    };
    let Some(word) = command_word(command, "state") else {
        feedback(host, "Usage: /laserio strong <x> <y> <z> <side> <on|off>");
        return;
    };
    let strong = match word.to_lowercase().as_str() {
        "on" => true,
        "off" => false,
        _ => {
            feedback(host, "Unknown state: on or off.");
            return;
        }
    };
    let slot = CardSlot {
        face,
        index: command_index(command),
    };
    if !edit_card(host, level, pos, slot, |card| card.with_rs_strong(strong)) {
        feedback(host, "LaserIO: no card on that side.");
        return;
    }
    feedback(
        host,
        &format!(
            "LaserIO: the {} side's strong output is {}",
            FACE_NAMES[face],
            if strong { "on" } else { "off" }
        ),
    );
}

/// `/laserio filter <pos> <side> none|mod <ns>|item|tag|nbt <ns> <path>`: the
/// harness path for a card's filter list (upstream's filter screens are a
/// gap). A Brigadier `word` holds no `:`, so an id arrives as namespace and
/// path words and is reassembled into the saved spec (`item:<id>`,
/// `mod:<namespace>`, `tag:<id>`, `nbt:<component-id>`). A comma in the path
/// lists several entries of the same kind (`item minecraft dirt,stone` is
/// upstream's multi-entry basic filter); one spec stays one entry. Applied to
/// what an extract card takes and to what an insert card accepts. The rule's
/// allow/deny mode and sensor and-mode are kept (`/laserio deny`, `/laserio
/// and`).
pub(crate) fn set_filter_command(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let usage = "Usage: /laserio filter <x> <y> <z> <side> <none|mod|item|tag|nbt|count> <namespace> <path>";
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) = command_target(host, command, usage) else {
        return;
    };
    let rules = match command_word(command, "kind") {
        Some(kind) => {
            let (Some(ns), Some(path)) =
                (command_word(command, "ns"), command_word(command, "path"))
            else {
                feedback(host, usage);
                return;
            };
            match kind.to_lowercase().as_str() {
                "item" | "tag" | "nbt" | "count" => {
                    let lower = kind.to_lowercase();
                    let mut rules = Vec::new();
                    for path_part in path.split(',') {
                        if path_part.is_empty() {
                            feedback(host, usage);
                            return;
                        }
                        let spec = format!("{lower}:{ns}:{path_part}");
                        let Some(rule) = ItemFilter::parse(&spec) else {
                            feedback(
                                host,
                                &format!(
                                    "Unknown filter '{spec}': none, mod <namespace>, item|tag|nbt <namespace> <path>, count <namespace> <path>:<n>."
                                ),
                            );
                            return;
                        };
                        rules.push(rule);
                    }
                    rules
                }
                // A mod filter names only a namespace; the path word is unused.
                "mod" => {
                    let spec = format!("mod:{ns}");
                    let Some(rule) = ItemFilter::parse(&spec) else {
                        feedback(
                            host,
                            &format!(
                                "Unknown filter '{spec}': none, mod <namespace>, item|tag|nbt <namespace> <path>."
                            ),
                        );
                        return;
                    };
                    vec![rule]
                }
                // Clearing takes dummy namespace/path words (a `word` cannot
                // hold the colon of a saved spec, so the usage is uniform).
                "none" => Vec::new(),
                _ => {
                    feedback(host, usage);
                    return;
                }
            }
        }
        None => Vec::new(),
    };
    let slot = CardSlot {
        face,
        index: command_index(command),
    };
    if cards_at(host, level, pos).at(face, slot.index).is_none() {
        feedback(host, "LaserIO: no card on that side.");
        return;
    }
    let label = rules
        .iter()
        .map(ItemFilter::saved)
        .collect::<Vec<String>>()
        .join(",");
    if !set_filter(host, level, pos, slot, rules) {
        feedback(host, "LaserIO: the node refused that filter.");
        return;
    }
    if label.is_empty() {
        feedback(
            host,
            &format!("LaserIO: the {} side has no filter.", FACE_NAMES[face]),
        );
    } else {
        feedback(
            host,
            &format!("LaserIO: the {} side filters {label}", FACE_NAMES[face]),
        );
    }
}

/// `/laserio filterlist <pos> <side> <specs>`: the harness path for a
/// multi-entry filter list (upstream's FilterBasic/FilterCount 15 slots and
/// FilterTag/FilterNBT string lists). `<specs>` is the greedy text argument,
/// so saved specs arrive whole (`item:minecraft:dirt item:minecraft:stone` or
/// comma-separated); `none` or an empty list clears the side. Each spec is
/// the same `item:`/`mod:`/`tag:`/`nbt:` form `/laserio filter` builds.
pub(crate) fn set_filter_list_command(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let usage = "Usage: /laserio filterlist <x> <y> <z> <side> <specs>";
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) = command_target(host, command, usage) else {
        return;
    };
    let Some(raw) = command_word(command, "specs") else {
        feedback(host, usage);
        return;
    };
    let normalized = raw.split_whitespace().collect::<Vec<&str>>().join(",");
    let Some(rules) = parse_filter_list(&normalized) else {
        feedback(
            host,
            &format!(
                "Unknown filter list '{raw}': item:<id>, mod:<namespace>, tag:<id>, nbt:<component-id>, count:<id>:<n>."
            ),
        );
        return;
    };
    // A greedy `specs` text must be the last argument, so this command has no
    // `[index]`: it addresses the side's first card. `/laserio filter` (whose
    // path takes a comma list) and the card menu address any card.
    let slot = CardSlot { face, index: 0 };
    if cards_at(host, level, pos).get(face).is_none() {
        feedback(host, "LaserIO: no card on that side.");
        return;
    }
    let label = rules
        .iter()
        .map(ItemFilter::saved)
        .collect::<Vec<String>>()
        .join(",");
    if !set_filter(host, level, pos, slot, rules) {
        feedback(host, "LaserIO: the node refused that filter.");
        return;
    }
    if label.is_empty() {
        feedback(
            host,
            &format!("LaserIO: the {} side has no filter.", FACE_NAMES[face]),
        );
    } else {
        feedback(
            host,
            &format!("LaserIO: the {} side filters {label}", FACE_NAMES[face]),
        );
    }
}

/// `/laserio deny <pos> <side> on|off>`: the harness path for a filter's
/// allow/deny toggle (upstream's filter screen is a gap; the flag lives on the
/// filter stack there). `on` is upstream's deny mode: the rule's answer is
/// inverted. Keeps the side's filter rule.
pub(crate) fn set_deny_command(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let usage = "Usage: /laserio deny <x> <y> <z> <side> <on|off>";
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) = command_target(host, command, usage) else {
        return;
    };
    let Some(mode) = command_word(command, "mode").and_then(FilterMode::named) else {
        feedback(host, usage);
        return;
    };
    let slot = CardSlot {
        face,
        index: command_index(command),
    };
    if cards_at(host, level, pos).at(face, slot.index).is_none() {
        feedback(host, "LaserIO: no card on that side.");
        return;
    }
    if !set_filter_mode(host, level, pos, slot, mode) {
        feedback(host, "LaserIO: the node refused that mode.");
        return;
    }
    feedback(
        host,
        &format!(
            "LaserIO: the {} side's filter mode is {}",
            FACE_NAMES[face],
            mode.name()
        ),
    );
}

/// `/laserio and <pos> <side> on|off>`: the harness path for a sensor card's
/// and-mode (upstream `BaseCard.getAnd` / CARD_AND_MODE, toggled on the card
/// screen only for SENSOR cards). `on` requires every filter entry to match
/// the sensed inventory; `off` matches any entry (upstream's default). Keeps
/// the side's filter list and allow/deny mode.
pub(crate) fn set_and_command(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let usage = "Usage: /laserio and <x> <y> <z> <side> <on|off>";
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) = command_target(host, command, usage) else {
        return;
    };
    let Some(and_mode) =
        command_word(command, "mode").and_then(|word| match word.to_lowercase().as_str() {
            "on" | "and" => Some(true),
            "off" | "or" => Some(false),
            _ => None,
        })
    else {
        feedback(host, usage);
        return;
    };
    let slot = CardSlot {
        face,
        index: command_index(command),
    };
    if cards_at(host, level, pos).at(face, slot.index).is_none() {
        feedback(host, "LaserIO: no card on that side.");
        return;
    }
    if !set_and_mode(host, level, pos, slot, and_mode) {
        feedback(host, "LaserIO: the node refused that mode.");
        return;
    }
    feedback(
        host,
        &format!(
            "LaserIO: the {} side's sensor and-mode is {}",
            FACE_NAMES[face],
            if and_mode { "on" } else { "off" }
        ),
    );
}

/// `/laserio face <pos> <side>`: point a connector at one side.
pub(crate) fn set_face_command(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let Some(level) = acting_level(host) else {
        feedback(host, "LaserIO: no level to write.");
        return;
    };
    let Some((pos, face)) =
        command_target(host, command, "Usage: /laserio face <x> <y> <z> <side>")
    else {
        return;
    };
    let Some(lasers) = Lasers::resolve(host) else {
        return;
    };
    if !is_connector(host, lasers, level, pos) {
        feedback(host, "LaserIO: no laser connector there.");
        return;
    }
    if !host.set_block_property(pos, "facing", FACE_NAMES[face]) {
        feedback(host, "LaserIO: the connector refused that side.");
        return;
    }
    feedback(
        host,
        &format!("LaserIO: connector faces {}", FACE_NAMES[face]),
    );
}

/// The `pos` argument of a command as a block position.
fn command_pos(command: &CommandInvocation) -> Option<Pos> {
    match command.argument("pos")? {
        CommandArgumentValue::BlockPos(pos) => Some(*pos),
        _ => None,
    }
}

/// A `word` argument of a command.
fn command_word<'a>(command: &'a CommandInvocation, name: &str) -> Option<&'a str> {
    match command.argument(name)? {
        CommandArgumentValue::String(word) => Some(word),
        _ => None,
    }
}

/// The `side` argument of a command, as a face, or the line to answer a bad one
/// with: the six names the model has, as 0.1.0 did.
fn command_face(command: &CommandInvocation) -> Result<Face, String> {
    let Some(word) = command_word(command, "side") else {
        return Err("Usage: the side is down, up, north, south, west or east.".to_string());
    };
    face_named(&word.to_lowercase())
        .ok_or_else(|| format!("Unknown side '{word}': down, up, north, south, west or east."))
}

/// The `pos` and `side` arguments of a command, or the line to answer a bad one
/// with (the usage when the position is missing, the side's names when the side
/// is wrong).
fn command_target(
    host: &mut dyn ServerHost,
    command: &CommandInvocation,
    usage: &str,
) -> Option<(Pos, Face)> {
    let Some(pos) = command_pos(command) else {
        feedback(host, usage);
        return None;
    };
    match command_face(command) {
        Ok(face) => Some((pos, face)),
        Err(line) => {
            feedback(host, &line);
            None
        }
    }
}

/// An `integer` argument of a command.
fn command_integer(command: &CommandInvocation, name: &str) -> Option<i32> {
    match command.argument(name)? {
        CommandArgumentValue::Integer(value) => Some(*value),
        _ => None,
    }
}

/// Answer the command's source (its silence, track-output and swapped-in player
/// rules apply, as for any command).
fn feedback(host: &mut dyn ServerHost, line: &str) {
    let _ = host.commands().feedback(Text::literal(line));
}

/// A reply to the player who right-clicked, outside the command path.
pub(crate) fn tell(host: &mut dyn ServerHost, player: u128, line: &str) {
    let Some(player) = host.player(player) else {
        return;
    };
    let _ = player.tell(host, Text::literal(line));
}

/// The menus a player has open, keyed by (player uuid, window id): either a
/// node's menu or one side's card menu, and the quick-craft drag in progress
/// on each.
#[derive(Default)]
pub(crate) struct Menus {
    open: HashMap<(u128, i32), OpenMenu>,
    drag: HashMap<(u128, i32), Drag>,
}

/// One open menu of this port.
#[derive(Clone, Copy)]
enum OpenMenu {
    Node(NodeMenu),
    Card(CardMenu),
}

/// One open node menu: the node it edits, the level it was opened in, the side
/// the settings row shows and the card of that side it addresses.
#[derive(Clone, Copy)]
struct NodeMenu {
    level: LevelRef,
    pos: Pos,
    selected: Face,
    index: usize,
}

/// One open card menu: the node, the side and the slot of the card it edits.
#[derive(Clone, Copy)]
struct CardMenu {
    level: LevelRef,
    pos: Pos,
    side: Face,
    index: usize,
}

/// One display stack from an item id and a count: the menus show copies, so
/// an id the game does not know is simply absent.
fn display_stack(host: &mut dyn ServerHost, item: &str, count: u32) -> Option<ItemStack> {
    let id = Identifier::parse(item).ok()?;
    let key = host.item_key(&id)?;
    ItemStack::new(key, count)
}

/// The stacks that stand for a node's cards and one side's addressed card's
/// settings.
fn menu_stacks(
    host: &mut dyn ServerHost,
    data: &NodeData,
    selected: Face,
    index: usize,
) -> Vec<Option<ItemStack>> {
    let overclockers = data.settings[selected]
        .get(index)
        .map(CardSettings::overclocks)
        .unwrap_or(0);
    menu_entries(
        &data.cards,
        overclockers,
        data.node_overclocks[selected],
        selected,
        index,
    )
    .into_iter()
    .map(|entry| {
        let entry = entry?;
        display_stack(host, entry.item, entry.count)
    })
    .collect()
}

/// The stacks one side's card menu shows: the card, its overclockers, its
/// filter entries and its amount.
fn card_menu_stacks(
    host: &mut dyn ServerHost,
    card: Card,
    overclocks: u8,
    rules: &[ItemFilter],
) -> Vec<Option<ItemStack>> {
    card_menu_entries(card, overclocks, rules)
        .into_iter()
        .map(|entry| {
            let entry = entry?;
            display_stack(host, &entry.item, entry.count)
        })
        .collect()
}

/// The distinct item ids of the inventory on `side` of the node at `pos`, in
/// slot order: what an empty filter slot of the card menu offers to put in.
fn palette_at(host: &mut dyn ServerHost, level: LevelRef, pos: Pos, side: Face) -> Vec<String> {
    let Some(handler) = container(host, level, step(pos, side), opposite(side)) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = Vec::new();
    for slot in 0..handler.size(host) {
        let Some(resource) = handler.resource(host, slot) else {
            continue;
        };
        let id = resource.as_stack().item().id(&*host);
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

/// Open the node menu at `pos` for `player`: a three-row chest menu listing each
/// side's card and the selected side's settings. Returns whether it opened.
pub(crate) fn open_node_menu(
    host: &mut dyn ServerHost,
    player: u128,
    pos: Pos,
    menus: &mut Menus,
) -> bool {
    let Some(level) = host.player(player).and_then(|player| player.level(host)) else {
        return false;
    };
    if !is_node(&*host, level, pos) {
        return false;
    }
    let data = NodeData::read(host, level, pos);
    let selected = data
        .cards
        .cards()
        .map(|(face, _)| face)
        .next()
        .unwrap_or(NORTH);
    let items = menu_stacks(host, &data, selected, 0);
    let title = Text::literal(format!("Laser Node at {}, {}, {}", pos[0], pos[1], pos[2]));
    let Ok(Some(window)) = host.open_menu(player, MENU_ROWS, title, items, MenuReplace::CloseFirst)
    else {
        return false;
    };
    menus.open.insert(
        (player, window),
        OpenMenu::Node(NodeMenu {
            level,
            pos,
            selected,
            index: 0,
        }),
    );
    true
}

/// `/laserio menu <pos>`: open the node's menu for the command's player (the
/// harness path for a node a player cannot aim at).
pub(crate) fn menu_command(
    host: &mut dyn ServerHost,
    command: &CommandInvocation,
    menus: &mut Menus,
) {
    let Some(pos) = command_pos(command) else {
        feedback(host, "Usage: /laserio menu <x> <y> <z>");
        return;
    };
    let Some(player) = host.players().acting_player() else {
        feedback(host, "LaserIO: no player to open the menu for.");
        return;
    };
    if !open_node_menu(host, player.uuid(), pos, menus) {
        feedback(
            host,
            "LaserIO: no laser node there, or its menu did not open.",
        );
    }
}

/// Open the menu of the card at `index` on `side` of the node at `pos` for
/// `player`: a two-row chest menu listing the card, its overclocker count, its
/// filter entries and the amount. Returns whether it opened (a side with no
/// card there has no card menu, as upstream's card menu needs a card item).
pub(crate) fn open_card_menu(
    host: &mut dyn ServerHost,
    player: u128,
    pos: Pos,
    side: Face,
    index: usize,
    menus: &mut Menus,
) -> bool {
    let Some(level) = host.player(player).and_then(|player| player.level(host)) else {
        return false;
    };
    if !is_node(&*host, level, pos) {
        return false;
    }
    let data = NodeData::read(host, level, pos);
    let Some(card) = data.cards.at(side, index) else {
        return false;
    };
    let own = data.settings[side].get(index).cloned().unwrap_or_default();
    let items = card_menu_stacks(host, card, own.overclocks(), own.filter().rules());
    let title = Text::literal(format!(
        "LaserIO Card at {}, {}, {} ({})",
        pos[0], pos[1], pos[2], FACE_NAMES[side]
    ));
    let opened = host.open_menu(
        player,
        CARD_MENU_ROWS,
        title,
        items,
        MenuReplace::CloseFirst,
    );
    let Ok(Some(window)) = opened else {
        return false;
    };
    menus.open.insert(
        (player, window),
        OpenMenu::Card(CardMenu {
            level,
            pos,
            side,
            index,
        }),
    );
    true
}

/// `/laserio cardmenu <pos> <side> [index]`: open one card's card menu for
/// the command's player (the harness path, as `/laserio menu` is for the node).
pub(crate) fn card_menu_command(
    host: &mut dyn ServerHost,
    command: &CommandInvocation,
    menus: &mut Menus,
) {
    let usage = "Usage: /laserio cardmenu <x> <y> <z> <side> [index]";
    let Some((pos, side)) = command_target(host, command, usage) else {
        return;
    };
    let index = command_index(command);
    let Some(player) = host.players().acting_player() else {
        feedback(host, "LaserIO: no player to open the menu for.");
        return;
    };
    if !open_card_menu(host, player.uuid(), pos, side, index, menus) {
        feedback(
            host,
            "LaserIO: no card on that side, or its menu did not open.",
        );
    }
}

/// A click in one of this port's menus: the node menu's side/settings edit or
/// the card menu's setting edit.
pub(crate) fn click_menu(host: &mut dyn ServerHost, event: &MenuClickedEvent, menus: &mut Menus) {
    let Some(open) = menus.open.get(&(event.uuid, event.window)).copied() else {
        return;
    };
    if event.mode == DRAG_MODE {
        click_menu_drag(host, event, open, menus);
        return;
    }
    // Any other click ends a drag in progress, as vanilla's doClick resets it.
    menus.drag.remove(&(event.uuid, event.window));
    let Ok(slot) = usize::try_from(event.slot) else {
        return;
    };
    match open {
        OpenMenu::Node(state) => click_node_menu(host, event, slot, state, menus),
        OpenMenu::Card(state) => click_card_menu(host, event, slot, state, menus),
    }
}

/// A quick-craft drag click (`mode` [`DRAG_MODE`]): vanilla sends a start
/// click (phase 0), one click per crossed slot (phase 1) and an end click
/// (phase 2), the phase in the button's low bits and the drag type above them.
/// The crossed slots are staged per open menu; when the drag ends, the card
/// menu's overclocker slot takes its vanilla share.
fn click_menu_drag(
    host: &mut dyn ServerHost,
    event: &MenuClickedEvent,
    open: OpenMenu,
    menus: &mut Menus,
) {
    let key = (event.uuid, event.window);
    let (_, phase) = drag_stage(event.button);
    match phase {
        0 => {
            let carried = match host.menu(event.uuid, event.window) {
                Some(menu) => menu.cursor().stack(host).map_or(0, |stack| stack.count()),
                None => 0,
            };
            match Drag::start(event.button, carried) {
                Some(drag) => {
                    menus.drag.insert(key, drag);
                }
                None => {
                    menus.drag.remove(&key);
                }
            }
        }
        1 => {
            let Ok(slot) = usize::try_from(event.slot) else {
                return;
            };
            if let Some(drag) = menus.drag.get_mut(&key) {
                drag.add(slot);
            }
        }
        2 => {
            let Some(drag) = menus.drag.remove(&key) else {
                return;
            };
            match open {
                OpenMenu::Card(state) => finish_card_drag(host, event, state, &drag),
                OpenMenu::Node(state) => finish_node_drag(host, event, state, &drag),
            }
        }
        _ => {
            menus.drag.remove(&key);
        }
    }
}

/// The end of a quick-craft drag on a card menu: the overclocker slot takes the
/// share vanilla's distribution gives it (nothing when the drag never crossed
/// it), moved from the cursor and saved in one transaction.
fn finish_card_drag(
    host: &mut dyn ServerHost,
    event: &MenuClickedEvent,
    state: CardMenu,
    drag: &Drag,
) {
    let Some(menu) = host.menu(event.uuid, event.window) else {
        return;
    };
    let cursor = menu.cursor();
    let Some(carried) = cursor.stack(host) else {
        return;
    };
    if carried.item().id(&*host) != OVERCLOCKER_CARD {
        return;
    }
    let mut data = NodeData::read(host, state.level, state.pos);
    let Some(own) = data.settings[state.side].get(state.index).cloned() else {
        return;
    };
    let installed = own.overclocks();
    let count = drag.install(
        CARD_MENU_OVERCLOCK_SLOT,
        carried.count(),
        installed,
        MAX_CARD_OVERCLOCKERS,
    );
    if count == 0 {
        return;
    }
    let Some(resource) = cursor.resource(host) else {
        return;
    };
    let next = clamp_overclock(i32::from(installed) + i32::from(count));
    let saved = host.transaction(|host, tx| {
        if cursor.extract(host, tx, &resource, u32::from(count)) != u32::from(count) {
            return Err(());
        }
        data.settings[state.side][state.index] = own.clone().with_overclocks(next);
        if data.write(host, state.level, state.pos) {
            Ok(())
        } else {
            Err(())
        }
    });
    if saved.is_ok()
        && let Some(card) = data.cards.at(state.side, state.index)
    {
        let items = card_menu_stacks(host, card, next, own.filter().rules());
        let _ = host.menu_set_items(event.uuid, event.window, items);
    }
}

/// The end of a quick-craft drag on a node menu: the item-backed overclocker
/// slot takes the share vanilla's distribution gives it (nothing when the
/// drag never crossed it), moved from the cursor and saved in one transaction.
fn finish_node_drag(
    host: &mut dyn ServerHost,
    event: &MenuClickedEvent,
    state: NodeMenu,
    drag: &Drag,
) {
    let Some(menu) = host.menu(event.uuid, event.window) else {
        return;
    };
    let cursor = menu.cursor();
    let Some(carried) = cursor.stack(host) else {
        return;
    };
    if carried.item().id(&*host) != OVERCLOCKER_NODE {
        return;
    }
    let mut data = NodeData::read(host, state.level, state.pos);
    let installed = data.node_overclocks[state.selected];
    let count = node_drag_install(drag, carried.count(), installed);
    if count == 0 {
        return;
    }
    let Some(resource) = cursor.resource(host) else {
        return;
    };
    let next = clamp_node_overclock(i32::from(installed) + i32::from(count));
    let saved = host.transaction(|host, tx| {
        if cursor.extract(host, tx, &resource, u32::from(count)) != u32::from(count) {
            return Err(());
        }
        data.node_overclocks[state.selected] = next;
        if data.write(host, state.level, state.pos) {
            Ok(())
        } else {
            Err(())
        }
    });
    if saved.is_ok() {
        let items = menu_stacks(host, &data, state.selected, state.index);
        let _ = host.menu_set_items(event.uuid, event.window, items);
    }
}

/// A click in a node menu: select a side, open a side's card menu (a right
/// click), or change one of the selected side's settings, save it (the menu
/// path is the write path), then re-render the menu.
fn click_node_menu(
    host: &mut dyn ServerHost,
    event: &MenuClickedEvent,
    slot: usize,
    state: NodeMenu,
    menus: &mut Menus,
) {
    let Some(action) = menu_click(event.button, slot) else {
        return;
    };
    let mut data = NodeData::read(host, state.level, state.pos);
    let mut selected = state.selected;
    let mut index = state.index;
    match action {
        MenuAction::NodeOverclocker => {
            click_node_overclocker(host, event, state);
            let data = NodeData::read(host, state.level, state.pos);
            let items = menu_stacks(host, &data, selected, index);
            let _ = host.menu_set_items(event.uuid, event.window, items);
            return;
        }
        MenuAction::OpenCard(face) => {
            // A right click on a side slot opens its addressed card's menu
            // (upstream's LaserNodeSlot opens the clicked card), replacing the
            // node menu; the node menu's own close event forgets its entry.
            let index = card_menu_index(selected, index, face, data.cards.list(face).len());
            open_card_menu(host, event.uuid, state.pos, face, index, menus);
            return;
        }
        MenuAction::Select(face) => {
            selected = face;
            index = 0;
        }
        MenuAction::BumpCard => {
            index = next_card_index(index, data.cards.list(selected).len());
        }
        MenuAction::CycleMode => {
            if let Some(card) = data.cards.at(selected, index) {
                data.cards =
                    data.cards
                        .replace_at(selected, index, card.with_mode(next_mode(card.mode())));
            }
        }
        MenuAction::BumpAmount => {
            if let Some(card) = data.cards.at(selected, index) {
                let amount = i32::try_from(bump_amount(card.amount())).unwrap_or(1);
                data.cards = data.cards.replace_at(
                    selected,
                    index,
                    card.with_extract(i32::from(card.channel()), amount),
                );
            }
        }
        MenuAction::BumpChannel => {
            if let Some(card) = data.cards.at(selected, index) {
                data.cards = data.cards.replace_at(
                    selected,
                    index,
                    card.with_channel(i32::from(bump_channel(card.channel()))),
                );
            }
        }
        MenuAction::BumpOverclock => {
            if let Some(own) = data.settings[selected].get(index).cloned() {
                let next = bump_overclock(own.overclocks());
                data.settings[selected][index] = own.with_overclocks(next);
            }
        }
        MenuAction::CycleGate => {
            if let Some(card) = data.cards.at(selected, index) {
                data.cards = data.cards.replace_at(
                    selected,
                    index,
                    card.with_rs_gate(i32::from(next_gate(card.rs_gate()))),
                );
            }
        }
    }
    if !data.write(host, state.level, state.pos) {
        // The node is gone (broken while the menu was open): close the menu.
        host.close_menu(event.uuid);
        menus.open.remove(&(event.uuid, event.window));
        return;
    }
    menus.open.insert(
        (event.uuid, event.window),
        OpenMenu::Node(NodeMenu {
            selected,
            index,
            ..state
        }),
    );
    let items = menu_stacks(host, &data, selected, index);
    let _ = host.menu_set_items(event.uuid, event.window, items);
}

/// The overclocker `item` a click can take from the player when the cursor is
/// empty, with the place it lives: the main hand first, then the first
/// inventory slot holding one. Upstream's overclocker slots only ever see the
/// cursor; a mod menu's clicks move nothing at this pin, so the item is
/// reached through the hand or the inventory instead (recorded deviation).
fn held_upgrade(
    host: &mut dyn ServerHost,
    player: u128,
    item: &str,
) -> Option<(ItemPlace, String)> {
    let hand = ItemPlace::PlayerHand {
        player,
        hand: Hand::Main,
    };
    if let Some(stack) = hand.stack(host)
        && stack.item().id(&*host) == item
    {
        return Some((hand, item.to_string()));
    }
    let player_ref = host.player(player)?;
    let slots = player_ref.inventory_slots(&*host)?;
    for (slot, stack) in slots {
        if stack.item().id(&*host) != item {
            continue;
        }
        let Some(slot) = player_slot_number(slot) else {
            continue;
        };
        return Some((ItemPlace::PlayerSlot { player, slot }, item.to_string()));
    }
    None
}

/// The `ItemPlace::PlayerSlot` number of a `player_inventory_slots` index: 0..36
/// the main inventory and hotbar, 100..=103 the armour (feet to head), -106 the
/// off hand. The two numberings differ (the read lists the off hand as 40 and
/// the armour as 36..40), so one is mapped to the other; the body and saddle
/// slots have no item place.
fn player_slot_number(slot: u32) -> Option<i32> {
    match slot {
        0..=35 => i32::try_from(slot).ok(),
        36..=39 => i32::try_from(slot).ok().map(|armour| armour + 64),
        40 => Some(-106),
        _ => None,
    }
}

/// A click on the node menu's item-backed node-overclocker slot: a plain
/// click inserts or removes one, a shift-click moves the whole stack and a
/// hotbar key swaps it with that hotbar slot (the click's `mode`).
fn click_node_overclocker(host: &mut dyn ServerHost, event: &MenuClickedEvent, state: NodeMenu) {
    match event.mode {
        QUICK_MOVE_MODE => quick_move_node_overclocker(host, event, state),
        SWAP_MODE => swap_node_overclocker(host, event, state),
        _ => click_node_overclocker_one(host, event, state),
    }
}

/// A plain click on the node menu's item-backed node-overclocker slot: insert
/// one when the click carries an overclocker (the cursor's, else the hand's or
/// the inventory's), take one out when it carries nothing. The count is saved
/// on the side (upstream keeps the stack in the side's ninth handler slot) and
/// the item moves in the same transaction as the save, so a refused save puts
/// the item back.
fn click_node_overclocker_one(
    host: &mut dyn ServerHost,
    event: &MenuClickedEvent,
    state: NodeMenu,
) {
    let Some(menu) = host.menu(event.uuid, event.window) else {
        return;
    };
    let cursor = menu.cursor();
    let cursor_stack = cursor.stack(host);
    let cursor_id = cursor_stack.map(|stack| stack.item().id(&*host));
    let source = if cursor_id.is_some() {
        None
    } else {
        held_upgrade(host, event.uuid, OVERCLOCKER_NODE)
    };
    let carried: Option<String> = match &cursor_id {
        Some(id) => Some(id.clone()),
        None => source.as_ref().map(|(_, id)| id.clone()),
    };
    let mut data = NodeData::read(host, state.level, state.pos);
    let installed = data.node_overclocks[state.selected];
    match overclock_click(
        carried.as_deref(),
        OVERCLOCKER_NODE,
        installed,
        MAX_NODE_OVERCLOCKERS,
    ) {
        OverclockAction::Nothing => {}
        OverclockAction::Insert => {
            let Some((place, _)) = source else {
                return;
            };
            let Some(resource) = place.resource(host) else {
                return;
            };
            let next = install_overclocker(installed, MAX_NODE_OVERCLOCKERS);
            let _ = host.transaction(|host, tx| {
                if place.extract(host, tx, &resource, 1) != 1 {
                    return Err(());
                }
                data.node_overclocks[state.selected] = next;
                if data.write(host, state.level, state.pos) {
                    Ok(())
                } else {
                    Err(())
                }
            });
        }
        OverclockAction::Remove => {
            let taken = pickup_count(installed);
            let Some(given) = display_stack(host, OVERCLOCKER_NODE, taken) else {
                return;
            };
            let resource = ItemResource::of(&given);
            let _ = host.transaction(|host, tx| {
                if cursor.insert(host, tx, &resource, taken) != taken {
                    return Err(());
                }
                data.node_overclocks[state.selected] = 0;
                if data.write(host, state.level, state.pos) {
                    Ok(())
                } else {
                    Err(())
                }
            });
        }
    }
}

/// The menu slot `slot` lives in, for `event`'s menu.
fn overclocker_place(
    host: &mut dyn ServerHost,
    event: &MenuClickedEvent,
    slot: usize,
) -> Option<ItemPlace> {
    let menu = host.menu(event.uuid, event.window)?;
    Some(ItemPlace::MenuSlot { menu, slot })
}

/// A shift-click on the node-overclocker slot: the whole stack moves between
/// the slot and the player's inventory (upstream's `quickMoveStack`, which
/// moves the ninth slot's stack to the inventory and an inventory overclocker
/// stack into it, up to its eight-item limit). The item moves and the saved
/// count changes in one transaction, so a refused move or write moves nothing.
fn quick_move_node_overclocker(
    host: &mut dyn ServerHost,
    event: &MenuClickedEvent,
    state: NodeMenu,
) {
    let Some(place) = overclocker_place(host, event, MENU_NODE_OVERCLOCK_SLOT) else {
        return;
    };
    let mut data = NodeData::read(host, state.level, state.pos);
    let installed = data.node_overclocks[state.selected];
    let source = held_upgrade(host, event.uuid, OVERCLOCKER_NODE);
    let carried = source.as_ref().map(|(_, id)| id.clone());
    let carried_count = source
        .as_ref()
        .and_then(|(place, _)| place.stack(host))
        .map_or(0, |stack| stack.count());
    let carried_id = carried.as_deref();
    match overclock_quick_move(
        installed,
        carried_id,
        carried_count,
        OVERCLOCKER_NODE,
        MAX_NODE_OVERCLOCKERS,
    ) {
        OverclockQuickMove::Nothing => {}
        OverclockQuickMove::PutIn { count } => {
            let Some((source, _)) = source else {
                return;
            };
            let Some(resource) = source.resource(host) else {
                return;
            };
            let want = u32::from(count).min(source.amount(host));
            let _ = host.transaction(|host, tx| {
                let taken = source.extract(host, tx, &resource, want);
                if taken == 0 || place.insert(host, tx, &resource, taken) != taken {
                    return Err(());
                }
                data.node_overclocks[state.selected] = clamp_node_overclock(
                    i32::from(installed).saturating_add(i32::try_from(taken).unwrap_or(0)),
                );
                if data.write(host, state.level, state.pos) {
                    Ok(())
                } else {
                    Err(())
                }
            });
        }
        OverclockQuickMove::TakeOut { count } => {
            let Some(resource) = place.resource(host) else {
                return;
            };
            let want = u32::from(count).min(place.amount(host));
            let _ = host.transaction(|host, tx| {
                let taken = place.extract(host, tx, &resource, want);
                if taken == 0 {
                    return Err(());
                }
                let mut left = taken;
                for slot in 0..36 {
                    if left == 0 {
                        break;
                    }
                    let inventory = ItemPlace::PlayerSlot {
                        player: event.uuid,
                        slot,
                    };
                    left -= inventory.insert(host, tx, &resource, left);
                }
                // A full inventory aborts the move: the stack stays in the slot
                // instead of being dropped at the commit.
                if left > 0 {
                    return Err(());
                }
                data.node_overclocks[state.selected] =
                    installed.saturating_sub(u8::try_from(taken).unwrap_or(0));
                if data.write(host, state.level, state.pos) {
                    Ok(())
                } else {
                    Err(())
                }
            });
        }
    }
}

/// A hotbar-key click on the node-overclocker slot: the slot's stack and hotbar
/// slot `event.button` exchange, as vanilla's `Slot.swap`. The slot takes only
/// the overclocker and at most its eight-item limit, so another item or a
/// bigger stack refuses the swap and nothing moves.
fn swap_node_overclocker(host: &mut dyn ServerHost, event: &MenuClickedEvent, state: NodeMenu) {
    if !(0..9).contains(&event.button) {
        return;
    }
    let Some(place) = overclocker_place(host, event, MENU_NODE_OVERCLOCK_SLOT) else {
        return;
    };
    let hotbar_place = ItemPlace::PlayerSlot {
        player: event.uuid,
        slot: event.button,
    };
    let hotbar_stack = hotbar_place.stack(host);
    let hotbar_pair = hotbar_stack
        .as_ref()
        .map(|stack| (stack.item().id(&*host), stack.count()));
    let mut data = NodeData::read(host, state.level, state.pos);
    let installed = data.node_overclocks[state.selected];
    let Some(swap) = overclock_swap(
        installed,
        hotbar_pair
            .as_ref()
            .map(|(id, count)| (id.as_str(), *count)),
        OVERCLOCKER_NODE,
        MAX_NODE_OVERCLOCKERS,
    ) else {
        return;
    };
    let slot_stack = place.stack(host);
    let _ = host.transaction(|host, tx| {
        for (place, stack) in [(&place, &slot_stack), (&hotbar_place, &hotbar_stack)] {
            if let Some(stack) = stack {
                let resource = ItemResource::of(stack);
                if place.extract(host, tx, &resource, stack.count()) != stack.count() {
                    return Err(());
                }
            }
        }
        for (place, stack) in [(&place, &hotbar_stack), (&hotbar_place, &slot_stack)] {
            if let Some(stack) = stack {
                let resource = ItemResource::of(stack);
                if place.insert(host, tx, &resource, stack.count()) != stack.count() {
                    return Err(());
                }
            }
        }
        data.node_overclocks[state.selected] = swap.installed;
        if data.write(host, state.level, state.pos) {
            Ok(())
        } else {
            Err(())
        }
    });
}

/// A click in a card menu: bump the overclocker count or the amount, or take
/// out / put in one filter entry, save it (the menu path is the write path),
/// then re-render the menu.
fn click_card_menu(
    host: &mut dyn ServerHost,
    event: &MenuClickedEvent,
    slot: usize,
    state: CardMenu,
    menus: &mut Menus,
) {
    let Some(action) = card_menu_action(slot) else {
        return;
    };
    let mut data = NodeData::read(host, state.level, state.pos);
    let Some(card) = data.cards.at(state.side, state.index) else {
        // The card is gone (removed while the menu was open): close the menu.
        host.close_menu(event.uuid);
        menus.open.remove(&(event.uuid, event.window));
        return;
    };
    let mut own = data.settings[state.side]
        .get(state.index)
        .cloned()
        .unwrap_or_default();
    match action {
        CardMenuAction::Overclocker => {
            click_card_overclocker(host, event, state, &mut data, own);
            return;
        }
        CardMenuAction::BumpAmount => {
            let amount = i32::try_from(bump_amount(card.amount())).unwrap_or(1);
            data.cards = data.cards.replace_at(
                state.side,
                state.index,
                card.with_extract(i32::from(card.channel()), amount),
            );
        }
        CardMenuAction::ToggleFilter(index) => {
            let palette = palette_at(host, state.level, state.pos, state.side);
            let filter = own.filter().clone();
            let rules = toggle_filter(filter.rules(), index, &palette);
            let next = SideFilter::with_rules(rules, filter.mode()).with_and(filter.and_mode());
            own = own.with_filter(next);
        }
    }
    data.settings[state.side][state.index] = own.clone();
    if !data.write(host, state.level, state.pos) {
        host.close_menu(event.uuid);
        menus.open.remove(&(event.uuid, event.window));
        return;
    }
    let card = data.cards.at(state.side, state.index).unwrap_or(card);
    let items = card_menu_stacks(host, card, own.overclocks(), own.filter().rules());
    let _ = host.menu_set_items(event.uuid, event.window, items);
}

/// A click on the card menu's item-backed overclocker slot: a plain click
/// inserts or removes one, a shift-click moves the whole stack and a hotbar
/// key swaps it with that hotbar slot (the click's `mode`), as the node
/// menu's overclocker slot does. Saves the card's count and re-renders.
fn click_card_overclocker(
    host: &mut dyn ServerHost,
    event: &MenuClickedEvent,
    state: CardMenu,
    data: &mut NodeData,
    own: CardSettings,
) {
    let next = match event.mode {
        QUICK_MOVE_MODE => quick_move_card_overclocker(host, event, state, data, own),
        SWAP_MODE => swap_card_overclocker(host, event, state, data, own),
        _ => click_card_overclocker_one(host, event, state, data, own),
    };
    let Some(own) = next else {
        return;
    };
    let Some(card) = data.cards.at(state.side, state.index) else {
        return;
    };
    let items = card_menu_stacks(host, card, own.overclocks(), own.filter().rules());
    let _ = host.menu_set_items(event.uuid, event.window, items);
}

/// A plain click on the card menu's overclocker slot: insert one when the
/// click carries a card overclocker (the cursor's, else the hand's or the
/// inventory's), take one out when it carries nothing. The count is saved on
/// the card's settings (upstream keeps the stack in the card's own menu
/// handler) and the item moves in the same transaction as the save, so a
/// refused save puts the item back. Returns the settings after a saved move.
fn click_card_overclocker_one(
    host: &mut dyn ServerHost,
    event: &MenuClickedEvent,
    state: CardMenu,
    data: &mut NodeData,
    own: CardSettings,
) -> Option<CardSettings> {
    let menu = host.menu(event.uuid, event.window)?;
    let cursor = menu.cursor();
    let cursor_stack = cursor.stack(host);
    let cursor_id = cursor_stack.map(|stack| stack.item().id(&*host));
    let source = if cursor_id.is_some() {
        None
    } else {
        held_upgrade(host, event.uuid, OVERCLOCKER_CARD)
    };
    let carried: Option<String> = match &cursor_id {
        Some(id) => Some(id.clone()),
        None => source.as_ref().map(|(_, id)| id.clone()),
    };
    let installed = own.overclocks();
    match overclock_click(
        carried.as_deref(),
        OVERCLOCKER_CARD,
        installed,
        MAX_CARD_OVERCLOCKERS,
    ) {
        OverclockAction::Nothing => None,
        OverclockAction::Insert => {
            let (place, _) = source?;
            let resource = place.resource(host)?;
            let next = install_overclocker(installed, MAX_CARD_OVERCLOCKERS);
            let saved = host.transaction(|host, tx| {
                if place.extract(host, tx, &resource, 1) != 1 {
                    return Err(());
                }
                data.settings[state.side][state.index] = own.clone().with_overclocks(next);
                if data.write(host, state.level, state.pos) {
                    Ok(())
                } else {
                    Err(())
                }
            });
            saved.ok().map(|()| own.with_overclocks(next))
        }
        OverclockAction::Remove => {
            let taken = pickup_count(installed);
            let given = display_stack(host, OVERCLOCKER_CARD, taken)?;
            let resource = ItemResource::of(&given);
            let saved = host.transaction(|host, tx| {
                if cursor.insert(host, tx, &resource, taken) != taken {
                    return Err(());
                }
                data.settings[state.side][state.index] = own.clone().with_overclocks(0);
                if data.write(host, state.level, state.pos) {
                    Ok(())
                } else {
                    Err(())
                }
            });
            saved.ok().map(|()| own.with_overclocks(0))
        }
    }
}

/// A shift-click on the card menu's overclocker slot: the whole stack moves
/// between the slot and the player's inventory (upstream's `quickMoveStack`,
/// capped by the slot's four-item limit). The item moves and the saved count
/// changes in one transaction, so a refused move or write moves nothing.
fn quick_move_card_overclocker(
    host: &mut dyn ServerHost,
    event: &MenuClickedEvent,
    state: CardMenu,
    data: &mut NodeData,
    own: CardSettings,
) -> Option<CardSettings> {
    let place = overclocker_place(host, event, CARD_MENU_OVERCLOCK_SLOT)?;
    let installed = own.overclocks();
    let source = held_upgrade(host, event.uuid, OVERCLOCKER_CARD);
    let carried = source.as_ref().map(|(_, id)| id.clone());
    let carried_count = source
        .as_ref()
        .and_then(|(place, _)| place.stack(host))
        .map_or(0, |stack| stack.count());
    match overclock_quick_move(
        installed,
        carried.as_deref(),
        carried_count,
        OVERCLOCKER_CARD,
        MAX_CARD_OVERCLOCKERS,
    ) {
        OverclockQuickMove::Nothing => None,
        OverclockQuickMove::PutIn { count } => {
            let (source, _) = source?;
            let resource = source.resource(host)?;
            let want = u32::from(count).min(source.amount(host));
            let saved = host.transaction(|host, tx| {
                let taken = source.extract(host, tx, &resource, want);
                if taken == 0 || place.insert(host, tx, &resource, taken) != taken {
                    return Err(());
                }
                let next = clamp_overclock(
                    i32::from(installed).saturating_add(i32::try_from(taken).unwrap_or(0)),
                );
                data.settings[state.side][state.index] = own.clone().with_overclocks(next);
                if data.write(host, state.level, state.pos) {
                    Ok(())
                } else {
                    Err(())
                }
            });
            saved
                .ok()
                .map(|()| data.settings[state.side][state.index].clone())
        }
        OverclockQuickMove::TakeOut { count } => {
            let resource = place.resource(host)?;
            let want = u32::from(count).min(place.amount(host));
            let saved = host.transaction(|host, tx| {
                let taken = place.extract(host, tx, &resource, want);
                if taken == 0 {
                    return Err(());
                }
                let mut left = taken;
                for slot in 0..36 {
                    if left == 0 {
                        break;
                    }
                    let inventory = ItemPlace::PlayerSlot {
                        player: event.uuid,
                        slot,
                    };
                    left -= inventory.insert(host, tx, &resource, left);
                }
                // A full inventory aborts the move: the stack stays in the slot
                // instead of being dropped at the commit.
                if left > 0 {
                    return Err(());
                }
                let next = installed.saturating_sub(u8::try_from(taken).unwrap_or(0));
                data.settings[state.side][state.index] = own.clone().with_overclocks(next);
                if data.write(host, state.level, state.pos) {
                    Ok(())
                } else {
                    Err(())
                }
            });
            saved
                .ok()
                .map(|()| data.settings[state.side][state.index].clone())
        }
    }
}

/// A hotbar-key click on the card menu's overclocker slot: the slot's stack
/// and hotbar slot `event.button` exchange, as vanilla's `Slot.swap`, up to
/// the slot's four-item limit, so another item or a bigger stack refuses the
/// swap and nothing moves.
fn swap_card_overclocker(
    host: &mut dyn ServerHost,
    event: &MenuClickedEvent,
    state: CardMenu,
    data: &mut NodeData,
    own: CardSettings,
) -> Option<CardSettings> {
    if !(0..9).contains(&event.button) {
        return None;
    }
    let place = overclocker_place(host, event, CARD_MENU_OVERCLOCK_SLOT)?;
    let hotbar_place = ItemPlace::PlayerSlot {
        player: event.uuid,
        slot: event.button,
    };
    let hotbar_stack = hotbar_place.stack(host);
    let hotbar_pair = hotbar_stack
        .as_ref()
        .map(|stack| (stack.item().id(&*host), stack.count()));
    let installed = own.overclocks();
    let swap = overclock_swap(
        installed,
        hotbar_pair
            .as_ref()
            .map(|(id, count)| (id.as_str(), *count)),
        OVERCLOCKER_CARD,
        MAX_CARD_OVERCLOCKERS,
    )?;
    let slot_stack = place.stack(host);
    let saved = host.transaction(|host, tx| {
        for (place, stack) in [(&place, &slot_stack), (&hotbar_place, &hotbar_stack)] {
            if let Some(stack) = stack {
                let resource = ItemResource::of(stack);
                if place.extract(host, tx, &resource, stack.count()) != stack.count() {
                    return Err(());
                }
            }
        }
        for (place, stack) in [(&place, &hotbar_stack), (&hotbar_place, &slot_stack)] {
            if let Some(stack) = stack {
                let resource = ItemResource::of(stack);
                if place.insert(host, tx, &resource, stack.count()) != stack.count() {
                    return Err(());
                }
            }
        }
        data.settings[state.side][state.index] = own.clone().with_overclocks(swap.installed);
        if data.write(host, state.level, state.pos) {
            Ok(())
        } else {
            Err(())
        }
    });
    saved.ok().map(|()| own.with_overclocks(swap.installed))
}

/// A closed menu: forget it and any drag in progress on it.
pub(crate) fn close_menu(event: &MenuClosedEvent, menus: &mut Menus) {
    menus.open.remove(&(event.uuid, event.window));
    menus.drag.remove(&(event.uuid, event.window));
}

/// The custom GUI's header panel colour (ARGB): LaserIO's dark slate.
const GUI_PANEL: u32 = 0xFF_14_16_1E;
/// The accent line under the header, LaserIO's red-orange.
const GUI_ACCENT: u32 = 0xFF_C8_45_2C;
/// The header text colour.
const GUI_TITLE: u32 = 0xFF_E8_E8_F0;

/// The first container slot item ids of `menu`, for [`gui_screen`]: the port's
/// menus identify themselves by what they show.
fn menu_item_ids(host: &dyn ClientHost, menu: MenuRef) -> Vec<Option<String>> {
    (0..CARD_MENU_SIZE)
        .map(|slot| {
            menu.slot(host, slot)
                .flatten()
                .map(|stack| stack.item().id(host))
        })
        .collect()
}

/// Which of the port's menus `menu` is, with its slots' boxes: `None` for any
/// other menu (a player chest of the same size included).
fn gui_menu(host: &dyn ClientHost, menu: MenuRef) -> Option<(GuiScreen, Vec<Option<[f32; 4]>>)> {
    let slot_count = menu.slot_count(host)?;
    let ids = menu_item_ids(host, menu);
    let screen = gui_screen(
        slot_count,
        &ids.iter().map(Option::as_deref).collect::<Vec<_>>(),
    )?;
    let boxes = menu.slot_boxes(host)?;
    Some((screen, boxes))
}

/// Draw the custom GUI over one of the port's menus: a LaserIO header over the
/// panel and a column of drawn buttons beside it, each acting on a menu slot.
/// Every frame of the screen redraws it; other menus are left alone.
pub(crate) fn draw_menu_gui(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    screen: &ScreenView,
) {
    let Some(menu) = host.screen_menu() else {
        return;
    };
    let Some((kind, boxes)) = gui_menu(host, menu) else {
        return;
    };
    let Some([first_x, first_y, ..]) = boxes.first().copied().flatten() else {
        return;
    };
    let (left, top) = (first_x - 8.0, first_y - 18.0);
    // Replace the chest's title line with the mod's own header.
    draw.fill([left, top + 3.0, 176.0, 12.0], GUI_PANEL);
    draw.fill([left, top + 3.0, 176.0, 1.0], GUI_ACCENT);
    let title = match kind {
        GuiScreen::Node => "LaserIO Node",
        GuiScreen::Card => "LaserIO Card",
    };
    draw.text(title, [left + 3.0, top + 5.0], GUI_TITLE, false);
    // The buttons are the game's own widgets: the click-button oracle lists them.
    let controls = gui_controls(kind, &boxes);
    let hovered = gui_control_at(&controls, screen.mouse);
    for control in &controls {
        let hot = hovered.is_some_and(|hot| hot.slot == control.slot && hot.rect == control.rect);
        let _ = draw.widget_button(control.rect, &Text::literal(control.label), true, hot);
    }
}

/// A mouse press on the custom GUI over one of the port's menus: act on the
/// pressed control's slot as a slot click does. True when a control took it.
pub(crate) fn click_menu_gui(
    host: &mut dyn ClientHost,
    event: &mut ContainerMouseInputPreEvent,
) -> bool {
    if !matches!(
        event.input,
        ContainerMouseInput::Button {
            button: 0,
            pressed: true
        }
    ) {
        return false;
    }
    let menu = event.menu;
    let Some((kind, boxes)) = gui_menu(host, menu) else {
        return false;
    };
    let controls = gui_controls(kind, &boxes);
    let Some(control) = gui_control_at(&controls, host.cursor()) else {
        return false;
    };
    menu.click(
        host,
        &[MenuClick::Pickup {
            slot: Some(control.slot),
            button: MouseButton::Left,
        }],
    )
}

/// What a placed or refused card should say.
pub(crate) fn placement_line(face: Face) -> String {
    format!("LaserIO: item card placed on the {} side", FACE_NAMES[face])
}

/// The line a side that already holds a card answers with.
pub(crate) fn taken_face_line(face: Face) -> String {
    format!(
        "LaserIO: this side already has a card ({})",
        FACE_NAMES[face]
    )
}

/// The line a successful node-overclocker install answers with.
pub(crate) fn node_overclocker_line(face: Face) -> String {
    format!(
        "LaserIO: node overclocker installed on the {} side",
        FACE_NAMES[face]
    )
}

/// The line a side already holding a full overclocker stack answers with.
pub(crate) fn node_overclocker_full_line(face: Face) -> String {
    format!(
        "LaserIO: the {} side already holds {} node overclockers",
        FACE_NAMES[face], MAX_NODE_OVERCLOCKERS
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spectator_cannot_install_a_card() {
        assert!(!may_install(true, Some(true)));
        assert!(!may_install(true, None));
    }

    #[test]
    fn a_player_the_game_refuses_to_use_the_item_cannot_install_a_card() {
        assert!(!may_install(false, Some(false)));
        assert!(may_install(false, Some(true)));
        assert!(
            may_install(false, None),
            "an unanswered check keeps the old path"
        );
    }

    #[test]
    fn a_click_normal_names_the_face_the_host_checks() {
        assert_eq!(block_face([0, 1, 0]), Some(BlockFace::Up));
        assert_eq!(block_face([0, 0, -1]), Some(BlockFace::North));
        assert_eq!(block_face([2, 0, 0]), None);
    }
}
