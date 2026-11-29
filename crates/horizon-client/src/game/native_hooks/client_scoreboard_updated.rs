use super::*;

impl Game<'_> {
    /// A remote scoreboard packet (`SetObjective`, `SetDisplayObjective`, `SetScore`,
    /// `ResetScore` or `SetPlayerTeam`) updated this client's scoreboard.
    pub(in crate::game) fn native_client_scoreboard_updated(
        &mut self,
        change: mod_api::ClientScoreboardChange,
    ) {
        self.fire_client_scoreboard_updated(change);
    }
}

#[cfg(test)]
mod client_scoreboard_updated_tests {
    use mod_api::prelude::*;
    use mod_api::{
        ClientHost, ClientScoreboardChange, ClientScoreboardUpdatedEvent, Hooks, ModEntry,
    };
    use mod_platform::testing::with_mods;
    use std::sync::{Arc, Mutex};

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

    struct Recorder {
        events: Arc<Mutex<Vec<(ClientScoreboardChange, Option<String>, Option<usize>)>>>,
    }

    #[mod_api::__subscriptions]
    impl Hooks for Recorder {
        fn client_scoreboard_updated(
            &self,
            host: &mut dyn ClientHost,
            event: &mut ClientScoreboardUpdatedEvent,
        ) {
            let sidebar = host.client_session().client_scoreboard_sidebar();
            let summary = sidebar.map(|s| (s.name, s.entries.len()));
            self.events.lock().unwrap().push((
                event.change,
                summary.as_ref().map(|(n, _)| n.clone()),
                summary.map(|(_, len)| len),
            ));
        }
    }

    #[test]
    #[ignore = "daily"]
    fn scoreboard_packets_fire_client_scoreboard_updated_with_live_sidebar() {
        use crate::game::native_client_session::tests::logged_client;
        use crate::game::native_entity_refs::tests::with_client_game;
        use horizon_core::nbt::Tag;
        use horizon_protocol::packets::play::{self, Clientbound as C};

        let events = Arc::new(Mutex::new(Vec::new()));
        let mods: mod_api::Mods = vec![ModEntry::new(
            "sb-recorder",
            Box::new(Recorder {
                events: Arc::clone(&events),
            }),
        )]
        .into();

        with_mods(mods, || {
            with_client_game(|game| {
                let _server = logged_client(game);
                assert_eq!(game.client_session().client_scoreboard_sidebar(), None);

                game.handle_packet(C::SetObjective(play::SetObjective {
                    name: "sb".into(),
                    method: 0,
                    display: Some((Tag::String("SkyBlock".into()), 0, None)),
                }))
                .unwrap();
                game.handle_packet(C::SetDisplayObjective(play::SetDisplayObjective {
                    slot: 1,
                    objective: "sb".into(),
                }))
                .unwrap();
                game.handle_packet(C::SetScore(play::SetScore {
                    owner: "line_1".into(),
                    objective: "sb".into(),
                    score: 5,
                    display: None,
                    number_format: None,
                }))
                .unwrap();
                game.handle_packet(C::SetPlayerTeam(play::SetPlayerTeam {
                    name: "t1".into(),
                    method: 0,
                    parameters: Some(play::TeamParameters {
                        display_name: Tag::String("T1".into()),
                        options: 0,
                        name_tag_visibility: 0,
                        collision_rule: 0,
                        color: Some(6),
                        prefix: Tag::String("Purse: ".into()),
                        suffix: Tag::String("100".into()),
                    }),
                    players: vec!["line_1".into()],
                }))
                .unwrap();

                let sidebar = game
                    .client_session()
                    .client_scoreboard_sidebar()
                    .expect("sidebar active");
                assert_eq!(sidebar.name, "sb");
                assert_eq!(plain(&sidebar.title), "SkyBlock");
                assert_eq!(sidebar.entries.len(), 1);
                assert_eq!(plain(&sidebar.entries[0].formatted_line), "Purse: line_1100");
                let team = game
                    .client_session()
                    .client_scoreboard_team("line_1")
                    .expect("team present");
                assert_eq!(team.name, "t1");
                assert_eq!(team.color, Some(0xFFAA00));

                game.handle_packet(C::ResetScore(play::ResetScore {
                    owner: "line_1".into(),
                    objective: Some("sb".into()),
                }))
                .unwrap();

                let recorded = events.lock().unwrap();
                assert_eq!(
                    recorded.as_slice(),
                    &[
                        (ClientScoreboardChange::Objective, None, None),
                        (ClientScoreboardChange::DisplaySlot, Some("sb".into()), Some(0)),
                        (ClientScoreboardChange::Score, Some("sb".into()), Some(1)),
                        (ClientScoreboardChange::Team, Some("sb".into()), Some(1)),
                        (ClientScoreboardChange::ResetScore, Some("sb".into()), Some(0)),
                    ]
                );
            });
        });
    }
}
