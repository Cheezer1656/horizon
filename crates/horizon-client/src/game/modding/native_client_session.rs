//! Read-only projections of the connected client's existing state.

use super::{Game, remote::Remote};
#[cfg(test)]
use mod_api::prelude::*;
use mod_api::{BlockBreakingState, BlockPos, ClientFrameStats, ClientServer, PlayerRef};

impl Game<'_> {
    fn native_session(&self) -> Option<&Remote> {
        self.native_window().then_some(())?;
        self.native_lifecycle.epoch()?;
        self.remote.as_ref().filter(|remote| remote.logged_in)
    }

    /// The connected server, not a stale reconnect target. None outside a
    /// logged-in client world. External display names are not retained; memory
    /// connections have no address. Friend-invite secrets are redacted.
    pub(super) fn native_client_server(&self) -> Option<ClientServer> {
        let remote = self.native_session()?;
        Some(ClientServer {
            name: self
                .integrated
                .as_ref()
                .map(|server| server.world_name.clone()),
            address: (remote.session.address != "local")
                .then(|| horizon_client::net::shown_address(&remote.session.address)),
            integrated_local: self.integrated.is_some(),
            save_folder: self
                .integrated
                .as_ref()
                .map(|server| server.save_folder.clone()),
        })
    }

    /// The applied language code, not a pending options selection. None outside
    /// a logged-in client world. Read is_paused for the applied pause state.
    pub(super) fn native_client_language(&self) -> Option<String> {
        self.native_session()?;
        Some(horizon_client::lang::code())
    }

    /// `PlayerInfo.getLatency` of the local player in milliseconds, 0 before the server's first
    /// measurement; None outside a logged-in client world or before the server lists the player.
    pub(super) fn native_client_latency(&self) -> Option<u32> {
        self.native_session()?;
        let latency = self.own_latency()?;
        Some(u32::try_from(latency).unwrap_or(0))
    }

    /// The player list as the Tab overlay draws it ([`tab_list`]); None outside a logged-in
    /// client world.
    pub(super) fn native_client_tab_list(&self) -> Option<mod_api::ClientTabList> {
        let remote = self.native_session()?;
        Some(tab_list(
            &remote.listed_tab_players(),
            &self.score.board,
            self.tab_list.header.as_ref(),
            self.tab_list.footer.as_ref(),
        ))
    }

    /// The locator bar's tracked waypoints ([`waypoints`]); None outside a logged-in
    /// client world.
    pub(super) fn native_client_waypoints(&self) -> Option<mod_api::ClientWaypoints> {
        self.native_session()?;
        Some(waypoints(&self.waypoints))
    }

    /// The active scoreboard sidebar objective as the HUD draws it ([`scoreboard_sidebar`]);
    /// None outside a logged-in client world or when no sidebar objective is displayed.
    pub(super) fn native_client_scoreboard_sidebar(
        &self,
    ) -> Option<mod_api::ClientScoreboardObjective> {
        self.native_session()?;
        let objective = self.sidebar_objective()?;
        Some(scoreboard_sidebar(&self.score.board, objective))
    }

    /// The scoreboard team `player_name` belongs to ([`scoreboard_team`]); None outside a
    /// logged-in client world or when `player_name` is on no team.
    pub(super) fn native_client_scoreboard_team(
        &self,
        player_name: &str,
    ) -> Option<mod_api::ClientTeamInfo> {
        self.native_session()?;
        let team = self.score.board.players_team(player_name)?;
        Some(scoreboard_team(team))
    }

    /// The active HUD title, subtitle, animation times and action-bar overlay
    /// ([`client_titles`]); None outside a logged-in client world.
    pub(super) fn native_client_titles(&self) -> Option<mod_api::ClientTitles> {
        self.native_session()?;
        Some(client_titles(&self.titles))
    }

    /// The local player's item use (`isUsingItem`, `getUsedItemHand`, `getTicksUsingItem`,
    /// `getUseItemRemainingTicks`); None when no item is in use or outside a logged-in client
    /// world.
    pub(in crate::game) fn local_item_use(&self) -> Option<mod_api::ItemUse> {
        self.native_session()?;
        let (_, ticks) = self.using?;
        let ticks_used = i32::try_from(ticks).unwrap_or(i32::MAX);
        let hand = match self.used_hand()? {
            horizon_client::first_person::Hand::Main => mod_api::Hand::Main,
            horizon_client::first_person::Hand::Off => mod_api::Hand::Off,
        };
        Some(mod_api::ItemUse::new(
            hand,
            ticks_used,
            self.use_duration.saturating_sub(ticks_used),
        ))
    }

    /// `setYRot` / `setXRot` of the local player by a client mod: yaw as given, pitch `% 360`
    /// clamped to -90..90, the previous angles moved by as much (`Entity.turn`). Sends nothing:
    /// the tick's player sync (`remote_send_state`) carries the look.
    pub(in crate::game) fn set_local_rotation(
        &mut self,
        yaw: f32,
        pitch: f32,
    ) -> Result<(), mod_api::LocalRotationError> {
        if self.native_session().is_none() || self.player.is_none() {
            return Err(mod_api::LocalRotationError::NoWorld);
        }
        if !(yaw.is_finite() && pitch.is_finite()) {
            return Err(mod_api::LocalRotationError::NotFinite);
        }
        let pitch = (pitch % 360.0).clamp(-90.0, 90.0);
        let (turned_yaw, turned_pitch) = (yaw - self.yaw, pitch - self.pitch);
        self.rope_rot_old.0 += turned_yaw;
        self.rope_rot_old.1 += turned_pitch;
        self.yaw = yaw;
        self.pitch = pitch;
        if let Some(model) = self.player_model.as_mut() {
            model.previous_head_pitch += turned_pitch;
            model.head_pitch = pitch;
        }
        Ok(())
    }

    /// Existing local frame counters; None outside a logged-in client world.
    /// This read collects no history and sends nothing anywhere.
    pub(super) fn native_client_frame_stats(&self) -> Option<ClientFrameStats> {
        self.native_session()?;
        Some(ClientFrameStats {
            fps: self.fps,
            rendered_frames: self.frames,
            frame_time_ns: self
                .debug_charts
                .frame_times
                .latest()
                .and_then(|time| u64::try_from(time).ok()),
        })
    }

    pub(super) fn native_local_status(&self, player: PlayerRef) -> Option<()> {
        self.native_session()?;
        (self.local_player()? == player).then_some(())
    }

    /// The local player's predicted breaking state, including Idle. None for
    /// stale, nonlocal or fake handles and outside a logged-in client world.
    pub(super) fn player_block_breaking(&self, player: PlayerRef) -> Option<BlockBreakingState> {
        self.native_local_status(player)?;
        Some(
            self.mining
                .as_ref()
                .map_or(BlockBreakingState::Idle, |mining| {
                    BlockBreakingState::Breaking {
                        position: BlockPos::new(mining.pos[0], mining.pos[1], mining.pos[2]),
                        progress: mining.progress,
                        stage: mining.stage(),
                    }
                }),
        )
    }

    /// The local player's existing cave ambience mood, normally 0 through 1.
    /// None for stale, nonlocal or fake handles and outside a client world.
    pub(super) fn player_ambient_mood(&self, player: PlayerRef) -> Option<f32> {
        self.native_local_status(player)?;
        Some(self.ambience.moodiness)
    }
}

/// `PlayerTabOverlay`'s list: the overlay's own order and cap (`tab_list::sorted_players`) and
/// names (`tab_list::name_for_display`), so the read cannot drift from what is drawn.
fn tab_list(
    players: &[horizon_client::tab_list::TabPlayer],
    board: &horizon_client::scoreboard::Scoreboard,
    header: Option<&horizon_client::text::Text>,
    footer: Option<&horizon_client::text::Text>,
) -> mod_api::ClientTabList {
    use super::api_values::TryIntoApi;
    use horizon_client::tab_list::{name_for_display, sorted_players};
    // A text too deep for the API reads as its plain words rather than dropping the entry.
    let text = |text: &horizon_client::text::Text| {
        text.try_into_api()
            .unwrap_or_else(|_| mod_api::Text::literal(text.plain()))
    };
    let entries = sorted_players(players, board)
        .into_iter()
        .map(|p| {
            mod_api::ClientTabListEntry::new(
                p.name.clone(),
                p.uuid,
                // `GameType.byId`: an id it lacks is survival.
                mod_api::GameMode::from_id(p.game_mode).unwrap_or(mod_api::GameMode::Survival),
                p.latency,
                text(&name_for_display(p, board)),
            )
        })
        .collect();
    mod_api::ClientTabList::new(entries, header.map(text), footer.map(text))
}
/// `ClientWaypointManager`'s table: the tracked waypoints in the order the server sent them,
/// so the read cannot drift from what the bar holds.
fn waypoints(waypoints: &horizon_client::locator_bar::ClientWaypoints) -> mod_api::ClientWaypoints {
    use horizon_protocol::packets::play::{WaypointId, WaypointTarget};
    let entries = waypoints
        .entries()
        .iter()
        .map(|w| {
            let id = match &w.id {
                WaypointId::Uuid(uuid) => mod_api::ClientWaypointId::Uuid(*uuid),
                WaypointId::Name(name) => mod_api::ClientWaypointId::Name(name.clone()),
            };
            let target = match w.target {
                WaypointTarget::Empty => mod_api::ClientWaypointTarget::Empty,
                WaypointTarget::Block([x, y, z]) => {
                    mod_api::ClientWaypointTarget::Block(mod_api::BlockPos::new(x, y, z))
                }
                WaypointTarget::Chunk([x, z]) => mod_api::ClientWaypointTarget::Chunk([x, z]),
                WaypointTarget::Azimuth(angle) => mod_api::ClientWaypointTarget::Azimuth(angle),
            };
            // `Ident::read` validates the style on the wire, so a server-sent style always
            // parses; keep the entry on the default style rather than dropping it.
            let style = mod_api::Identifier::parse(&w.style).unwrap_or_else(|_| {
                mod_api::Identifier::parse("minecraft:default")
                    .expect("the default waypoint style is a valid identifier")
            });
            mod_api::ClientWaypointEntry::new(
                id,
                target,
                style,
                // The packet stores the colour as ARGB; the API takes RGB, as
                // `living_set_waypoint_color` does.
                w.color.map(|c| (c as u32) & 0x00FF_FFFF),
            )
        })
        .collect();
    mod_api::ClientWaypoints::new(entries)
}

/// `Hud.displayScoreboardSidebar`'s visible objective and entries, using `hud_overlays::sidebar_entries`
/// so the mod read matches the sidebar order, `#`-hidden filter, 15-entry cap and team formatting.
fn scoreboard_sidebar(
    board: &horizon_client::scoreboard::Scoreboard,
    objective: &horizon_client::scoreboard::Objective,
) -> mod_api::ClientScoreboardObjective {
    use super::api_values::TryIntoApi;
    use horizon_client::scoreboard::{NumberFormat, comp_text};
    let text = |text: &horizon_client::text::Text| {
        text.try_into_api()
            .unwrap_or_else(|_| mod_api::Text::literal(text.plain()))
    };
    let format = objective.format_or_default(NumberFormat::sidebar_default());
    let entries = horizon_client::hud_overlays::sidebar_entries(board, objective)
        .into_iter()
        .map(|entry| {
            let formatted = match board.players_team(&entry.owner) {
                Some(team) => team.formatted_name(entry.owner_name()),
                None => entry.owner_name(),
            };
            let display_name = entry.display.as_ref().map(|d| text(&comp_text(d)));
            let score_text = text(&entry.format_value(&format));
            mod_api::ClientScoreboardEntry::new(
                entry.owner,
                display_name,
                text(&formatted),
                entry.value,
                score_text,
            )
        })
        .collect();
    mod_api::ClientScoreboardObjective::new(
        objective.name.clone(),
        text(&objective.display_text()),
        entries,
    )
}

/// One `PlayerTeam` snapshot as held on the client scoreboard.
fn scoreboard_team(team: &horizon_client::scoreboard::Team) -> mod_api::ClientTeamInfo {
    use super::api_values::TryIntoApi;
    use horizon_client::scoreboard::{comp_text, team_color_rgb};
    let text = |text: &horizon_client::text::Text| {
        text.try_into_api()
            .unwrap_or_else(|_| mod_api::Text::literal(text.plain()))
    };
    let color = team.color.as_deref().and_then(team_color_rgb);
    let members = team.players.iter().cloned().collect();
    mod_api::ClientTeamInfo::new(
        team.name.clone(),
        text(&comp_text(&team.display_name)),
        text(&comp_text(&team.prefix)),
        text(&comp_text(&team.suffix)),
        color,
        members,
    )
}

/// Active title, subtitle and action-bar overlay state from `hud_overlays::Titles`.
fn client_titles(titles: &horizon_client::hud_overlays::Titles) -> mod_api::ClientTitles {
    use super::api_values::TryIntoApi;
    let text = |text: &horizon_client::text::Text| {
        text.try_into_api()
            .unwrap_or_else(|_| mod_api::Text::literal(text.plain()))
    };
    let active_title = titles.time > 0;
    let active_overlay = titles.overlay_time > 0;
    mod_api::ClientTitles::new(
        active_title
            .then_some(titles.title.as_ref())
            .flatten()
            .map(text),
        active_title
            .then_some(titles.subtitle.as_ref())
            .flatten()
            .map(text),
        titles.time,
        titles.fade_in,
        titles.stay,
        titles.fade_out,
        active_overlay
            .then_some(titles.overlay.as_ref())
            .flatten()
            .map(text),
        titles.overlay_time,
        titles.overlay_animated,
    )
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::native_entity_refs::tests::with_client_game;
    use super::*;

    /// The Tab overlay's names, order, cap, header and footer, as `client_tab_list` reads them.
    #[test]
    fn the_tab_list_reads_as_the_overlay_draws_it() {
        use horizon_client::{
            scoreboard::Scoreboard, tab_list::TabPlayer, text::Text as EngineText,
        };
        let mut board = Scoreboard::default();
        let team = board.add_team("red");
        team.prefix = serde_json::json!("[R] ");
        team.suffix = serde_json::json!(" *");
        board.add_to_team("Alex", "red");
        let mut named = TabPlayer::new(1, "Steve");
        named.display_name = Some(serde_json::json!({"text": "Captain"}));
        named.latency = 42;
        let teamed = TabPlayer::new(2, "Alex");
        let mut watcher = TabPlayer::new(3, "Bob");
        watcher.game_mode = 3;
        let mut first = TabPlayer::new(4, "Zed");
        first.list_order = 5;
        let header = EngineText::literal("Welcome");
        let list = tab_list(
            &[watcher, named, teamed, first],
            &board,
            Some(&header),
            None,
        );
        let names: Vec<_> = list.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            ["Zed", "Steve", "Alex", "Bob"],
            "list order, then spectators last"
        );
        fn plain(text: &mod_api::Text) -> String {
            let own = match &text.content {
                mod_api::text::TextContent::Literal(words) => words.as_str(),
                _ => "",
            };
            text.children
                .iter()
                .map(plain)
                .fold(own.to_owned(), |all, c| all + &c)
        }
        assert_eq!(plain(&list.entries[1].display), "Captain");
        assert_eq!(list.entries[1].latency, 42);
        assert_eq!(list.entries[1].uuid, 1);
        assert_eq!(plain(&list.entries[2].display), "[R] Alex *");
        assert_eq!(list.entries[3].game_mode, mod_api::GameMode::Spectator);
        assert_eq!(list.entries[0].game_mode, mod_api::GameMode::Survival);
        assert_eq!(list.header.as_ref().map(plain).as_deref(), Some("Welcome"));
        assert_eq!(list.footer, None);
        let crowd: Vec<_> = (0..100)
            .map(|i| TabPlayer::new(i, format!("p{i:03}")))
            .collect();
        let list = tab_list(&crowd, &board, None, None);
        assert_eq!(list.entries.len(), 80, "the overlay draws 80");
        assert_eq!(list.entries[0].name, "p000");
        assert_eq!(list.entries[79].name, "p079");
        assert_eq!(list.header, None);
        let mut overlay = horizon_client::tab_list::TabList::default();
        overlay.header = Some(EngineText::literal("Header"));
        overlay.footer = Some(EngineText::literal("Footer"));
        let set = tab_list(
            &[],
            &board,
            overlay.header.as_ref(),
            overlay.footer.as_ref(),
        );
        assert_eq!(set.header.as_ref().map(plain).as_deref(), Some("Header"));
        assert_eq!(set.footer.as_ref().map(plain).as_deref(), Some("Footer"));
        overlay.reset();
        let cleared = tab_list(
            &[],
            &board,
            overlay.header.as_ref(),
            overlay.footer.as_ref(),
        );
        assert_eq!(cleared.header, None);
        assert_eq!(cleared.footer, None);
    }
    /// The waypoint table as `client_waypoints` reads it: every tracked entry, in sent order.
    #[test]
    fn the_waypoints_read_as_the_bar_holds_them() {
        use horizon_client::locator_bar::ClientWaypoints;
        use horizon_protocol::packets::play::{
            TrackedWaypoint, WaypointId, WaypointTarget, waypoint_operation,
        };
        let tracked = |id, style: &str, color, target| TrackedWaypoint {
            operation: waypoint_operation::TRACK,
            id,
            style: style.into(),
            color,
            target,
        };
        let mut table = ClientWaypoints::default();
        table.apply(&tracked(
            WaypointId::Uuid(7),
            "minecraft:default",
            Some(0xFF10_2030u32 as i32),
            WaypointTarget::Block([4, 5, 6]),
        ));
        table.apply(&tracked(
            WaypointId::Name("home".into()),
            "minecraft:default",
            None,
            WaypointTarget::Azimuth(0.5),
        ));
        table.apply(&tracked(
            WaypointId::Uuid(9),
            "minecraft:default",
            Some(0xFF00_FF00u32 as i32),
            WaypointTarget::Chunk([3, -2]),
        ));
        let list = waypoints(&table);
        assert_eq!(
            list.entries.len(),
            3,
            "every tracked waypoint, in sent order"
        );
        let first = &list.entries[0];
        assert_eq!(first.id, mod_api::ClientWaypointId::Uuid(7));
        assert_eq!(
            first.target,
            mod_api::ClientWaypointTarget::Block(mod_api::BlockPos::new(4, 5, 6))
        );
        assert_eq!(first.style.to_string(), "minecraft:default");
        assert_eq!(
            first.color,
            Some(0x10_2030),
            "ARGB on the wire reads as RGB"
        );
        assert_eq!(
            list.entries[1].id,
            mod_api::ClientWaypointId::Name("home".into())
        );
        assert_eq!(
            list.entries[1].target,
            mod_api::ClientWaypointTarget::Azimuth(0.5)
        );
        assert_eq!(list.entries[1].color, None, "no colour sent stays none");
        assert_eq!(
            list.entries[2].target,
            mod_api::ClientWaypointTarget::Chunk([3, -2])
        );
        // Untracking drops the entry; the read follows the table.
        table.apply(&TrackedWaypoint {
            operation: waypoint_operation::UNTRACK,
            id: WaypointId::Uuid(9),
            style: "minecraft:default".into(),
            color: None,
            target: WaypointTarget::Empty,
        });
        let list = waypoints(&table);
        assert_eq!(list.entries.len(), 2, "untracked waypoints leave the table");
        assert_eq!(
            list.entries[1].id,
            mod_api::ClientWaypointId::Name("home".into())
        );
    }

    pub(in crate::game) fn logged_client(
        game: &mut Game<'_>,
    ) -> horizon_protocol::connection::Pipe {
        let (client, server) = horizon_protocol::connection::Pipe::pair();
        game.connect_local(client, "SessionReadTest").unwrap();
        let remote = game.remote.as_mut().unwrap();
        remote.logged_in = true;
        remote.entity_id = 7;
        remote.profile = 42;
        server
    }

    #[test]
    #[ignore = "daily"]
    fn client_session_reads_follow_connection_language_and_frame_state() {
        with_client_game(|game| {
            assert_eq!(game.client_session().client_server(), None);
            assert_eq!(game.client_session().client_language(), None);
            assert_eq!(game.client_session().client_frame_stats(), None);
            let _server = logged_client(game);
            let memory = game.client_session().client_server().unwrap();
            assert_eq!(memory.name, None);
            assert_eq!(memory.address, None);
            assert!(
                !memory.integrated_local,
                "a memory guest does not own the server"
            );

            game.remote.as_mut().unwrap().session.address = "127.0.0.1:25565".into();
            let external = game.client_session().client_server().unwrap();
            assert_eq!(external.address.as_deref(), Some("127.0.0.1:25565"));
            assert_eq!(
                external.name, None,
                "Session.name is the player, not the server"
            );
            assert!(
                !external.integrated_local,
                "loopback does not mean integrated"
            );
            game.remote.as_mut().unwrap().session.address = "friend:private-invite".into();
            assert_eq!(
                game.client_session()
                    .client_server()
                    .unwrap()
                    .address
                    .as_deref(),
                Some("Friend's world")
            );

            game.settings.language = "fr_fr".into();
            horizon_client::lang::scoped(horizon_client::lang::Language::of("es_es", []), || {
                assert_eq!(
                    game.client_session().client_language().as_deref(),
                    Some("es_es")
                );
                horizon_client::lang::scoped(
                    horizon_client::lang::Language::of("de_de", []),
                    || {
                        assert_eq!(
                            game.client_session().client_language().as_deref(),
                            Some("de_de")
                        );
                    },
                );
                assert_eq!(
                    game.client_session().client_language().as_deref(),
                    Some("es_es")
                );
            });
            game.debug_charts.frame_times.reset();
            assert_eq!(
                game.client_session()
                    .client_frame_stats()
                    .unwrap()
                    .frame_time_ns,
                None
            );
            game.fps = 63.5;
            game.frames = 99;
            game.debug_charts.frame_times.log(15_432_123);
            assert_eq!(
                game.client_session().client_frame_stats(),
                Some(ClientFrameStats {
                    fps: 63.5,
                    rendered_frames: 99,
                    frame_time_ns: Some(15_432_123),
                })
            );
            game.fps = 59.0;
            game.frames = 100;
            game.debug_charts.frame_times.log(17_123_456);
            assert_eq!(
                game.client_session().client_frame_stats(),
                Some(ClientFrameStats {
                    fps: 59.0,
                    rendered_frames: 100,
                    frame_time_ns: Some(17_123_456),
                })
            );
            game.pause = true;
            assert!(
                game.is_paused(),
                "the existing applied pause read remains canonical"
            );
            game.remote.as_mut().unwrap().logged_in = false;
            assert_eq!(game.client_session().client_server(), None);
            assert_eq!(game.client_session().client_language(), None);
            assert_eq!(game.client_session().client_frame_stats(), None);
            game.remote = None;
            // A reconnect target must not be mistaken for the current session.
            game.extras_connecting("stale.example:25565", "OldPlayer", false);
            assert_eq!(game.client_session().client_server(), None);
        });
    }

    #[test]
    #[ignore = "daily"]
    fn latency_and_item_use_read_the_local_player_as_the_client_sees_it() {
        with_client_game(|game| {
            assert_eq!(game.client_session().client_latency(), None);
            assert_eq!(game.local_item_use(), None);
            let _server = logged_client(game);
            assert_eq!(
                game.client_session().client_latency(),
                None,
                "not listed yet"
            );
            game.remote.as_mut().unwrap().list_self(0);
            assert_eq!(game.client_session().client_latency(), Some(0));
            game.remote.as_mut().unwrap().list_self(87);
            assert_eq!(game.client_session().client_latency(), Some(87));

            // A bow (use duration 72000) drawn in the main hand for 7 ticks.
            game.using = Some((game.selected, 7));
            game.use_duration = 72_000;
            assert_eq!(
                game.local_item_use(),
                Some(mod_api::ItemUse::new(mod_api::Hand::Main, 7, 71_993))
            );
            game.using = Some((super::super::shield::OFFHAND_SLOT, 3));
            assert_eq!(
                game.local_item_use().map(|u| u.hand),
                Some(mod_api::Hand::Off)
            );
            game.using = None;
            assert_eq!(game.local_item_use(), None, "released");

            game.remote.as_mut().unwrap().logged_in = false;
            assert_eq!(game.client_session().client_latency(), None);
            game.using = Some((game.selected, 7));
            assert_eq!(game.local_item_use(), None, "no world");
        });
    }

    #[test]
    #[ignore = "daily"]
    fn local_player_status_tracks_mining_mood_and_refuses_other_handles() {
        with_client_game(|game| {
            let _server = logged_client(game);
            let player = game.local_player().unwrap();
            assert_eq!(player.block_breaking(game), Some(BlockBreakingState::Idle));
            game.ambience.moodiness = 0.375;
            assert_eq!(player.ambient_mood(game), Some(0.375));
            for (progress, stage) in [(0.0, None), (0.45, Some(4)), (1.0, Some(9))] {
                game.mining = Some(super::super::Mining {
                    pos: [4, 65, -2],
                    progress,
                    per_tick: 0.0,
                    ticks: 3,
                });
                assert_eq!(
                    player.block_breaking(game),
                    Some(BlockBreakingState::Breaking {
                        position: BlockPos::new(4, 65, -2),
                        progress,
                        stage,
                    })
                );
            }
            game.mining = None;
            game.ambience.moodiness = 0.0;
            assert_eq!(player.block_breaking(game), Some(BlockBreakingState::Idle));
            assert_eq!(player.ambient_mood(game), Some(0.0));
            let fields = mod_api::__private::game::player_ref;
            let epoch = player.entity().epoch();
            for other in [
                fields(mod_api::EntityRef::new(epoch, 7), 43),
                fields(mod_api::EntityRef::new(epoch, 8), 42),
                fields(mod_api::EntityRef::new(epoch, 99), 999),
            ] {
                assert_eq!(other.block_breaking(game), None);
                assert_eq!(other.ambient_mood(game), None);
            }
            game.native_lifecycle
                .begin_open(mod_api::Authority::RemoteClient);
            assert_eq!(player.block_breaking(game), None, "the old epoch is stale");
            assert_eq!(player.ambient_mood(game), None);
            let current = game.local_player().unwrap();
            assert_eq!(current.ambient_mood(game), Some(0.0));
            game.options.execution_role =
                super::super::execution_role::ExecutionRole::IntegratedServer;
            assert_eq!(current.block_breaking(game), None);
            assert_eq!(current.ambient_mood(game), None);
            assert_eq!(game.client_session().client_server(), None);
            game.options.execution_role = super::super::execution_role::ExecutionRole::Client;
            game.remote.as_mut().unwrap().logged_in = false;
            assert_eq!(current.block_breaking(game), None);
            assert_eq!(current.ambient_mood(game), None);
            game.remote = None;
            assert_eq!(current.block_breaking(game), None);
        });
    }

    fn plain(text: &mod_api::Text) -> String {
        let own = match &text.content {
            mod_api::text::TextContent::Literal(words) => words.as_str(),
            _ => "",
        };
        text.children
            .iter()
            .map(plain)
            .fold(own.to_owned(), |all, c| all + &c)
    }

    /// The sidebar snapshot and team snapshot match vanilla's `SCORE_DISPLAY_ORDER`,
    /// `#`-hidden filter, 15-entry cap, team formatting and number formats.
    #[test]
    fn the_scoreboard_sidebar_and_team_read_as_drawn() {
        use horizon_client::scoreboard::{NumberFormat, RenderType, Scoreboard};
        let mut board = Scoreboard::default();
        board.add_objective(
            "sb",
            "dummy",
            serde_json::json!({"text": "SKYBLOCK", "color": "yellow", "bold": true}),
            RenderType::Integer,
            false,
            Some(NumberFormat::Blank),
        );
        let team = board.add_team("line1");
        team.display_name = serde_json::json!("Line One");
        team.prefix = serde_json::json!({"text": "Purse: ", "color": "white"});
        team.suffix = serde_json::json!({"text": "1,234", "color": "gold"});
        team.color = Some("gold".to_owned());
        board.add_to_team("a_holder", "line1");

        // Hidden entry (`#` prefix) must not appear.
        board.score_mut("#hidden", "sb").value = 999;
        // Tie-break on score = 10: case-insensitive owner order ("a_holder" before "B_holder").
        board.score_mut("B_holder", "sb").value = 10;
        let a = board.score_mut("a_holder", "sb");
        a.value = 10;
        a.display = Some(serde_json::json!(""));
        // 16 extra low-priority entries verify the 15-entry cap.
        for i in 0..16 {
            let entry = board.score_mut(&format!("row_{i:02}"), "sb");
            entry.value = i;
            if i == 15 {
                entry.number_format = Some(NumberFormat::Fixed(serde_json::json!("TOP")));
            }
        }

        let objective = board.objective("sb").unwrap();
        let snap = scoreboard_sidebar(&board, objective);
        assert_eq!(snap.name, "sb");
        assert_eq!(plain(&snap.title), "SKYBLOCK");
        assert_eq!(snap.entries.len(), 15, "capped at 15 visible entries");
        assert!(
            snap.entries.iter().all(|e| e.owner != "#hidden"),
            "#-prefixed entries are hidden"
        );
        // Score 15 ("row_15") is highest, with Fixed number format "TOP".
        assert_eq!(snap.entries[0].owner, "row_15");
        assert_eq!(snap.entries[0].score, 15);
        assert_eq!(plain(&snap.entries[0].score_text), "TOP");
        // Tie at score 10: a_holder < B_holder (case-insensitive), followed by row_10.
        let ten: Vec<_> = snap
            .entries
            .iter()
            .filter(|e| e.score == 10)
            .map(|e| e.owner.as_str())
            .collect();
        assert_eq!(ten, vec!["a_holder", "B_holder", "row_10"]);
        let a_entry = snap.entries.iter().find(|e| e.owner == "a_holder").unwrap();
        assert_eq!(plain(&a_entry.formatted_line), "Purse: 1,234");
        assert_eq!(a_entry.display_name.as_ref().map(plain), Some(String::new()));
        assert_eq!(plain(&a_entry.score_text), "");

        let team_snap = scoreboard_team(board.players_team("a_holder").unwrap());
        assert_eq!(team_snap.name, "line1");
        assert_eq!(plain(&team_snap.display_name), "Line One");
        assert_eq!(plain(&team_snap.prefix), "Purse: ");
        assert_eq!(plain(&team_snap.suffix), "1,234");
        assert_eq!(team_snap.color, Some(0xFFAA00));
        assert_eq!(team_snap.members, vec!["a_holder"]);
    }

    /// `client_titles` mirrors `hud_overlays::Titles` including active timer gating and resets.
    #[test]
    fn the_titles_snapshot_reads_active_title_subtitle_and_overlay() {
        use horizon_client::{hud_overlays::Titles, text::Text as EngineText};
        let mut titles = Titles::default();
        let empty = client_titles(&titles);
        assert_eq!(empty.title, None);
        assert_eq!(empty.subtitle, None);
        assert_eq!(empty.overlay, None);
        assert_eq!((empty.fade_in, empty.stay, empty.fade_out), (10, 70, 20));

        titles.set_times(4, 30, 6);
        titles.set_title(EngineText::literal("Boss Spawned"));
        titles.set_subtitle(EngineText::literal("Watch out"));
        titles.set_overlay(EngineText::literal("1,234/1,234❤"), true);
        let active = client_titles(&titles);
        assert_eq!(
            active.title.as_ref().map(plain).as_deref(),
            Some("Boss Spawned")
        );
        assert_eq!(
            active.subtitle.as_ref().map(plain).as_deref(),
            Some("Watch out")
        );
        assert_eq!(active.remaining_ticks, 40);
        assert_eq!((active.fade_in, active.stay, active.fade_out), (4, 30, 6));
        assert_eq!(
            active.overlay.as_ref().map(plain).as_deref(),
            Some("1,234/1,234❤")
        );
        assert_eq!(active.overlay_remaining_ticks, 60);
        assert!(active.overlay_animated);

        // Once the overlay timer expires, `overlay` reports None even if cached text lingered.
        titles.overlay_time = 0;
        assert_eq!(client_titles(&titles).overlay, None);

        titles.clear();
        titles.reset_times();
        let cleared = client_titles(&titles);
        assert_eq!(cleared.title, None);
        assert_eq!(cleared.subtitle, None);
        assert_eq!(cleared.remaining_ticks, 0);
        assert_eq!((cleared.fade_in, cleared.stay, cleared.fade_out), (10, 70, 20));
    }
}
