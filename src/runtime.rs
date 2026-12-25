// Pure LaserIO card and network logic (the standalone crate lib, injected as
// `crate::game::laserio`). No game access lives here.
//
// Upstream a laser node holds cards per side; an EXTRACT card pulls a stack's
// `extractAmt` from the inventory on its side every `getExtractSpeed` ticks and
// hands it to an INSERT card in the same channel, which inserts it into the
// inventory on its side. With no upgrades those defaults are one item every 20
// ticks, channel 0, and nothing is extracted when no destination accepts it.
// A destination is an INSERT card on the extract card's own channel (0–15) or a
// connector, which carries no card and relays for every channel; a channel no
// destination serves extracts nothing.

/// One of a node's six sides, in vanilla's `Direction.values()` order.
pub type Face = usize;

/// A block position, as the glue reads it from the level.
pub type Pos = [i32; 3];

pub const FACE_COUNT: usize = 6;

pub const DOWN: Face = 0;
pub const UP: Face = 1;
pub const NORTH: Face = 2;
pub const SOUTH: Face = 3;
pub const WEST: Face = 4;
pub const EAST: Face = 5;

/// `Direction.values()`'s names, which are also the connector's `facing` values.
pub const FACE_NAMES: [&str; FACE_COUNT] = ["down", "up", "north", "south", "west", "east"];

/// Upstream `BaseCard.getExtractSpeed` with no card overclocker: the ticks
/// between two operations of one card.
pub const OPERATION_TICK_DELAY: u64 = 20;

/// What one card overclocker takes off the operation delay: upstream's
/// `PacketUpdateCard` refuses a tick setting below
/// `max(20 - overclockerCount * 5, 1)`.
pub const OVERCLOCK_STEP: u64 = 5;

/// The floor that formula stops at: a card never runs more than once a tick.
pub const MIN_OPERATION_TICK_DELAY: u64 = 1;

/// The most overclockers one card slot can hold (a full stack); counts past
/// four change nothing because the delay is already at its floor.
pub const MAX_OVERCLOCKERS: u8 = 64;

/// The most node overclockers one side can hold: upstream's ninth handler
/// slot is the node-overclocker slot and `LaserNodeItemHandler.getSlotLimit(9)`
/// returns eight, so `n + 1` never exceeds the nine card slots.
pub const MAX_NODE_OVERCLOCKERS: u8 = 8;

/// The most card overclockers one card's overclocker slot can hold: upstream
/// `CardItemHandler.getSlotLimit(1)` returns four (a card-energy card's slot
/// 0 takes four too).
pub const MAX_CARD_OVERCLOCKERS: u8 = 4;

/// Upstream `CardItem.getItemExtractAmt` with no setting: the items one
/// operation moves.
pub const DEFAULT_AMOUNT: u32 = 1;

/// The most one operation moves: a full stack, which is what our `/laserio rate`
/// accepts at the top end (`Card` clamps to it).
pub const MAX_AMOUNT: u32 = 64;

/// Upstream's card channel is a byte but the settings screen offers 0–15.
pub const MAX_CHANNEL: u8 = 15;

/// The face's unit vector, as `Direction.normal()` gives it.
pub const fn face_normal(face: Face) -> [i32; 3] {
    match face {
        DOWN => [0, -1, 0],
        UP => [0, 1, 0],
        NORTH => [0, 0, -1],
        SOUTH => [0, 0, 1],
        WEST => [-1, 0, 0],
        EAST => [1, 0, 0],
        _ => [0, 0, 0],
    }
}

/// The position one step from `pos` through `face`.
pub const fn step(pos: Pos, face: Face) -> Pos {
    let [dx, dy, dz] = face_normal(face);
    [pos[0] + dx, pos[1] + dy, pos[2] + dz]
}

/// The side across a block from `face`.
pub const fn opposite(face: Face) -> Face {
    match face {
        DOWN => UP,
        UP => DOWN,
        NORTH => SOUTH,
        SOUTH => NORTH,
        WEST => EAST,
        EAST => WEST,
        _ => face,
    }
}

/// The face a state property or command names (`down`..`east`), if it names one.
pub fn face_named(name: &str) -> Option<Face> {
    FACE_NAMES.iter().position(|known| *known == name)
}

/// What a card does with the inventory on its side: upstream's
/// `BaseCard.TransferMode`, reduced to the three modes this slice operates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransferMode {
    /// Accepts items from the network and inserts them into its side's
    /// inventory (upstream's default when a card is crafted).
    Insert,
    /// Pulls items from its side's inventory into the network.
    Extract,
    /// Keeps its side's inventory stocked at a level: pulls only what is
    /// missing up to the level from the network's insert-side inventories
    /// (upstream's stocker card; the level is the count filter's count).
    Stock,
    /// Watches its side's inventory and publishes strength 15 on its channel
    /// while the card's filter matches a stack there, 0 otherwise
    /// (upstream's sensor mode; it moves no items).
    Sensor,
    /// Emits the network's strength for its channel on its side (upstream's
    /// redstone output card, modelled here as a mode of the item card: this
    /// port carries no separate redstone-card item).
    RsOut,
    /// Reads the external redstone strength on its side and folds it into
    /// its channel (upstream's redstone input card, modelled here as a
    /// mode of the item card like rsout). It moves no items.
    RsIn,
}

/// The saved-encoding flag that marks a stock card. It sits above the
/// amount field (bits 5..=11), so cards saved before stock existed read
/// back exactly as they were written.
const STOCK_BIT: i32 = 1 << 12;

/// The saved-encoding flags that mark sensor and redstone-output cards,
/// above the stock flag for the same reason.
const SENSOR_BIT: i32 = 1 << 13;
const RSOUT_BIT: i32 = 1 << 14;
const RSIN_BIT: i32 = 1 << 15;

/// The saved-encoding field of a card's redstone gate (bits 16..=17):
/// 0 = always enabled, 1 = enabled only at strength 0 ("low"),
/// 2 = enabled only above strength 0 ("high"), upstream's redstone modes.
const RS_GATE_SHIFT: u32 = 16;

/// The saved-encoding flag that marks a strong rsout card
/// (`CardRedstone.getStrong`), above the gate field.
const RS_STRONG_BIT: i32 = 1 << 18;

/// The strength a matched sensor publishes on its channel
/// (`LaserNodeBE.updateRedstoneFromSensor`).
pub const SENSOR_STRENGTH: i32 = 15;

/// The strength a sensor publishes on its channel: full when its filter
/// matches a stack in the sensed inventory, nothing otherwise.
pub const fn sensor_strength(matched: bool) -> i32 {
    if matched { SENSOR_STRENGTH } else { 0 }
}

/// A sensor card's count-filter threshold: upstream's `FilterCount` branch
/// (`LaserNodeBE.java:759-779`) matches a filtered stack while the sensed
/// inventory holds at least the stack's count, and only exactly that count
/// when the card's exact flag is set (`sensorCardCache.exact`). The port keeps
/// one filter entry and one threshold per side, saved together as one signed
/// int: none at zero, at-least when positive, exactly when negative
/// (upstream's count lives in the filter item's stack).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountFilter {
    want: u32,
    exact: bool,
}

impl CountFilter {
    /// A threshold of `want` items, exact or at least.
    pub const fn new(want: u32, exact: bool) -> Self {
        // The saved form is an i32; clamping here keeps `saved` total.
        let want = if want > i32::MAX as u32 {
            i32::MAX as u32
        } else {
            want
        };
        CountFilter { want, exact }
    }

    /// How many of the filtered item the sensed inventory must hold.
    pub const fn want(self) -> u32 {
        self.want
    }

    /// Whether the threshold demands exactly [`CountFilter::want`].
    pub const fn exact(self) -> bool {
        self.exact
    }

    /// Whether `have` of the filtered item satisfies the threshold:
    /// upstream's `amtHad >= count` and, under exact, `amtHad == count`.
    pub const fn matches(self, have: u32) -> bool {
        have >= self.want && (!self.exact || have == self.want)
    }

    /// The threshold a saved int carries: none at zero, at-least for a
    /// positive value, exactly for a negative one (a damaged save clamps).
    pub fn from_saved(saved: i32) -> Option<Self> {
        if saved == 0 {
            return None;
        }
        Some(Self::new(saved.unsigned_abs(), saved < 0))
    }

    /// The int this threshold saves as (the inverse of
    /// [`CountFilter::from_saved`]).
    pub fn saved(self) -> i32 {
        if self.want == 0 {
            return 0;
        }
        let want = i32::try_from(self.want).unwrap_or(i32::MAX);
        if self.exact { -want } else { want }
    }
}

/// Whether a card with redstone gate `gate` runs at channel strength
/// `strength` (`BaseCardCache.setEnabled`): ungated always; low mode is
/// disabled while the channel carries power; high mode while it does not.
/// Sensors are always enabled upstream and never consult this.
pub const fn rs_enabled(gate: u8, strength: i32) -> bool {
    match gate {
        1 => strength <= 0,
        2 => strength > 0,
        _ => true,
    }
}

/// Fold one publisher's strength into a network's per-channel strengths:
/// the channel keeps the strongest value any publisher contributes (here
/// the card's own channel, since this port carries one channel per card),
/// clamped to a signal's 0..=15 range, so a weak input never lowers a
/// channel a sensor already drives to full.
pub fn fold_channel(strengths: &mut [i32; 16], channel: u8, value: i32) {
    let slot = channel as usize;
    if let Some(current) = strengths.get_mut(slot) {
        *current = (*current).max(value.clamp(0, 15));
    }
}

/// The signal an output face answers to one read, upstream's two answers
/// (`LaserNode.getSignal` / `getDirectSignal`): the weak answer is the
/// channel strength either way (a strong card's +15 encoding is stripped);
/// the direct answer is the strength only for a strong card, and 0 for a
/// weak one — direct power is what carries through a solid neighbour.
pub const fn output_signal(strength: i32, strong: bool, direct: bool) -> i32 {
    // Manual clamp: `i32::clamp` is not const-stable (the count-cap slice
    // hit the same wall with `Ord::min`).
    let strength = if strength < 0 {
        0
    } else if strength > 15 {
        15
    } else {
        strength
    };
    if direct && !strong { 0 } else { strength }
}

impl TransferMode {
    /// The mode a command names, if it names one.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "insert" => Some(Self::Insert),
            "extract" => Some(Self::Extract),
            "stock" => Some(Self::Stock),
            "sensor" => Some(Self::Sensor),
            "rsout" => Some(Self::RsOut),
            "rsin" => Some(Self::RsIn),
            _ => None,
        }
    }

    /// The mode's command/readout name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Insert => "insert",
            Self::Extract => "extract",
            Self::Stock => "stock",
            Self::Sensor => "sensor",
            Self::RsOut => "rsout",
            Self::RsIn => "rsin",
        }
    }

    const fn bit(self) -> i32 {
        match self {
            Self::Insert => 0,
            Self::Extract => 1,
            Self::Stock => STOCK_BIT,
            Self::Sensor => SENSOR_BIT,
            Self::RsOut => RSOUT_BIT,
            Self::RsIn => RSIN_BIT,
        }
    }

    const fn from_bit(bit: i32) -> Self {
        if bit & SENSOR_BIT != 0 {
            Self::Sensor
        } else if bit & RSOUT_BIT != 0 {
            Self::RsOut
        } else if bit & RSIN_BIT != 0 {
            Self::RsIn
        } else if bit & STOCK_BIT != 0 {
            Self::Stock
        } else if bit & 1 == 1 {
            Self::Extract
        } else {
            Self::Insert
        }
    }
}

/// One card's settings. Upstream keeps these in the card item's components;
/// this slice keeps them in the node's block entity, with the same meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Card {
    mode: TransferMode,
    channel: u8,
    amount: u32,
    rs_gate: u8,
    rs_strong: bool,
}

impl Card {
    /// A freshly crafted item card: an inserter, channel 0, one item.
    pub const fn new() -> Self {
        Card {
            mode: TransferMode::Insert,
            channel: 0,
            amount: DEFAULT_AMOUNT,
            rs_gate: 0,
            rs_strong: false,
        }
    }

    /// The same card in another mode, keeping its channel and amount.
    pub const fn with_mode(self, mode: TransferMode) -> Self {
        Card { mode, ..self }
    }

    /// The same card with a new extract amount and channel, clamped to the
    /// values the settings offer (`Card` never carries an invalid setting).
    pub fn with_extract(self, channel: i32, amount: i32) -> Self {
        Card {
            channel: clamp_channel(channel),
            amount: u32::try_from(amount.clamp(1, i32::try_from(MAX_AMOUNT).unwrap_or(i32::MAX)))
                .unwrap_or(DEFAULT_AMOUNT),
            ..self
        }
    }

    /// The same card on another channel, keeping its mode and amount: the
    /// routing setting upstream's card screen writes.
    pub fn with_channel(self, channel: i32) -> Self {
        Card {
            channel: clamp_channel(channel),
            ..self
        }
    }

    pub const fn mode(self) -> TransferMode {
        self.mode
    }

    pub const fn channel(self) -> u8 {
        self.channel
    }

    pub const fn amount(self) -> u32 {
        self.amount
    }

    /// The card's redstone gate: 0 always runs, 1 runs only at strength 0,
    /// 2 only above it (upstream's redstone modes, on this card's channel).
    pub const fn rs_gate(self) -> u8 {
        self.rs_gate
    }

    /// The same card with a new redstone gate, clamped to the three modes
    /// the settings offer.
    pub fn with_rs_gate(self, gate: i32) -> Self {
        Card {
            rs_gate: u8::try_from(gate.clamp(0, 2)).unwrap_or(0),
            ..self
        }
    }

    /// Whether this card is a strong output (`CardRedstone.getStrong`):
    /// its face answers direct reads as well as weak ones.
    pub const fn rs_strong(self) -> bool {
        self.rs_strong
    }

    /// The same card with its strong flag set or cleared.
    pub const fn with_rs_strong(self, strong: bool) -> Self {
        Card {
            rs_strong: strong,
            ..self
        }
    }

    /// The block-entity integer this card saves as: mode bit, channel, amount.
    pub const fn saved(self) -> i32 {
        self.mode.bit()
            | (self.channel as i32) << 1
            | (self.amount as i32) << 5
            | (self.rs_gate as i32) << RS_GATE_SHIFT
            | if self.rs_strong { RS_STRONG_BIT } else { 0 }
    }

    /// Restore a card [`Card::saved`] wrote; anything out of range is clamped,
    /// so a damaged save is a valid card rather than a panic.
    pub fn from_saved(saved: i32) -> Self {
        Card {
            mode: TransferMode::from_bit(saved),
            channel: u8::try_from((saved >> 1) & 0xF).unwrap_or(0),
            // The amount field is bits 5..=11; masking it keeps the stock,
            // sensor, rsout and rsin flags (bits 12..=15) out of the amount.
            amount: u32::try_from((saved >> 5) & 0x7F)
                .unwrap_or(MAX_AMOUNT)
                .clamp(DEFAULT_AMOUNT, MAX_AMOUNT),
            rs_gate: u8::try_from((saved >> RS_GATE_SHIFT) & 0x3)
                .unwrap_or(0)
                .min(2),
            rs_strong: saved & RS_STRONG_BIT != 0,
        }
    }
}

impl Default for Card {
    fn default() -> Self {
        Self::new()
    }
}

/// The card a right-click with one of the mod's card items installs on the
/// clicked side: the item card starts as an inserter (upstream's default),
/// while the separate redstone card (`CardRedstone`) starts as an output card
/// on channel 0 (the port's redstone-card item; `/laserio mode … rsin` makes
/// it an input card). Any other item installs nothing.
pub fn card_from_item(item_id: &str) -> Option<Card> {
    match item_id {
        "laserio:card_item" => Some(Card::new()),
        "laserio:card_redstone" => Some(Card::new().with_mode(TransferMode::RsOut)),
        _ => None,
    }
}

/// One card's item filter, as upstream's filter items decide it
/// (`BaseCardCache.isStackValidForCard`): with no filter every stack is valid;
/// a basic filter accepts only its item, a mod filter only items from its
/// creator mod, a tag filter only members of its tag. This slice keeps **one**
/// entry list per card (upstream's filter items hold a list of stacks); the
/// list, its allow/deny mode and the sensor and-mode live in [`SideFilter`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemFilter {
    /// No filter item in the card: any stack is valid.
    Any,
    /// A basic filter (`FilterBasic`): only this exact item id.
    Item(String),
    /// A mod filter (`FilterMod`): only items whose id names this namespace
    /// (upstream compares creator mod ids; vanilla's is `minecraft`).
    Mod(String),
    /// A tag filter (`FilterTag`): only members of this item tag. Membership
    /// is the game's merged-tag read, resolved by the glue and passed in as
    /// `in_tag`, so this rule stays pure.
    Tag(String),
    /// An NBT filter (`FilterNBT`): only stacks whose component-type names
    /// intersect this component id. Presence is the stack's own component
    /// patch, resolved by the glue and passed in as `has_component`, so this
    /// rule stays pure.
    Nbt(String),
    /// A count filter (`FilterCount`): only this exact item id, carrying the
    /// amount the inserter's cap reads (upstream's filter stack count,
    /// `BaseCardCache.getFilterAmt`).
    Count { item: String, count: u32 },
}

impl ItemFilter {
    /// Parse a saved/command spec (`none`, `item:<id>`, `mod:<namespace>`,
    /// `tag:<id>`, `nbt:<component-id>`, `count:<id>:<n>`); anything else is
    /// not a filter.
    pub fn parse(spec: &str) -> Option<Self> {
        if spec == "none" {
            return Some(Self::Any);
        }
        let (kind, value) = spec.split_once(':')?;
        if value.is_empty() {
            return None;
        }
        match kind {
            "item" if is_namespaced(value) => Some(Self::Item(value.to_string())),
            "tag" if is_namespaced(value) => Some(Self::Tag(value.to_string())),
            "nbt" if is_namespaced(value) => Some(Self::Nbt(value.to_string())),
            "mod" if !value.contains(':') => Some(Self::Mod(value.to_string())),
            // A count filter is its item plus the amount: `<id>:<count>`.
            "count" => {
                let (item, count) = id_and_count(value)?;
                Some(Self::Count { item, count })
            }
            _ => None,
        }
    }

    /// The spec this filter saves as (and the command accepts).
    pub fn saved(&self) -> String {
        match self {
            Self::Any => "none".to_string(),
            Self::Item(id) => format!("item:{id}"),
            Self::Mod(namespace) => format!("mod:{namespace}"),
            Self::Tag(id) => format!("tag:{id}"),
            Self::Nbt(id) => format!("nbt:{id}"),
            Self::Count { item, count } => format!("count:{item}:{count}"),
        }
    }

    /// Whether a stack of `item_id` is valid for a card holding this filter,
    /// given whether `item_id` is in the filter's tag (`in_tag` is only asked
    /// of a tag filter; the glue resolves it from the world's merged tags).
    pub fn accepts(&self, item_id: &str, in_tag: bool) -> bool {
        self.accepts_stack(item_id, in_tag, false)
    }

    /// Whether a stack is valid for a card holding this filter, given the
    /// glue-resolved facts about the stack: whether its item is in the
    /// filter's tag (`in_tag`) and whether it carries the filter's component
    /// (`has_component`). An NBT filter cannot be judged from the item id
    /// alone, so [`ItemFilter::accepts`] (which passes `false`) never matches
    /// one; the transfer pass always asks through this method.
    pub fn accepts_stack(&self, item_id: &str, in_tag: bool, has_component: bool) -> bool {
        match self {
            Self::Any => true,
            Self::Item(id) => item_id == id,
            Self::Mod(namespace) => namespace_of(item_id) == namespace.as_str(),
            Self::Tag(_) => in_tag,
            Self::Nbt(_) => has_component,
            Self::Count { item, .. } => item_id == item,
        }
    }
}

/// Upstream `BaseFilter.getAllowList`: a filter item is an allow-list by
/// default, and deny mode inverts its answer (`BaseCardCache`:
/// `isStackValidForCard` returns `isAllowList` on a match and `!isAllowList`
/// otherwise).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterMode {
    /// The default: a matching stack is accepted.
    #[default]
    Allow,
    /// Upstream's deny mode: a matching stack is refused, everything else
    /// accepted.
    Deny,
}

impl FilterMode {
    /// The mode a command or saved name asks for: `allow`/`deny`, and the
    /// command's `off`/`on` shorthand for the same two (upstream's screen
    /// toggles the allow flag; `on` means deny is on).
    pub fn named(name: &str) -> Option<Self> {
        match name.to_lowercase().as_str() {
            "allow" | "off" => Some(Self::Allow),
            "deny" | "on" => Some(Self::Deny),
            _ => None,
        }
    }

    /// The name the readout prints.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
        }
    }
}

/// Parse a saved/command comma-separated list of filter specs
/// (`item:minecraft:dirt,item:minecraft:stone`); `none` (or an empty string)
/// yields no rules, and any malformed entry rejects the whole list.
pub fn parse_filter_list(specs: &str) -> Option<Vec<ItemFilter>> {
    let mut rules = Vec::new();
    if specs.trim().is_empty() {
        return Some(rules);
    }
    for part in specs.split(',') {
        let rule = ItemFilter::parse(part.trim())?;
        if rule != ItemFilter::Any {
            rules.push(rule);
        }
    }
    Some(rules)
}

/// One side's filter setting: the list of rules, the allow/deny mode and the
/// sensor card's and-mode. Upstream keeps an entry list in the filter item's
/// stack and the allow/and flags on the card; this port keeps them in the
/// node's saved data beside the card (the recorded settings-in-BE deviation).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideFilter {
    rules: Vec<ItemFilter>,
    mode: FilterMode,
    and_mode: bool,
}

impl Default for SideFilter {
    /// An empty side: no rule (accepts everything) in allow mode.
    fn default() -> Self {
        SideFilter {
            rules: Vec::new(),
            mode: FilterMode::Allow,
            and_mode: false,
        }
    }
}

impl SideFilter {
    /// The setting a single rule and a mode name.
    pub fn new(rule: ItemFilter, mode: FilterMode) -> Self {
        Self::with_rules(
            if rule == ItemFilter::Any {
                Vec::new()
            } else {
                vec![rule]
            },
            mode,
        )
    }

    /// The setting a rule list and a mode name; `Any` entries are dropped
    /// because absence of a rule is an empty list (upstream's empty filter).
    pub fn with_rules(rules: Vec<ItemFilter>, mode: FilterMode) -> Self {
        SideFilter {
            rules: rules
                .into_iter()
                .filter(|rule| *rule != ItemFilter::Any)
                .collect(),
            mode,
            and_mode: false,
        }
    }

    /// The rule list (basic/mod/tag/NBT; empty when no filter is present).
    pub fn rules(&self) -> &[ItemFilter] {
        &self.rules
    }

    /// The saved comma-separated spec list (`none` when empty).
    pub fn saved(&self) -> String {
        if self.rules.is_empty() {
            return "none".to_string();
        }
        let specs: Vec<String> = self.rules.iter().map(ItemFilter::saved).collect();
        specs.join(",")
    }

    /// The allow/deny mode.
    pub const fn mode(&self) -> FilterMode {
        self.mode
    }

    /// The same setting in another allow/deny mode, keeping its rules.
    pub fn with_mode(mut self, mode: FilterMode) -> Self {
        self.mode = mode;
        self
    }

    /// Whether the sensor card's and-mode is on (upstream `BaseCard.getAnd`:
    /// all filter entries must match, instead of any).
    pub const fn and_mode(&self) -> bool {
        self.and_mode
    }

    /// The same setting with the sensor and-mode set or cleared.
    pub fn with_and(mut self, and_mode: bool) -> Self {
        self.and_mode = and_mode;
        self
    }

    /// Whether a filter is present at all: a mode alone does nothing
    /// (upstream's `filterCard.isEmpty()` early return).
    pub fn has_rule(&self) -> bool {
        !self.rules.is_empty()
    }

    /// Apply the allow/deny inversion to a whole-list match: upstream's
    /// `isStackValidForCard` returns `isAllowList` on a match and
    /// `!isAllowList` otherwise, while an empty filter accepts everything.
    pub fn accepts_match(&self, matched: bool) -> bool {
        !self.has_rule() || matched == (self.mode == FilterMode::Allow)
    }

    /// Whether the setting accepts a stack, given the glue-resolved facts:
    /// upstream's `isStackValidForCard` accepts everything when there is no
    /// filter, otherwise any entry matching is a match, answered by the
    /// allow/deny mode. And-mode does not enter the stack predicate upstream.
    pub fn accepts_stack(&self, item_id: &str, in_tag: bool, has_component: bool) -> bool {
        if !self.has_rule() {
            return true;
        }
        let matched = self
            .rules
            .iter()
            .any(|rule| rule.accepts_stack(item_id, in_tag, has_component));
        self.accepts_match(matched)
    }

    /// The amount a count entry gives `item_id`: upstream's `getFilterAmt`
    /// read by an inserter, where the matching filter stack's count is the
    /// cap. None when no count entry matches - a basic entry carries no
    /// amount here (upstream's stack would answer its own count, usually 1).
    pub fn count_amt(&self, item_id: &str) -> Option<u32> {
        self.rules.iter().find_map(|rule| match rule {
            ItemFilter::Count { item, count } if item == item_id => Some(*count),
            _ => None,
        })
    }

    /// Whether a sensor card with this setting matches, given a predicate that
    /// answers one filter entry: a sensor with no filter never matches; OR
    /// mode needs any entry matched, and-mode needs every entry matched; the
    /// allow/deny mode then inverts the whole answer.
    pub fn sensor_accepts<F>(&self, mut rule_matches: F) -> bool
    where
        F: FnMut(&ItemFilter) -> bool,
    {
        if !self.has_rule() {
            return false;
        }
        let matched = if self.and_mode {
            let mut all = true;
            for rule in &self.rules {
                if !rule_matches(rule) {
                    all = false;
                    break;
                }
            }
            all
        } else {
            let mut any = false;
            for rule in &self.rules {
                if rule_matches(rule) {
                    any = true;
                    break;
                }
            }
            any
        };
        matched == (self.mode == FilterMode::Allow)
    }
}

/// How much of `want` an insert card with a count cap may still take when the
/// destination already holds `already` of the item: upstream's inserter-side
/// cap (`ItemHandlerUtil`, `filterCount - alreadyInInv`, floored at zero, so
/// a cap below the pre-load accepts nothing more).
pub fn capped_insert(cap: u32, already: u32, want: u32) -> u32 {
    want.min(cap.saturating_sub(already))
}

/// How much of `per_op` an extract card may remove this operation when the
/// source inventory holds `amt_in_inv` of the item and the card's count entry
/// keeps `filter_count` there: upstream's extractor
/// (`LaserNodeBE.sendItems`) computes `amtAllowedToRemove = amtInInv -
/// filterCount` and takes `min(extractStack.getCount(), amtAllowedToRemove)`,
/// so the source keeps at least the count. A count at or above the inventory
/// leaves nothing to take.
pub fn keep_at_count(filter_count: u32, amt_in_inv: u32, per_op: u32) -> u32 {
    per_op.min(amt_in_inv.saturating_sub(filter_count))
}

/// The cap a command value names: a negative value clears the side's cap, any
/// other value is the cap itself (zero inserts nothing).
pub fn clamp_cap(cap: i32) -> Option<u32> {
    u32::try_from(cap).ok()
}

/// How much of `per_op` a stock card pulls this operation when its stocked
/// inventory already holds `already` of the item and the level to keep is
/// `level`: upstream's count stocker prunes items already at their count
/// and otherwise takes `min(desired - amtHad, extractAmt)`
/// (`LaserNodeBE.findItemStackForStocker`), so a level at or below the
/// pre-load pulls nothing and the source keeps the rest.
pub fn stock_want(level: u32, already: u32, per_op: u32) -> u32 {
    per_op.min(level.saturating_sub(already))
}

/// The level a stock card keeps for `item_id`: upstream's stocker
/// (`LaserNodeBE.java:1372`) reads `getFilterAmt` of the card's count filter
/// as the stock level. An explicit `/laserio stock` level still wins when set;
/// otherwise the matching count entry supplies it. None means no level, so
/// the card pulls nothing.
pub fn stock_level(explicit: Option<u32>, filter: &SideFilter, item_id: &str) -> Option<u32> {
    explicit.or_else(|| filter.count_amt(item_id))
}

/// The threshold a sensor applies to one filter rule's accepted amount:
/// upstream's `FilterCount` branch (`LaserNodeBE.java:759-779`) reads
/// `getFilterAmt` of the count entry as the required count and the card's
/// `exact` flag to choose at-least vs exactly. When a `Count` rule is present
/// its amount is the threshold and the explicit `CountFilter` contributes only
/// its exactness; other rules keep the port's `/laserio countfilter` int,
/// which carries both amount and exactness.
pub fn sensor_threshold(explicit: Option<CountFilter>, rule: &ItemFilter) -> Option<CountFilter> {
    match rule {
        ItemFilter::Count { count, .. } => Some(CountFilter::new(
            *count,
            explicit.is_some_and(CountFilter::exact),
        )),
        _ => explicit,
    }
}

/// One card's own settings: its filter list (with the allow/deny mode and the
/// sensor and-mode), its insert count cap, its stock level, its sensor count
/// threshold and its card-overclocker count. Upstream keeps every one of them
/// on the card item (its components, and the card's own menu inventory); this
/// port keeps them in the node's block entity keyed by the card's slot - the
/// recorded settings-in-BE deviation - but each card owns its own set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CardSettings {
    filter: SideFilter,
    cap: Option<u32>,
    stock: Option<u32>,
    count: Option<CountFilter>,
    overclocks: u8,
}

impl CardSettings {
    /// Fresh settings: no filter, no cap, no level, no threshold, no
    /// overclockers (upstream's freshly crafted card starts empty).
    pub fn new() -> Self {
        Self::default()
    }

    /// The card's filter list, allow/deny mode and sensor and-mode.
    pub fn filter(&self) -> &SideFilter {
        &self.filter
    }

    /// The same settings with another filter.
    pub fn with_filter(mut self, filter: SideFilter) -> Self {
        self.filter = filter;
        self
    }

    /// The insert card's count cap (`filterCount`), none for uncapped.
    pub const fn cap(&self) -> Option<u32> {
        self.cap
    }

    /// The same settings with another cap (`None` clears it).
    pub fn with_cap(mut self, cap: Option<u32>) -> Self {
        self.cap = cap;
        self
    }

    /// The stock card's level, none for no level.
    pub const fn stock(&self) -> Option<u32> {
        self.stock
    }

    /// The same settings with another stock level (`None` clears it).
    pub fn with_stock(mut self, stock: Option<u32>) -> Self {
        self.stock = stock;
        self
    }

    /// The sensor's count threshold, none for presence only.
    pub const fn count(&self) -> Option<CountFilter> {
        self.count
    }

    /// The same settings with another count threshold (`None` clears it).
    pub fn with_count(mut self, count: Option<CountFilter>) -> Self {
        self.count = count;
        self
    }

    /// The card's overclocker count.
    pub const fn overclocks(&self) -> u8 {
        self.overclocks
    }

    /// The same settings with another overclocker count.
    pub fn with_overclocks(mut self, overclocks: u8) -> Self {
        self.overclocks = overclocks;
        self
    }
}

/// The settings one side's card list has, in slot order: a saved list is
/// truncated or padded to the cards that are really there, so a removed
/// card's settings never linger on the card that shifts into its slot. A save
/// written before settings were per card carries one set for the whole side;
/// the first card owns it (the slot every side-wide command addressed), and
/// the rest start fresh - upstream's per-card components have no side-wide
/// value to inherit.
pub fn settings_for_cards(saved: Vec<CardSettings>, cards: usize) -> Vec<CardSettings> {
    let mut settings: Vec<CardSettings> = saved.into_iter().take(cards).collect();
    settings.resize_with(cards, CardSettings::default);
    settings
}

/// Whether `id` is a namespaced identifier (`namespace:path`, both halves
/// nonempty), the shape a registry id always has.
fn is_namespaced(id: &str) -> bool {
    match id.split_once(':') {
        Some((namespace, path)) => !namespace.is_empty() && !path.is_empty(),
        None => false,
    }
}

/// A count filter's value split into its item id and amount
/// (`minecraft:dirt:5`): the id must be namespaced and the amount a number.
fn id_and_count(value: &str) -> Option<(String, u32)> {
    let (item, count) = value.rsplit_once(':')?;
    if !is_namespaced(item) {
        return None;
    }
    let count = count.parse().ok()?;
    Some((item.to_string(), count))
}

/// The namespace of an item id (`minecraft:dirt` → `minecraft`); an id with
/// no colon is its own namespace.
pub fn namespace_of(item_id: &str) -> &str {
    match item_id.split_once(':') {
        Some((namespace, _)) => namespace,
        None => item_id,
    }
}

/// A channel setting clamped to the range upstream's card screen offers (`Card`
/// never carries an invalid setting, whatever a command or a save says).
fn clamp_channel(channel: i32) -> u8 {
    u8::try_from(channel.clamp(0, i32::from(MAX_CHANNEL))).unwrap_or(MAX_CHANNEL)
}

/// The most cards one side may hold: upstream's nine card slots
/// (`LaserNodeContainer.CARDSLOTS = 9`).
pub const MAX_CARDS_PER_SIDE: usize = 9;

/// How many of a side's cards may operate in one tick with `node_overclockers`
/// installed: upstream's `countCardsHandled > nodeSideCache.overClocker` check
/// admits one card, plus one per node overclocker
/// (`LaserNodeBE.java:215,263,1156`).
pub const fn operating_cards(node_overclockers: u8) -> usize {
    node_overclockers as usize + 1
}

/// The cards one side's saved data carries: the card list is the authority
/// when present; an older save's single `card_<face>` int reads as a one-card
/// list. Both forms are clamped to [`MAX_CARDS_PER_SIDE`].
pub fn cards_from_saved(single: Option<i32>, list: Option<&[i32]>) -> Vec<Card> {
    match list {
        Some(list) => list
            .iter()
            .take(MAX_CARDS_PER_SIDE)
            .map(|saved| Card::from_saved(*saved))
            .collect(),
        None => single
            .map(|saved| vec![Card::from_saved(saved)])
            .unwrap_or_default(),
    }
}

/// The cards one node holds: upstream has nine slots per side; this port keeps
/// a list per side in slot order (the first card is the one the per-side
/// settings and the side's menu describe).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cards {
    sides: [Vec<Card>; FACE_COUNT],
}

impl Default for Cards {
    fn default() -> Self {
        Self::new()
    }
}

impl Cards {
    /// A node with no cards.
    pub fn new() -> Self {
        Cards {
            sides: std::array::from_fn(|_| Vec::new()),
        }
    }

    /// The first card on `face`, if the face has one: the card the per-side
    /// settings and the side's menu describe (upstream's first occupied slot).
    pub fn get(&self, face: Face) -> Option<Card> {
        self.sides.get(face)?.first().copied()
    }

    /// The card at `index` on `face`, if the side holds that many.
    pub fn at(&self, face: Face, index: usize) -> Option<Card> {
        self.sides.get(face)?.get(index).copied()
    }

    /// Every card on `face`, in slot order.
    pub fn list(&self, face: Face) -> &[Card] {
        self.sides.get(face).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The cards with `face` replaced by `card` (or cleared): the one-card
    /// shape older code and saves use.
    pub fn with(self, face: Face, card: Option<Card>) -> Self {
        self.with_list(face, card.into_iter().collect())
    }

    /// The cards with `face` replaced by `list`, clamped to the nine slots.
    pub fn with_list(mut self, face: Face, list: Vec<Card>) -> Self {
        if let Some(slot) = self.sides.get_mut(face) {
            *slot = list.into_iter().take(MAX_CARDS_PER_SIDE).collect();
        }
        self
    }

    /// The cards with `card` appended to `face`'s list, if it has room.
    pub fn push(mut self, face: Face, card: Card) -> Self {
        if let Some(slot) = self.sides.get_mut(face)
            && slot.len() < MAX_CARDS_PER_SIDE
        {
            slot.push(card);
        }
        self
    }

    /// The cards with `face`'s `index` removed (a bad index changes nothing).
    pub fn remove(mut self, face: Face, index: usize) -> Self {
        if let Some(slot) = self.sides.get_mut(face)
            && index < slot.len()
        {
            slot.remove(index);
        }
        self
    }

    /// The cards with `face`'s `index` replaced by `card` (a bad index
    /// changes nothing).
    pub fn replace_at(mut self, face: Face, index: usize, card: Card) -> Self {
        if let Some(slot) = self.sides.get_mut(face)
            && let Some(slot_card) = slot.get_mut(index)
        {
            *slot_card = card;
        }
        self
    }

    /// Every side with its cards in slot order, empty sides included.
    pub fn sides(&self) -> impl Iterator<Item = (Face, &[Card])> + '_ {
        self.sides
            .iter()
            .enumerate()
            .map(|(face, list)| (face, list.as_slice()))
    }

    /// Every card this node holds, in side then slot order.
    pub fn cards(&self) -> impl Iterator<Item = (Face, Card)> + '_ {
        self.sides
            .iter()
            .enumerate()
            .flat_map(|(face, list)| list.iter().map(move |card| (face, *card)))
    }

    /// How many cards the node holds.
    pub fn count(&self) -> usize {
        self.sides.iter().map(Vec::len).sum()
    }

    /// Whether the node has no cards at all.
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// How many of `face`'s cards may operate this tick with
    /// `node_overclockers` installed (never more than the side holds).
    pub fn operating(&self, face: Face, node_overclockers: u8) -> usize {
        let held = self.list(face).len();
        held.min(operating_cards(node_overclockers))
    }
}

/// The rows a node's menu opens with: a chest-like menu of `MENU_ROWS * 9`
/// display slots, the player's inventory beneath them (`open_menu`).
pub const MENU_ROWS: u8 = 3;

/// The menu's display slot count; the player's inventory follows it.
pub const MENU_SIZE: usize = MENU_ROWS as usize * 9;

/// The menu item that stands for a side carrying a card.
pub const MENU_CARD_ITEM: &str = "laserio:card_item";
/// The mode chip: its count is the transfer mode's index (1 insert .. 6 rsin).
pub const MENU_MODE_ITEM: &str = "laserio:logic_chip";
/// The amount setting: its count is the card's amount (1..=64).
pub const MENU_AMOUNT_ITEM: &str = "minecraft:redstone";
/// The channel setting: its count is the channel plus one (1..=16).
pub const MENU_CHANNEL_ITEM: &str = "minecraft:repeater";
/// The overclocker setting: its count is the count plus one (1..=5).
pub const MENU_OVERCLOCK_ITEM: &str = "minecraft:sugar";
/// The redstone gate setting: its count is the gate plus one (1..=3).
pub const MENU_GATE_ITEM: &str = "minecraft:lever";
/// The card selector: its count is the addressed card index plus one.
pub const MENU_INDEX_ITEM: &str = "minecraft:paper";
/// The node-overclocker slot's item: its count is the side's installed node
/// overclockers (upstream's `OverclockerNode` stack in the ninth handler slot).
pub const MENU_NODE_OVERCLOCK_ITEM: &str = "laserio:overclocker_node";

/// The slot of the selected side's mode chip.
pub const MENU_MODE_SLOT: usize = 9;
/// The slot of the selected side's amount setting.
pub const MENU_AMOUNT_SLOT: usize = 10;
/// The slot of the selected side's channel setting.
pub const MENU_CHANNEL_SLOT: usize = 11;
/// The slot of the selected side's overclocker setting.
pub const MENU_OVERCLOCK_SLOT: usize = 12;
/// The slot of the selected side's redstone gate setting.
pub const MENU_GATE_SLOT: usize = 13;
/// The slot of the selected side's card selector: its count is the addressed
/// card index plus one, and a click moves to the next card on that side.
pub const MENU_CARD_SLOT: usize = 14;
/// The slot of the selected side's node-overclocker stack: upstream's ninth
/// handler slot, added beside the card grid (`LaserNodeContainer`
/// `addSlotRange(handler, 9, 152, 78, 1, 18)`; `LaserNodeItemHandler`
/// accepts only an `OverclockerNode` there and `getSlotLimit(9)` is eight).
/// Its count is the side's installed node overclockers, and the slot is empty
/// at zero. A click puts one in or takes one out.
pub const MENU_NODE_OVERCLOCK_SLOT: usize = 15;

/// The overclocker count that already reaches the one-tick floor
/// (`operation_delay` stops changing there), so the menu cycles 0..=4.
pub const OVERCLOCK_CYCLE: u8 = 4;

/// The three redstone gates a card's saved integer can carry (off, low, high).
const GATE_MODES: u8 = 3;

/// What one click on a node-menu slot does. The six side slots select the
/// side the settings row edits; the settings slots change one value each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    /// Show this side's card and settings (`FACE_NAMES` order, 0..6).
    Select(Face),
    /// Open the addressed card's own menu on this side (a right click on its
    /// side slot, as upstream's `LaserNodeSlot` opens the clicked card).
    OpenCard(Face),
    /// Move the selected side's card to the next transfer mode.
    CycleMode,
    /// Raise the selected side's amount by one, wrapping at a full stack.
    BumpAmount,
    /// Raise the selected side's channel by one, wrapping at 15.
    BumpChannel,
    /// Add one card overclocker, wrapping at the delay floor.
    BumpOverclock,
    /// Move the selected side's redstone gate on by one, wrapping.
    CycleGate,
    /// Address the next card on the selected side, wrapping at its count.
    BumpCard,
    /// Put one node overclocker into the selected side's ninth slot, or take
    /// one out of it.
    NodeOverclocker,
}

/// The left mouse button's number in a menu click (`MenuClickedEvent.button`).
pub const LEFT_BUTTON: i32 = 0;
/// The right mouse button's number in a menu click.
pub const RIGHT_BUTTON: i32 = 1;

/// What a click on `slot` does; `None` for the player's inventory slots and
/// for the outside click (-999).
pub fn menu_action(slot: usize) -> Option<MenuAction> {
    if slot < FACE_COUNT {
        return Some(MenuAction::Select(slot));
    }
    match slot {
        MENU_MODE_SLOT => Some(MenuAction::CycleMode),
        MENU_AMOUNT_SLOT => Some(MenuAction::BumpAmount),
        MENU_CHANNEL_SLOT => Some(MenuAction::BumpChannel),
        MENU_OVERCLOCK_SLOT => Some(MenuAction::BumpOverclock),
        MENU_GATE_SLOT => Some(MenuAction::CycleGate),
        MENU_CARD_SLOT => Some(MenuAction::BumpCard),
        MENU_NODE_OVERCLOCK_SLOT => Some(MenuAction::NodeOverclocker),
        _ => None,
    }
}

/// What a click with `button` on `slot` of the node menu does: a right click on
/// a side slot opens that side's addressed card menu ([`MenuAction::OpenCard`])
/// where any other click keeps [`menu_action`]'s meaning.
pub fn menu_click(button: i32, slot: usize) -> Option<MenuAction> {
    match (menu_action(slot), button) {
        (Some(MenuAction::Select(face)), RIGHT_BUTTON) => Some(MenuAction::OpenCard(face)),
        (action, _) => action,
    }
}

/// The card index a right-click on `clicked` opens: the selected side's
/// addressed index, healed to its card count; another side starts at its first
/// card, as a left click's side switch resets the selector. A side holding no
/// card has no index to open.
pub fn card_menu_index(selected: Face, index: usize, clicked: Face, cards: usize) -> usize {
    if clicked != selected || cards == 0 {
        0
    } else {
        index.min(cards - 1)
    }
}

/// The next transfer mode in the menu's cycle (upstream's six modes).
pub const fn next_mode(mode: TransferMode) -> TransferMode {
    match mode {
        TransferMode::Insert => TransferMode::Extract,
        TransferMode::Extract => TransferMode::Stock,
        TransferMode::Stock => TransferMode::Sensor,
        TransferMode::Sensor => TransferMode::RsOut,
        TransferMode::RsOut => TransferMode::RsIn,
        TransferMode::RsIn => TransferMode::Insert,
    }
}

/// The amount after one click: 1..=64, wrapping to one at a full stack.
pub const fn bump_amount(amount: u32) -> u32 {
    amount % MAX_AMOUNT + 1
}

/// The channel after one click: 0..=15, wrapping.
pub const fn bump_channel(channel: u8) -> u8 {
    (channel + 1) % (MAX_CHANNEL + 1)
}

/// The overclocker count after one click: 0..=4, wrapping at the delay floor.
pub const fn bump_overclock(overclockers: u8) -> u8 {
    if overclockers >= OVERCLOCK_CYCLE {
        0
    } else {
        overclockers + 1
    }
}

/// The redstone gate after one click: off -> low -> high -> off.
pub const fn next_gate(gate: u8) -> u8 {
    (gate + 1) % GATE_MODES
}

/// The card index after one click on the selector: it wraps at the side's card
/// count, and a side with fewer than two cards stays on the first. A stale
/// index larger than the side heals to the first card.
pub const fn next_card_index(index: usize, cards: usize) -> usize {
    if cards < 2 { 0 } else { (index + 1) % cards }
}

/// The index the mode chip shows for a mode (1..=6, insert first).
const fn mode_index(mode: TransferMode) -> u32 {
    match mode {
        TransferMode::Insert => 1,
        TransferMode::Extract => 2,
        TransferMode::Stock => 3,
        TransferMode::Sensor => 4,
        TransferMode::RsOut => 5,
        TransferMode::RsIn => 6,
    }
}

/// One stack the node menu shows: the item id and its count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuEntry {
    pub item: &'static str,
    pub count: u32,
}

/// The stacks the node menu shows: each side's cards (the side slot's count is
/// how many it holds) in its side slot, then the selected side's addressed
/// card's settings (mode chip, amount, channel, overclocker, gate), the card
/// selector and the selected side's node-overclocker stack. A selected side
/// with no card shows no settings; an index past the cards that side holds
/// clamps to its last card. The node-overclocker slot is the node's, so it
/// shows (when the side holds any) even with no card there.
pub fn menu_entries(
    cards: &Cards,
    overclockers: u8,
    node_overclockers: u8,
    selected: Face,
    index: usize,
) -> Vec<Option<MenuEntry>> {
    let mut entries = vec![None; MENU_SIZE];
    for (face, list) in cards.sides() {
        if !list.is_empty() {
            entries[face] = Some(MenuEntry {
                item: MENU_CARD_ITEM,
                count: u32::try_from(list.len()).unwrap_or(u32::MAX),
            });
        }
    }
    if node_overclockers > 0 {
        entries[MENU_NODE_OVERCLOCK_SLOT] = Some(MenuEntry {
            item: MENU_NODE_OVERCLOCK_ITEM,
            count: u32::from(node_overclockers),
        });
    }
    let held = cards.list(selected).len();
    if held == 0 {
        return entries;
    }
    let index = index.min(held - 1);
    let Some(card) = cards.at(selected, index) else {
        return entries;
    };
    entries[MENU_CARD_SLOT] = Some(MenuEntry {
        item: MENU_INDEX_ITEM,
        count: u32::try_from(index + 1).unwrap_or(u32::MAX),
    });
    entries[MENU_MODE_SLOT] = Some(MenuEntry {
        item: MENU_MODE_ITEM,
        count: mode_index(card.mode()),
    });
    entries[MENU_AMOUNT_SLOT] = Some(MenuEntry {
        item: MENU_AMOUNT_ITEM,
        count: card.amount(),
    });
    entries[MENU_CHANNEL_SLOT] = Some(MenuEntry {
        item: MENU_CHANNEL_ITEM,
        count: u32::from(card.channel()) + 1,
    });
    entries[MENU_OVERCLOCK_SLOT] = Some(MenuEntry {
        item: MENU_OVERCLOCK_ITEM,
        count: u32::from(overclockers.min(OVERCLOCK_CYCLE)) + 1,
    });
    entries[MENU_GATE_SLOT] = Some(MenuEntry {
        item: MENU_GATE_ITEM,
        count: u32::from(card.rs_gate()) + 1,
    });
    entries
}

/// The rows a card's own menu opens with: upstream's `CardItemContainer`
/// holds 2 fixed slots (the card, the overclocker) and 15 filter slots, so a
/// two-row menu shows them all and the amount rides in the spare 18th slot.
pub const CARD_MENU_ROWS: u8 = 2;

/// The card menu's display slot count; the player's inventory follows it.
pub const CARD_MENU_SIZE: usize = CARD_MENU_ROWS as usize * 9;

/// The slot of the card itself (upstream's first fixed slot).
pub const CARD_MENU_CARD_SLOT: usize = 0;
/// The slot of the card's overclocker (upstream's second fixed slot).
pub const CARD_MENU_OVERCLOCK_SLOT: usize = 1;
/// The first of the filter slots (upstream's `FILTERSLOTS` start at slot 2).
pub const CARD_MENU_FILTER_SLOT: usize = 2;
/// How many filter slots the menu offers (upstream's `FILTERSLOTS`).
pub const CARD_MENU_FILTER_SLOTS: usize = 15;
/// The amount setting: the 18th slot of the two-row menu (upstream's amount
/// is a screen button, not a container slot - a recorded deviation).
pub const CARD_MENU_AMOUNT_SLOT: usize = 17;

/// The menu item that stands for the card itself.
pub const CARD_MENU_CARD_ITEM: &str = "laserio:card_item";
/// The overclocker item the card menu's second fixed slot shows and takes:
/// upstream's `CardOverclockSlot` accepts only an `OverclockerCard`.
pub const CARD_MENU_OVERCLOCK_ITEM: &str = "laserio:overclocker_card";
/// The amount setting: its count is the card's amount (1..=64).
pub const CARD_MENU_AMOUNT_ITEM: &str = "minecraft:redstone";
/// The marker a filter entry shows when it is not a basic item filter.
pub const CARD_MENU_FILTER_MARKER: &str = "minecraft:name_tag";

/// What one click on a card-menu slot does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardMenuAction {
    /// Move the card-menu overclocker slot: a plain click inserts or removes
    /// one, a shift-click moves the whole stack, a hotbar key swaps it.
    Overclocker,
    /// Raise the card's amount by one, wrapping at a full stack.
    BumpAmount,
    /// Take out or put in filter entry `index` (`0..CARD_MENU_FILTER_SLOTS`).
    ToggleFilter(usize),
}

/// What a click on `slot` of the card menu does; `None` for the card display,
/// the player's inventory slots and the outside click (-999).
pub fn card_menu_action(slot: usize) -> Option<CardMenuAction> {
    if let Some(index) = slot
        .checked_sub(CARD_MENU_FILTER_SLOT)
        .filter(|index| *index < CARD_MENU_FILTER_SLOTS)
    {
        return Some(CardMenuAction::ToggleFilter(index));
    }
    match slot {
        CARD_MENU_OVERCLOCK_SLOT => Some(CardMenuAction::Overclocker),
        CARD_MENU_AMOUNT_SLOT => Some(CardMenuAction::BumpAmount),
        _ => None,
    }
}

/// One stack the card menu shows: the item id and its count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardMenuEntry {
    pub item: String,
    pub count: u32,
}

/// The marker item a filter entry shows as: a basic entry shows the item it
/// filters, every other kind the one marker.
fn filter_marker(rule: &ItemFilter) -> String {
    match rule {
        ItemFilter::Item(id) => id.clone(),
        _ => CARD_MENU_FILTER_MARKER.to_string(),
    }
}

/// The stacks the card menu shows: the card, its overclocker stack, one
/// marker per filter entry in the filter slots, and the amount.
pub fn card_menu_entries(
    card: Card,
    overclocks: u8,
    rules: &[ItemFilter],
) -> Vec<Option<CardMenuEntry>> {
    let mut entries = vec![None; CARD_MENU_SIZE];
    entries[CARD_MENU_CARD_SLOT] = Some(CardMenuEntry {
        item: CARD_MENU_CARD_ITEM.to_string(),
        count: 1,
    });
    // The overclocker slot is item-backed, empty at zero (upstream's
    // CardOverclockSlot over the card's handler).
    entries[CARD_MENU_OVERCLOCK_SLOT] = if overclocks > 0 {
        Some(CardMenuEntry {
            item: CARD_MENU_OVERCLOCK_ITEM.to_string(),
            count: u32::from(overclocks.min(MAX_CARD_OVERCLOCKERS)),
        })
    } else {
        None
    };
    for (index, rule) in rules.iter().take(CARD_MENU_FILTER_SLOTS).enumerate() {
        entries[CARD_MENU_FILTER_SLOT + index] = Some(CardMenuEntry {
            item: filter_marker(rule),
            count: 1,
        });
    }
    entries[CARD_MENU_AMOUNT_SLOT] = Some(CardMenuEntry {
        item: CARD_MENU_AMOUNT_ITEM.to_string(),
        count: card.amount(),
    });
    entries
}

/// The filter list after a click on filter slot `index`: an occupied slot
/// takes its entry out (upstream takes the filter item out of its slot), an
/// empty one puts in the first palette item the list does not already hold
/// (upstream puts a filter item in). The palette is the distinct item ids of
/// the inventory on the card's side, in slot order. An out-of-range index or
/// an exhausted palette changes nothing.
pub fn toggle_filter(rules: &[ItemFilter], index: usize, palette: &[String]) -> Vec<ItemFilter> {
    if index >= CARD_MENU_FILTER_SLOTS {
        return rules.to_vec();
    }
    if index < rules.len() {
        let mut next = rules.to_vec();
        next.remove(index);
        return next;
    }
    let held: Vec<&str> = rules
        .iter()
        .filter_map(|rule| match rule {
            ItemFilter::Item(id) => Some(id.as_str()),
            _ => None,
        })
        .collect();
    let Some(id) = palette.iter().find(|id| !held.contains(&id.as_str())) else {
        return rules.to_vec();
    };
    let mut next = rules.to_vec();
    next.push(ItemFilter::Item((*id).clone()));
    next
}

/// The player inventory slots every chest menu appends after its own.
pub const MENU_PLAYER_SLOTS: usize = 36;

/// One of the port's menus the custom GUI decorates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiScreen {
    /// The node's three-row menu.
    Node,
    /// One side's two-row card menu.
    Card,
}

/// A control the custom GUI draws beside one of the port's menus: a button in
/// GUI pixels and the menu slot a press on it acts on, as a slot click does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuiControl {
    /// The button's rectangle `[x, y, width, height]` in GUI pixels.
    pub rect: [f32; 4],
    /// The menu slot a press on it acts on.
    pub slot: usize,
    /// The button's label, as it is drawn.
    pub label: &'static str,
}

/// The side tabs' labels, in `FACE_NAMES` order.
pub const GUI_FACE_LABELS: [&str; FACE_COUNT] = ["D", "U", "N", "S", "W", "E"];

/// The width and height of one drawn control.
const GUI_CONTROL: f32 = 18.0;
/// The gap between a control column and the panel beside it.
const GUI_GAP: f32 = 4.0;
/// A chest panel's vanilla width.
const GUI_PANEL_WIDTH: f32 = 176.0;
/// A chest menu's first slot sits this far right of its panel's left edge.
const GUI_PANEL_LEFT_SLOT: f32 = 8.0;
/// A chest menu's first slot sits this far below its panel's top edge.
const GUI_PANEL_TOP_SLOT: f32 = 18.0;

/// Which of the port's menus, if any, a menu with `slot_count` slots and the
/// first slot item ids `ids` is.
///
/// The card menu shows the card in its first slot (its overclocker slot is
/// item-backed and may be empty); the node menu shows a card in a side slot.
/// Any other chest menu of the same size is not one of the port's (a player's
/// own chest holding those exact items is the only ambiguity).
pub fn gui_screen(slot_count: usize, ids: &[Option<&str>]) -> Option<GuiScreen> {
    let at = |slot: usize| ids.get(slot).copied().flatten();
    if slot_count == CARD_MENU_SIZE + MENU_PLAYER_SLOTS
        && at(CARD_MENU_CARD_SLOT) == Some(CARD_MENU_CARD_ITEM)
    {
        return Some(GuiScreen::Card);
    }
    if slot_count == MENU_SIZE + MENU_PLAYER_SLOTS
        && (0..FACE_COUNT).any(|face| at(face) == Some(MENU_CARD_ITEM))
    {
        return Some(GuiScreen::Node);
    }
    None
}

/// One column of controls, stacked from the panel's `top`, for the entries
/// `(slot, label)` whose slot the menu shows (a hidden slot has no control).
fn gui_column(
    boxes: &[Option<[f32; 4]>],
    x: f32,
    top: f32,
    entries: impl IntoIterator<Item = (usize, &'static str)>,
) -> Vec<GuiControl> {
    let mut controls: Vec<GuiControl> = Vec::new();
    for (slot, label) in entries {
        if boxes.get(slot).copied().flatten().is_none() {
            continue;
        }
        let row = controls.len() as f32;
        controls.push(GuiControl {
            rect: [
                x,
                top + GUI_GAP + row * (GUI_CONTROL + 2.0),
                GUI_CONTROL,
                GUI_CONTROL,
            ],
            slot,
            label,
        });
    }
    controls
}

/// The controls the custom GUI draws for `screen`, from its container slots'
/// boxes in menu order (`[x, y, 16, 16]` in GUI pixels): one side tab beside
/// each side slot of the node menu, and one button per settings slot.
///
/// Every column sits outside the panel, so a press on a control is over no
/// slot and cannot also be a slot click. A panel too close to the window edge
/// leaves its columns off-screen (unreachable, not misplaced).
pub fn gui_controls(screen: GuiScreen, boxes: &[Option<[f32; 4]>]) -> Vec<GuiControl> {
    let Some([first_x, first_y, ..]) = boxes.first().copied().flatten() else {
        return Vec::new();
    };
    let (left, top) = (first_x - GUI_PANEL_LEFT_SLOT, first_y - GUI_PANEL_TOP_SLOT);
    let (left_column, right_column) = (
        left - GUI_CONTROL - GUI_GAP,
        left + GUI_PANEL_WIDTH + GUI_GAP,
    );
    match screen {
        GuiScreen::Node => {
            let mut controls = gui_column(
                boxes,
                left_column,
                top,
                GUI_FACE_LABELS
                    .iter()
                    .enumerate()
                    .map(|(face, label)| (face, *label)),
            );
            controls.extend(gui_column(
                boxes,
                right_column,
                top,
                [
                    (MENU_MODE_SLOT, "M>"),
                    (MENU_AMOUNT_SLOT, "A+"),
                    (MENU_OVERCLOCK_SLOT, "O+"),
                    (MENU_CARD_SLOT, "C>"),
                ],
            ));
            controls
        }
        GuiScreen::Card => gui_column(
            boxes,
            right_column,
            top,
            [
                (CARD_MENU_OVERCLOCK_SLOT, "O+"),
                (CARD_MENU_AMOUNT_SLOT, "A+"),
            ],
        ),
    }
}

/// The control of `controls` under `at` (GUI pixels), if any.
pub fn gui_control_at(controls: &[GuiControl], at: [f32; 2]) -> Option<GuiControl> {
    controls.iter().copied().find(|control| {
        let [x, y, width, height] = control.rect;
        at[0] >= x && at[0] < x + width && at[1] >= y && at[1] < y + height
    })
}

/// An inventory a network can move into: the block that reaches it and the
/// side through which it reaches it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Endpoint {
    pub laser: Pos,
    pub face: Face,
}

/// Which extract cards a destination serves. Upstream matches an extract card to
/// the insert cards of its **own channel**; a connector carries no card, so it
/// relays for every channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Service {
    /// A connector's side: it relays whatever reaches it.
    AnyChannel,
    /// A node's insert card: only the channel the card is set to.
    Channel(u8),
}

impl Service {
    /// Whether a card on `channel` may send into this destination.
    pub const fn accepts(self, channel: u8) -> bool {
        match self {
            Self::AnyChannel => true,
            Self::Channel(served) => served == channel,
        }
    }

    /// The channel this destination serves, `None` for a relay.
    pub const fn channel(self) -> Option<u8> {
        match self {
            Self::AnyChannel => None,
            Self::Channel(served) => Some(served),
        }
    }
}

/// An [`Endpoint`] together with the cards it serves, which is what an operation
/// asks before it moves anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Destination {
    pub at: Endpoint,
    pub service: Service,
    /// The slot of the node card that serves this destination, `None` for a
    /// connector's relay: each card carries its own filter and cap, so an
    /// operation must know which one it is inserting through.
    pub card: Option<usize>,
}

/// A card's operation phase, from its block, side and delay: it spreads a
/// level's cards over the cadence instead of moving them all on one tick
/// (upstream ticks each card on its own `remainingSleep` counter, which a
/// block-entity write inside the tick would lose at this pin). The delay comes
/// from the side's overclockers ([`operation_delay`]).
pub fn phase_of(pos: Pos, face: Face, delay: u64) -> u64 {
    let delay = delay.max(MIN_OPERATION_TICK_DELAY);
    (i64::from(pos[0]) + i64::from(pos[1]) + i64::from(pos[2]) + face as i64)
        .rem_euclid(delay as i64) as u64
}

/// Whether this tick is the card's operation tick, for a card whose period is
/// `delay` ticks.
pub fn is_operation_tick(game_time: u64, phase: u64, delay: u64) -> bool {
    let delay = delay.max(MIN_OPERATION_TICK_DELAY);
    game_time.wrapping_add(phase).is_multiple_of(delay)
}

/// The ticks between two operations of a card with `overclockers` installed:
/// upstream's `PacketUpdateCard` floor, `max(20 - overclockerCount * 5, 1)`.
/// Upstream keeps the delay a card setting the GUI clamps to that floor; this
/// port has no card screen, so the count is the setting and the floor is the
/// delay (recorded deviation in `notes.md`).
pub fn operation_delay(overclockers: u8) -> u64 {
    OPERATION_TICK_DELAY
        .saturating_sub(OVERCLOCK_STEP.saturating_mul(u64::from(overclockers)))
        .max(MIN_OPERATION_TICK_DELAY)
}

/// The items one operation may move: the card's amount setting, capped by
/// the overclocker ceiling `max(overclockers * 16, 8)` - upstream's
/// `PacketUpdateCard` clamp of `CardItem.getItemExtractAmt` (the card
/// screen's amount button uses the same ceiling as its maximum). The ceiling
/// is applied per use: this port has no card screen, so the saved setting is
/// kept and installing overclockers raises what one operation may move.
pub const fn extract_amount(amount: u32, overclockers: u8) -> u32 {
    let ceiling = if overclockers == 0 {
        8
    } else {
        16u32 * overclockers as u32
    };
    if amount < ceiling { amount } else { ceiling }
}

/// The overclocker count a saved int carries, clamped to a valid count (a
/// damaged save reads as none rather than as an impossible stack).
pub fn clamp_overclock(saved: i32) -> u8 {
    u8::try_from(saved.clamp(0, i32::from(MAX_OVERCLOCKERS))).unwrap_or(0)
}

/// The overclocker count after installing one item: one more, capped at
/// `limit`, the slot's stack limit ([`MAX_NODE_OVERCLOCKERS`] on the node's
/// ninth slot, [`MAX_CARD_OVERCLOCKERS`] on a card's).
pub const fn install_overclocker(installed: u8, limit: u8) -> u8 {
    if installed >= limit {
        limit
    } else {
        installed + 1
    }
}

/// The node-overclocker count a saved int carries, clamped to the ninth slot's
/// stack limit (a damaged save reads as none rather than as an impossible
/// stack).
pub fn clamp_node_overclock(saved: i32) -> u8 {
    u8::try_from(saved.clamp(0, i32::from(MAX_NODE_OVERCLOCKERS))).unwrap_or(0)
}

/// What a click on an item-backed overclocker slot does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverclockAction {
    /// The carried stack holds an overclocker and the slot has room: put one
    /// in.
    Insert,
    /// Nothing is carried and the slot holds one: take one out.
    Remove,
    /// Change nothing: another item is carried, the slot is full, or it is
    /// empty.
    Nothing,
}

/// What a click on an item-backed overclocker slot does: `carried` is the
/// item id of the stack the click carries (the cursor's, else the one found in
/// the player's hand or inventory), `overclocker` the slot's item id,
/// `installed` the slot's count and `limit` its stack limit. Upstream's ninth
/// node slot takes the carried `OverclockerNode` up to `getSlotLimit(9) = 8`
/// and gives one back on an empty cursor; a card's slot takes an
/// `OverclockerCard` up to four the same way.
pub fn overclock_click(
    carried: Option<&str>,
    overclocker: &str,
    installed: u8,
    limit: u8,
) -> OverclockAction {
    match carried {
        Some(item) if item == overclocker && install_overclocker(installed, limit) != installed => {
            OverclockAction::Insert
        }
        Some(_) => OverclockAction::Nothing,
        None if installed > 0 => OverclockAction::Remove,
        None => OverclockAction::Nothing,
    }
}

/// What a plain click with an empty cursor moves out of an overclocker slot
/// onto it: the whole stack, as vanilla's pickup takes all of a slot's stack
/// (the slot keeps nothing).
pub const fn pickup_count(installed: u8) -> u32 {
    installed as u32
}

/// A menu click's `mode` ids, as `MenuClickedEvent.mode` carries vanilla's
/// `ClickType` ordinal: a plain pickup.
pub const PICKUP_MODE: i32 = 0;
/// A shift-click's quick move (`ClickType.QUICK_MOVE`).
pub const QUICK_MOVE_MODE: i32 = 1;
/// A hotbar key's swap with a hotbar slot (`ClickType.SWAP`), the key's
/// hotbar index in the click's `button`.
pub const SWAP_MODE: i32 = 2;

/// What a shift-click on an item-backed overclocker slot moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverclockQuickMove {
    /// Move this many out of the slot into the player's inventory.
    TakeOut {
        /// How many the slot holds.
        count: u8,
    },
    /// Move this many into the slot from the carried stack.
    PutIn {
        /// How many go in: the carried count, capped by the slot's limit.
        count: u8,
    },
    /// Change nothing.
    Nothing,
}

/// What a shift-click (`mode` [`QUICK_MOVE_MODE`]) on an item-backed
/// overclocker slot does. A slot holding items gives them all to the
/// inventory (upstream's `quickMoveStack` from the handler slot); an empty
/// slot takes as much of a carried overclocker stack as its `limit` allows
/// (upstream's from the inventory), `carried_count` being that stack's count.
/// Nothing for another item or an empty carried stack.
pub fn overclock_quick_move(
    installed: u8,
    carried: Option<&str>,
    carried_count: u32,
    overclocker: &str,
    limit: u8,
) -> OverclockQuickMove {
    if installed > 0 {
        return OverclockQuickMove::TakeOut { count: installed };
    }
    let room = limit.saturating_sub(installed);
    match carried {
        Some(item) if item == overclocker => {
            let count = u8::try_from(carried_count.min(u32::from(room))).unwrap_or(room);
            if count == 0 {
                OverclockQuickMove::Nothing
            } else {
                OverclockQuickMove::PutIn { count }
            }
        }
        _ => OverclockQuickMove::Nothing,
    }
}

/// What a hotbar-key click on an item-backed overclocker slot exchanged: the
/// two counts after the swap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverclockSwap {
    /// The overclocker count the slot holds after the swap.
    pub installed: u8,
    /// The overclocker count the hotbar slot holds after the swap.
    pub hotbar: u8,
}

/// What a hotbar-key click (`mode` [`SWAP_MODE`], `button` the hotbar index)
/// on an item-backed overclocker slot does: the slot's stack and that hotbar
/// slot's exchange, as vanilla's `Slot.swap`. `hotbar` is that slot's stack
/// (item id, count) and `limit` the menu slot's stack limit. None when the
/// hotbar stack is another item or holds more than the slot takes - the
/// slot's `mayPlace` refuses it - or when the saved count is already past the
/// slot's limit (there is no stack to swap) - so the swap never loses an item.
pub fn overclock_swap(
    installed: u8,
    hotbar: Option<(&str, u32)>,
    overclocker: &str,
    limit: u8,
) -> Option<OverclockSwap> {
    if installed > limit {
        return None;
    }
    let incoming = match hotbar {
        None => 0,
        Some((item, count)) if item == overclocker => {
            if count > u32::from(limit) {
                return None;
            }
            u8::try_from(count).ok()?
        }
        Some(_) => return None,
    };
    Some(OverclockSwap {
        installed: incoming,
        hotbar: installed,
    })
}

/// A menu click's `mode` for a quick-craft drag (`ClickType.QUICK_CRAFT`): a
/// drag over two or more slots arrives as a start click, one click per crossed
/// slot and an end click (a drag over one slot is a plain pickup).
pub const DRAG_MODE: i32 = 5;

/// The drag type and phase a quick-craft click's `button` packs: vanilla puts
/// the phase in the low two bits (0 start, 1 add slot, 2 end) and the type
/// above them (0 left, 1 right, 2 creative fill).
pub fn drag_stage(button: i32) -> (u8, u8) {
    (
        u8::try_from((button >> 2) & 3).unwrap_or(0),
        u8::try_from(button & 3).unwrap_or(0),
    )
}

/// A quick-craft drag in progress on one menu: its type and the slots the
/// pointer crossed, in order (vanilla's `quickCraftSlots`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Drag {
    kind: u8,
    slots: Vec<usize>,
}

impl Drag {
    /// The drag a start click (phase 0) begins: `button` is the click's and
    /// `carried` the cursor stack's count, because a drag needs something to
    /// spread. An unknown type (3) or an empty cursor starts nothing.
    pub fn start(button: i32, carried: u32) -> Option<Drag> {
        let (kind, _) = drag_stage(button);
        if carried == 0 || kind >= 3 {
            return None;
        }
        Some(Drag {
            kind,
            slots: Vec::new(),
        })
    }

    /// Cross a slot: once each, as vanilla's `quickCraftSlots` set does.
    pub fn add(&mut self, slot: usize) {
        if !self.slots.contains(&slot) {
            self.slots.push(slot);
        }
    }

    /// The slots crossed so far.
    pub fn slots(&self) -> &[usize] {
        &self.slots
    }

    /// The stack count the drag places in `slot` when it ends: vanilla's
    /// `getQuickCraftPlaceCount` for the drag's type (left shares the carried
    /// count between the crossed slots, right gives one each, creative fill
    /// fills to the slot's limit), capped by what the cursor carries and by
    /// the slot's room. Zero for a slot the drag never crossed. A one-slot
    /// drag never reaches here (the client re-runs it as a plain pickup); the
    /// one-item answer is the conservative fallback.
    pub fn install(&self, slot: usize, carried: u32, installed: u8, limit: u8) -> u8 {
        if carried == 0 || !self.slots.contains(&slot) {
            return 0;
        }
        let place = if self.slots.len() <= 1 {
            1
        } else {
            match self.kind {
                0 => carried / self.slots.len() as u32,
                1 => 1,
                2 => u32::from(limit),
                _ => 0,
            }
        };
        let room = u32::from(limit.saturating_sub(installed));
        u8::try_from(place.min(carried).min(room)).unwrap_or(0)
    }
}

/// The node-overclocker share a quick-craft drag places in the node menu's
/// overclocker slot when it ends: vanilla's distribution for the drag's type
/// over the crossed slots ([`Drag::install`]), capped by the slot's
/// [`MAX_NODE_OVERCLOCKERS`]. Zero when the drag never crossed the slot.
pub fn node_drag_install(drag: &Drag, carried: u32, installed: u8) -> u8 {
    drag.install(
        MENU_NODE_OVERCLOCK_SLOT,
        carried,
        installed,
        MAX_NODE_OVERCLOCKERS,
    )
}

/// The order one operation tries the destinations that serve `channel` in: block
/// position then side, so the same network always gives the same order and the
/// source endpoint is never a destination of itself. A destination on another
/// channel is not asked at all — upstream hands an extract card's stack only to
/// insert cards of its own channel, and an operation with no match extracts
/// nothing.
pub fn destination_order(
    destinations: &[Destination],
    source: Endpoint,
    channel: u8,
) -> Vec<usize> {
    let mut order: Vec<usize> = (0..destinations.len())
        .filter(|&index| {
            destinations[index].at != source && destinations[index].service.accepts(channel)
        })
        .collect();
    order.sort_by_key(|&index| destinations[index].at);
    order
}

/// Run one operation's budget down the destination `order`: each destination
/// takes what it can, and the rest goes to the next. Returns how much moved,
/// never more than `budget`. An empty `order` moves nothing and asks no one,
/// which is why a card with no destination does not extract at all.
pub fn spend_budget(
    budget: u32,
    order: &[usize],
    mut insert: impl FnMut(usize, u32) -> u32,
) -> u32 {
    let mut spent = 0;
    for &index in order {
        let remaining = budget - spent;
        if remaining == 0 {
            break;
        }
        spent += insert(index, remaining).min(remaining);
    }
    spent
}

/// The furthest two laser blocks may be paired, in blocks: upstream's
/// `LaserWrench.maxDistance`.
pub const LINK_RANGE: i32 = 8;

/// Whether two positions are within the wrench's pairing range: upstream's
/// `BlockPos.closerThan(pos, maxDistance)`, a strict Euclidean bound (exactly
/// eight blocks away is already refused).
pub fn link_allowed(from: Pos, to: Pos) -> bool {
    let [dx, dy, dz] = [
        i64::from(to[0]) - i64::from(from[0]),
        i64::from(to[1]) - i64::from(from[1]),
        i64::from(to[2]) - i64::from(from[2]),
    ];
    let range = i64::from(LINK_RANGE);
    dx * dx + dy * dy + dz * dz < range * range
}

/// A dimension-qualified position: upstream's `GlobalPos`, the site one end of
/// a link stands at. An advanced connector saves its partner with the
/// dimension key, so a pair can span levels.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GlobalPos {
    /// The dimension's id, e.g. `minecraft:the_nether`.
    pub dimension: String,
    /// The block position in that dimension.
    pub pos: Pos,
}

impl GlobalPos {
    /// A site at `pos` in `dimension`.
    pub fn new(dimension: impl Into<String>, pos: Pos) -> GlobalPos {
        GlobalPos {
            dimension: dimension.into(),
            pos,
        }
    }
}

/// What limits a pair: the ordinary wrench's reach, or an advanced
/// connector's freedom to pair "despite distance" across dimensions
/// (upstream `LaserWrench.use`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkReach {
    /// Same dimension and within [`LINK_RANGE`] blocks.
    Wrench,
    /// No limit: two advanced connectors pair wherever they are.
    Advanced,
}

/// Whether `to` is reachable from `from` under `reach`.
pub fn link_reachable(from: &GlobalPos, to: &GlobalPos, reach: LinkReach) -> bool {
    match reach {
        LinkReach::Advanced => true,
        LinkReach::Wrench => from.dimension == to.dimension && link_allowed(from.pos, to.pos),
    }
}

/// What one wrench click decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkAction {
    /// Nothing was pending: this block is now the one to pair with.
    Pending { at: GlobalPos },
    /// The same block was clicked twice: the pending choice is cleared.
    Cancelled { at: GlobalPos },
    /// The pending block and this one are now linked.
    Paired { from: GlobalPos, to: GlobalPos },
    /// The click was out of reach: nothing changed and the choice stands.
    Refused { from: GlobalPos, to: GlobalPos },
    /// The clicked block was linked: its link is gone.
    Unlinked { at: GlobalPos },
}

/// The pairing decision for one wrench click, and the pending site after it.
/// `linked` says whether the clicked block already has a link (a click on it
/// removes that link, as upstream's `handleConnection` disconnects).
pub fn link_click(
    pending: Option<GlobalPos>,
    clicked: GlobalPos,
    linked: bool,
    reach: LinkReach,
) -> (Option<GlobalPos>, LinkAction) {
    if linked {
        return (None, LinkAction::Unlinked { at: clicked });
    }
    match pending {
        None => (Some(clicked.clone()), LinkAction::Pending { at: clicked }),
        Some(from) if from == clicked => (None, LinkAction::Cancelled { at: clicked }),
        Some(from) if link_reachable(&from, &clicked, reach) => {
            (None, LinkAction::Paired { from, to: clicked })
        }
        Some(from) => (
            Some(from.clone()),
            LinkAction::Refused { from, to: clicked },
        ),
    }
}

/// The readout line for a link seen from `here` (a dimension id): the
/// partner's position when it is in the same dimension, its dimension and
/// position when it is elsewhere (a bare position would read as this level),
/// or that it has none.
pub fn link_line(target: Option<&GlobalPos>, here: &str) -> String {
    match target {
        Some(target) if target.dimension == here => {
            format!(
                "linked to {},{},{}",
                target.pos[0], target.pos[1], target.pos[2]
            )
        }
        Some(target) => format!(
            "linked to {} {},{},{}",
            target.dimension, target.pos[0], target.pos[1], target.pos[2]
        ),
        None => "unlinked".to_string(),
    }
}

/// The beam's red: upstream's `new Color(1f, 0f, 0f, 0.33f)` RGB half
/// (`BaseLaserBE.laserColor`).
pub const BEAM_RGB: u32 = 0x00_FF_00_00;
/// The beam's default alpha: upstream's 0.33, as a byte (84).
pub const BEAM_ALPHA: u8 = 84;
/// The alpha a held laser wrench adds (upstream's per-network `wrenchAlpha`,
/// `RenderUtils.drawLasersLast2:103`; the settings screen that set it is not
/// carried, so the port uses one constant).
pub const WRENCH_ALPHA: u8 = 86;
/// The green a pending wrench selection rims its block with: upstream's
/// `Color.GREEN` at the overlay render's half alpha (`RenderUtils.java:39`).
pub const HIGHLIGHT_ARGB: u32 = 0x80_00_FF_00;
/// The rim's width in pixels.
pub const HIGHLIGHT_WIDTH: f32 = 2.0;
/// How near (in blocks) a pending selection is rimmed: the pin's rim limit
/// (`visuals` notes).
pub const HIGHLIGHT_RANGE: i32 = 32;
/// Ticks one flow particle takes to walk a beam.
pub const PARTICLE_PERIOD: u64 = 20;

/// The beam colour as `0xAARRGGBB`: upstream's red, its alpha raised by the
/// wrench's while a laser wrench is held.
pub fn beam_argb(holding_wrench: bool) -> u32 {
    let alpha = if holding_wrench {
        BEAM_ALPHA.saturating_add(WRENCH_ALPHA)
    } else {
        BEAM_ALPHA
    };
    (u32::from(alpha) << 24) | BEAM_RGB
}

/// The centre of a block, the point a beam starts and ends at
/// (`RenderUtils.drawLasersLast2`'s `new Vector3f(0.5f, .5f, .5f)` plus the
/// partner's `+ .5f` offsets).
fn centre(pos: Pos) -> [f64; 3] {
    [
        f64::from(pos[0]) + 0.5,
        f64::from(pos[1]) + 0.5,
        f64::from(pos[2]) + 0.5,
    ]
}

/// One beam line between two paired sites.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    /// The first site's centre, in blocks.
    pub from: [f64; 3],
    /// The partner's centre, in blocks.
    pub to: [f64; 3],
    /// The line's packed `0xAARRGGBB` colour.
    pub argb: u32,
}

/// The beam between two paired sites, both in `here`: one level's segment in
/// the beam colour (`beam_argb`). A partner in another level has no line in
/// this view - a level not in place draws no geometry - so it is none.
pub fn beam_between(
    from: &GlobalPos,
    to: &GlobalPos,
    here: &str,
    holding_wrench: bool,
) -> Option<Beam> {
    if from.dimension != here || to.dimension != here {
        return None;
    }
    Some(Beam {
        from: centre(from.pos),
        to: centre(to.pos),
        argb: beam_argb(holding_wrench),
    })
}

/// The rim a pending wrench selection draws on its block: position, ARGB and
/// pixel width. Upstream draws the overlay only for the selection's own
/// dimension (`ClientEvents.java:38`), and the pin rims only within
/// [`HIGHLIGHT_RANGE`] blocks of the player.
pub fn highlight_rim(
    selected: Option<&GlobalPos>,
    here: &str,
    player: Pos,
) -> Option<([i32; 3], u32, f32)> {
    let selected = selected?;
    if selected.dimension != here {
        return None;
    }
    let [dx, dy, dz] = [
        i64::from(selected.pos[0]) - i64::from(player[0]),
        i64::from(selected.pos[1]) - i64::from(player[1]),
        i64::from(selected.pos[2]) - i64::from(player[2]),
    ];
    let range = i64::from(HIGHLIGHT_RANGE);
    let near = dx * dx + dy * dy + dz * dz <= range * range;
    near.then_some((selected.pos, HIGHLIGHT_ARGB, HIGHLIGHT_WIDTH))
}

/// The point a flow particle sits at `game_time` along a beam, walking from
/// `from` to `to` once per [`PARTICLE_PERIOD`] ticks; none when the pair is
/// not both in this level.
pub fn particle_site(
    from: &GlobalPos,
    to: &GlobalPos,
    here: &str,
    game_time: u64,
) -> Option<[f64; 3]> {
    if from.dimension != here || to.dimension != here {
        return None;
    }
    let walk = (game_time % PARTICLE_PERIOD) as f64 / PARTICLE_PERIOD as f64;
    let start = centre(from.pos);
    let end = centre(to.pos);
    Some([
        start[0] + (end[0] - start[0]) * walk,
        start[1] + (end[1] - start[1]) * walk,
        start[2] + (end[2] - start[2]) * walk,
    ])
}

/// The `/laserio beam` readout of one block as the client would draw it: the
/// beam line with its colour at the wrench state and its depth, the pending
/// selection's rim, and the flow particle's site.
pub fn beam_readout(
    at: &GlobalPos,
    partner: Option<&GlobalPos>,
    here: &str,
    holding_wrench: bool,
    highlight: Option<&GlobalPos>,
    player: Pos,
    game_time: u64,
) -> String {
    let beam = match partner {
        Some(partner) if at.dimension != here || partner.dimension != here => {
            format!("beam none (partner in {})", partner.dimension)
        }
        Some(partner) => format!(
            "beam {},{},{} -> {},{},{} color #{:08X} depth tested",
            at.pos[0],
            at.pos[1],
            at.pos[2],
            partner.pos[0],
            partner.pos[1],
            partner.pos[2],
            beam_argb(holding_wrench),
        ),
        None => "beam none (unlinked)".to_string(),
    };
    let rim = match highlight_rim(highlight, here, player) {
        Some((pos, argb, _width)) => {
            let at = format!("{},{},{}", pos[0], pos[1], pos[2]);
            format!("highlight {at} color #{argb:08X}")
        }
        None => "highlight none".to_string(),
    };
    let site = partner.and_then(|p| particle_site(at, p, here, game_time));
    let particle = match site {
        Some([x, y, z]) => format!("particle {x:.1},{y:.1},{z:.1}"),
        None => "particle none".to_string(),
    };
    format!("{beam}; {rim}; {particle}")
}

/// The connector pairs the session knows, one partner per site: upstream
/// keeps them on each block entity's `renderedConnections`, but the pin hands
/// the client no mod block-entity data without an update tag, so the port
/// records them at the wrench clicks (a relog clears them - recorded
/// deviation).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pairs {
    links: std::collections::BTreeMap<GlobalPos, GlobalPos>,
}

impl Pairs {
    /// No pairs yet.
    pub fn new() -> Pairs {
        Pairs::default()
    }

    /// Record a pair; upstream is 1-1, so a new pair drops each side's old one.
    pub fn add(&mut self, a: &GlobalPos, b: &GlobalPos) {
        self.remove(a);
        self.remove(b);
        self.links.insert(a.clone(), b.clone());
        self.links.insert(b.clone(), a.clone());
    }

    /// Drop the pair that touches `at`, both directions.
    pub fn remove(&mut self, at: &GlobalPos) {
        if let Some(partner) = self.links.remove(at) {
            self.links.remove(&partner);
        }
    }

    /// The site paired with `at`, if any.
    pub fn partner_of(&self, at: &GlobalPos) -> Option<&GlobalPos> {
        self.links.get(at)
    }

    /// Every pair once, the site that sorts first leading.
    pub fn pairs(&self) -> Vec<(GlobalPos, GlobalPos)> {
        self.links
            .iter()
            .filter(|(a, b)| a < b)
            .map(|(a, b)| (a.clone(), b.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_follow_vanillas_direction_order() {
        assert_eq!(FACE_NAMES, ["down", "up", "north", "south", "west", "east"]);
        for (index, name) in FACE_NAMES.iter().enumerate() {
            assert_eq!(face_named(name), Some(index), "{name}");
        }
        assert_eq!(face_named("sideways"), None);
        assert_eq!(face_normal(NORTH), [0, 0, -1]);
        assert_eq!(face_normal(EAST), [1, 0, 0]);
        assert_eq!(face_normal(SOUTH), [0, 0, 1]);
        assert_eq!(opposite(WEST), EAST);
        assert_eq!(step([4, 5, 6], UP), [4, 6, 6]);
        assert_eq!(step([4, 5, 6], WEST), [3, 5, 6]);
    }

    #[test]
    fn the_rate_is_one_item_every_twenty_ticks() {
        assert_eq!(DEFAULT_AMOUNT, 1, "upstream `CardItem.getItemExtractAmt`");
        assert_eq!(
            OPERATION_TICK_DELAY, 20,
            "upstream `BaseCard.getExtractSpeed`"
        );
        assert_eq!(MAX_AMOUNT, 64, "one stack per operation at most");
        assert_eq!(MAX_CHANNEL, 15, "upstream's channel is a 4-bit choice");
    }

    #[test]
    fn an_operation_runs_every_twenty_ticks_offset_by_position_and_side() {
        // The node at (1, 100, 0), west side: 1 + 100 + 0 + 4 == 105, 105 % 20 == 5.
        let delay = OPERATION_TICK_DELAY;
        let phase = phase_of([1, 100, 0], WEST, delay);
        assert_eq!(phase, 5);
        assert!(is_operation_tick(15, phase, delay));
        assert!(!is_operation_tick(16, phase, delay));
        assert!(is_operation_tick(35, phase, delay));
        assert!(!is_operation_tick(0, phase, delay));
        // Two sides of the same node do not fire together.
        assert_ne!(phase_of([1, 100, 0], EAST, delay), phase);
    }

    #[test]
    fn an_overclocker_shortens_the_operation_delay() {
        // Upstream `PacketUpdateCard`: the tick setting is refused below
        // `max(20 - overclockerCount * 5, 1)`.
        assert_eq!(operation_delay(0), 20);
        assert_eq!(operation_delay(1), 15);
        assert_eq!(operation_delay(2), 10);
        assert_eq!(operation_delay(3), 5);
        assert_eq!(operation_delay(4), 1, "the floor is one tick");
        assert_eq!(operation_delay(5), 1, "past the floor nothing changes");
        assert_eq!(operation_delay(64), 1, "a full overclocker stack");
        // The saved int clamps to a valid count (a damaged save is zero).
        assert_eq!(clamp_overclock(-3), 0);
        assert_eq!(clamp_overclock(0), 0);
        assert_eq!(clamp_overclock(3), 3);
        assert_eq!(clamp_overclock(i32::MAX), MAX_OVERCLOCKERS);
    }

    #[test]
    fn the_overclocker_ceiling_caps_the_extract_amount() {
        // Upstream `PacketUpdateCard`: a card's extract amount is refused
        // above `max(overClockerCount * 16, 8)` (the card screen's amount
        // button uses the same ceiling as its maximum), while
        // `CardItem.getItemExtractAmt` keeps the setting itself.
        assert_eq!(extract_amount(64, 0), 8, "no overclocker: at most eight");
        assert_eq!(extract_amount(64, 1), 16);
        assert_eq!(extract_amount(64, 2), 32, "two overclockers: 2 * 16");
        assert_eq!(extract_amount(64, 3), 48);
        assert_eq!(extract_amount(64, 4), 64, "four reach a full stack");
        assert_eq!(
            extract_amount(64, 8),
            64,
            "past four the setting is the cap"
        );
        // Below the ceiling the setting is untouched.
        assert_eq!(extract_amount(1, 0), 1);
        assert_eq!(extract_amount(8, 0), 8);
        assert_eq!(extract_amount(20, 2), 20);
        // The ceiling is applied per use: the saved setting is not narrowed,
        // so installing overclockers raises what one operation may move.
        let card = Card::new().with_extract(0, 64);
        assert_eq!(card.amount(), 64);
        assert_eq!(extract_amount(card.amount(), 0), 8);
        assert_eq!(extract_amount(card.amount(), 2), 32);
        assert_eq!(extract_amount(card.amount(), 4), 64);
    }

    #[test]
    fn the_cadence_follows_the_overclocked_delay() {
        let pos = [1, 100, 0];
        let delay = operation_delay(3);
        assert_eq!(delay, 5);
        let phase = phase_of(pos, WEST, delay);
        assert!(phase < delay, "the phase is inside the period");
        let start = (0..delay)
            .find(|tick| is_operation_tick(*tick, phase, delay))
            .expect("one tick in phase per period");
        for tick in start..start + 3 * delay {
            assert_eq!(
                is_operation_tick(tick, phase, delay),
                (tick - start) % delay == 0,
                "tick {tick}"
            );
        }
        // Over one fixed window an overclocked card operates strictly more
        // often than the same card at its default cadence.
        let window = 80;
        let operations = |delay: u64| {
            let phase = phase_of(pos, WEST, delay);
            (0..window)
                .filter(|tick| is_operation_tick(*tick, phase, delay))
                .count()
        };
        let slow = operations(operation_delay(0));
        let fast = operations(operation_delay(3));
        assert_eq!(slow, 4);
        assert_eq!(fast, 16);
        assert!(fast >= 3 * slow, "fast {fast} vs slow {slow}");
    }

    #[test]
    fn a_fresh_card_is_an_inserter_on_channel_zero_with_one_item() {
        let card = Card::new();
        assert_eq!(card.mode(), TransferMode::Insert);
        assert_eq!(card.channel(), 0);
        assert_eq!(card.amount(), 1);
        assert_eq!(Card::from_saved(card.saved()), card);
    }

    #[test]
    fn a_card_clamps_its_channel_and_amount() {
        let card = Card::new().with_mode(TransferMode::Extract);
        assert_eq!(card.with_extract(99, 0).channel(), MAX_CHANNEL);
        assert_eq!(card.with_extract(99, 0).amount(), 1);
        assert_eq!(card.with_extract(0, 200).amount(), MAX_AMOUNT);
        assert_eq!(card.with_extract(0, -5).amount(), DEFAULT_AMOUNT);
        assert_eq!(card.with_extract(3, 7).amount(), 7);
        assert_eq!(card.with_extract(3, 7).channel(), 3);
        assert_eq!(
            card.with_mode(TransferMode::Extract).mode(),
            TransferMode::Extract
        );
    }

    #[test]
    fn mode_names_round_trip() {
        assert_eq!(TransferMode::named("insert"), Some(TransferMode::Insert));
        assert_eq!(TransferMode::named("extract"), Some(TransferMode::Extract));
        assert_eq!(TransferMode::named("stock"), Some(TransferMode::Stock));
        assert_eq!(TransferMode::Insert.name(), "insert");
        assert_eq!(TransferMode::Extract.name(), "extract");
        assert_eq!(TransferMode::Stock.name(), "stock");
    }

    #[test]
    fn a_node_keeps_one_card_per_side() {
        let mut cards = Cards::new();
        assert!(cards.is_empty());
        assert_eq!(cards.get(WEST), None);
        assert_eq!(cards.count(), 0);
        cards = cards.with(WEST, Some(Card::new()));
        assert_eq!(cards.get(WEST), Some(Card::new()));
        assert_eq!(cards.get(EAST), None);
        assert_eq!(cards.count(), 1);
        assert_eq!(
            cards.cards().collect::<Vec<(Face, Card)>>(),
            vec![(WEST, Card::new())]
        );
        cards = cards.with(WEST, None);
        assert!(cards.is_empty());
        // A face past the six sides is ignored rather than panicking.
        assert_eq!(cards.clone().with(FACE_COUNT, Some(Card::new())), cards);
    }

    #[test]
    fn destinations_are_deterministic_and_never_the_source() {
        let at = |laser, face| Endpoint { laser, face };
        let destinations = [
            Destination {
                at: at([9, 0, 0], UP),
                service: Service::AnyChannel,
                card: None,
            },
            Destination {
                at: at([2, 0, 0], WEST),
                service: Service::AnyChannel,
                card: None,
            },
            Destination {
                at: at([2, 0, 0], DOWN),
                service: Service::AnyChannel,
                card: None,
            },
            Destination {
                at: at([1, 0, 0], WEST),
                service: Service::AnyChannel,
                card: None,
            },
        ];
        let source = at([1, 0, 0], WEST);
        assert_eq!(destination_order(&destinations, source, 0), vec![2, 1, 0]);
        // The same network read in another order gives the same order.
        let reversed = [
            destinations[2],
            destinations[0],
            destinations[3],
            destinations[1],
        ];
        assert_eq!(destination_order(&reversed, source, 0), vec![0, 3, 1]);
        // A lone endpoint is not its own destination.
        assert!(destination_order(&destinations[3..], source, 0).is_empty());
    }

    #[test]
    fn an_insert_card_serves_only_its_own_channel() {
        let served = Service::Channel(3);
        assert_eq!(served.channel(), Some(3));
        assert!(served.accepts(3));
        assert!(!served.accepts(0));
        assert!(!served.accepts(15));
    }

    #[test]
    fn a_connector_relays_for_every_channel() {
        assert_eq!(Service::AnyChannel.channel(), None);
        for channel in 0..=MAX_CHANNEL {
            assert!(Service::AnyChannel.accepts(channel), "channel {channel}");
        }
    }

    #[test]
    fn an_extract_card_reaches_only_the_destinations_on_its_channel() {
        let at = |laser, face| Endpoint { laser, face };
        let destinations = [
            Destination {
                at: at([9, 0, 0], NORTH),
                service: Service::Channel(0),
                card: Some(0),
            },
            Destination {
                at: at([2, 0, 0], NORTH),
                service: Service::Channel(3),
                card: Some(1),
            },
            Destination {
                at: at([4, 0, 0], EAST),
                service: Service::AnyChannel,
                card: None,
            },
            Destination {
                at: at([2, 0, 0], SOUTH),
                service: Service::Channel(7),
                card: Some(0),
            },
        ];
        let source = at([1, 0, 0], WEST);
        // Channel 3: its own card and the relay, nearest position first.
        assert_eq!(destination_order(&destinations, source, 3), vec![1, 2]);
        // Channel 7: that card and the relay.
        assert_eq!(destination_order(&destinations, source, 7), vec![3, 2]);
        // Channel 5: only the relay — no insert card serves channel 5.
        assert_eq!(destination_order(&destinations, source, 5), vec![2]);
        // Channel 0: the card on channel 0 answers, the one on 3 does not.
        assert_eq!(destination_order(&destinations, source, 0), vec![2, 0]);
    }

    #[test]
    fn an_extract_card_with_no_destination_on_its_channel_extracts_nothing() {
        // Upstream matches an extract card to insert cards of the same channel and
        // takes nothing when none answers; a mismatched destination is not asked.
        let source = Endpoint {
            laser: [1, 0, 0],
            face: WEST,
        };
        let destinations = [Destination {
            at: Endpoint {
                laser: [9, 0, 0],
                face: NORTH,
            },
            service: Service::Channel(0),
            card: Some(0),
        }];
        let order = destination_order(&destinations, source, 3);
        assert!(order.is_empty(), "channel 3 has no destination here");
        assert_eq!(
            spend_budget(4, &order, |_, _| unreachable!(
                "a destination on another channel is never asked"
            )),
            0
        );
    }

    #[test]
    fn a_channel_is_clamped_and_the_rate_keeps_it() {
        let card = Card::new().with_mode(TransferMode::Extract);
        assert_eq!(card.with_channel(-1).channel(), 0);
        assert_eq!(card.with_channel(99).channel(), MAX_CHANNEL);
        assert_eq!(card.with_channel(3).channel(), 3);
        // The rate keeps the channel, and the channel keeps the rate.
        let routed = card.with_channel(3).with_extract(3, 8);
        assert_eq!((routed.channel(), routed.amount()), (3, 8));
        assert_eq!(routed.with_channel(5).amount(), 8);
        assert_eq!(Card::from_saved(routed.saved()), routed);
    }

    #[test]
    fn the_budget_spills_to_the_next_destination() {
        let mut calls: Vec<(usize, u32)> = Vec::new();
        let spent = spend_budget(DEFAULT_AMOUNT, &[0, 1], |index, remaining| {
            calls.push((index, remaining));
            remaining.min(if index == 0 { 0 } else { 1 })
        });
        assert_eq!(spent, 1);
        assert_eq!(calls, vec![(0, 1), (1, 1)]);
    }

    #[test]
    fn a_filter_spec_round_trips_and_rejects_garbage() {
        for spec in ["none", "item:minecraft:dirt", "mod:minecraft", "tag:c:dirt"] {
            let filter = ItemFilter::parse(spec).unwrap_or_else(|| panic!("{spec} parses"));
            assert_eq!(filter.saved(), spec, "{spec} round-trips");
        }
        assert_eq!(ItemFilter::parse("none"), Some(ItemFilter::Any));
        for bad in [
            "",
            "item:",
            "mod:",
            "tag:",
            "dirt",
            "foo:minecraft:dirt",
            "item",
        ] {
            assert_eq!(ItemFilter::parse(bad), None, "{bad:?} is not a filter spec");
        }
    }

    #[test]
    fn a_basic_filter_accepts_only_its_item() {
        // Upstream basic filter (BaseCardCache): the stack's item must equal a
        // filtered item; with no filter every stack is valid.
        let dirt = ItemFilter::Item("minecraft:dirt".to_string());
        assert!(dirt.accepts("minecraft:dirt", false));
        assert!(!dirt.accepts("minecraft:stone", false));
        assert!(ItemFilter::Any.accepts("minecraft:stone", false));
        assert!(ItemFilter::Any.accepts("laserio:laser_node", false));
    }

    #[test]
    fn an_absent_item_filter_accepts_nothing_in_the_source() {
        // The SELFTEST edge: a filter naming an item the source does not hold
        // accepts neither of the source's stacks, so nothing moves.
        let gravel = ItemFilter::Item("minecraft:gravel".to_string());
        assert!(!gravel.accepts("minecraft:stone", false));
        assert!(!gravel.accepts("minecraft:dirt", false));
    }

    #[test]
    fn a_mod_filter_matches_the_items_namespace() {
        let vanilla = ItemFilter::Mod("minecraft".to_string());
        assert!(vanilla.accepts("minecraft:dirt", false));
        assert!(!vanilla.accepts("laserio:laser_node", false));
        assert_eq!(namespace_of("minecraft:dirt"), "minecraft");
        assert_eq!(namespace_of("laserio:laser_node"), "laserio");
    }

    #[test]
    fn a_tag_filter_accepts_only_tag_members() {
        // Membership itself is the game's tag read (glue); the pure rule is
        // that a tag filter accepts exactly the members it is told about.
        let tag = ItemFilter::Tag("c:dirt".to_string());
        assert!(tag.accepts("minecraft:dirt", true));
        assert!(!tag.accepts("minecraft:dirt", false));
        assert!(!tag.accepts("minecraft:stone", false));
    }

    #[test]
    fn an_insert_side_filter_judges_by_the_same_predicate() {
        // Upstream's inserter acceptance is the same BaseCardCache predicate as
        // the extract scan, so on the insert side a tag filter admits exactly
        // the tag's members, a mod filter matches by namespace, and deny mode
        // inverts the whole-list answer - the rule the IFM in-game phase proves.
        let tag = SideFilter::new(ItemFilter::Tag("c:stone".to_string()), FilterMode::Allow);
        assert!(tag.accepts_stack("minecraft:stone", true, false));
        assert!(!tag.accepts_stack("minecraft:dirt", false, false));
        let deny = SideFilter::new(ItemFilter::Tag("c:stone".to_string()), FilterMode::Deny);
        assert!(!deny.accepts_stack("minecraft:stone", true, false));
        assert!(deny.accepts_stack("minecraft:dirt", false, false));
        let vanilla = SideFilter::new(ItemFilter::Mod("minecraft".to_string()), FilterMode::Allow);
        assert!(vanilla.accepts_stack("minecraft:dirt", false, false));
        assert!(!vanilla.accepts_stack("laserio:logic_chip", false, false));
    }

    #[test]
    fn a_count_filter_spec_round_trips() {
        // Upstream's FilterCount holds an item stack: the item and its count.
        let count = ItemFilter::parse("count:minecraft:dirt:5").expect("a count spec parses");
        assert_eq!(
            count,
            ItemFilter::Count {
                item: "minecraft:dirt".to_string(),
                count: 5,
            }
        );
        assert_eq!(
            count.saved(),
            "count:minecraft:dirt:5",
            "the spec round-trips"
        );
        for bad in [
            "count:",
            "count:minecraft:dirt",
            "count:dirt:5",
            "count:minecraft:dirt:x",
            "count:minecraft:dirt:",
        ] {
            assert_eq!(ItemFilter::parse(bad), None, "{bad:?} is not a count spec");
        }
    }

    #[test]
    fn a_count_filter_accepts_only_its_item() {
        // BaseCardCache: a count filter is a basic filter for identity; its
        // count rides along for the cap.
        let count = ItemFilter::Count {
            item: "minecraft:dirt".to_string(),
            count: 5,
        };
        assert!(count.accepts("minecraft:dirt", false));
        assert!(!count.accepts("minecraft:stone", false));
    }

    #[test]
    fn a_count_entry_gives_the_insert_cap() {
        // Upstream getFilterAmt: the matching count stack's count is the
        // inserter's cap; a list without a count entry has no cap.
        let dirt5 = ItemFilter::Count {
            item: "minecraft:dirt".to_string(),
            count: 5,
        };
        let one = SideFilter::new(dirt5.clone(), FilterMode::Allow);
        assert_eq!(one.count_amt("minecraft:dirt"), Some(5));
        assert_eq!(one.count_amt("minecraft:stone"), None);
        let mixed = SideFilter::with_rules(
            vec![dirt5, ItemFilter::Item("minecraft:stone".to_string())],
            FilterMode::Allow,
        );
        assert_eq!(mixed.count_amt("minecraft:dirt"), Some(5));
        assert_eq!(
            mixed.count_amt("minecraft:stone"),
            None,
            "a basic entry carries no amount"
        );
        let basic = SideFilter::new(
            ItemFilter::Item("minecraft:dirt".to_string()),
            FilterMode::Allow,
        );
        assert_eq!(basic.count_amt("minecraft:dirt"), None);
    }

    #[test]
    fn a_count_cap_leaves_only_the_room_up_to_the_cap() {
        // Upstream inserter-side cap (ItemHandlerUtil:170-179): insert only
        // `filterCount - alreadyInInv` of the filtered item.
        assert_eq!(capped_insert(20, 18, 1), 1, "one short of the cap moves");
        assert_eq!(capped_insert(20, 18, 4), 2, "the budget stops at the cap");
        assert_eq!(capped_insert(20, 20, 1), 0, "at the cap nothing moves");
        // The SELFTEST edge: a cap below the pre-load accepts nothing more.
        assert_eq!(capped_insert(10, 18, 4), 0, "cap below the pre-load");
        assert_eq!(capped_insert(0, 0, 4), 0, "a zero cap inserts nothing");
    }

    #[test]
    fn a_count_entry_keeps_its_amount_in_the_extract_source() {
        // Upstream extractor (LaserNodeBE.sendItems): amtAllowedToRemove =
        // amtInInv - filterCount, then min(extractAmt, amtAllowedToRemove),
        // so the source inventory keeps the count entry's amount.
        assert_eq!(
            keep_at_count(5, 20, 8),
            8,
            "plenty above the count: the rate"
        );
        assert_eq!(keep_at_count(5, 12, 8), 7, "the count is the floor");
        assert_eq!(keep_at_count(5, 5, 8), 0, "at the count nothing leaves");
        assert_eq!(keep_at_count(5, 3, 8), 0, "below the count nothing leaves");
        assert_eq!(keep_at_count(0, 20, 8), 8, "a zero count keeps nothing");
    }

    #[test]
    fn a_cap_command_value_clamps_to_an_optional_cap() {
        assert_eq!(clamp_cap(-1), None, "a negative cap clears the cap");
        assert_eq!(clamp_cap(0), Some(0));
        assert_eq!(clamp_cap(20), Some(20));
    }

    #[test]
    fn a_stock_card_keeps_its_saved_settings() {
        // Upstream STOCK is a third transfer mode (BaseCard.TransferMode):
        // the saved encoding must round-trip it without disturbing the
        // insert/extract cards existing saves already hold.
        let stock = Card::new()
            .with_mode(TransferMode::Stock)
            .with_extract(3, 4);
        assert_eq!(Card::from_saved(stock.saved()), stock);
        let extract = Card::new()
            .with_mode(TransferMode::Extract)
            .with_extract(3, 4);
        assert_eq!(Card::from_saved(extract.saved()), extract);
        assert_eq!(Card::from_saved(Card::new().saved()), Card::new());
    }

    #[test]
    fn a_stock_level_want_stops_at_the_level() {
        // Upstream count stocker (LaserNodeBE.findItemStackForStocker): pull
        // only min(level - alreadyInStocker, extractAmt) per operation.
        assert_eq!(stock_want(20, 18, 1), 1, "one short of the level pulls one");
        assert_eq!(stock_want(20, 18, 4), 2, "the pull stops at the level");
        assert_eq!(stock_want(20, 20, 4), 0, "at the level nothing pulls");
        // The SELFTEST edge: a level below the pre-load pulls nothing.
        assert_eq!(stock_want(10, 18, 4), 0, "level below the pre-load");
        assert_eq!(stock_want(0, 0, 4), 0, "a zero level pulls nothing");
    }

    #[test]
    fn a_count_entry_supplies_the_stock_level_without_an_explicit_level() {
        // Upstream LaserNodeBE.java:1372 (stocker) reads getFilterAmt of the
        // card's count filter as the level to keep. An explicit /laserio stock
        // level wins when set; otherwise the matching count entry gives it.
        let filter = SideFilter::new(
            ItemFilter::Count {
                item: "minecraft:dirt".to_string(),
                count: 20,
            },
            FilterMode::Allow,
        );
        assert_eq!(
            stock_level(None, &filter, "minecraft:dirt"),
            Some(20),
            "the count entry is the stock level"
        );
        assert_eq!(
            stock_level(Some(10), &filter, "minecraft:dirt"),
            Some(10),
            "an explicit level takes precedence"
        );
        assert_eq!(
            stock_level(None, &filter, "minecraft:stone"),
            None,
            "an unrelated item has no count entry"
        );
        let basic = SideFilter::new(
            ItemFilter::Item("minecraft:dirt".to_string()),
            FilterMode::Allow,
        );
        assert_eq!(
            stock_level(None, &basic, "minecraft:dirt"),
            None,
            "a basic entry carries no amount"
        );
    }

    #[test]
    fn a_count_entry_supplies_the_sensor_threshold_and_its_exact_flag() {
        // Upstream LaserNodeBE.java:759-779 (sensor) reads getFilterAmt of the
        // count entry as the threshold and the card's exact flag to choose
        // at-least vs exactly. Without a count entry the port's own
        // /laserio countfilter int still supplies the threshold.
        let entry = ItemFilter::Count {
            item: "minecraft:dirt".to_string(),
            count: 10,
        };
        let at_least = sensor_threshold(None, &entry);
        assert_eq!(at_least, Some(CountFilter::new(10, false)));
        assert!(!at_least.is_some_and(|t| t.matches(5)));
        assert!(at_least.is_some_and(|t| t.matches(10)));
        assert!(at_least.is_some_and(|t| t.matches(12)));
        let exact = sensor_threshold(Some(CountFilter::new(10, true)), &entry);
        assert_eq!(exact, Some(CountFilter::new(10, true)));
        assert!(exact.is_some_and(|t| t.matches(10)));
        assert!(!exact.is_some_and(|t| t.matches(12)));
        assert_eq!(
            sensor_threshold(Some(CountFilter::new(20, false)), &entry),
            Some(CountFilter::new(10, false)),
            "the count entry supplies the amount"
        );
        let basic = ItemFilter::Item("minecraft:dirt".to_string());
        assert_eq!(sensor_threshold(None, &basic), None);
        assert_eq!(
            sensor_threshold(Some(CountFilter::new(10, false)), &basic),
            Some(CountFilter::new(10, false)),
            "an explicit threshold still applies without a count entry"
        );
    }

    #[test]
    fn an_nbt_filter_matches_by_component_presence() {
        // Upstream FilterNBT: the stack's component-type names must intersect
        // the filter's. The glue resolves presence (`has_component`) from the
        // stack's own component patch, as it resolves tag membership.
        let named = ItemFilter::Nbt("minecraft:custom_name".to_string());
        assert!(named.accepts_stack("minecraft:dirt", false, true));
        assert!(!named.accepts_stack("minecraft:dirt", false, false));
        assert!(!named.accepts_stack("minecraft:stone", false, false));
        // Without a stack the presence question is unanswerable: no match.
        assert!(!named.accepts("minecraft:dirt", false));
        assert_eq!(named.saved(), "nbt:minecraft:custom_name");
        assert_eq!(
            ItemFilter::parse("nbt:minecraft:custom_name"),
            Some(named),
            "the saved spec round-trips"
        );
    }

    #[test]
    fn a_deny_filter_inverts_the_match_answer() {
        // Upstream BaseCardCache.isStackValidForCard: a match answers the
        // allow-list mode itself and a non-match its negation, so deny mode
        // swaps the two answers for the same rule.
        let dirt = ItemFilter::Item("minecraft:dirt".to_string());
        let deny = SideFilter::new(dirt.clone(), FilterMode::Deny);
        assert!(
            !deny.accepts_stack("minecraft:dirt", false, false),
            "deny refuses the item its rule matches"
        );
        assert!(
            deny.accepts_stack("minecraft:stone", false, false),
            "deny accepts what the rule does not match"
        );
        let allow = SideFilter::new(dirt, FilterMode::Allow);
        assert!(allow.accepts_stack("minecraft:dirt", false, false));
        assert!(!allow.accepts_stack("minecraft:stone", false, false));
    }

    #[test]
    fn a_deny_mode_with_no_filter_still_accepts_everything() {
        // Upstream's empty-filter early return precedes the inversion: a card
        // with no filter accepts every stack whatever its mode.
        let none = SideFilter::new(ItemFilter::Any, FilterMode::Deny);
        assert!(none.accepts_stack("minecraft:dirt", false, false));
        assert!(none.accepts_stack("laserio:laser_node", false, false));
    }

    #[test]
    fn a_filter_mode_round_trips_its_names() {
        assert_eq!(FilterMode::named("allow"), Some(FilterMode::Allow));
        assert_eq!(FilterMode::named("deny"), Some(FilterMode::Deny));
        assert_eq!(FilterMode::named("on"), Some(FilterMode::Deny));
        assert_eq!(FilterMode::named("off"), Some(FilterMode::Allow));
        assert_eq!(FilterMode::named("garbage"), None);
        assert_eq!(FilterMode::Allow.name(), "allow");
        assert_eq!(FilterMode::Deny.name(), "deny");
        let side = SideFilter::new(
            ItemFilter::Item("minecraft:dirt".to_string()),
            FilterMode::Deny,
        );
        assert!(side.has_rule());
        assert_eq!(side.mode(), FilterMode::Deny);
        assert!(!SideFilter::default().has_rule());
    }

    #[test]
    fn a_multi_entry_filter_accepts_the_union_of_its_rules() {
        // Upstream BaseFilter's basic/count lists hold several entries and
        // BaseCardCache.isStackValidForCard answers isAllowList on ANY match,
        // !isAllowList otherwise (the union, inverted as a whole in deny mode).
        let dirt = ItemFilter::Item("minecraft:dirt".to_string());
        let stone = ItemFilter::Item("minecraft:stone".to_string());
        let both = SideFilter::with_rules(vec![dirt.clone(), stone.clone()], FilterMode::Allow);
        assert!(both.has_rule());
        assert_eq!(both.rules().len(), 2);
        assert!(both.accepts_stack("minecraft:dirt", false, false));
        assert!(both.accepts_stack("minecraft:stone", false, false));
        assert!(
            !both.accepts_stack("minecraft:gravel", false, false),
            "a third stack stays"
        );
        assert_eq!(both.saved(), "item:minecraft:dirt,item:minecraft:stone");
        assert_eq!(
            parse_filter_list("item:minecraft:dirt,item:minecraft:stone"),
            Some(vec![dirt.clone(), stone.clone()])
        );
        assert_eq!(
            parse_filter_list("item:minecraft:dirt"),
            Some(vec![ItemFilter::Item("minecraft:dirt".to_string())])
        );
        assert_eq!(parse_filter_list("none"), Some(Vec::new()));
        let deny = SideFilter::with_rules(vec![dirt, stone], FilterMode::Deny);
        assert!(!deny.accepts_stack("minecraft:dirt", false, false));
        assert!(!deny.accepts_stack("minecraft:stone", false, false));
        assert!(deny.accepts_stack("minecraft:gravel", false, false));
    }

    #[test]
    fn an_and_mode_sensor_needs_every_filter_entry() {
        // Upstream BaseCard.getAnd + LaserNodeBE.senseItems: OR mode matches
        // any entry, AND mode requires every entry to match the sensed chest.
        let dirt = ItemFilter::Item("minecraft:dirt".to_string());
        let stone = ItemFilter::Item("minecraft:stone".to_string());
        let gravel = ItemFilter::Item("minecraft:gravel".to_string());
        let or = SideFilter::with_rules(vec![dirt.clone(), stone.clone()], FilterMode::Allow);
        assert!(!or.and_mode());
        assert!(or.sensor_accepts(|rule| rule == &dirt));
        assert!(or.sensor_accepts(|rule| rule == &stone));
        assert!(!or.sensor_accepts(|rule| rule == &gravel));
        let and = or.with_and(true);
        assert!(and.and_mode());
        assert!(
            !and.sensor_accepts(|rule| rule == &dirt),
            "and-mode needs both entries"
        );
        assert!(and.sensor_accepts(|rule| rule == &dirt || rule == &stone));
        assert!(
            !SideFilter::default()
                .with_and(true)
                .sensor_accepts(|_| true),
            "a sensor with no filter never matches"
        );
    }

    #[test]
    fn a_sensor_and_rsout_card_keep_their_saved_settings() {
        // Upstream SENSOR is a fourth transfer mode (BaseCard.TransferMode);
        // a sensor card must round-trip without disturbing insert/extract/stock.
        let sensor = Card::new()
            .with_mode(TransferMode::Sensor)
            .with_extract(1, 1);
        assert_eq!(Card::from_saved(sensor.saved()), sensor);
        assert_eq!(sensor.mode(), TransferMode::Sensor);
        let rsout = Card::new()
            .with_mode(TransferMode::RsOut)
            .with_extract(1, 1);
        assert_eq!(Card::from_saved(rsout.saved()), rsout);
        assert_eq!(rsout.mode(), TransferMode::RsOut);
        // Pre-sensor saves (insert/extract/stock encodings) read back unchanged.
        for card in [
            Card::new(),
            Card::new().with_mode(TransferMode::Extract),
            Card::new().with_mode(TransferMode::Stock),
        ] {
            assert_eq!(Card::from_saved(card.saved()), card);
        }
        assert_eq!(TransferMode::named("sensor"), Some(TransferMode::Sensor));
        assert_eq!(TransferMode::named("rsout"), Some(TransferMode::RsOut));
        assert_eq!(TransferMode::Sensor.name(), "sensor");
        assert_eq!(TransferMode::RsOut.name(), "rsout");
    }

    #[test]
    fn a_sensor_publishes_full_strength_only_when_matched() {
        // LaserNodeBE.updateRedstoneFromSensor: 15 when the filter matches, else 0.
        assert_eq!(sensor_strength(true), 15);
        assert_eq!(sensor_strength(false), 0);
    }

    #[test]
    fn a_redstone_gate_follows_upstream_set_enabled() {
        // BaseCardCache.setEnabled: mode 0 always; mode 1 (low) disabled when
        // the channel carries power; mode 2 (high) disabled when it does not.
        assert!(rs_enabled(0, 0));
        assert!(rs_enabled(0, 15));
        assert!(rs_enabled(1, 0));
        assert!(!rs_enabled(1, 15));
        assert!(!rs_enabled(1, 1));
        assert!(!rs_enabled(2, 0));
        assert!(rs_enabled(2, 15));
        assert!(rs_enabled(2, 1));
        // The gate is a card setting: clamped, saved, and kept by mode edits.
        let gated = Card::new().with_mode(TransferMode::Extract).with_rs_gate(2);
        assert_eq!(gated.rs_gate(), 2);
        assert_eq!(Card::from_saved(gated.saved()), gated);
        assert_eq!(Card::new().with_rs_gate(99).rs_gate(), 2);
        assert_eq!(Card::new().with_rs_gate(-1).rs_gate(), 0);
        assert_eq!(Card::new().rs_gate(), 0, "a fresh card is ungated");
    }

    #[test]
    fn an_rs_input_card_keeps_its_saved_settings() {
        // Upstream's redstone input card (CardRedstone transfer mode 0):
        // here a mode of the item card, like rsout. It must round-trip
        // without disturbing the saved insert/extract/stock/sensor/rsout
        // encodings.
        let rsin = Card::new().with_mode(TransferMode::RsIn).with_extract(1, 1);
        assert_eq!(Card::from_saved(rsin.saved()), rsin);
        assert_eq!(rsin.mode(), TransferMode::RsIn);
        assert_eq!(TransferMode::named("rsin"), Some(TransferMode::RsIn));
        assert_eq!(TransferMode::RsIn.name(), "rsin");
        for card in [
            Card::new(),
            Card::new().with_mode(TransferMode::Extract),
            Card::new().with_mode(TransferMode::Stock),
            Card::new().with_mode(TransferMode::Sensor),
            Card::new().with_mode(TransferMode::RsOut),
        ] {
            assert_eq!(Card::from_saved(card.saved()), card);
        }
    }

    #[test]
    fn a_redstone_card_item_installs_as_an_output_card() {
        // Upstream's separate CardRedstone item (LaserNode.useWithoutItem puts
        // any BaseCard on the clicked side): the port's redstone card item
        // installs as an output card on channel 0, while the item card still
        // installs as an inserter and any other item installs nothing.
        let redstone = card_from_item("laserio:card_redstone")
            .expect("the redstone card item installs a card");
        assert_eq!(redstone.mode(), TransferMode::RsOut);
        assert_eq!(redstone.channel(), 0);
        assert_eq!(redstone.amount(), DEFAULT_AMOUNT);
        assert_eq!(Card::from_saved(redstone.saved()), redstone);
        let item = card_from_item("laserio:card_item").expect("the item card installs a card");
        assert_eq!(item, Card::new());
        assert_eq!(item.mode(), TransferMode::Insert);
        assert_eq!(card_from_item("laserio:logic_chip"), None);
    }

    #[test]
    fn an_input_fold_keeps_the_strongest_signal_per_channel() {
        // populateThisRedstoneNetwork: an input card raises its channel to
        // the read strength, never lowers it below a stronger publisher.
        let mut strengths = [0; 16];
        fold_channel(&mut strengths, 1, 7);
        assert_eq!(strengths[1], 7);
        fold_channel(&mut strengths, 1, 15);
        assert_eq!(strengths[1], 15);
        fold_channel(&mut strengths, 1, 3);
        assert_eq!(strengths[1], 15, "a weaker input never lowers the channel");
        fold_channel(&mut strengths, 2, 5);
        assert_eq!(strengths[2], 5);
        assert_eq!(strengths[1], 15, "channels fold independently");
        fold_channel(&mut strengths, 3, 99);
        assert_eq!(strengths[3], 15, "a signal above 15 clamps to full");
        fold_channel(&mut strengths, 4, -3);
        assert_eq!(strengths[4], 0, "a negative read contributes nothing");
    }

    #[test]
    fn a_strong_rsout_card_keeps_its_saved_settings() {
        // Upstream's strong flag lives on the output card
        // (CardRedstone.getStrong); here it is a flag on the rsout card.
        // It must round-trip without disturbing mode/channel/amount/gate.
        let strong = Card::new()
            .with_mode(TransferMode::RsOut)
            .with_extract(3, 4)
            .with_rs_gate(2)
            .with_rs_strong(true);
        assert!(strong.rs_strong());
        assert_eq!(Card::from_saved(strong.saved()), strong);
        let weak = Card::new().with_mode(TransferMode::RsOut);
        assert!(!weak.rs_strong(), "a fresh rsout card is weak");
        assert_eq!(Card::from_saved(weak.saved()), weak);
        assert!(
            !strong.with_rs_strong(false).rs_strong(),
            "the flag clears again"
        );
        assert_eq!(
            Card::from_saved(strong.with_rs_strong(false).saved()).rs_gate(),
            2,
            "clearing strong keeps the gate"
        );
    }

    #[test]
    fn a_strong_output_answers_direct_only_when_strong() {
        // LaserNode.getSignal answers the stripped strength either way;
        // getDirectSignal answers it only for a strong card (encoded +15
        // upstream), and 0 for a weak one.
        assert_eq!(output_signal(15, false, false), 15);
        assert_eq!(output_signal(15, false, true), 0);
        assert_eq!(output_signal(15, true, false), 15);
        assert_eq!(output_signal(15, true, true), 15);
        assert_eq!(output_signal(7, true, true), 7);
        assert_eq!(output_signal(7, false, true), 0);
        assert_eq!(output_signal(0, true, true), 0);
        assert_eq!(output_signal(99, true, false), 15, "strength clamps to 15");
        assert_eq!(output_signal(-3, true, true), 0);
    }

    #[test]
    fn a_network_without_destinations_moves_nothing() {
        assert_eq!(
            spend_budget(DEFAULT_AMOUNT, &[], |_, _| unreachable!("no destination")),
            0
        );
        let mut calls = 0;
        let spent = spend_budget(4, &[0], |_, _| {
            calls += 1;
            0
        });
        assert_eq!(spent, 0);
        assert_eq!(calls, 1, "the destination was asked and refused");
    }

    #[test]
    fn a_count_threshold_matches_at_or_above_its_count() {
        // Upstream's FilterCount branch (LaserNodeBE.java:759-779): a filtered
        // stack matches while the sensed inventory holds at least its count.
        let at_least = CountFilter::new(20, false);
        assert!(!at_least.matches(19), "below the threshold");
        assert!(at_least.matches(20), "at the threshold");
        assert!(at_least.matches(21), "above the threshold");
    }

    #[test]
    fn an_exact_count_threshold_matches_only_at_its_count() {
        // The exact flag (`sensorCardCache.exact`) demands equality, not just
        // the lower bound: one item above falls back out of the match.
        let exact = CountFilter::new(20, true);
        assert!(!exact.matches(19));
        assert!(exact.matches(20));
        assert!(!exact.matches(21), "exact rejects one above");
    }

    #[test]
    fn a_count_threshold_round_trips_through_its_saved_int() {
        // One signed int carries the threshold: none at zero, at-least when
        // positive, exactly when negative.
        assert_eq!(CountFilter::from_saved(0), None);
        assert_eq!(
            CountFilter::from_saved(20),
            Some(CountFilter::new(20, false))
        );
        assert_eq!(
            CountFilter::from_saved(-20),
            Some(CountFilter::new(20, true))
        );
        assert_eq!(CountFilter::new(20, false).saved(), 20);
        assert_eq!(CountFilter::new(20, true).saved(), -20);
        // A damaged save clamps instead of panicking.
        assert_eq!(
            CountFilter::from_saved(i32::MIN),
            Some(CountFilter::new(i32::MAX as u32, true))
        );
        assert_eq!(CountFilter::new(u32::MAX, false).saved(), i32::MAX);
    }

    #[test]
    fn the_menu_maps_its_slots_to_one_action_each() {
        // The six side slots select that side, in `FACE_NAMES` order.
        for face in 0..FACE_COUNT {
            assert_eq!(
                menu_action(face),
                Some(MenuAction::Select(face)),
                "side {face}"
            );
        }
        assert_eq!(menu_action(MENU_MODE_SLOT), Some(MenuAction::CycleMode));
        assert_eq!(menu_action(MENU_AMOUNT_SLOT), Some(MenuAction::BumpAmount));
        assert_eq!(
            menu_action(MENU_CHANNEL_SLOT),
            Some(MenuAction::BumpChannel)
        );
        assert_eq!(
            menu_action(MENU_OVERCLOCK_SLOT),
            Some(MenuAction::BumpOverclock)
        );
        assert_eq!(menu_action(MENU_GATE_SLOT), Some(MenuAction::CycleGate));
        assert_eq!(menu_action(MENU_CARD_SLOT), Some(MenuAction::BumpCard));
        assert_eq!(
            menu_action(MENU_NODE_OVERCLOCK_SLOT),
            Some(MenuAction::NodeOverclocker)
        );
        // The player's inventory slots and an outside click act on nothing.
        assert_eq!(menu_action(MENU_SIZE), None);
        assert_eq!(menu_action(usize::MAX), None, "an outside click (-999)");
    }

    #[test]
    fn the_menu_shows_each_sides_card_and_the_selected_sides_settings() {
        let cards = Cards::new()
            .with(
                WEST,
                Some(
                    Card::new()
                        .with_mode(TransferMode::Extract)
                        .with_extract(3, 7),
                ),
            )
            .with(NORTH, Some(Card::new().with_mode(TransferMode::Sensor)));
        let entries = menu_entries(&cards, 2, 0, WEST, 0);
        assert_eq!(entries.len(), MENU_SIZE);
        assert_eq!(
            entries[WEST],
            Some(MenuEntry {
                item: MENU_CARD_ITEM,
                count: 1
            })
        );
        assert_eq!(
            entries[NORTH],
            Some(MenuEntry {
                item: MENU_CARD_ITEM,
                count: 1
            })
        );
        assert_eq!(entries[EAST], None, "no card, no side entry");
        // The selected side's settings: extract is the second mode, amount 7,
        // channel 3 shown as 4, two overclockers shown as 3, gate off shown as 1.
        assert_eq!(
            entries[MENU_MODE_SLOT],
            Some(MenuEntry {
                item: MENU_MODE_ITEM,
                count: 2
            })
        );
        assert_eq!(
            entries[MENU_AMOUNT_SLOT],
            Some(MenuEntry {
                item: MENU_AMOUNT_ITEM,
                count: 7
            })
        );
        assert_eq!(
            entries[MENU_CHANNEL_SLOT],
            Some(MenuEntry {
                item: MENU_CHANNEL_ITEM,
                count: 4
            })
        );
        assert_eq!(
            entries[MENU_OVERCLOCK_SLOT],
            Some(MenuEntry {
                item: MENU_OVERCLOCK_ITEM,
                count: 3
            })
        );
        assert_eq!(
            entries[MENU_GATE_SLOT],
            Some(MenuEntry {
                item: MENU_GATE_ITEM,
                count: 1
            })
        );
        // A selected side with no card has no settings to show.
        let empty = menu_entries(&cards, 0, 0, EAST, 0);
        assert_eq!(empty[MENU_MODE_SLOT], None);
        assert_eq!(empty[MENU_AMOUNT_SLOT], None);
    }

    #[test]
    fn a_side_card_selector_wraps_at_the_side_card_count() {
        // No card and one card both stay on the first; two or more wrap.
        assert_eq!(next_card_index(0, 0), 0);
        assert_eq!(next_card_index(0, 1), 0);
        assert_eq!(next_card_index(0, 2), 1);
        assert_eq!(next_card_index(1, 2), 0);
        assert_eq!(next_card_index(1, 3), 2);
        assert_eq!(next_card_index(2, 3), 0);
        // A stale index larger than the side heals to the first card.
        assert_eq!(next_card_index(7, 2), 0);
    }

    #[test]
    fn a_right_click_on_a_side_slot_opens_that_sides_card_menu() {
        // Upstream's LaserNodeScreen: a right-click on a card slot sends
        // OpenCardPayload for that slot's card. Here one slot stands for a
        // whole side, so the right click opens the addressed card's own menu
        // instead of selecting the side.
        assert_eq!(
            menu_click(RIGHT_BUTTON, WEST),
            Some(MenuAction::OpenCard(WEST))
        );
        assert_eq!(
            menu_click(LEFT_BUTTON, WEST),
            Some(MenuAction::Select(WEST))
        );
        // Every other slot keeps the plain action, whatever the button.
        assert_eq!(
            menu_click(RIGHT_BUTTON, MENU_OVERCLOCK_SLOT),
            Some(MenuAction::BumpOverclock)
        );
        assert_eq!(
            menu_click(RIGHT_BUTTON, MENU_CARD_SLOT),
            Some(MenuAction::BumpCard)
        );
        // The player's inventory slots and an outside click act on nothing.
        assert_eq!(menu_click(RIGHT_BUTTON, MENU_SIZE), None);
        assert_eq!(menu_click(RIGHT_BUTTON, usize::MAX), None);
    }

    #[test]
    fn the_card_a_side_slot_opens_is_the_addressed_one() {
        // The selected side opens the index the selector addresses, healed to
        // its card count; another side starts at its first card, as a left
        // click's side switch resets the selector.
        assert_eq!(card_menu_index(WEST, 1, WEST, 2), 1);
        assert_eq!(card_menu_index(WEST, 5, WEST, 2), 1);
        assert_eq!(card_menu_index(WEST, 1, EAST, 3), 0);
        // A side holding no card has no index to open.
        assert_eq!(card_menu_index(WEST, 1, WEST, 0), 0);
    }

    #[test]
    fn the_menu_addresses_any_card_of_the_selected_side() {
        let cards = Cards::new()
            .with(
                WEST,
                Some(
                    Card::new()
                        .with_mode(TransferMode::Insert)
                        .with_extract(0, 3),
                ),
            )
            .push(
                WEST,
                Card::new()
                    .with_mode(TransferMode::Extract)
                    .with_extract(4, 9),
            );
        // Card 0: insert (mode index 1), amount 3, selector shows one.
        let first = menu_entries(&cards, 0, 0, WEST, 0);
        assert_eq!(
            first[MENU_MODE_SLOT],
            Some(MenuEntry {
                item: MENU_MODE_ITEM,
                count: 1
            })
        );
        assert_eq!(
            first[MENU_AMOUNT_SLOT],
            Some(MenuEntry {
                item: MENU_AMOUNT_ITEM,
                count: 3
            })
        );
        assert_eq!(
            first[MENU_CARD_SLOT],
            Some(MenuEntry {
                item: MENU_INDEX_ITEM,
                count: 1
            })
        );
        // Card 1: extract (mode index 2), amount 9, its own two overclockers as
        // three, selector shows two.
        let second = menu_entries(&cards, 2, 0, WEST, 1);
        assert_eq!(
            second[MENU_MODE_SLOT],
            Some(MenuEntry {
                item: MENU_MODE_ITEM,
                count: 2
            })
        );
        assert_eq!(
            second[MENU_AMOUNT_SLOT],
            Some(MenuEntry {
                item: MENU_AMOUNT_ITEM,
                count: 9
            })
        );
        assert_eq!(
            second[MENU_OVERCLOCK_SLOT],
            Some(MenuEntry {
                item: MENU_OVERCLOCK_ITEM,
                count: 3
            })
        );
        assert_eq!(
            second[MENU_CARD_SLOT],
            Some(MenuEntry {
                item: MENU_INDEX_ITEM,
                count: 2
            })
        );
        // A stale index clamps to the last card instead of showing nothing.
        let stale = menu_entries(&cards, 0, 0, WEST, 7);
        assert_eq!(
            stale[MENU_AMOUNT_SLOT],
            Some(MenuEntry {
                item: MENU_AMOUNT_ITEM,
                count: 9
            })
        );
        assert_eq!(
            stale[MENU_CARD_SLOT],
            Some(MenuEntry {
                item: MENU_INDEX_ITEM,
                count: 2
            })
        );
    }

    #[test]
    fn a_menu_click_wraps_each_setting_inside_what_the_screen_offers() {
        // The amount is 1..=64, the channel 0..=15, the overclocker 0..=4
        // (the delay floor), the gate off -> low -> high, and the mode cycles
        // through the six upstream transfer modes.
        assert_eq!(bump_amount(1), 2);
        assert_eq!(bump_amount(64), 1, "a full stack wraps");
        assert_eq!(bump_channel(0), 1);
        assert_eq!(bump_channel(15), 0);
        assert_eq!(bump_overclock(0), 1);
        assert_eq!(bump_overclock(4), 0, "four is the delay floor");
        assert_eq!(next_gate(0), 1);
        assert_eq!(next_gate(1), 2);
        assert_eq!(next_gate(2), 0);
        let mut mode = TransferMode::Insert;
        let mut seen = Vec::new();
        for _ in 0..6 {
            seen.push(mode);
            mode = next_mode(mode);
        }
        assert_eq!(mode, TransferMode::Insert, "six modes, then back");
        assert_eq!(seen.len(), 6);
    }

    #[test]
    fn the_card_menu_maps_its_slots_to_one_action_each() {
        // Upstream's CardItemContainer: the card, the overclocker, 15 filter
        // slots, and the amount in the spare 18th slot of a two-row menu.
        assert_eq!(card_menu_action(CARD_MENU_CARD_SLOT), None);
        assert_eq!(
            card_menu_action(CARD_MENU_OVERCLOCK_SLOT),
            Some(CardMenuAction::Overclocker)
        );
        for index in 0..CARD_MENU_FILTER_SLOTS {
            assert_eq!(
                card_menu_action(CARD_MENU_FILTER_SLOT + index),
                Some(CardMenuAction::ToggleFilter(index)),
                "filter slot {index}"
            );
        }
        assert_eq!(
            card_menu_action(CARD_MENU_AMOUNT_SLOT),
            Some(CardMenuAction::BumpAmount)
        );
        // The player's inventory slots and an outside click act on nothing.
        assert_eq!(card_menu_action(CARD_MENU_SIZE), None);
        assert_eq!(
            card_menu_action(usize::MAX),
            None,
            "an outside click (-999)"
        );
    }

    #[test]
    fn the_card_menu_shows_the_card_its_filter_entries_and_the_amount() {
        let card = Card::new()
            .with_mode(TransferMode::Extract)
            .with_extract(3, 7);
        let rules = vec![
            ItemFilter::Item("minecraft:dirt".to_string()),
            ItemFilter::Mod("minecraft".to_string()),
        ];
        let entries = card_menu_entries(card, 2, &rules);
        assert_eq!(entries.len(), CARD_MENU_SIZE);
        assert_eq!(
            entries[CARD_MENU_CARD_SLOT],
            Some(CardMenuEntry {
                item: CARD_MENU_CARD_ITEM.to_string(),
                count: 1
            })
        );
        // Two overclockers show as a two-item stack (the slot is item-backed).
        assert_eq!(
            entries[CARD_MENU_OVERCLOCK_SLOT],
            Some(CardMenuEntry {
                item: CARD_MENU_OVERCLOCK_ITEM.to_string(),
                count: 2
            })
        );
        // A basic entry shows the item it filters; any other kind a marker.
        assert_eq!(
            entries[CARD_MENU_FILTER_SLOT],
            Some(CardMenuEntry {
                item: "minecraft:dirt".to_string(),
                count: 1
            })
        );
        assert_eq!(
            entries[CARD_MENU_FILTER_SLOT + 1],
            Some(CardMenuEntry {
                item: CARD_MENU_FILTER_MARKER.to_string(),
                count: 1
            })
        );
        assert_eq!(entries[CARD_MENU_FILTER_SLOT + 2], None, "no third entry");
        assert_eq!(
            entries[CARD_MENU_AMOUNT_SLOT],
            Some(CardMenuEntry {
                item: CARD_MENU_AMOUNT_ITEM.to_string(),
                count: 7
            })
        );
    }

    #[test]
    fn a_card_menu_filter_click_takes_out_and_puts_in_entries() {
        let dirt = ItemFilter::Item("minecraft:dirt".to_string());
        let stone = ItemFilter::Item("minecraft:stone".to_string());
        let palette = vec!["minecraft:dirt".to_string(), "minecraft:stone".to_string()];
        // An occupied slot takes its entry out (upstream takes the filter
        // item out of its slot) and the list closes the gap.
        assert_eq!(
            toggle_filter(&[dirt.clone(), stone.clone()], 0, &palette),
            vec![stone.clone()]
        );
        // An empty slot puts in the first palette item the list does not
        // already hold (upstream puts a filter item in).
        assert_eq!(
            toggle_filter(std::slice::from_ref(&dirt), 1, &palette),
            vec![dirt.clone(), stone.clone()]
        );
        assert_eq!(toggle_filter(&[], 0, &palette), vec![dirt.clone()]);
        // Two clicks on one slot are the round trip out and back in.
        assert_eq!(
            toggle_filter(std::slice::from_ref(&dirt), 0, &palette),
            Vec::new()
        );
        // An exhausted palette and an out-of-range slot change nothing.
        assert_eq!(
            toggle_filter(&[dirt.clone(), stone.clone()], 2, &palette),
            vec![dirt.clone(), stone.clone()]
        );
        assert_eq!(
            toggle_filter(
                std::slice::from_ref(&dirt),
                CARD_MENU_FILTER_SLOTS,
                &palette
            ),
            vec![dirt.clone()]
        );
    }

    #[test]
    fn the_gui_knows_which_menu_it_decorates() {
        // The card menu is two rows: the card, the overclocker, the filter
        // markers and the amount, then the player's 36 slots.
        let card = vec![Some(CARD_MENU_CARD_ITEM), Some(CARD_MENU_OVERCLOCK_ITEM)];
        assert_eq!(
            gui_screen(CARD_MENU_SIZE + MENU_PLAYER_SLOTS, &card),
            Some(GuiScreen::Card)
        );
        // The overclocker slot is item-backed and empty at zero overclockers:
        // the card in the first slot and the two-row size still identify it.
        let card_empty = vec![Some(CARD_MENU_CARD_ITEM), None];
        assert_eq!(
            gui_screen(CARD_MENU_SIZE + MENU_PLAYER_SLOTS, &card_empty),
            Some(GuiScreen::Card)
        );
        // The node menu is three rows with at least one side carrying a card.
        let mut node = vec![None; MENU_SIZE];
        node[WEST] = Some(MENU_CARD_ITEM);
        assert_eq!(
            gui_screen(MENU_SIZE + MENU_PLAYER_SLOTS, &node),
            Some(GuiScreen::Node)
        );
        // A plain chest of either size is not one of the port's menus.
        let mut chest = vec![None; MENU_SIZE];
        chest[0] = Some("minecraft:dirt");
        assert_eq!(gui_screen(MENU_SIZE + MENU_PLAYER_SLOTS, &chest), None);
        let mut two_rows = vec![None; CARD_MENU_SIZE];
        two_rows[0] = Some("minecraft:dirt");
        assert_eq!(
            gui_screen(CARD_MENU_SIZE + MENU_PLAYER_SLOTS, &two_rows),
            None
        );
        // The player's own inventory is not one of them either.
        assert_eq!(gui_screen(MENU_PLAYER_SLOTS, &[]), None);
    }

    #[test]
    fn the_gui_controls_name_the_slot_a_press_acts_on() {
        // A box per container slot, one row of 9 at a time.
        let boxes: Vec<Option<[f32; 4]>> = (0..MENU_SIZE + MENU_PLAYER_SLOTS)
            .map(|slot| {
                Some([
                    100.0 + (slot % 9) as f32 * 18.0,
                    50.0 + (slot / 9) as f32 * 18.0,
                    16.0,
                    16.0,
                ])
            })
            .collect();
        let controls = gui_controls(GuiScreen::Node, &boxes);
        // One tab per side plus the four settings buttons.
        assert_eq!(controls.len(), FACE_COUNT + 4);
        assert!(controls.iter().any(|c| c.slot == WEST && c.label == "W"));
        assert!(
            controls
                .iter()
                .any(|c| c.slot == MENU_AMOUNT_SLOT && c.label == "A+")
        );
        assert!(
            controls
                .iter()
                .any(|c| c.slot == MENU_CARD_SLOT && c.label == "C>")
        );
        let card = gui_controls(GuiScreen::Card, &boxes);
        assert_eq!(card.len(), 2);
        assert!(
            card.iter()
                .any(|c| c.slot == CARD_MENU_AMOUNT_SLOT && c.label == "A+")
        );
        // A hidden slot has no control.
        let mut hidden = boxes.clone();
        hidden[WEST] = None;
        hidden[MENU_AMOUNT_SLOT] = None;
        let controls = gui_controls(GuiScreen::Node, &hidden);
        assert!(!controls.iter().any(|c| c.slot == WEST));
        assert!(!controls.iter().any(|c| c.slot == MENU_AMOUNT_SLOT));
    }

    #[test]
    fn a_press_hits_a_control_inside_its_rect_only() {
        let controls = [GuiControl {
            rect: [10.0, 20.0, 18.0, 18.0],
            slot: WEST,
            label: "W",
        }];
        assert_eq!(gui_control_at(&controls, [10.0, 20.0]), Some(controls[0]));
        assert_eq!(gui_control_at(&controls, [27.9, 37.9]), Some(controls[0]));
        assert_eq!(
            gui_control_at(&controls, [28.0, 20.0]),
            None,
            "the right edge is outside"
        );
        assert_eq!(gui_control_at(&controls, [9.9, 20.0]), None, "left of it");
        assert_eq!(gui_control_at(&controls, [10.0, 38.0]), None, "below it");
    }

    #[test]
    fn the_wrench_pairs_within_eight_blocks_only() {
        // Upstream's `BlockPos.closerThan(pos, 8)`: a strict Euclidean bound,
        // so exactly 8 blocks away is already out of range.
        let origin = [0, 0, 0];
        assert!(link_allowed(origin, [7, 0, 0]));
        assert!(link_allowed(origin, [0, -6, 0]));
        assert!(link_allowed(origin, [4, 4, 4]), "48 < 64");
        assert!(!link_allowed(origin, [8, 0, 0]), "exactly 8 is refused");
        assert!(!link_allowed(origin, [5, 5, 5]), "75 >= 64");
        // The rule is symmetric: the order of the two clicks does not matter.
        assert_eq!(
            link_allowed([10, 100, 0], [16, 100, 4]),
            link_allowed([16, 100, 4], [10, 100, 0])
        );
    }

    #[test]
    fn a_wrench_click_pairs_unpairs_and_refuses() {
        let here = "minecraft:the_end";
        let a = GlobalPos::new(here, [10, 100, 0]);
        let b = GlobalPos::new(here, [16, 100, 0]);
        let far = GlobalPos::new(here, [30, 100, 0]);
        // The first click on an unlinked block is the pending one.
        let (pending, action) = link_click(None, a.clone(), false, LinkReach::Wrench);
        assert_eq!(pending, Some(a.clone()));
        assert_eq!(action, LinkAction::Pending { at: a.clone() });
        // The same block again clears the choice.
        let (pending, action) = link_click(pending, a.clone(), false, LinkReach::Wrench);
        assert_eq!(pending, None);
        assert_eq!(action, LinkAction::Cancelled { at: a.clone() });
        // A second block in range pairs the two.
        let (pending, action) = link_click(Some(a.clone()), b.clone(), false, LinkReach::Wrench);
        assert_eq!(pending, None);
        assert_eq!(
            action,
            LinkAction::Paired {
                from: a.clone(),
                to: b.clone()
            }
        );
        // Out of range is refused and keeps the pending block.
        let (pending, action) = link_click(Some(a.clone()), far.clone(), false, LinkReach::Wrench);
        assert_eq!(pending, Some(a.clone()));
        assert_eq!(
            action,
            LinkAction::Refused {
                from: a.clone(),
                to: far
            }
        );
        // Another dimension is refused too: the plain wrench is same-level only
        // (upstream `!level.equals(sourceLevel)`).
        let elsewhere = GlobalPos::new("minecraft:the_nether", [10, 100, 0]);
        let (pending, action) =
            link_click(Some(a.clone()), elsewhere.clone(), false, LinkReach::Wrench);
        assert_eq!(pending, Some(a.clone()));
        assert_eq!(
            action,
            LinkAction::Refused {
                from: a,
                to: elsewhere
            }
        );
        // A click on an already linked block removes its link.
        let (pending, action) = link_click(
            Some(GlobalPos::new(here, [10, 100, 0])),
            b.clone(),
            true,
            LinkReach::Wrench,
        );
        assert_eq!(pending, None);
        assert_eq!(action, LinkAction::Unlinked { at: b });
    }

    #[test]
    fn two_advanced_connectors_pair_across_distance_and_dimensions() {
        // Upstream `LaserWrench.use`: "If both nodes are Advanced, we can connect
        // them despite distance, so skip that check and connect now" - no range
        // and no level equality for two advanced connectors.
        let a = GlobalPos::new("minecraft:the_end", [0, 100, 0]);
        let far = GlobalPos::new("minecraft:the_end", [400, 100, 0]);
        let nether = GlobalPos::new("minecraft:the_nether", [0, 100, 0]);
        let (pending, action) =
            link_click(Some(a.clone()), far.clone(), false, LinkReach::Advanced);
        assert_eq!(pending, None);
        assert_eq!(
            action,
            LinkAction::Paired {
                from: a.clone(),
                to: far
            }
        );
        let (pending, action) =
            link_click(Some(a.clone()), nether.clone(), false, LinkReach::Advanced);
        assert_eq!(pending, None);
        assert_eq!(
            action,
            LinkAction::Paired {
                from: a,
                to: nether
            }
        );
        // The advanced reach changes only the reach rule: a linked block still
        // unlinks, and the same block still cancels.
        let b = GlobalPos::new("minecraft:the_end", [1, 100, 0]);
        let (_, action) = link_click(Some(b.clone()), b.clone(), false, LinkReach::Advanced);
        assert!(matches!(action, LinkAction::Cancelled { .. }));
        let (_, action) = link_click(None, b.clone(), true, LinkReach::Advanced);
        assert_eq!(action, LinkAction::Unlinked { at: b });
    }

    #[test]
    fn the_link_readout_names_the_partner_and_its_dimension_when_elsewhere() {
        let here = "minecraft:the_end";
        assert_eq!(link_line(None, here), "unlinked");
        assert_eq!(
            link_line(Some(&GlobalPos::new(here, [53, 100, 4])), here),
            "linked to 53,100,4"
        );
        assert_eq!(
            link_line(Some(&GlobalPos::new(here, [-1, 0, 7])), here),
            "linked to -1,0,7"
        );
        // A partner in another level says so: a bare position would read as
        // this level.
        assert_eq!(
            link_line(
                Some(&GlobalPos::new("minecraft:the_nether", [0, 100, 0])),
                here
            ),
            "linked to minecraft:the_nether 0,100,0"
        );
    }

    #[test]
    fn a_node_keeps_a_card_list_per_side() {
        // Upstream keeps nine card slots per side (LaserNodeContainer.
        // CARDSLOTS = 9); the first card is the one the side's settings and
        // menu describe.
        let a = Card::new()
            .with_mode(TransferMode::Extract)
            .with_extract(0, 1);
        let b = Card::new()
            .with_mode(TransferMode::Extract)
            .with_extract(1, 1);
        let mut cards = Cards::new().with(WEST, Some(a));
        assert_eq!(cards.list(WEST), std::slice::from_ref(&a));
        cards = cards.push(WEST, b);
        assert_eq!(cards.list(WEST), &[a, b]);
        assert_eq!(cards.get(WEST), Some(a), "the first card is the side's");
        assert_eq!(cards.at(WEST, 1), Some(b));
        assert_eq!(cards.at(WEST, 2), None);
        assert_eq!(cards.count(), 2);
        // The list clamps at upstream's nine slots.
        for _ in 0..20 {
            cards = cards.push(WEST, a);
        }
        assert_eq!(cards.list(WEST).len(), MAX_CARDS_PER_SIDE);
        // Removing one shifts the rest; replacing keeps the order.
        cards = cards.remove(WEST, 0);
        assert_eq!(cards.list(WEST).len(), MAX_CARDS_PER_SIDE - 1);
        assert_eq!(cards.at(WEST, 0), Some(b));
        cards = cards.replace_at(WEST, 0, a);
        assert_eq!(cards.at(WEST, 0), Some(a));
        // Another side is untouched, and a bad index changes nothing.
        assert!(cards.list(EAST).is_empty());
        let same = cards.clone().remove(WEST, 99);
        assert_eq!(same, cards);
        assert_eq!(cards.cards().count(), cards.count());
    }

    #[test]
    fn an_old_save_reads_one_card_and_the_list_wins() {
        // `cards_<face>` is the authority; a save with only `card_<face>`
        // (every version before this slice) reads as a one-card list.
        let a = Card::new().with_mode(TransferMode::Extract);
        let b = Card::new().with_extract(3, 4);
        assert!(cards_from_saved(None, None).is_empty());
        assert_eq!(cards_from_saved(Some(a.saved()), None), vec![a]);
        assert_eq!(
            cards_from_saved(Some(a.saved()), Some(&[a.saved(), b.saved()])),
            vec![a, b]
        );
        assert!(cards_from_saved(Some(a.saved()), Some(&[])).is_empty());
        // A list past the nine slots is clamped.
        let long: Vec<i32> = (0..20).map(|_| a.saved()).collect();
        assert_eq!(
            cards_from_saved(None, Some(&long)).len(),
            MAX_CARDS_PER_SIDE
        );
    }

    #[test]
    fn a_node_overclocker_raises_how_many_cards_operate() {
        // Upstream LaserNodeBE: `if (countCardsHandled > nodeSideCache.
        // overClocker) continue;` - one card runs, plus one per node
        // overclocker, and only a successful operation counts.
        assert_eq!(operating_cards(0), 1);
        assert_eq!(operating_cards(1), 2);
        assert_eq!(operating_cards(3), 4);
        let cards = Cards::new()
            .push(WEST, Card::new())
            .push(WEST, Card::new())
            .push(WEST, Card::new());
        assert_eq!(cards.operating(WEST, 0), 1);
        assert_eq!(cards.operating(WEST, 1), 2);
        assert_eq!(cards.operating(WEST, 2), 3);
        assert_eq!(cards.operating(WEST, 9), 3, "never more than it holds");
        assert_eq!(cards.operating(EAST, 9), 0, "no cards, nothing runs");
    }

    #[test]
    fn a_node_overclocker_item_raises_the_side_count_to_the_slot_limit() {
        // Upstream's ninth handler slot accepts only the OverclockerNode item
        // and returns `getSlotLimit(9) = 8` (LaserNodeItemHandler), so one side
        // holds at most eight and `n + 1` cards operate.
        assert_eq!(install_overclocker(0, MAX_NODE_OVERCLOCKERS), 1);
        assert_eq!(install_overclocker(1, MAX_NODE_OVERCLOCKERS), 2);
        assert_eq!(install_overclocker(7, MAX_NODE_OVERCLOCKERS), 8);
        // The ninth slot's stack limit is eight.
        assert_eq!(install_overclocker(8, MAX_NODE_OVERCLOCKERS), 8);
        assert_eq!(
            install_overclocker(255, MAX_NODE_OVERCLOCKERS),
            8,
            "a damaged count clamps"
        );
        assert_eq!(
            operating_cards(install_overclocker(0, MAX_NODE_OVERCLOCKERS)),
            2
        );
        assert_eq!(operating_cards(MAX_NODE_OVERCLOCKERS), MAX_CARDS_PER_SIDE);
        // The saved int clamps to the slot limit as well, so a command or an
        // old save cannot install past the stack; a negative one is none.
        assert_eq!(clamp_node_overclock(-1), 0);
        assert_eq!(clamp_node_overclock(3), 3);
        assert_eq!(clamp_node_overclock(i32::MAX), MAX_NODE_OVERCLOCKERS);
    }

    #[test]
    fn the_node_overclocker_slot_shows_the_sides_item_count() {
        // Upstream's ninth handler slot shows the side's node-overclocker
        // stack; this port shows it in its own menu slot, empty at zero.
        let cards = Cards::new().push(WEST, Card::new());
        let empty = menu_entries(&cards, 0, 0, WEST, 0);
        assert_eq!(empty[MENU_NODE_OVERCLOCK_SLOT], None, "no item, no entry");
        let two = menu_entries(&cards, 0, 2, WEST, 0);
        assert_eq!(
            two[MENU_NODE_OVERCLOCK_SLOT],
            Some(MenuEntry {
                item: MENU_NODE_OVERCLOCK_ITEM,
                count: 2
            })
        );
        // The slot is the node's, not the selected side's card's: a side with
        // no card still shows the node overclockers installed on it.
        let no_card = menu_entries(&Cards::new(), 0, 1, WEST, 0);
        assert_eq!(
            no_card[MENU_NODE_OVERCLOCK_SLOT],
            Some(MenuEntry {
                item: MENU_NODE_OVERCLOCK_ITEM,
                count: 1
            })
        );
    }

    #[test]
    fn a_node_overclocker_slot_click_inserts_or_removes_one() {
        // The carried item decides: one overclocker goes in while the ninth
        // slot has room, nothing else goes in, and an empty hand takes one out.
        let limit = MAX_NODE_OVERCLOCKERS;
        assert_eq!(
            overclock_click(
                Some(MENU_NODE_OVERCLOCK_ITEM),
                MENU_NODE_OVERCLOCK_ITEM,
                0,
                limit
            ),
            OverclockAction::Insert
        );
        assert_eq!(
            overclock_click(
                Some(MENU_NODE_OVERCLOCK_ITEM),
                MENU_NODE_OVERCLOCK_ITEM,
                MAX_NODE_OVERCLOCKERS - 1,
                limit
            ),
            OverclockAction::Insert
        );
        assert_eq!(
            overclock_click(
                Some(MENU_NODE_OVERCLOCK_ITEM),
                MENU_NODE_OVERCLOCK_ITEM,
                MAX_NODE_OVERCLOCKERS,
                limit
            ),
            OverclockAction::Nothing,
            "the ninth slot is full"
        );
        assert_eq!(
            overclock_click(Some("minecraft:dirt"), MENU_NODE_OVERCLOCK_ITEM, 0, limit),
            OverclockAction::Nothing,
            "another item does not install"
        );
        assert_eq!(
            overclock_click(None, MENU_NODE_OVERCLOCK_ITEM, 3, limit),
            OverclockAction::Remove
        );
        assert_eq!(
            overclock_click(None, MENU_NODE_OVERCLOCK_ITEM, 0, limit),
            OverclockAction::Nothing,
            "nothing to take out"
        );
    }

    #[test]
    fn a_pickup_takes_the_whole_node_overclocker_stack() {
        // Vanilla's pickup moves the slot's whole stack onto the cursor; the
        // slot keeps nothing.
        assert_eq!(pickup_count(0), 0);
        assert_eq!(pickup_count(1), 1);
        assert_eq!(
            u8::try_from(pickup_count(MAX_NODE_OVERCLOCKERS)).unwrap_or(0),
            MAX_NODE_OVERCLOCKERS
        );
    }

    #[test]
    fn a_shift_click_moves_the_whole_node_overclocker_stack() {
        // Upstream quickMoveStack: a stack in the ninth slot goes to the
        // inventory whole, and an OverclockerNode in the inventory goes into
        // the slot, up to getSlotLimit(9) = 8.
        let one = Some(MENU_NODE_OVERCLOCK_ITEM);
        let limit = MAX_NODE_OVERCLOCKERS;
        assert_eq!(
            overclock_quick_move(2, None, 0, MENU_NODE_OVERCLOCK_ITEM, limit),
            OverclockQuickMove::TakeOut { count: 2 },
            "the slot's whole stack moves out"
        );
        assert_eq!(
            overclock_quick_move(0, one, 2, MENU_NODE_OVERCLOCK_ITEM, limit),
            OverclockQuickMove::PutIn { count: 2 },
            "the carried whole stack moves in"
        );
        assert_eq!(
            overclock_quick_move(0, one, 12, MENU_NODE_OVERCLOCK_ITEM, limit),
            OverclockQuickMove::PutIn {
                count: MAX_NODE_OVERCLOCKERS
            },
            "the slot's eight-item limit caps what goes in"
        );
        assert_eq!(
            overclock_quick_move(
                MAX_NODE_OVERCLOCKERS,
                one,
                5,
                MENU_NODE_OVERCLOCK_ITEM,
                limit
            ),
            OverclockQuickMove::TakeOut {
                count: MAX_NODE_OVERCLOCKERS
            },
            "a full slot is emptied, not filled"
        );
        assert_eq!(
            overclock_quick_move(
                0,
                Some("minecraft:dirt"),
                5,
                MENU_NODE_OVERCLOCK_ITEM,
                limit
            ),
            OverclockQuickMove::Nothing,
            "another item never goes in"
        );
        assert_eq!(
            overclock_quick_move(0, None, 0, MENU_NODE_OVERCLOCK_ITEM, limit),
            OverclockQuickMove::Nothing
        );
    }

    #[test]
    fn a_hotbar_key_swaps_the_node_overclocker_slot_with_that_hotbar_slot() {
        // Vanilla's SWAP click exchanges the two stacks whole; the slot takes
        // only the overclocker and at most eight, as its mayPlace decides.
        let one = Some((MENU_NODE_OVERCLOCK_ITEM, 1));
        let limit = MAX_NODE_OVERCLOCKERS;
        assert_eq!(
            overclock_swap(2, one, MENU_NODE_OVERCLOCK_ITEM, limit),
            Some(OverclockSwap {
                installed: 1,
                hotbar: 2
            })
        );
        assert_eq!(
            overclock_swap(2, None, MENU_NODE_OVERCLOCK_ITEM, limit),
            Some(OverclockSwap {
                installed: 0,
                hotbar: 2
            }),
            "an empty hotbar slot still takes the slot's stack"
        );
        let three = Some((MENU_NODE_OVERCLOCK_ITEM, 3));
        assert_eq!(
            overclock_swap(0, three, MENU_NODE_OVERCLOCK_ITEM, limit),
            Some(OverclockSwap {
                installed: 3,
                hotbar: 0
            })
        );
        assert_eq!(
            overclock_swap(
                2,
                Some(("minecraft:dirt", 1)),
                MENU_NODE_OVERCLOCK_ITEM,
                limit
            ),
            None,
            "the slot refuses another item"
        );
        let pair = (
            MENU_NODE_OVERCLOCK_ITEM,
            u32::from(MAX_NODE_OVERCLOCKERS) + 1,
        );
        let too_many = Some(pair);
        assert_eq!(
            overclock_swap(2, too_many, MENU_NODE_OVERCLOCK_ITEM, limit),
            None,
            "the slot's limit refuses the swap"
        );
    }

    #[test]
    fn the_card_overclocker_slot_shows_the_cards_item_count() {
        // Upstream's card menu second fixed slot is a CardOverclockSlot over
        // CardItemHandler slot 1: it shows the card's overclocker stack, empty
        // at zero, and its getSlotLimit(1) is four.
        let card = Card::new().with_extract(0, 1);
        assert_eq!(CARD_MENU_OVERCLOCK_ITEM, "laserio:overclocker_card");
        assert_eq!(
            card_menu_entries(card, 0, &[])[CARD_MENU_OVERCLOCK_SLOT],
            None,
            "no item, no entry"
        );
        assert_eq!(
            card_menu_entries(card, 2, &[])[CARD_MENU_OVERCLOCK_SLOT],
            Some(CardMenuEntry {
                item: CARD_MENU_OVERCLOCK_ITEM.to_string(),
                count: 2
            })
        );
        assert_eq!(
            card_menu_entries(card, 9, &[])[CARD_MENU_OVERCLOCK_SLOT],
            Some(CardMenuEntry {
                item: CARD_MENU_OVERCLOCK_ITEM.to_string(),
                count: u32::from(MAX_CARD_OVERCLOCKERS)
            }),
            "the slot shows at most its four-item limit"
        );
    }

    #[test]
    fn a_card_overclocker_slot_click_inserts_or_removes_one() {
        // The carried item decides, as on the node's overclocker slot: one
        // overclocker goes in while the slot has room, an empty hand takes one
        // out (upstream's CardOverclockSlot.mayPlace accepts only the item).
        let item = CARD_MENU_OVERCLOCK_ITEM;
        assert_eq!(
            overclock_click(Some(item), item, 0, MAX_CARD_OVERCLOCKERS),
            OverclockAction::Insert
        );
        assert_eq!(
            overclock_click(
                Some(item),
                item,
                MAX_CARD_OVERCLOCKERS,
                MAX_CARD_OVERCLOCKERS
            ),
            OverclockAction::Nothing,
            "the slot is full"
        );
        assert_eq!(
            overclock_click(Some("minecraft:dirt"), item, 0, MAX_CARD_OVERCLOCKERS),
            OverclockAction::Nothing,
            "another item does not install"
        );
        assert_eq!(
            overclock_click(None, item, 2, MAX_CARD_OVERCLOCKERS),
            OverclockAction::Remove
        );
        assert_eq!(
            overclock_click(None, item, 0, MAX_CARD_OVERCLOCKERS),
            OverclockAction::Nothing
        );
    }

    #[test]
    fn a_shift_click_moves_the_whole_card_overclocker_stack() {
        // Upstream's quickMoveStack moves the overclocker stack between the
        // card's menu slot and the inventory, capped by getSlotLimit(1) = 4.
        let item = Some(CARD_MENU_OVERCLOCK_ITEM);
        assert_eq!(
            overclock_quick_move(0, item, 2, CARD_MENU_OVERCLOCK_ITEM, MAX_CARD_OVERCLOCKERS),
            OverclockQuickMove::PutIn { count: 2 }
        );
        assert_eq!(
            overclock_quick_move(0, item, 12, CARD_MENU_OVERCLOCK_ITEM, MAX_CARD_OVERCLOCKERS),
            OverclockQuickMove::PutIn {
                count: MAX_CARD_OVERCLOCKERS
            },
            "the slot's four-item limit caps what goes in"
        );
        assert_eq!(
            overclock_quick_move(2, item, 5, CARD_MENU_OVERCLOCK_ITEM, MAX_CARD_OVERCLOCKERS),
            OverclockQuickMove::TakeOut { count: 2 },
            "a filled slot gives its stack back first"
        );
        assert_eq!(
            overclock_quick_move(
                0,
                Some("minecraft:dirt"),
                5,
                CARD_MENU_OVERCLOCK_ITEM,
                MAX_CARD_OVERCLOCKERS
            ),
            OverclockQuickMove::Nothing,
            "another item never goes in"
        );
    }

    #[test]
    fn a_hotbar_key_swaps_the_card_overclocker_slot_with_that_hotbar_slot() {
        // Vanilla's SWAP click exchanges the two stacks whole, as on the node's
        // slot, but the card slot takes at most four.
        let item = CARD_MENU_OVERCLOCK_ITEM;
        assert_eq!(
            overclock_swap(2, Some((item, 1)), item, MAX_CARD_OVERCLOCKERS),
            Some(OverclockSwap {
                installed: 1,
                hotbar: 2
            })
        );
        assert_eq!(
            overclock_swap(1, None, item, MAX_CARD_OVERCLOCKERS),
            Some(OverclockSwap {
                installed: 0,
                hotbar: 1
            }),
            "an empty hotbar slot still takes the slot's stack"
        );
        assert_eq!(
            overclock_swap(1, Some(("minecraft:dirt", 1)), item, MAX_CARD_OVERCLOCKERS),
            None,
            "the slot refuses another item"
        );
        assert_eq!(
            overclock_swap(
                1,
                Some((item, u32::from(MAX_CARD_OVERCLOCKERS) + 1)),
                item,
                MAX_CARD_OVERCLOCKERS
            ),
            None,
            "the slot's limit refuses the swap"
        );
        assert_eq!(
            overclock_swap(
                MAX_CARD_OVERCLOCKERS + 1,
                Some((item, 1)),
                item,
                MAX_CARD_OVERCLOCKERS
            ),
            None,
            "a saved count past the slot's limit has no stack to swap"
        );
    }

    #[test]
    fn a_quick_craft_drag_installs_each_slots_share() {
        // Vanilla packs the drag type above the phase in the click's button:
        // a left drag starts at 0, adds slots at 1 and ends at 2; a right drag
        // the same plus 4.
        assert_eq!(drag_stage(0), (0, 0));
        assert_eq!(drag_stage(1), (0, 1));
        assert_eq!(drag_stage(2), (0, 2));
        assert_eq!(drag_stage(4), (1, 0));
        assert_eq!(drag_stage(6), (1, 2));
        assert_eq!(drag_stage(8), (2, 0));
        // A drag starts only with a carried stack and a known type.
        assert_eq!(Drag::start(0, 0), None, "nothing to spread");
        assert!(Drag::start(4, 2).is_some());
        // One click per crossed slot, each once.
        let mut drag = Drag::start(0, 2).expect("a left drag over a carried stack");
        drag.add(1);
        drag.add(2);
        drag.add(1);
        assert_eq!(drag.slots(), &[1, 2]);
        // A left drag shares the carried count between the crossed slots: two
        // over two slots places one in each, so one into the overclocker slot.
        assert_eq!(drag.install(1, 2, 0, MAX_CARD_OVERCLOCKERS), 1);
        assert_eq!(drag.install(2, 2, 0, MAX_CARD_OVERCLOCKERS), 1);
        assert_eq!(
            drag.install(0, 2, 0, MAX_CARD_OVERCLOCKERS),
            0,
            "a slot the drag never crossed gets nothing"
        );
        assert_eq!(
            drag.install(1, 2, MAX_CARD_OVERCLOCKERS, MAX_CARD_OVERCLOCKERS),
            0,
            "a full slot has no room"
        );
        // The slot's room caps the share even when the drag would place more.
        assert_eq!(
            drag.install(1, 2, MAX_CARD_OVERCLOCKERS - 1, MAX_CARD_OVERCLOCKERS),
            1
        );
        assert_eq!(
            drag.install(1, 0, 0, MAX_CARD_OVERCLOCKERS),
            0,
            "an empty cursor"
        );
        // A right drag places one in each crossed slot.
        let mut right = Drag::start(4, 2).expect("a right drag");
        right.add(1);
        right.add(2);
        assert_eq!(right.install(1, 2, 0, MAX_CARD_OVERCLOCKERS), 1);
        // Four over two slots: two each on the left.
        let mut four = Drag::start(0, 4).expect("a left drag of four");
        four.add(1);
        four.add(2);
        assert_eq!(four.install(1, 4, 0, MAX_CARD_OVERCLOCKERS), 2);
        // A drag over one slot is a plain pickup: one item.
        let mut one = Drag::start(0, 3).expect("a left drag");
        one.add(1);
        assert_eq!(one.install(1, 3, 0, MAX_CARD_OVERCLOCKERS), 1);
    }

    #[test]
    fn a_drag_over_the_node_overclocker_slot_installs_its_share() {
        // The node menu's overclocker slot is upstream's ninth handler slot,
        // a plain Slot, so a quick-craft drag over it takes vanilla's share of
        // the carried stack exactly as the card menu's slot does - with the
        // node slot's own eight-item limit.
        let mut drag = Drag::start(0, 4).expect("a left drag of four");
        drag.add(MENU_NODE_OVERCLOCK_SLOT);
        drag.add(MENU_MODE_SLOT);
        assert_eq!(
            node_drag_install(&drag, 4, 0),
            2,
            "four over two slots places two in the node slot"
        );
        assert_eq!(
            node_drag_install(&drag, 4, 7),
            1,
            "the slot's room caps the share"
        );
        assert_eq!(
            node_drag_install(&drag, 4, MAX_NODE_OVERCLOCKERS),
            0,
            "a full slot takes nothing"
        );
        let mut elsewhere = Drag::start(0, 4).expect("a left drag");
        elsewhere.add(MENU_MODE_SLOT);
        assert_eq!(
            node_drag_install(&elsewhere, 4, 0),
            0,
            "a drag that never crossed the slot installs nothing"
        );
    }

    #[test]
    fn a_side_settings_list_migrates_an_old_single_set_to_card_0() {
        // Before this slice one filter/cap/stock/count/overclocker set served
        // the whole side (the recorded settings-in-BE deviation). Upstream
        // keeps them on each card item; a save written with one set and
        // several cards gives it to the first card - the slot every
        // side-wide command addressed - and the rest start fresh.
        let old = CardSettings::new()
            .with_filter(SideFilter::new(
                ItemFilter::Item("minecraft:dirt".to_string()),
                FilterMode::Allow,
            ))
            .with_cap(Some(8))
            .with_stock(Some(2))
            .with_count(Some(CountFilter::new(5, true)))
            .with_overclocks(2);
        let migrated = settings_for_cards(vec![old.clone()], 3);
        assert_eq!(migrated.len(), 3);
        assert_eq!(migrated[0], old);
        assert_eq!(migrated[1], CardSettings::default());
        assert_eq!(migrated[2], CardSettings::default());
        // The list follows the card list: a removed card's set never lingers
        // on the card that shifts into its slot.
        assert_eq!(
            settings_for_cards(vec![old.clone(), CardSettings::default()], 1),
            vec![old.clone()]
        );
        assert!(settings_for_cards(vec![old], 0).is_empty());
    }

    #[test]
    fn each_cards_settings_round_trip_independently() {
        // Upstream keeps the filter list, cap, stock level, count threshold
        // and overclockers on the card itself (BaseCard/BaseCardCache and the
        // card's own inventory), so two cards on one side never share them.
        let a = CardSettings::new()
            .with_filter(SideFilter::new(
                ItemFilter::Item("minecraft:dirt".to_string()),
                FilterMode::Deny,
            ))
            .with_cap(clamp_cap(5))
            .with_stock(clamp_cap(-1))
            .with_count(CountFilter::from_saved(-7))
            .with_overclocks(clamp_overclock(2));
        let b = CardSettings::new()
            .with_filter(SideFilter::new(
                ItemFilter::Tag("c:ores".to_string()),
                FilterMode::Allow,
            ))
            .with_cap(clamp_cap(-2))
            .with_count(CountFilter::from_saved(9));
        assert_eq!(a.filter().saved(), "item:minecraft:dirt");
        assert_eq!(b.filter().saved(), "tag:c:ores");
        assert_eq!(a.filter().mode(), FilterMode::Deny);
        assert_eq!(b.filter().mode(), FilterMode::Allow);
        assert!(a.filter().clone().with_and(true).and_mode());
        assert_eq!(a.cap(), Some(5));
        assert_eq!(b.cap(), None);
        assert_eq!(a.stock(), None, "a negative level clears it");
        assert_eq!(a.count().map(CountFilter::saved), Some(-7));
        assert_eq!(b.count().map(CountFilter::saved), Some(9));
        assert_eq!(a.overclocks(), 2);
        assert_eq!(b.overclocks(), 0);
        // The per-card filters judge stacks independently: a's deny list
        // refuses dirt, b's tag list accepts only tag members.
        assert!(!a.filter().accepts_stack("minecraft:dirt", false, false));
        assert!(a.filter().accepts_stack("minecraft:stone", false, false));
        assert!(!b.filter().accepts_stack("minecraft:stone", false, false));
        assert!(b.filter().accepts_stack("minecraft:iron_ore", true, false));
        // The delay is the card's own: b's default is a's slow neighbour.
        assert_eq!(operation_delay(a.overclocks()), 10);
        assert_eq!(operation_delay(b.overclocks()), 20);
    }
}

#[cfg(test)]
mod client_tests {
    use super::*;

    fn end(pos: Pos) -> GlobalPos {
        GlobalPos::new("minecraft:the_end", pos)
    }

    #[test]
    fn the_beam_is_upstreams_red_brighter_with_the_wrench() {
        assert_eq!(
            beam_argb(false),
            0x54FF0000,
            "upstream `new Color(1f, 0f, 0f, 0.33f)`"
        );
        assert_eq!(
            beam_argb(true),
            0xAAFF0000,
            "upstream adds the wrench alpha while a wrench is held"
        );
    }

    #[test]
    fn a_beam_spans_two_sites_only_in_the_level_in_place() {
        let a = end([47, 100, 4]);
        let b = end([53, 100, 4]);
        let beam = beam_between(&a, &b, "minecraft:the_end", false).expect("both in the End");
        assert_eq!(beam.from, [47.5, 100.5, 4.5], "the block centre");
        assert_eq!(beam.to, [53.5, 100.5, 4.5]);
        assert_eq!(beam.argb, 0x54FF0000);
        let far = GlobalPos::new("minecraft:the_nether", [2, 100, 2]);
        assert_eq!(
            beam_between(&a, &far, "minecraft:the_end", true),
            None,
            "a partner in another level has no line in this view"
        );
        assert_eq!(
            beam_between(&a, &b, "minecraft:overworld", false),
            None,
            "the viewer is not in the pair's level"
        );
    }

    #[test]
    fn the_highlight_rims_a_pending_block_near_the_player() {
        let pending = end([47, 100, 4]);
        assert_eq!(
            highlight_rim(Some(&pending), "minecraft:the_end", [50, 100, 5]),
            Some(([47, 100, 4], 0x8000FF00, 2.0))
        );
        assert_eq!(
            highlight_rim(Some(&pending), "minecraft:the_end", [79, 100, 4]).map(|rim| rim.0),
            Some([47, 100, 4]),
            "32 blocks is the rim limit"
        );
        assert_eq!(
            highlight_rim(Some(&pending), "minecraft:the_end", [80, 100, 4]),
            None,
            "33 blocks is past it"
        );
        assert_eq!(
            highlight_rim(Some(&pending), "minecraft:the_nether", [47, 100, 4]),
            None,
            "upstream draws the selection only in its own dimension"
        );
        assert_eq!(highlight_rim(None, "minecraft:the_end", [47, 100, 4]), None);
    }

    #[test]
    fn a_particle_walks_the_beam_with_the_game_time() {
        let a = end([47, 100, 4]);
        let b = end([53, 100, 4]);
        assert_eq!(
            particle_site(&a, &b, "minecraft:the_end", 0),
            Some([47.5, 100.5, 4.5])
        );
        assert_eq!(
            particle_site(&a, &b, "minecraft:the_end", 5),
            Some([49.0, 100.5, 4.5])
        );
        assert_eq!(
            particle_site(&a, &b, "minecraft:the_end", 10),
            Some([50.5, 100.5, 4.5])
        );
        assert_eq!(
            particle_site(&a, &b, "minecraft:the_end", 20),
            Some([47.5, 100.5, 4.5]),
            "one walk every twenty ticks"
        );
        let far = GlobalPos::new("minecraft:the_nether", [2, 100, 2]);
        assert_eq!(particle_site(&a, &far, "minecraft:the_end", 5), None);
    }

    #[test]
    fn the_beam_readout_names_the_line_the_rim_and_the_particle() {
        let a = end([47, 100, 4]);
        let b = end([53, 100, 4]);
        assert_eq!(
            beam_readout(
                &a,
                Some(&b),
                "minecraft:the_end",
                false,
                None,
                [50, 100, 5],
                10
            ),
            "beam 47,100,4 -> 53,100,4 color #54FF0000 depth tested; highlight none; particle 50.5,100.5,4.5"
        );
        assert_eq!(
            beam_readout(
                &a,
                Some(&b),
                "minecraft:the_end",
                true,
                Some(&a),
                [50, 100, 5],
                10
            ),
            "beam 47,100,4 -> 53,100,4 color #AAFF0000 depth tested; highlight 47,100,4 color #8000FF00; particle 50.5,100.5,4.5"
        );
        let far = GlobalPos::new("minecraft:the_nether", [2, 100, 2]);
        assert_eq!(
            beam_readout(
                &a,
                Some(&far),
                "minecraft:the_end",
                false,
                None,
                [50, 100, 5],
                10
            ),
            "beam none (partner in minecraft:the_nether); highlight none; particle none"
        );
        assert_eq!(
            beam_readout(&a, None, "minecraft:the_end", false, None, [50, 100, 5], 10),
            "beam none (unlinked); highlight none; particle none"
        );
    }

    #[test]
    fn the_pending_selection_follows_the_one_partner_rule() {
        let a = end([47, 100, 4]);
        let b = end([53, 100, 4]);
        let c = end([60, 100, 4]);
        let mut pairs = Pairs::new();
        assert_eq!(pairs.partner_of(&a), None);
        pairs.add(&a, &b);
        assert_eq!(
            pairs.partner_of(&a),
            Some(&b),
            "the pair reads back from both ends"
        );
        assert_eq!(pairs.partner_of(&b), Some(&a));
        // Upstream is 1-1: a new pair drops each side's old one.
        pairs.add(&b, &c);
        assert_eq!(pairs.partner_of(&a), None, "a's old pair is gone");
        assert_eq!(pairs.partner_of(&b), Some(&c));
        pairs.add(&a, &c);
        assert_eq!(pairs.partner_of(&b), None);
        assert_eq!(pairs.partner_of(&c), Some(&a));
        // Unlinking drops both directions.
        pairs.remove(&a);
        assert_eq!(pairs.partner_of(&c), None);
        assert!(pairs.pairs().is_empty());
    }
}
