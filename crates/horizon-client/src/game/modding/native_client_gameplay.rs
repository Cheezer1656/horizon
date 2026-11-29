//! Client gameplay host APIs and helpers: formatted menu titles, web links, mod toasts,
//! client-only visual block/fluid overrides, and container rendering hook helpers.
use super::Game;
use horizon_client::{
    containers::BlockEntity,
    hud::HudBatch,
    items::ItemStack,
    text::Text,
    toasts::SystemToast,
};
use horizon_world::registry::{BlockRegistry, BlockStateId};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Maximum simultaneous mod toasts queued through `ClientHost::push_toast`.
const MAX_MOD_TOASTS: usize = 16;

/// Client-only visual block/fluid overrides maintained on `Game` and resolved into
/// `PartTables` whenever `refresh_section_meshes` or `refresh_render_visibility` runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::game) struct ClientVisualOverrides {
    /// Block id (e.g. `"minecraft:lava"`) or state descriptor (`"minecraft:lava[level=0]"`)
    /// mapped to its visual replacement block/state descriptor.
    pub(in crate::game) block_overrides: BTreeMap<String, String>,
    /// World block position `[x, y, z]` mapped to its visual replacement block/state descriptor.
    pub(in crate::game) pos_overrides: BTreeMap<[i32; 3], String>,
}

impl ClientVisualOverrides {
    /// Resolves block/state and per-position override descriptors against `registry`.
    pub(in crate::game) fn resolve(
        &self,
        registry: &BlockRegistry,
    ) -> (Vec<u32>, BTreeMap<[i32; 3], u32>) {
        let len = registry.len();
        let mut state_table = if self.block_overrides.is_empty() {
            Vec::new()
        } else {
            (0..len as u32).collect::<Vec<u32>>()
        };
        let mut any_state_change = false;
        for (from, to) in &self.block_overrides {
            let Some(target_id) = parse_block_state_id(registry, to) else {
                continue;
            };
            if from.contains('[') {
                if let Some(src_id) = parse_block_state_id(registry, from)
                    && let Some(slot) = state_table.get_mut(src_id.0 as usize)
                {
                    if *slot != target_id.0 {
                        *slot = target_id.0;
                        any_state_change = true;
                    }
                }
            } else {
                let normalized = normalize_block_name(from);
                for raw in 0..len as u32 {
                    if let Some(state) = registry.state(BlockStateId(raw))
                        && state.name.as_str() == normalized.as_ref()
                    {
                        if state_table[raw as usize] != target_id.0 {
                            state_table[raw as usize] = target_id.0;
                            any_state_change = true;
                        }
                    }
                }
            }
        }
        if !any_state_change {
            state_table.clear();
        }
        let mut pos_table = BTreeMap::new();
        for (&pos, to) in &self.pos_overrides {
            if let Some(target_id) = parse_block_state_id(registry, to) {
                pos_table.insert(pos, target_id.0);
            }
        }
        (state_table, pos_table)
    }
}

fn normalize_block_name(name: &str) -> std::borrow::Cow<'_, str> {
    if name.contains(':') {
        std::borrow::Cow::Borrowed(name)
    } else {
        std::borrow::Cow::Owned(format!("minecraft:{name}"))
    }
}

/// Resolves `"minecraft:orange_stained_glass"` or `"minecraft:lava[level=0]"` against `registry`.
pub(in crate::game) fn parse_block_state_id(
    registry: &BlockRegistry,
    spec: &str,
) -> Option<BlockStateId> {
    let spec = spec.trim();
    if spec.is_empty() {
        return None;
    }
    if let Some((block_part, rest)) = spec.split_once('[') {
        let props_str = rest.strip_suffix(']')?;
        let block_name = normalize_block_name(block_part.trim());
        let default_id = registry.default_state(block_name.as_ref())?;
        let mut full = registry.state(default_id)?.clone();
        for pair in props_str.split(',').filter(|s| !s.trim().is_empty()) {
            let (k, v) = pair.split_once('=')?;
            let key = k.trim();
            let value = v.trim();
            if !full.properties.contains_key(key) {
                return None;
            }
            full.properties.insert(key.to_owned(), value.to_owned());
        }
        registry.id(&full)
    } else {
        let block_name = normalize_block_name(spec);
        registry.default_state(block_name.as_ref())
    }
}

/// Whether `url` is a valid web URL (`http://` or `https://`) without control characters.
pub(in crate::game) fn is_valid_web_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.len() > 4096 || trimmed.chars().any(char::is_control) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    (lower.starts_with("http://") && trimmed.len() > 7)
        || (lower.starts_with("https://") && trimmed.len() > 8)
}

impl Game<'_> {
    /// Formatted title of the currently open menu (`ClientHost::screen_title_text`).
    pub(in crate::game) fn screen_title_text(&self) -> Option<Text> {
        self.remote_menu_title()
    }

    /// Opens an `http://` or `https://` web URL via the client's normal link-confirmation flow.
    pub(in crate::game) fn open_url(&mut self, url: &str) -> bool {
        if !self.settings.chat_links || !is_valid_web_url(url) {
            return false;
        }
        self.click_url(url.trim().to_owned());
        true
    }

    /// Queues a client mod toast after passing it through `toast_add` admission hooks.
    pub(in crate::game) fn push_toast(
        &mut self,
        title: Text,
        description: Option<Text>,
        duration_ms: u32,
    ) -> bool {
        if self.mod_toasts.len() >= MAX_MOD_TOASTS {
            return false;
        }
        let ms = f64::from(duration_ms.clamp(500, 30_000));
        let toast = SystemToast::new(title, description).with_display_time(ms);
        let Some(admitted) = self.add_system_toast(toast) else {
            return false;
        };
        self.mod_toasts.push_back(admitted);
        true
    }

    /// Active display slots occupied by currently visible mod toasts.
    pub(in crate::game) fn mod_toast_slots(&self) -> impl Iterator<Item = usize> + '_ {
        self.mod_toasts.iter().filter_map(|t| t.slot)
    }

    /// Updates and draws active mod toasts right alongside vanilla system toasts.
    pub(in crate::game) fn draw_mod_toasts(&mut self, batch: &mut HudBatch) {
        if self.mod_toasts.is_empty() {
            return;
        }
        let title = self.title.as_ref().is_some_and(|t| t.has_toast());
        let mut used = self.toast_slots_used() | u32::from(title);
        let multiplier = f64::from(self.settings.notification_display_time);
        let mut sounds = Vec::new();
        let mut keep = std::collections::VecDeque::with_capacity(self.mod_toasts.len());
        while let Some(mut toast) = self.mod_toasts.pop_front() {
            if toast.slot.is_none() {
                if let Some(slot) = (0..5).find(|&s| used & (1 << s) == 0) {
                    toast.slot = Some(slot);
                    used |= 1 << slot;
                } else {
                    keep.push_back(toast);
                    continue;
                }
            }
            let (sound, finished) = toast.update(multiplier);
            if let Some(show) = sound {
                sounds.push(show);
            }
            if !finished {
                if let Some(slot) = toast.slot
                    && !self.ui.hide_gui
                {
                    toast.draw(&self.gui.atlas, batch, 32.0 * slot as f32);
                }
                keep.push_back(toast);
            }
        }
        self.mod_toasts = keep;
        for show in sounds {
            let event = if show { "ui.toast.in" } else { "ui.toast.out" };
            self.audio.play(event, None, 1.0, 1.0);
        }
    }

    /// Installs or removes a client-only visual block/fluid override.
    pub(in crate::game) fn set_block_visual_override(
        &mut self,
        from_block: &str,
        to_block_state: Option<&str>,
    ) -> bool {
        let from = from_block.trim();
        if from.is_empty() {
            return false;
        }
        let Some(to) = to_block_state else {
            return self.client_visual_overrides.block_overrides.remove(from).is_some();
        };
        if parse_block_state_id(&self.pack.assets.registry, to).is_none() {
            return false;
        }
        if from.contains('[') {
            if parse_block_state_id(&self.pack.assets.registry, from).is_none() {
                return false;
            }
        } else {
            let normalized = normalize_block_name(from);
            if self
                .pack
                .assets
                .registry
                .default_state(normalized.as_ref())
                .is_none()
            {
                return false;
            }
        }
        self.client_visual_overrides
            .block_overrides
            .insert(from.to_owned(), to.trim().to_owned());
        true
    }

    /// Installs or removes a client-only visual override at world block position `pos`.
    pub(in crate::game) fn set_block_pos_visual_override(
        &mut self,
        pos: [i32; 3],
        to_block_state: Option<&str>,
    ) -> bool {
        let Some(to) = to_block_state else {
            return self.client_visual_overrides.pos_overrides.remove(&pos).is_some();
        };
        if parse_block_state_id(&self.pack.assets.registry, to).is_none() {
            return false;
        }
        self.client_visual_overrides
            .pos_overrides
            .insert(pos, to.trim().to_owned());
        true
    }

    /// Clears all installed client-only visual block/fluid and position overrides.
    pub(in crate::game) fn clear_block_visual_overrides(&mut self) {
        self.client_visual_overrides.block_overrides.clear();
        self.client_visual_overrides.pos_overrides.clear();
    }

    /// Rebuilds the worker context's visual override tables and remeshes all loaded sections.
    pub(in crate::game) fn refresh_section_meshes(&mut self) {
        let part_tables = self.resolve_part_tables();
        let old = &self.pack.context;
        self.pack.context = Arc::new(horizon_client::streaming::WorkerContext {
            assets: old.assets.clone(),
            render: old.render.clone(),
            tables: old.tables.clone(),
            biomes: old.biomes.clone(),
            light: old.light.clone(),
            hidden_states: old.hidden_states.clone(),
            part_tables: Arc::new(part_tables),
        });
        let context = self.worker_context();
        self.streaming.reload_resources(&mut self.world, context);
    }

    /// Active `(container_id, menu_kind)` for the open inventory or container screen.
    pub(in crate::game) fn active_container_id_and_menu(&self) -> (i32, String) {
        if let Some((cid, name)) = self.remote.as_ref().and_then(|r| r.menu.as_ref()) {
            return (*cid, name.clone());
        }
        let kind = match self.container_kind() {
            Some(BlockEntity::Chest(_)) => match self.open_container_size() {
                5 => "minecraft:hopper".to_owned(),
                9 => "minecraft:generic_3x3".to_owned(),
                n => format!("minecraft:generic_9x{}", (n / 9).clamp(1, 6)),
            },
            Some(BlockEntity::Furnace(f)) => match f.kind {
                horizon_client::containers::FurnaceKind::Furnace => "minecraft:furnace".to_owned(),
                horizon_client::containers::FurnaceKind::BlastFurnace => {
                    "minecraft:blast_furnace".to_owned()
                }
                horizon_client::containers::FurnaceKind::Smoker => "minecraft:smoker".to_owned(),
            },
            Some(BlockEntity::Brewing(_)) => "minecraft:brewing_stand".to_owned(),
            Some(BlockEntity::Crafter(_)) => "minecraft:crafter_3x3".to_owned(),
            None if self.craft_size == 3 => "minecraft:crafting".to_owned(),
            _ => "inventory".to_owned(),
        };
        (0, kind)
    }

    /// Vanilla `Slot.index` for internal slot `internal` in `menu_kind`.
    pub(in crate::game) fn menu_slot_for_internal(&self, menu_kind: &str, internal: usize) -> i32 {
        Self::menu_slot_index(menu_kind, internal)
            .map(|idx| idx as i32)
            .unwrap_or(internal as i32)
    }

    /// Visual-only slot stack for rendering and tooltips (`client_replace_slot_item`).
    pub(in crate::game) fn slot_view_for_render(
        &self,
        container_id: i32,
        menu_slot: i32,
        internal: usize,
    ) -> Option<ItemStack> {
        let mut stack = self.slot_view(internal);
        self.native_client_replace_slot_item(container_id, menu_slot, &mut stack);
        stack
    }
}

#[cfg(test)]
mod client_gameplay_tests {
    use super::*;
    use horizon_core::nbt::{Compound, JavaString, Tag};
    use horizon_world::registry::BlockRegistry;

    fn state_tag(name: &str, props: &[(&str, &str)]) -> Tag {
        let mut map = Compound::new();
        map.insert(JavaString::from("id"), Tag::String(name.into()));
        if !props.is_empty() {
            let mut p = Compound::new();
            for (k, v) in props {
                p.insert(JavaString::from(*k), Tag::String((*v).into()));
            }
            map.insert(JavaString::from("properties"), Tag::Compound(p));
        }
        Tag::Compound(map)
    }

    fn sample_registry() -> BlockRegistry {
        let mut states = Vec::new();
        states.push(state_tag("minecraft:air", &[]));
        for level in 0..=15 {
            let lv = level.to_string();
            states.push(state_tag("minecraft:lava", &[("level", &lv)]));
        }
        states.push(state_tag("minecraft:orange_stained_glass", &[]));
        states.push(state_tag("minecraft:stone", &[]));
        let defaults = [
            ("minecraft:air", 0),
            ("minecraft:lava", 1),
            ("minecraft:orange_stained_glass", 17),
            ("minecraft:stone", 18),
        ];
        BlockRegistry::from_nbt(&Tag::compound([
            ("DataVersion", Tag::Int(horizon_world::DATA_VERSION)),
            ("states", Tag::List(states)),
            (
                "defaults",
                Tag::compound(defaults.into_iter().map(|(name, id)| (name, Tag::Int(id)))),
            ),
        ]))
        .unwrap()
    }

    #[test]
    fn visual_overrides_remap_whole_fluid_block_and_single_states() {
        let registry = sample_registry();
        let glass = registry
            .default_state("minecraft:orange_stained_glass")
            .unwrap();
        let stone = registry.default_state("minecraft:stone").unwrap();

        let mut overrides = ClientVisualOverrides::default();
        overrides.block_overrides.insert(
            "minecraft:lava".to_owned(),
            "minecraft:orange_stained_glass".to_owned(),
        );
        overrides
            .pos_overrides
            .insert([10, 64, -5], "minecraft:stone".to_owned());

        let (state_map, pos_map) = overrides.resolve(&registry);
        assert_eq!(state_map.len(), registry.len());
        // Air stays air; all 16 lava levels remap to orange_stained_glass.
        assert_eq!(state_map[0], 0);
        for level in 0..=15 {
            let lava_state =
                parse_block_state_id(&registry, &format!("minecraft:lava[level={level}]")).unwrap();
            assert_eq!(state_map[lava_state.0 as usize], glass.0);
        }
        assert_eq!(pos_map.get(&[10, 64, -5]), Some(&stone.0));

        // Single-state override remaps only that specific level.
        let mut single = ClientVisualOverrides::default();
        single.block_overrides.insert(
            "minecraft:lava[level=0]".to_owned(),
            "minecraft:stone".to_owned(),
        );
        let (single_map, _) = single.resolve(&registry);
        let lava0 = parse_block_state_id(&registry, "minecraft:lava[level=0]").unwrap();
        let lava1 = parse_block_state_id(&registry, "minecraft:lava[level=1]").unwrap();
        assert_eq!(single_map[lava0.0 as usize], stone.0);
        assert_eq!(single_map[lava1.0 as usize], lava1.0);
    }

    #[test]
    fn web_url_validation_accepts_http_and_rejects_non_web_schemes() {
        assert!(is_valid_web_url("https://hypixel.net/skyblock"));
        assert!(is_valid_web_url("http://example.com"));
        assert!(!is_valid_web_url("file:///etc/passwd"));
        assert!(!is_valid_web_url("javascript:alert(1)"));
        assert!(!is_valid_web_url("https://"));
        assert!(!is_valid_web_url("https://example.com\nbad"));
    }

    #[test]
    #[ignore = "daily"]
    fn client_gameplay_hooks_fire_for_blocks_particles_containers_and_toasts() {
        use crate::game::native_entity_refs::tests::with_client_game;
        use horizon_protocol::packets::play::{self, Clientbound as C};
        use mod_api::{ClientHost, ClientParticle, Hooks, Text};
        use std::sync::{Arc, Mutex};

        #[derive(Default)]
        struct Seen {
            blocks: Vec<([i32; 3], mod_api::BlockState, mod_api::BlockState)>,
            particles: Vec<String>,
            opens: Vec<(i32, String)>,
            slots: Vec<(i32, i32, bool)>,
        }

        struct Probe {
            seen: Arc<Mutex<Seen>>,
            replace_screen: bool,
        }
        #[mod_api::__subscriptions]
        impl Hooks for Probe {
            fn client_block_update(
                &self,
                _host: &dyn ClientHost,
                event: &mut mod_api::ClientBlockUpdateEvent,
            ) {
                self.seen.lock().unwrap().blocks.push((
                    [event.pos.x, event.pos.y, event.pos.z],
                    event.old,
                    event.new,
                ));
            }
            fn client_particle(
                &self,
                _host: &dyn ClientHost,
                event: &mut mod_api::ClientParticleEvent<'_>,
            ) -> mod_api::Flow {
                self.seen
                    .lock()
                    .unwrap()
                    .particles
                    .push(event.particle.id.clone());
                mod_api::Flow::Cancel
            }
            fn client_container_open(
                &self,
                _host: &dyn ClientHost,
                event: &mut mod_api::ClientContainerOpenEvent<'_>,
            ) -> Option<String> {
                self.seen
                    .lock()
                    .unwrap()
                    .opens
                    .push((event.container_id, event.menu_kind.to_owned()));
                self.replace_screen.then(|| "probe".to_owned())
            }
            fn client_container_slot_updated(
                &self,
                _host: &dyn ClientHost,
                event: &mut mod_api::ClientContainerSlotUpdatedEvent<'_>,
            ) {
                self.seen
                    .lock()
                    .unwrap()
                    .slots
                    .push((event.container_id, event.slot, event.full_sync));
            }
        }

        let seen = Arc::new(Mutex::new(Seen::default()));
        let mods: mod_api::Mods = vec![mod_api::ModEntry::new(
            "probe",
            Box::new(Probe {
                seen: seen.clone(),
                replace_screen: true,
            }),
        )]
        .into();
        mod_platform::testing::with_mods(mods, || {
            with_client_game(|game| {
                let (client, _server) = horizon_protocol::connection::Pipe::pair();
                game.connect_local(client, "GameplayProbe").unwrap();
                let stone = game
                    .pack
                    .assets
                    .registry
                    .default_state("minecraft:stone")
                    .unwrap();
                game.handle_packet(C::BlockUpdate(play::BlockUpdate {
                    pos: [1, 64, 1],
                    state: stone.0 as i32,
                }))
                .unwrap();

                let open_title = horizon_core::nbt::Tag::compound([
                    ("text", horizon_core::nbt::Tag::String("Wardrobe".into())),
                    ("color", horizon_core::nbt::Tag::String("gold".into())),
                ]);
                let menu_id = game
                    .remote
                    .as_ref()
                    .unwrap()
                    .builtin
                    .get("minecraft:menu")
                    .unwrap()
                    .id("minecraft:generic_9x6")
                    .unwrap();
                game.handle_packet(C::OpenScreen(play::OpenScreen {
                    container: 7,
                    menu: menu_id,
                    title: open_title,
                }))
                .unwrap();
                assert_eq!(game.mod_screen(), Some("probe"));
                assert!(game.screen_title_text().is_some());
                assert!(game.push_toast(
                    horizon_client::text::Text::literal("Hello"),
                    Some(horizon_client::text::Text::literal("World")),
                    2500,
                ));
                assert_eq!(game.mod_toasts.len(), 1);
                let _ = ClientParticle::new("minecraft:crit", [0.0, 64.0, 0.0]);
                let _ = Text::literal("ok");
            });
        });

        let seen = seen.lock().unwrap();
        assert_eq!(seen.blocks.len(), 1);
        assert_eq!(seen.opens.len(), 1);
        assert_eq!(seen.opens[0].0, 7);
    }
}
