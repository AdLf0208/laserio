//! The connector family's client half: the beam a pair draws, the wrench
//! highlight and the flow particles.
//!
//! Upstream draws these in block-entity renderers (`RenderUtils.drawLasersLast2`,
//! `BlockOverlayRender`, the item-flow particle). At this pin the drawing routes
//! are `submit_custom_geometry` (unlit world lines), `visuals` (block rims) and
//! `client_tick_post` (particles); `world_drawn` is a raw render place outside
//! `mod_api` and is recorded blocked in the port's notes. The rules are
//! [`crate::runtime`]'s; this file reads the session and the client host and
//! hands the results to the drawing routes.

use crate::laser::{Pending, WRENCH};
use crate::runtime::{Pairs, beam_between, highlight_rim, particle_site};

/// The client half's session state: the connector pairs to draw a beam
/// between, and whether the local player held the wrench at the last frame
/// (the readout's colour state).
#[derive(Clone, Debug, Default)]
pub(crate) struct Beams {
    /// The pairs the server half recorded at the wrench clicks.
    pub pairs: Pairs,
    /// Whether the local player held the wrench at the last client frame.
    pub holding_wrench: bool,
}

/// The beam line width in pixels (upstream draws a 0.025-block ribbon,
/// `RenderUtils.java:108`; a world line is measured in pixels).
const BEAM_WIDTH: f32 = 2.0;

/// One flow particle per pair every this many client ticks (upstream emits
/// one per moved item; the port rate-limits, as the pin asks).
pub(crate) const PARTICLE_EVERY: u64 = 5;

/// Whether `hand` holds the laser wrench.
fn holds(host: &dyn mod_api::ClientHost, hand: mod_api::Hand) -> bool {
    let Some(held) = host.local_held_stack(hand) else {
        return false;
    };
    held.item().id(host) == WRENCH
}

/// Whether the local player holds the laser wrench, main hand or off hand:
/// upstream's `getWrench`, which the beam alpha and the overlay both read.
pub(crate) fn wrench_held_locally(host: &dyn mod_api::ClientHost) -> bool {
    mod_api::Hand::BOTH.iter().any(|hand| holds(host, *hand))
}

/// Draw the beam lines of every session pair in the level in place, in the
/// beam colour of the current wrench state.
pub(crate) fn draw_beams(
    host: &dyn mod_api::ClientHost,
    draw: &mut dyn mod_api::WorldDrawContext,
    pairs: &Pairs,
    holding_wrench: bool,
) {
    let here = host.dimension();
    let lines: Vec<mod_api::WorldLine> = pairs
        .pairs()
        .into_iter()
        .filter_map(|(a, b)| beam_between(&a, &b, here, holding_wrench))
        .map(|beam| {
            mod_api::WorldLine::new(
                beam.from,
                beam.to,
                beam.argb,
                BEAM_WIDTH,
                mod_api::WorldDepth::Tested,
            )
        })
        .collect();
    if lines.is_empty() {
        return;
    }
    // A refusal (the view's capacity is spent) draws nothing this frame; it is
    // not fatal, and the next frame asks again.
    let _ = draw.lines(&lines);
}

/// The rims of every pending wrench selection, while the local player holds
/// the wrench (upstream draws the overlay only for a held wrench,
/// `ClientEvents.java:36-42`), near enough for the pin's rim limit.
pub(crate) fn highlight_rims(
    host: &dyn mod_api::ClientHost,
    pending: &Pending,
    holding_wrench: bool,
) -> Vec<mod_api::BlockRim> {
    if !holding_wrench {
        return Vec::new();
    }
    let Some(local) = host.local_player() else {
        return Vec::new();
    };
    let Some(player) = local.entity().block_position(host) else {
        return Vec::new();
    };
    let here = host.dimension();
    pending
        .values()
        .filter_map(|site| highlight_rim(Some(&site.at), here, player))
        .map(|(pos, argb, width)| mod_api::BlockRim::new(pos, argb, width))
        .collect()
}

/// Emit the flow particles of the pairs in this level: one dust particle per
/// pair, in the beam's colour, at the site the walk rule gives for `tick`.
pub(crate) fn emit_particles(
    host: &mut dyn mod_api::ClientHost,
    pairs: &Pairs,
    tick: u64,
    particle: Option<mod_api::ParticleKey>,
) {
    let Some(key) = particle else {
        return;
    };
    // The hook also runs on the title screen, where there is no world to read.
    if host.local_player().is_none() {
        return;
    }
    let here = host.dimension();
    let mut options = mod_api::ParticleOptions::simple(key);
    options.color = [1.0, 0.0, 0.0, 1.0];
    for (a, b) in pairs.pairs() {
        if let Some(at) = particle_site(&a, &b, here, tick) {
            let _ = host.add_particle(&options, at, [0.0; 3]);
        }
    }
}
