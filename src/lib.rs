//! LaserIO for Horizon: a laser node with one item card per side, and the
//! network of nodes and connectors that moves items between them.
//!
//! LaserIO (see `FINDINGS.md`) keeps cards on a laser node: an extract card pulls
//! items out of the inventory on its side, an insert card puts them into the
//! inventory on its side, and a laser connector relays the network onwards. This
//! slice keeps one card per side (upstream: nine), treats the contiguous run of
//! touching laser blocks as the network, and runs each extract card's 20-tick
//! operation at the end of the level's tick.
//!
//! The rules are what [`runtime`] decides (faces, cadence, amount, destination
//! order and the budget); [`laser`] is the game side:
//!
//! - [`laser`] holds the node's block entity part, the queue a node's tick fills,
//!   the per-network pass at the end of the level's tick, the card placement and
//!   the `/laserio` command handlers;
//! - this file is the one `impl Hooks`.
pub mod runtime;

mod beam;
mod laser;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use mod_api::{
    self, ClientHost, Command, ContainerMouseInputPreEvent, Flow, Hand, Hooks, HostSide,
    InteractionResult, LevelTickPostEvent, RegisterCommandsEvent, Registrar, RegistrationContext,
    RightClickBlockEvent, RunModCommandEvent, ScreenRenderPostEvent, ServerHost,
};

use crate::beam::Beams;
use crate::laser::{Deferred, Menus, Node, Pending, Placement, Queue, Signals};

/// The mod's session state: the nodes whose block entity ticked this tick,
/// the redstone strengths the tick publishes for rsout faces, the node
/// menus players have open, the connector each player selected with the
/// wrench, the link writes owed to levels not in place when they were
/// decided, and the client half's pairs (with the wrench state of the last
/// frame) and particle key.
#[derive(Default)]
struct Mod {
    queue: Arc<Mutex<Queue>>,
    signals: Signals,
    menus: Mutex<Menus>,
    pending: Mutex<Pending>,
    deferred: Mutex<Deferred>,
    beams: Mutex<Beams>,
    particle: OnceLock<mod_api::ParticleKey>,
    client_ticks: AtomicU64,
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    /// Declare the node's block entity type (the home of its per-side cards) and
    /// attach the one part that makes it tick. A refusal here can only mean the
    /// same part attached twice, which is a broken build rather than a world.
    fn register(&self, registrar: &mut dyn Registrar, _context: &RegistrationContext) {
        // The flow particle is a vanilla dust particle tinted with the beam's
        // colour; a key is requested at load and resolved before any world can
        // emit it.
        let _ = self.particle.set(registrar.particle_key("minecraft:dust"));
        let kind = registrar
            .block_entity_type("laser_node")
            .blocks(&["laser_node"])
            .build();
        // The connector holds only its saved link (no part: a declared type
        // starts with an empty compound, and nothing ticks it), so a paired
        // pair can keep the partner position.
        let _connector_kind = registrar
            .block_entity_type("laser_connector")
            .blocks(&["laser_connector"])
            .build();
        // The advanced connector keeps a dimension-qualified partner (its
        // link may span levels), also without a part.
        let _advanced_kind = registrar
            .block_entity_type("laser_connector_advanced")
            .blocks(&["laser_connector_advanced"])
            .build();
        let attached = registrar.block_entity_part(
            &kind,
            Node::new(Arc::clone(&self.queue), Arc::clone(&self.signals)),
        );
        debug_assert!(
            attached.is_ok(),
            "the laser node part attaches once: {attached:?}"
        );
        // No separate `block_part` here: `block_entity_part` attaches the
        // part to every block of the type, and the engine routes its
        // `BlockPart` hooks (block_signal, is_signal_source) for those
        // blocks too — a second attach is refused as a duplicate
        // (ironfurnaces' declare records the same trap).
    }

    /// Right-clicking a node with an item card places it on the clicked side
    /// (upstream's `LaserNode.useWithoutItem`); with an empty main hand it
    /// opens the node's menu. The main hand only, because the game fires this
    /// hook once per hand.
    fn right_click_block(&self, host: HostSide, event: &mut RightClickBlockEvent<'_>) -> Flow {
        let HostSide::Server(host) = host else {
            return Flow::Continue;
        };
        let click = event.click;
        if click.hand != Hand::Main {
            return Flow::Continue;
        }
        // The wrench pairs connectors: select one, click another, click a
        // linked one to unlink (upstream's LaserWrench.use).
        if click
            .stack
            .is_some_and(|held| held.item().id(host) == laser::WRENCH)
        {
            let line = {
                let mut pending = self
                    .pending
                    .lock()
                    .expect("the wrench pending lock is held for one click");
                let mut deferred = self
                    .deferred
                    .lock()
                    .expect("the deferred link lock is held for one click");
                let mut beams = self
                    .beams
                    .lock()
                    .expect("the beam lock is held for one click");
                laser::wrench_click(
                    host,
                    click.pos,
                    click.player,
                    &mut pending,
                    &mut deferred,
                    &mut beams.pairs,
                )
            };
            if let Some(line) = line {
                laser::tell(host, click.player, &line);
                *event.cancellation_result = InteractionResult::Success;
                return Flow::Cancel;
            }
            return Flow::Continue;
        }
        let Some(held) = click.stack else {
            // An empty hand opens the node's menu (upstream's node screen);
            // a non-node block is left to the game.
            let opened = {
                let mut menus = self
                    .menus
                    .lock()
                    .expect("the node menu lock is held for one open");
                laser::open_node_menu(host, click.player, click.pos, &mut menus)
            };
            if opened {
                *event.cancellation_result = InteractionResult::Success;
                return Flow::Cancel;
            }
            return Flow::Continue;
        };
        // The node overclocker installs on the clicked side of a node. Upstream
        // keeps it in the side's ninth handler slot; this port has no item
        // slots, so the click is the install path.
        if held.item().id(host) == laser::OVERCLOCKER_NODE {
            match laser::install_node_overclocker_from_item(
                host,
                click.pos,
                click.hit.face,
                held,
                click.player,
                click.hand,
            ) {
                Placement::NotMine => return Flow::Continue,
                Placement::Placed { face } => {
                    laser::tell(host, click.player, &laser::node_overclocker_line(face));
                    *event.cancellation_result = InteractionResult::Success;
                    return Flow::Cancel;
                }
                Placement::Taken { face } => {
                    laser::tell(host, click.player, &laser::node_overclocker_full_line(face));
                    return Flow::Cancel;
                }
            }
        }
        match laser::place_card_from_item(
            host,
            click.pos,
            click.hit.face,
            held,
            click.player,
            click.hand,
        ) {
            Placement::NotMine => Flow::Continue,
            Placement::Placed { face } => {
                laser::tell(host, click.player, &laser::placement_line(face));
                Flow::Cancel
            }
            Placement::Taken { face } => {
                laser::tell(host, click.player, &laser::taken_face_line(face));
                Flow::Cancel
            }
        }
    }

    /// A click in a menu the port opened (the node menu or a card menu):
    /// select a side, change one of its settings, save it, and re-render.
    fn menu_clicked(&self, host: &mut dyn ServerHost, event: &mut mod_api::MenuClickedEvent) {
        let mut menus = self
            .menus
            .lock()
            .expect("the menu lock is held for one click");
        laser::click_menu(host, event, &mut menus);
    }

    /// A closed menu: forget it.
    fn menu_closed(&self, _host: &mut dyn ServerHost, event: &mut mod_api::MenuClosedEvent) {
        let mut menus = self
            .menus
            .lock()
            .expect("the menu lock is held for one close");
        laser::close_menu(event, &mut menus);
    }

    /// After a screen drew: paint the custom GUI over one of the port's menus
    /// (the header and the drawn buttons beside it). Every screen passes here;
    /// only the two chest menus of this port get the GUI.
    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        laser::draw_menu_gui(host, event.draw, event.screen);
    }

    /// A mouse press on a container screen: a press on one of the custom GUI's
    /// drawn buttons acts on its menu slot as a slot click does, and the press
    /// goes no further (so it is one action, not two).
    fn container_mouse_input_pre(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ContainerMouseInputPreEvent,
    ) -> Flow {
        if laser::click_menu_gui(host, event) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    /// After the level's tick: run every queued node network's extract cards, one
    /// pass per network, in one transaction. A client's tick runs nothing.
    fn level_tick_post(&self, host: HostSide, event: &mut LevelTickPostEvent) {
        let HostSide::Server(host) = host else {
            return;
        };
        // The pass reaches containers through this level's `ITEMS` capability, and
        // `LevelRef::capability` answers only for the level the server ticks now.
        // Outside that window the queue is left alone and the next tick retries,
        // rather than dropping a node's work: the queue is bounded by the number of
        // nodes, so waiting costs nothing.
        if !event.level.in_place(host) {
            return;
        }
        let queued = {
            // Only this expression runs under the lock: one `remove` on the port's
            // own state, which cannot panic and so cannot poison it.
            self.queue
                .lock()
                .expect("the laser node queue lock is held for one drain")
                .take(event.level)
        };
        let mut deferred = self
            .deferred
            .lock()
            .expect("the deferred link lock is held for one drain");
        laser::run_pass(host, event.level, queued, &self.signals, &mut deferred);
    }

    /// One frame of world geometry: a beam line between every paired connector
    /// of this level, in the mod's red, brighter while the wrench is held.
    fn submit_custom_geometry(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::SubmitCustomGeometryEvent<'_>,
    ) {
        let holding_wrench = beam::wrench_held_locally(host);
        let mut beams = self
            .beams
            .lock()
            .expect("the beam lock is held for one frame");
        beams.holding_wrench = holding_wrench;
        beam::draw_beams(host, event.draw, &beams.pairs, holding_wrench);
    }

    /// The world frame's block rims: a pending wrench selection is rimmed green
    /// while the local player holds the wrench (upstream's overlay render).
    fn visuals(&self, host: &dyn ClientHost, event: &mut mod_api::VisualsEvent<'_>) {
        let holding_wrench = beam::wrench_held_locally(host);
        let mut beams = self
            .beams
            .lock()
            .expect("the beam lock is held for one frame");
        beams.holding_wrench = holding_wrench;
        let rims = {
            let pending = self
                .pending
                .lock()
                .expect("the pending lock is held for one frame");
            beam::highlight_rims(host, &pending, holding_wrench)
        };
        event.rims.extend(rims);
    }

    /// Once a client tick: emit the flow particles of the beams, rate-limited
    /// to one pass per [`beam::PARTICLE_EVERY`] ticks.
    fn client_tick_post(
        &self,
        host: &mut dyn ClientHost,
        _event: &mut mod_api::ClientTickPostEvent,
    ) {
        let tick = self.client_ticks.fetch_add(1, Ordering::Relaxed);
        if !tick.is_multiple_of(beam::PARTICLE_EVERY) {
            return;
        }
        let beams = self
            .beams
            .lock()
            .expect("the beam lock is held for one tick");
        let pairs = beams.pairs.clone();
        beam::emit_particles(host, &pairs, tick, self.particle.get().copied());
    }

    /// `/laserio info` is a readout; `card`/`remove`/`mode`/`rate`/`channel`/
    /// `face`/`menu` change or open a node's automation and are operator-only
    /// (level 2): the menu is the player surface, these are its harness path.
    fn register_commands(&self, _host: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        event
            .commands
            .push(Command::new("laserio info <pos:block_pos>"));
        // The client half's readout: the beam, the highlight and the flow
        // particle of one block, as the client draws them.
        event
            .commands
            .push(Command::new("laserio beam <pos:block_pos>"));
        event
            .commands
            .push(Command::op("laserio card <pos:block_pos> <side:word>", 2));
        event.commands.push(Command::op(
            "laserio remove <pos:block_pos> <side:word> [index:integer]",
            2,
        ));
        event.commands.push(Command::op(
            "laserio mode <pos:block_pos> <side:word> <mode:word> [index:integer]",
            2,
        ));
        event.commands.push(Command::op(
            "laserio rate <pos:block_pos> <side:word> <amount:integer> [index:integer]",
            2,
        ));
        event.commands.push(Command::op(
            "laserio channel <pos:block_pos> <side:word> <channel:integer> [index:integer]",
            2,
        ));
        event.commands.push(Command::op(
            "laserio filter <pos:block_pos> <side:word> <kind:word> <ns:word> <path:word> [index:integer]",
            2,
        ));
        event.commands.push(Command::op(
            "laserio filterlist <pos:block_pos> <side:word> <specs:text>",
            2,
        ));
        event.commands.push(Command::op(
            "laserio deny <pos:block_pos> <side:word> <mode:word> [index:integer]",
            2,
        ));
        event.commands.push(Command::op(
            "laserio and <pos:block_pos> <side:word> <mode:word> [index:integer]",
            2,
        ));
        event.commands.push(Command::op(
            "laserio cap <pos:block_pos> <side:word> <amount:integer> [index:integer]",
            2,
        ));
        event.commands.push(Command::op(
            "laserio overclock <pos:block_pos> <side:word> <amount:integer> [index:integer]",
            2,
        ));
        event.commands.push(Command::op(
            "laserio nodeoverclock <pos:block_pos> <side:word> <amount:integer>",
            2,
        ));
        event.commands.push(Command::op(
            "laserio stock <pos:block_pos> <side:word> <amount:integer> [index:integer]",
            2,
        ));
        event.commands.push(Command::op(
            "laserio countfilter <pos:block_pos> <side:word> <amount:integer> [index:integer]",
            2,
        ));
        event.commands.push(Command::op(
            "laserio gate <pos:block_pos> <side:word> <gate:word> [index:integer]",
            2,
        ));
        event.commands.push(Command::op(
            "laserio strong <pos:block_pos> <side:word> <state:word> [index:integer]",
            2,
        ));
        event
            .commands
            .push(Command::op("laserio face <pos:block_pos> <side:word>", 2));
        event
            .commands
            .push(Command::op("laserio menu <pos:block_pos>", 2));
        event.commands.push(Command::op(
            "laserio cardmenu <pos:block_pos> <side:word> [index:integer]",
            2,
        ));
    }

    /// Run the usages [`Hooks::register_commands`] declares, after the game
    /// has parsed and permission-checked them.
    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        let literals: Vec<&str> = event.command.literals.iter().map(String::as_str).collect();
        match literals.as_slice() {
            ["laserio", "info"] => laser::info(host, event.command),
            ["laserio", "beam"] => {
                let (pairs, holding) = {
                    let beams = self
                        .beams
                        .lock()
                        .expect("the beam lock is held for one command");
                    (beams.pairs.clone(), beams.holding_wrench)
                };
                let pending = self
                    .pending
                    .lock()
                    .expect("the pending lock is held for one read");
                laser::beam_command(host, event.command, &pairs, holding, &pending);
            }
            ["laserio", "card"] => laser::set_card_command(host, event.command, true),
            ["laserio", "remove"] => laser::set_card_command(host, event.command, false),
            ["laserio", "mode"] => laser::set_mode_command(host, event.command),
            ["laserio", "rate"] => laser::set_rate_command(host, event.command),
            ["laserio", "channel"] => laser::set_channel_command(host, event.command),
            ["laserio", "filter"] => laser::set_filter_command(host, event.command),
            ["laserio", "filterlist"] => laser::set_filter_list_command(host, event.command),
            ["laserio", "deny"] => laser::set_deny_command(host, event.command),
            ["laserio", "and"] => laser::set_and_command(host, event.command),
            ["laserio", "cap"] => laser::set_cap_command(host, event.command),
            ["laserio", "overclock"] => laser::set_overclock_command(host, event.command),
            ["laserio", "nodeoverclock"] => {
                laser::set_node_overclock_command(host, event.command);
            }
            ["laserio", "stock"] => laser::set_stock_command(host, event.command),
            ["laserio", "countfilter"] => laser::set_count_command(host, event.command),
            ["laserio", "gate"] => laser::set_gate_command(host, event.command),
            ["laserio", "strong"] => laser::set_strong_command(host, event.command),
            ["laserio", "face"] => laser::set_face_command(host, event.command),
            ["laserio", "menu"] => {
                let mut menus = self
                    .menus
                    .lock()
                    .expect("the menu lock is held for one command");
                laser::menu_command(host, event.command, &mut menus);
            }
            ["laserio", "cardmenu"] => {
                let mut menus = self
                    .menus
                    .lock()
                    .expect("the menu lock is held for one command");
                laser::card_menu_command(host, event.command, &mut menus);
            }
            _ => return Flow::Continue,
        }
        Flow::Cancel
    }
}
