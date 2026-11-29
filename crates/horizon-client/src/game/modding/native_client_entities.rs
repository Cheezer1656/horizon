//! Read-only client entity and client level inspection for native and wasm mods.
use super::Game;
use super::api_values::TryIntoApi;
use super::commands::Target;
use horizon_client::items::ItemStack;
use horizon_client::save;
use horizon_client::text::Text;
use mod_api::{
    BlockEntityAt, ClientDisplayData, ClientEntityFlags, EntityRef, EquipmentSlot, LevelRef,
    MapState,
};

/// The most chunks one `level_client_block_entities` read spans (matches `level_block_entities`).
const MAX_CLIENT_BLOCK_ENTITY_CHUNKS: i64 = 64;

fn armor_slot_index(slot: EquipmentSlot) -> Option<usize> {
    match slot {
        EquipmentSlot::Head => Some(0),
        EquipmentSlot::Chest => Some(1),
        EquipmentSlot::Legs => Some(2),
        EquipmentSlot::Feet => Some(3),
        _ => None,
    }
}

fn non_empty_stack(stack: Option<ItemStack>) -> Option<ItemStack> {
    stack.filter(|s| s.count > 0 && &*s.item != "minecraft:air")
}

impl Game<'_> {
    /// The entity's display name as styled `Text` (`Entity.getDisplayName`), preserving
    /// formatting, colours and child components.
    pub(super) fn entity_display_name(&self, entity: EntityRef) -> Option<Text> {
        let t = self.native_entity_read_target(entity)?;
        if let Some(r) = &self.remote {
            let id = i32::try_from(entity.id()).ok()?;
            if let Some((_, Some(name))) = r.level_player(id) {
                let member = Text::literal(name.to_owned());
                return Some(match self.score.board.players_team(name) {
                    Some(team) => team.formatted_name(member),
                    None => member,
                });
            }
            if let Target::Stand(id) = t
                && let Some(name) = self
                    .armor_stands
                    .iter()
                    .find(|a| a.id == id)
                    .and_then(|a| a.custom_name.clone())
            {
                return Some(name);
            }
            if let Target::Mob(id) = t
                && let Some(name) = self
                    .mobs
                    .iter()
                    .find(|m| m.id == id && !m.removed)
                    .and_then(|m| m.custom_name_text.clone())
            {
                return Some(name);
            }
        }
        Some(self.target_name(t))
    }

    /// The entity's custom name as styled `Text` (`Entity.getCustomName`), or `None` when
    /// no custom name is set or the handle is stale.
    pub(super) fn entity_custom_name_text(&self, entity: EntityRef) -> Option<Text> {
        let t = self.native_entity_read_target(entity)?;
        match t {
            Target::Mob(id) => self
                .mobs
                .iter()
                .find(|m| m.id == id && !m.removed)
                .and_then(|m| {
                    m.custom_name_text
                        .clone()
                        .or_else(|| m.custom_name.as_ref().map(|s| Text::literal(s.clone())))
                }),
            Target::Stand(id) => self
                .armor_stands
                .iter()
                .find(|a| a.id == id)
                .and_then(|a| a.custom_name.clone()),
            Target::Frame(id) => self
                .item_frames
                .iter()
                .find(|f| f.id == id)
                .and_then(|f| f.custom_name.as_ref())
                .map(horizon_client::entity_nbt::name_text),
            _ => None,
        }
    }

    /// The item stack worn or held in `slot` by a client-tracked player, mob, armor stand
    /// or dragon.
    pub(super) fn entity_client_equipment(
        &self,
        entity: EntityRef,
        slot: EquipmentSlot,
    ) -> Option<ItemStack> {
        if self.is_logical_server() {
            return None;
        }
        let target = self.native_client_entity_target(entity)?;
        let raw = match target {
            Target::Player => match slot {
                EquipmentSlot::MainHand => self.inventory.get(self.selected).cloned().flatten(),
                EquipmentSlot::OffHand => self.offhand.clone(),
                EquipmentSlot::Body | EquipmentSlot::Saddle => {
                    self.equipment.get(slot as usize).cloned()
                }
                _ => self.armor[armor_slot_index(slot)?].clone(),
            },
            Target::Mob(id) => {
                self.mobs
                    .iter()
                    .find(|m| m.id == id && !m.removed)?
                    .equipment_stacks()[slot as usize]
                    .clone()
            }
            Target::Stand(id) => self
                .armor_stands
                .iter()
                .find(|a| a.id == id)?
                .equipment
                .get(slot as usize)
                .cloned(),
            Target::Dragon(id) => self
                .dragon
                .as_ref()
                .filter(|d| d.id == id)?
                .equipment
                .get(slot as usize)
                .cloned(),
            _ => None,
        };
        non_empty_stack(raw)
    }

    /// Synced `[health, max_health]` of a client-tracked player, mob, armor stand or dragon.
    pub(super) fn entity_client_health(&self, entity: EntityRef) -> Option<[f32; 2]> {
        if self.is_logical_server() {
            return None;
        }
        match self.native_client_entity_target(entity)? {
            Target::Player => {
                let health = self.player.as_ref()?.health.health();
                let max_health = self
                    .native_target_attribute(
                        Target::Player,
                        "minecraft:max_health",
                        horizon_world::attribute_map::ValueKind::Computed,
                    )
                    .map(|v| v as f32)
                    .unwrap_or(20.0);
                Some([health, max_health])
            }
            Target::Mob(id) => self
                .mobs
                .iter()
                .find(|m| m.id == id && !m.removed)
                .map(|m| [m.health, m.attrs.max_health]),
            Target::Stand(id) => self
                .armor_stands
                .iter()
                .find(|a| a.id == id)
                .map(|a| [a.health, 20.0]),
            Target::Dragon(id) => self
                .dragon
                .as_ref()
                .filter(|d| d.id == id)
                .map(|d| [d.health, super::dragon::MAX_HEALTH]),
            _ => None,
        }
    }

    /// Synced visibility, glow, name-visibility, baby and tick-count flags on a client entity.
    pub(super) fn entity_client_flags(&self, entity: EntityRef) -> Option<ClientEntityFlags> {
        if self.is_logical_server() {
            return None;
        }
        if let Some(target) = self.native_client_entity_target(entity) {
            let flags = match target {
                Target::Player => ClientEntityFlags::new(
                    self.own_invisible(),
                    self.potions.effects.get("glowing").is_some(),
                    false,
                    false,
                    0,
                ),
                Target::Mob(id) => {
                    let m = self.mobs.iter().find(|m| m.id == id && !m.removed)?;
                    ClientEntityFlags::new(
                        m.is_invisible(),
                        m.is_currently_glowing(),
                        m.name_visible,
                        m.is_baby(),
                        i32::try_from(m.age).unwrap_or(i32::MAX),
                    )
                }
                Target::Stand(id) => {
                    let a = self.armor_stands.iter().find(|a| a.id == id)?;
                    ClientEntityFlags::new(
                        a.invisible,
                        self.tracked_entity_glowing(id),
                        a.name_visible,
                        a.small,
                        0,
                    )
                }
                Target::Item(id) => {
                    let d = self.dropped.iter().find(|d| d.id == id)?;
                    ClientEntityFlags::new(false, self.tracked_entity_glowing(id), false, false, d.age)
                }
                Target::Frame(id) => {
                    let f = self.item_frames.iter().find(|f| f.id == id)?;
                    ClientEntityFlags::new(
                        f.invisible,
                        self.tracked_entity_glowing(id),
                        false,
                        false,
                        0,
                    )
                }
                _ => ClientEntityFlags::new(
                    false,
                    self.tracked_entity_glowing(entity.id()),
                    false,
                    false,
                    0,
                ),
            };
            return Some(flags);
        }
        if self.native_client_display_position(entity).is_some() {
            return Some(ClientEntityFlags::new(
                false,
                self.tracked_entity_glowing(entity.id()),
                false,
                false,
                0,
            ));
        }
        None
    }

    /// The item stack held by a client-tracked dropped item or item frame.
    pub(super) fn entity_client_item_stack(&self, entity: EntityRef) -> Option<ItemStack> {
        if self.is_logical_server() {
            return None;
        }
        match self.native_client_entity_target(entity)? {
            Target::Item(id) => {
                let d = self.dropped.iter().find(|d| d.id == id)?;
                non_empty_stack(Some(d.stack.clone()))
            }
            Target::Frame(id) => {
                let f = self.item_frames.iter().find(|f| f.id == id)?;
                non_empty_stack(f.item.clone())
            }
            _ => None,
        }
    }

    /// Content shown by a client-tracked `text_display`, `item_display` or `block_display`.
    pub(super) fn entity_client_display(&self, entity: EntityRef) -> Option<ClientDisplayData> {
        if self.is_logical_server() {
            return None;
        }
        let remote = self.remote.as_ref().filter(|r| r.logged_in)?;
        (self.native_lifecycle.epoch() == Some(entity.epoch())).then_some(())?;
        let id = i32::try_from(entity.id()).ok()?;
        remote.tracked(id)?;
        let display = self.text_displays.get(&id)?;
        Some(display.client_display_snapshot(
            &self.pack.assets.registry,
            |stack| stack.try_into_api().ok(),
        ))
    }

    /// Direct passengers currently riding `entity` on the client, in boarding order.
    pub(super) fn entity_client_passengers(&self, entity: EntityRef) -> Option<Vec<EntityRef>> {
        if self.is_logical_server() {
            return None;
        }
        if self.native_client_entity_target(entity).is_none()
            && self.native_client_display_position(entity).is_none()
        {
            return None;
        }
        let seats = self.seated_passengers(entity.id());
        Some(
            seats
                .into_iter()
                .filter_map(|(_, id, _)| self.entity(id))
                .collect(),
        )
    }

    /// Loaded block entities in `[min, max)` (maxima exclusive, at most 64 chunks) of the
    /// client's current level, sorted by position.
    pub(super) fn level_client_block_entities(
        &self,
        level: LevelRef,
        min: [i32; 3],
        max: [i32; 3],
    ) -> Option<Vec<BlockEntityAt>> {
        if self.is_logical_server() {
            return None;
        }
        let world = self.native_level_read_world(level)?;
        if (0..3).any(|axis| min[axis] >= max[axis]) {
            return None;
        }
        let bottom = world.shape.min_y;
        if max[1] <= bottom || i64::from(min[1]) >= i64::from(bottom) + i64::from(world.shape.height)
        {
            return None;
        }
        let (chunk_min, chunk_max) = (
            [min[0] >> 4, min[2] >> 4],
            [(max[0] - 1) >> 4, (max[2] - 1) >> 4],
        );
        let across = |axis: usize| i64::from(chunk_max[axis]) - i64::from(chunk_min[axis]) + 1;
        if across(0) * across(1) > MAX_CLIENT_BLOCK_ENTITY_CHUNKS {
            return None;
        }
        let inside = |(x, y, z): (i32, i32, i32)| {
            (min[0]..max[0]).contains(&x)
                && (min[1]..max[1]).contains(&y)
                && (min[2]..max[2]).contains(&z)
        };
        let mut found = Vec::new();
        for chunk_x in chunk_min[0]..=chunk_max[0] {
            for chunk_z in chunk_min[1]..=chunk_max[1] {
                if !world.chunks.contains_key(&(chunk_x, chunk_z)) {
                    continue;
                }
                for &pos in world.block_entities.in_chunk((chunk_x, chunk_z)) {
                    if !inside(pos) {
                        continue;
                    }
                    let Some(entity) = world
                        .block_entities
                        .get(&pos)
                        .filter(|entity| !save::block_entity_placeholder(entity))
                    else {
                        continue;
                    };
                    let (x, y, z) = pos;
                    let Some(block) = self.pack.assets.registry.state(world.block(x, y, z)) else {
                        continue;
                    };
                    let id = save::block_entity_id(entity, &block.name).to_owned();
                    found.push(BlockEntityAt::new([x, y, z], id));
                }
            }
        }
        found.sort_unstable_by_key(|at| at.pos);
        Some(found)
    }

    /// Every loaded `[chunk_x, chunk_z]` in the client's current level, sorted by `x` then `z`.
    pub(super) fn level_client_loaded_chunks(&self, level: LevelRef) -> Option<Vec<[i32; 2]>> {
        if self.is_logical_server() {
            return None;
        }
        let world = self.native_level_read_world(level)?;
        let mut positions: Vec<[i32; 2]> =
            world.chunks.keys().map(|&(x, z)| [x, z]).collect();
        positions.sort_unstable();
        Some(positions)
    }

    /// A client-received filled map by id, without reading disk or installing a missing map.
    pub(super) fn level_client_map_data(&self, level: LevelRef, id: i32) -> Option<MapState> {
        if self.is_logical_server() {
            return None;
        }
        self.native_level_read_world(level)?;
        let map = self.maps.data.get(&id)?;
        Some(MapState {
            center: map.center,
            scale: map.scale,
            dimension: map.dimension.clone(),
            locked: map.locked,
            tracking: map.tracking,
            unlimited: map.unlimited,
            colors: map.colors.clone(),
        })
    }
}

#[cfg(test)]
mod client_entity_inspection_tests {
    use super::super::native_hooks::{ResolvedEntityRenderStyle, apply_entity_render_style};
    use horizon_client::mesher::Vertex;

    /// `apply_entity_render_style` scales alpha and multiplies RGB tint on ABGR-packed colours.
    #[test]
    fn entity_render_style_scales_alpha_and_rgb_tint() {
        let mut vertices = [Vertex {
            pos: [0.0; 3],
            uv: [0.0; 2],
            glint_uv: [0.0; 2],
            color: 0xFF_80_40_C0, // A=255, B=128, G=64, R=192
            normal: [0; 4],
            light: 0,
            layer: 0,
        }];
        let style = ResolvedEntityRenderStyle {
            alpha: 0.5,
            tint: Some(0x80_FF_00), // R=128, G=255, B=0
            hide_armor_mask: 0,
            hide_cape: false,
            hide_head: false,
        };
        apply_entity_render_style(&mut vertices, style);
        let c = vertices[0].color;
        let a = (c >> 24) & 0xFF;
        let b = (c >> 16) & 0xFF;
        let g = (c >> 8) & 0xFF;
        let r = c & 0xFF;
        assert_eq!(a, 128);
        assert_eq!(b, 0);
        assert_eq!(g, 64);
        assert_eq!(r, 192 * 128 / 255);
    }

    #[test]
    #[ignore = "daily"]
    fn client_entity_inspection_reads_equipment_health_flags_displays_and_maps() {
        use crate::game::native_client_session::tests::logged_client;
        use crate::game::native_entity_refs::tests::with_client_game;
        use horizon_core::nbt::Tag;
        use horizon_protocol::entity_data::Value;
        use horizon_protocol::item::Stack;
        use horizon_protocol::packets::play::{self, Clientbound as C};
        use mod_api::{ClientDisplayData, EquipmentSlot};

        with_client_game(|game| {
            let _server = logged_client(game);
            let builtin = game.remote.as_ref().unwrap().builtin.clone();
            let id = |reg: &str, name: &str| builtin.get(reg).unwrap().id(name).unwrap();
            let level = game.native_client_level().unwrap();

            // Spawn an armor stand with a styled custom name + helmet + invisible + small flags.
            game.handle_packet(C::AddEntity(play::AddEntity {
                id: 40,
                uuid: 40,
                kind: id("minecraft:entity_type", "minecraft:armor_stand"),
                position: [2.5, 64.0, 2.5],
                velocity: [0.0; 3],
                pitch: 0,
                yaw: 0,
                head_yaw: 0,
                data: 0,
            }))
            .unwrap();
            game.handle_packet(C::SetEntityData(play::SetEntityData {
                id: 40,
                values: vec![
                    (0, 0, Value::Byte(0x20 | 0x40)), // invisible + glowing
                    (
                        2,
                        6,
                        Value::OptText(Some(Tag::String("§6Boss Stand".into()))),
                    ),
                    (3, 8, Value::Bool(true)), // custom_name_visible
                    (15, 0, Value::Byte(0x01)), // small armor stand
                ],
            }))
            .unwrap();
            game.handle_packet(C::SetEquipment(play::SetEquipment {
                id: 40,
                slots: vec![(
                    5,
                    Some(Stack::new(id("minecraft:item", "minecraft:diamond_helmet"), 1)),
                )],
            }))
            .unwrap();

            let stand = game.entity(40).expect("armor stand tracked");
            // Existing server-only living() contract stays untouched.
            assert_eq!(game.living(stand), None);
            let helmet = stand
                .client_equipment(game, EquipmentSlot::Head)
                .expect("helmet readable on client");
            assert_eq!(helmet.item().id(game).as_str(), "minecraft:diamond_helmet");
            assert_eq!(stand.client_health(game), Some([20.0, 20.0]));
            let flags = stand.client_flags(game).expect("flags readable");
            assert!(flags.invisible);
            assert!(flags.glowing);
            assert!(flags.custom_name_visible);
            assert!(flags.is_baby);
            let custom = stand.custom_name_text(game).unwrap().expect("custom name");
            assert_eq!(
                match &custom.content {
                    mod_api::text::TextContent::Literal(s) => s.as_str(),
                    _ => "",
                },
                "§6Boss Stand"
            );

            // Dropped item stack read.
            game.handle_packet(C::AddEntity(play::AddEntity {
                id: 41,
                uuid: 41,
                kind: id("minecraft:entity_type", "minecraft:item"),
                position: [3.0, 64.0, 3.0],
                velocity: [0.0; 3],
                pitch: 0,
                yaw: 0,
                head_yaw: 0,
                data: 0,
            }))
            .unwrap();
            game.handle_packet(C::SetEntityData(play::SetEntityData {
                id: 41,
                values: vec![(
                    8,
                    7,
                    Value::Item(Some(Stack::new(id("minecraft:item", "minecraft:emerald"), 3))),
                )],
            }))
            .unwrap();
            let dropped = game.entity(41).expect("dropped item tracked");
            let stack = dropped
                .client_item_stack(game)
                .expect("dropped stack readable");
            assert_eq!(stack.item().id(game).as_str(), "minecraft:emerald");
            assert_eq!(stack.count(), 3);

            // Text display snapshot read.
            game.handle_packet(C::AddEntity(play::AddEntity {
                id: 42,
                uuid: 42,
                kind: id("minecraft:entity_type", "minecraft:text_display"),
                position: [4.0, 66.0, 4.0],
                velocity: [0.0; 3],
                pitch: 0,
                yaw: 0,
                head_yaw: 0,
                data: 0,
            }))
            .unwrap();
            game.handle_packet(C::SetEntityData(play::SetEntityData {
                id: 42,
                values: vec![(23, 5, Value::Text(Tag::String("Hello Display".into())))],
            }))
            .unwrap();
            let display = game.entity(42).expect("text display tracked");
            match display.client_display(game) {
                Some(ClientDisplayData::Text(t)) => {
                    assert_eq!(
                        match &t.content {
                            mod_api::text::TextContent::Literal(s) => s.as_str(),
                            _ => "",
                        },
                        "Hello Display"
                    );
                }
                other => panic!("expected ClientDisplayData::Text, got {other:?}"),
            }

            // Client map data read.
            game.handle_packet(C::MapItemData(play::MapItemData {
                map_id: 77,
                scale: 1,
                locked: true,
                decorations: None,
                patch: Some(play::MapPatch {
                    width: 2,
                    height: 1,
                    start_x: 0,
                    start_y: 0,
                    colors: vec![12, 34],
                }),
            }))
            .unwrap();
            let map = level
                .client_map_data(game, 77)
                .expect("client map readable");
            assert_eq!(map.scale, 1);
            assert!(map.locked);
            assert_eq!(map.colors[0], 12);
            assert_eq!(map.colors[1], 34);
            assert!(level.client_loaded_chunks(game).is_some());
        });
    }
}
