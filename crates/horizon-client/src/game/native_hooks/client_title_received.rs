use super::*;

impl Game<'_> {
    /// A server title packet (`SetTitleText`, `SetSubtitleText`, `SetTitlesAnimation` or
    /// `ClearTitles`) arrived on the client. Mods may edit `message` (for Title/Subtitle)
    /// or cancel the update.
    pub(in crate::game) fn native_client_title_received(
        &mut self,
        kind: mod_api::ClientTitleKind,
        message: &mut mod_api::Text,
        cancel: &mut bool,
    ) {
        self.fire_client_title_received(kind, message, cancel);
    }

    /// Dispatches `client_title_received`; returns `false` when cancelled.
    pub(in crate::game) fn title_received(
        &mut self,
        kind: mod_api::ClientTitleKind,
        line: Option<&mut horizon_client::text::Text>,
    ) -> bool {
        if !mod_api::__private::listened(mod_api::HookId::ClientTitleReceived) {
            return true;
        }
        let mut message = match &line {
            Some(text) => match horizon_client_lib::api_text::to_api(text) {
                Ok(api) => api,
                Err(_) => return true,
            },
            None => mod_api::Text::literal(""),
        };
        let mut cancel = false;
        self.native_client_title_received(kind, &mut message, &mut cancel);
        if let Some(target) = line
            && let Ok(text) = horizon_client_lib::api_text::to_engine(&message)
        {
            *target = text;
        }
        !cancel
    }
}

#[cfg(test)]
mod client_title_received_tests {
    use mod_api::prelude::*;
    use mod_api::{
        ClientActionBarReceivedEvent, ClientHost, ClientTitleKind, ClientTitleReceivedEvent, Flow,
        Hooks, ModEntry, Text,
    };
    use mod_platform::testing::with_mods;
    use std::sync::{Arc, Mutex};

    fn plain(text: &Text) -> String {
        let own = match &text.content {
            mod_api::text::TextContent::Literal(words) => words.as_str(),
            _ => "",
        };
        text.children
            .iter()
            .map(plain)
            .fold(own.to_owned(), |all, c| all + &c)
    }

    struct FilterMod {
        seen_action_bars: Arc<Mutex<Vec<(bool, String)>>>,
        seen_titles: Arc<Mutex<Vec<(ClientTitleKind, String)>>>,
    }

    #[mod_api::__subscriptions]
    impl Hooks for FilterMod {
        fn client_action_bar_received(
            &self,
            _: &mut dyn ClientHost,
            event: &mut ClientActionBarReceivedEvent<'_>,
        ) -> Flow {
            let text = plain(event.message);
            self.seen_action_bars
                .lock()
                .unwrap()
                .push((event.from_system_chat, text.clone()));
            if text == "drop" {
                return Flow::Cancel;
            }
            if text == "hp" {
                *event.message = Text::literal("HP: 100/100");
            }
            Flow::Continue
        }

        fn client_title_received(
            &self,
            _: &mut dyn ClientHost,
            event: &mut ClientTitleReceivedEvent<'_>,
        ) -> Flow {
            let text = plain(event.message);
            self.seen_titles
                .lock()
                .unwrap()
                .push((event.kind, text.clone()));
            if text == "block" {
                return Flow::Cancel;
            }
            if event.kind == ClientTitleKind::Title {
                *event.message = Text::literal("REWRITTEN");
            }
            Flow::Continue
        }
    }

    #[test]
    #[ignore = "daily"]
    fn action_bar_and_title_packets_fire_hooks_and_update_client_titles() {
        use crate::game::native_client_session::tests::logged_client;
        use crate::game::native_entity_refs::tests::with_client_game;
        use horizon_core::nbt::Tag;
        use horizon_protocol::packets::play::{self, Clientbound as C};

        let seen_action_bars = Arc::new(Mutex::new(Vec::new()));
        let seen_titles = Arc::new(Mutex::new(Vec::new()));
        let mods: mod_api::Mods = vec![ModEntry::new(
            "titles-filter",
            Box::new(FilterMod {
                seen_action_bars: Arc::clone(&seen_action_bars),
                seen_titles: Arc::clone(&seen_titles),
            }),
        )]
        .into();

        with_mods(mods, || {
            with_client_game(|game| {
                let _server = logged_client(game);

                // SetActionBarText rewrite + cancel.
                game.handle_packet(C::SetActionBarText(play::Text {
                    text: Tag::String("hp".into()),
                }))
                .unwrap();
                let snap = game.client_session().client_titles().unwrap();
                assert_eq!(snap.overlay.as_ref().map(plain).as_deref(), Some("HP: 100/100"));
                assert_eq!(snap.overlay_remaining_ticks, 60);

                game.handle_packet(C::SetActionBarText(play::Text {
                    text: Tag::String("drop".into()),
                }))
                .unwrap();
                let snap = game.client_session().client_titles().unwrap();
                assert_eq!(
                    snap.overlay.as_ref().map(plain).as_deref(),
                    Some("HP: 100/100"),
                    "cancelled SetActionBarText keeps previous overlay"
                );

                // SystemChat { overlay: true } also fires client_action_bar_received.
                game.handle_packet(C::SystemChat(play::SystemChat {
                    content: Tag::String("mana".into()),
                    overlay: true,
                }))
                .unwrap();
                let snap = game.client_session().client_titles().unwrap();
                assert_eq!(snap.overlay.as_ref().map(plain).as_deref(), Some("mana"));

                // Titles: animation, title rewrite, blocked subtitle, allowed subtitle, clear.
                game.handle_packet(C::SetTitlesAnimation(play::TitlesAnimation {
                    fade_in: 5,
                    stay: 40,
                    fade_out: 15,
                }))
                .unwrap();
                game.handle_packet(C::SetTitleText(play::Text {
                    text: Tag::String("BOSS".into()),
                }))
                .unwrap();
                game.handle_packet(C::SetSubtitleText(play::Text {
                    text: Tag::String("block".into()),
                }))
                .unwrap();
                let snap = game.client_session().client_titles().unwrap();
                assert_eq!(snap.title.as_ref().map(plain).as_deref(), Some("REWRITTEN"));
                assert_eq!(snap.subtitle, None);
                assert_eq!(snap.remaining_ticks, 60);
                assert_eq!((snap.fade_in, snap.stay, snap.fade_out), (5, 40, 15));

                game.handle_packet(C::SetSubtitleText(play::Text {
                    text: Tag::String("Phase 2".into()),
                }))
                .unwrap();
                let snap = game.client_session().client_titles().unwrap();
                assert_eq!(snap.subtitle.as_ref().map(plain).as_deref(), Some("Phase 2"));

                game.handle_packet(C::ClearTitles(play::Bool1 { value: true }))
                    .unwrap();
                let snap = game.client_session().client_titles().unwrap();
                assert_eq!(snap.title, None);
                assert_eq!(snap.subtitle, None);
                assert_eq!(snap.remaining_ticks, 0);
                assert_eq!((snap.fade_in, snap.stay, snap.fade_out), (10, 70, 20));

                assert_eq!(
                    seen_action_bars.lock().unwrap().as_slice(),
                    &[
                        (false, "hp".into()),
                        (false, "drop".into()),
                        (true, "mana".into()),
                    ]
                );
                assert_eq!(seen_titles.lock().unwrap().len(), 5);
            });
        });
    }
}
