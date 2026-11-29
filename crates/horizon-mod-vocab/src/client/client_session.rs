//! Read-only client session and local-player status.

use crate::{BlockPos, GameMode, Identifier, ItemStack, Text};

/// The connected server, not the reconnect target of an earlier session.
#[derive(Clone, Debug, PartialEq, Eq)]
// exhaustive: the game builds it with a literal; mods only read it
#[derive(horizon_mod_api_macros::Wire)]
pub struct ClientServer {
    /// The integrated world's display name. External connections do not retain
    /// a server display name; this is `None`, never the connecting player's name.
    pub name: Option<String>,
    /// The joined address, with friend-invite secrets redacted. Memory
    /// connections have no address (`None`), not a made-up socket address.
    pub address: Option<String>,
    /// This window owns the connected integrated server. A loopback address
    /// alone does not make this true; a splitscreen guest does not own it.
    pub integrated_local: bool,
    /// Folder name relative to the instance's saves directory for the owned
    /// integrated world. Renaming the world in-game leaves this key unchanged.
    /// External connections and splitscreen guests return `None`.
    pub save_folder: Option<String>,
}

/// The local player's item use as the client sees it (`LivingEntity.isUsingItem`,
/// `getUsedItemHand`, `getTicksUsingItem`, `getUseItemRemainingTicks`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct ItemUse {
    /// The hand holding the item in use.
    pub hand: crate::Hand,
    /// Ticks the item has been used so far.
    pub ticks_used: i32,
    /// Ticks left until the use completes; with `ticks_used`, the item's use duration.
    pub ticks_remaining: i32,
}

impl ItemUse {
    /// An item use of `hand`, `ticks_used` ticks old with `ticks_remaining` left.
    pub fn new(hand: crate::Hand, ticks_used: i32, ticks_remaining: i32) -> Self {
        Self {
            hand,
            ticks_used,
            ticks_remaining,
        }
    }
}

/// Existing local frame counters, sampled only when requested by a mod.
#[derive(Clone, Copy, Debug, PartialEq)]
// exhaustive: the game builds it with a literal; mods only read it
#[derive(horizon_mod_api_macros::Wire)]
pub struct ClientFrameStats {
    /// The game's most recently computed frames per second (updated about once
    /// a second), not an inverse of a single frame time.
    pub fps: f32,
    /// Frames rendered by this window since it started, including menus.
    pub rendered_frames: u64,
    /// The most recent completed frame's wall interval in nanoseconds, including
    /// waits. `None` before a frame sample exists or after the chart was reset.
    pub frame_time_ns: Option<u64>,
}

/// The local player's current block-breaking operation. An unavailable player
/// returns `None` from the handle, distinct from [`Self::Idle`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum BlockBreakingState {
    /// No block is currently being broken.
    Idle,
    /// The client's current breaking target and predicted progress.
    Breaking {
        /// The target block.
        position: BlockPos,
        /// The accumulated breaking fraction, as the client holds it.
        progress: f32,
        /// The visible crack stage, 0 through 9; absent while progress is zero.
        stage: Option<u8>,
    },
}

/// The player list as the Tab overlay draws it (`PlayerTabOverlay`), read with
/// `ClientSession::client_tab_list`: what this client has been sent, changing as the server
/// updates the list.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct ClientTabList {
    /// The listed players in drawn order (`getPlayerInfos`: higher list order first, spectators
    /// last, then team name and profile name), at most the 80 the overlay draws.
    pub entries: Vec<ClientTabListEntry>,
    /// The header the server set; `None` when it is empty or was cleared.
    pub header: Option<Text>,
    /// The footer the server set; `None` when it is empty or was cleared.
    pub footer: Option<Text>,
}

impl ClientTabList {
    /// A list from its entries, header and footer.
    pub fn new(
        entries: Vec<ClientTabListEntry>,
        header: Option<Text>,
        footer: Option<Text>,
    ) -> Self {
        Self {
            entries,
            header,
            footer,
        }
    }
}

/// One listed player (`PlayerInfo`) as the Tab overlay shows it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct ClientTabListEntry {
    /// The profile name (`GameProfile.name`).
    pub name: String,
    /// The profile UUID.
    pub uuid: u128,
    /// The game mode the server reported.
    pub game_mode: GameMode,
    /// The latency in milliseconds the ping icon shows; negative when unknown.
    pub latency: i32,
    /// The name as drawn (`getNameForDisplay`): the display name the server set, else the
    /// profile name with its team's prefix, suffix and colour; italic for a spectator.
    pub display: Text,
}

impl ClientTabListEntry {
    /// An entry from its parts.
    pub fn new(name: String, uuid: u128, game_mode: GameMode, latency: i32, display: Text) -> Self {
        Self {
            name,
            uuid,
            game_mode,
            latency,
            display,
        }
    }
}

/// The locator bar's tracked waypoints (`ClientWaypointManager`), read with
/// `ClientSession::client_waypoints`: what this client has been sent, changing as the server
/// tracks and untracks waypoints.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct ClientWaypoints {
    /// The tracked waypoints in the order the server sent them.
    pub entries: Vec<ClientWaypointEntry>,
}

impl ClientWaypoints {
    /// Waypoints from their entries.
    pub fn new(entries: Vec<ClientWaypointEntry>) -> Self {
        Self { entries }
    }
}

/// One tracked waypoint (`TrackedWaypoint`) as the locator bar holds it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct ClientWaypointEntry {
    /// The waypoint's identifier: the tracked entity's UUID, or its name when it has no entity.
    pub id: ClientWaypointId,
    /// What the waypoint points at: a block, a chunk, a bearing, or nothing.
    pub target: ClientWaypointTarget,
    /// The waypoint's icon style (`Waypoint.Icon.style`, a `waypoint_style` asset id such as
    /// `minecraft:default`).
    pub style: Identifier,
    /// The waypoint's icon colour as `0xRRGGBB`, as `living_set_waypoint_color` takes it;
    /// `None` when the server sent none (the bar then colours the dot from the waypoint's id).
    pub color: Option<u32>,
}

impl ClientWaypointEntry {
    /// A waypoint from its parts.
    pub fn new(
        id: ClientWaypointId,
        target: ClientWaypointTarget,
        style: Identifier,
        color: Option<u32>,
    ) -> Self {
        Self {
            id,
            target,
            style,
            color,
        }
    }
}

/// A tracked waypoint's identifier (`Either<UUID, String>`).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum ClientWaypointId {
    /// The tracked entity's UUID (a player's waypoint).
    Uuid(u128),
    /// The waypoint's name (a named waypoint with no entity).
    Name(String),
}

/// What a tracked waypoint points at (`TrackedWaypoint`'s `Type` and contents).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum ClientWaypointTarget {
    /// An untracked waypoint (`TrackedWaypoint.empty`).
    Empty,
    /// A block position (`Vec3iWaypoint`).
    Block(BlockPos),
    /// A chunk (`ChunkWaypoint`).
    Chunk([i32; 2]),
    /// A bearing in radians (`AzimuthWaypoint`).
    Azimuth(f32),
}

/// The active scoreboard sidebar objective (`Hud.displayScoreboardSidebar`), read with
/// `ClientSession::client_scoreboard_sidebar`: the player's team sidebar slot when set,
/// else the global `sidebar` display slot, with up to 15 visible entries in drawn order.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct ClientScoreboardObjective {
    /// The objective's internal name (`Objective.getName`).
    pub name: String,
    /// The objective's header title (`Objective.getDisplayName`).
    pub title: Text,
    /// Visible sidebar lines in vanilla `SCORE_DISPLAY_ORDER` (up to 15 entries).
    pub entries: Vec<ClientScoreboardEntry>,
}

impl ClientScoreboardObjective {
    /// A sidebar objective from its parts.
    pub fn new(name: String, title: Text, entries: Vec<ClientScoreboardEntry>) -> Self {
        Self {
            name,
            title,
            entries,
        }
    }
}

/// One visible entry on the client's scoreboard sidebar.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct ClientScoreboardEntry {
    /// The score holder's raw owner name (`PlayerScoreEntry.owner`).
    pub owner: String,
    /// Optional per-entry display name override sent by the server (`PlayerScoreEntry.display`).
    pub display_name: Option<Text>,
    /// The rendered line text after applying the owner's team prefix, colour and suffix
    /// (`PlayerTeam.formatNameForTeam`).
    pub formatted_line: Text,
    /// The numeric score value (`PlayerScoreEntry.value`).
    pub score: i32,
    /// The formatted score column text (`PlayerScoreEntry.formatValue`).
    pub score_text: Text,
}

impl ClientScoreboardEntry {
    /// A sidebar entry from its parts.
    pub fn new(
        owner: String,
        display_name: Option<Text>,
        formatted_line: Text,
        score: i32,
        score_text: Text,
    ) -> Self {
        Self {
            owner,
            display_name,
            formatted_line,
            score,
            score_text,
        }
    }
}

/// A client-side scoreboard team (`PlayerTeam`), read with
/// `ClientSession::client_scoreboard_team`.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct ClientTeamInfo {
    /// The team's internal name (`PlayerTeam.getName`).
    pub name: String,
    /// The team's display name (`PlayerTeam.getDisplayName`).
    pub display_name: Text,
    /// The prefix prepended to members' names (`PlayerTeam.getPlayerPrefix`).
    pub prefix: Text,
    /// The suffix appended to members' names (`PlayerTeam.getPlayerSuffix`).
    pub suffix: Text,
    /// The team's RGB colour (`0xRRGGBB`), or `None` when reset/unset.
    pub color: Option<u32>,
    /// Member names currently on this team, in scoreboard order.
    pub members: Vec<String>,
}

impl ClientTeamInfo {
    /// A team snapshot from its parts.
    pub fn new(
        name: String,
        display_name: Text,
        prefix: Text,
        suffix: Text,
        color: Option<u32>,
        members: Vec<String>,
    ) -> Self {
        Self {
            name,
            display_name,
            prefix,
            suffix,
            color,
            members,
        }
    }
}

/// Which kind of remote scoreboard packet triggered `Hooks::client_scoreboard_updated`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum ClientScoreboardChange {
    /// An objective was created, edited or removed (`ClientboundSetObjectivePacket`).
    Objective,
    /// A display slot assignment changed (`ClientboundSetDisplayObjectivePacket`).
    DisplaySlot,
    /// A score entry was set or updated (`ClientboundSetScorePacket`).
    Score,
    /// One or all scores for a holder were reset (`ClientboundResetScorePacket`).
    ResetScore,
    /// A scoreboard team or its membership changed (`ClientboundSetPlayerTeamPacket`).
    Team,
}

/// Active title, subtitle and action-bar overlay state on the client HUD (`Hud` titles/overlay),
/// read with `ClientSession::client_titles`.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct ClientTitles {
    /// Active title text while `remaining_ticks > 0`.
    pub title: Option<Text>,
    /// Active subtitle text while `remaining_ticks > 0`.
    pub subtitle: Option<Text>,
    /// Ticks remaining before the current title and subtitle clear.
    pub remaining_ticks: i32,
    /// Title fade-in duration in ticks.
    pub fade_in: i32,
    /// Title stay duration in ticks.
    pub stay: i32,
    /// Title fade-out duration in ticks.
    pub fade_out: i32,
    /// Active action-bar overlay text while `overlay_remaining_ticks > 0`.
    pub overlay: Option<Text>,
    /// Ticks remaining for the action-bar overlay.
    pub overlay_remaining_ticks: i32,
    /// Whether the action-bar overlay uses animated rainbow colour (e.g. jukebox "Now Playing").
    pub overlay_animated: bool,
}

impl ClientTitles {
    /// A titles and action-bar snapshot from its parts.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        title: Option<Text>,
        subtitle: Option<Text>,
        remaining_ticks: i32,
        fade_in: i32,
        stay: i32,
        fade_out: i32,
        overlay: Option<Text>,
        overlay_remaining_ticks: i32,
        overlay_animated: bool,
    ) -> Self {
        Self {
            title,
            subtitle,
            remaining_ticks,
            fade_in,
            stay,
            fade_out,
            overlay,
            overlay_remaining_ticks,
            overlay_animated,
        }
    }
}

/// Which kind of server title packet fired `Hooks::client_title_received`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum ClientTitleKind {
    /// `ClientboundSetTitleTextPacket`: replaces the title text and starts the display timer.
    Title,
    /// `ClientboundSetSubtitleTextPacket`: replaces the subtitle text.
    Subtitle,
    /// `ClientboundSetTitlesAnimationPacket`: updates fade-in, stay and fade-out ticks (negative keeps current).
    Times {
        /// Fade-in duration in ticks (negative keeps current).
        fade_in: i32,
        /// Stay duration in ticks (negative keeps current).
        stay: i32,
        /// Fade-out duration in ticks (negative keeps current).
        fade_out: i32,
    },
    /// `ClientboundClearTitlesPacket`: clears title/subtitle, optionally resetting default times.
    Clear {
        /// Whether to reset fade-in, stay and fade-out times to vanilla defaults (10, 70, 20).
        reset_times: bool,
    },
}

/// Read-only synced state flags on a client entity, read with `EntityRef::client_flags`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct ClientEntityFlags {
    /// Whether the entity's synced `INVISIBLE` shared flag (bit 5) is set.
    pub invisible: bool,
    /// Whether the entity's synced `GLOWING` shared flag (bit 6) is set.
    pub glowing: bool,
    /// Whether the entity's custom name is always visible (`DATA_CUSTOM_NAME_VISIBLE`).
    pub custom_name_visible: bool,
    /// Whether a living entity is currently a baby (`AgeableMob` / `Zombie` / `ArmorStand` small).
    pub is_baby: bool,
    /// Client-side age / tick count of the entity when tracked, else 0.
    pub tick_count: i32,
}

impl ClientEntityFlags {
    /// Client entity flags from their parts.
    pub fn new(
        invisible: bool,
        glowing: bool,
        custom_name_visible: bool,
        is_baby: bool,
        tick_count: i32,
    ) -> Self {
        Self {
            invisible,
            glowing,
            custom_name_visible,
            is_baby,
            tick_count,
        }
    }
}

/// Content shown by a client-tracked display entity (`text_display`, `item_display` or
/// `block_display`), read with `EntityRef::client_display`.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum ClientDisplayData {
    /// `minecraft:text_display`: the formatted display text component.
    Text(Text),
    /// `minecraft:item_display`: the displayed item stack, if any.
    Item(Option<ItemStack>),
    /// `minecraft:block_display`: the displayed block id (e.g. `"minecraft:stone"`), if any.
    Block(Option<String>),
}
