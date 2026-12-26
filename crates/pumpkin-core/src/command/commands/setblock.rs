use pumpkin_data::translation;
use pumpkin_util::PermissionLvl;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;
use pumpkin_world::world::BlockFlags;

use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::block::{BlockStateArgument, BlockStateArgumentType};
use crate::command::argument_types::coordinates::block_pos::BlockPosArgumentType;
use crate::command::context::command_context::CommandContext;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};

const DESCRIPTION: &str = "Place a block.";
const PERMISSION: &str = "minecraft:command.setblock";

const ERROR_FAILED: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_SETBLOCK_FAILED,
    translation::java::COMMANDS_SETBLOCK_FAILED,
);

#[derive(Clone, Copy)]
enum Mode {
    /// with particles + item drops
    Destroy,

    /// only replaces air
    Keep,

    /// default; without particles
    Replace,

    /// places block without triggering updates around it
    Strict,
}

pub(super) fn apply_block_nbt(
    world: &crate::world::World,
    pos: BlockPos,
    input: &BlockStateArgument,
) {
    let Some(tag) = &input.nbt else {
        return;
    };
    if input.state.block_entity_type == u16::MAX || world.get_block(&pos) != input.block {
        return;
    }
    let Some(entity) = world.get_block_entity(&pos).or_else(|| {
        crate::block::entities::create_block_entity(input.state.block_entity_type, pos)
    }) else {
        return;
    };
    let mut data = tag.clone();
    data.put_string("id", entity.resource_location().to_owned());
    data.put_int("x", pos.0.x);
    data.put_int("y", pos.0.y);
    data.put_int("z", pos.0.z);
    world.add_block_entity_nbt(pos, &data);
}

struct SetBlockExecutor(Mode);

impl CommandExecutor for SetBlockExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let input = BlockStateArgumentType::get(context, "block")?;
        let block_state_id = input.state.id;
        let mode = self.0;
        let world = context.source.world();
        let pos = BlockPosArgumentType::get_loaded_block_pos(context, "pos")?;

        let success = match mode {
            Mode::Destroy => {
                world.break_block(
                    &pos,
                    None,
                    BlockFlags::SKIP_DROPS | BlockFlags::NOTIFY_ALL | BlockFlags::FORCE_STATE,
                );
                world.set_block_state(
                    &pos,
                    block_state_id,
                    BlockFlags::NOTIFY_ALL | BlockFlags::FORCE_STATE,
                );
                true
            }
            Mode::Replace => {
                world.set_block_state(
                    &pos,
                    block_state_id,
                    BlockFlags::NOTIFY_ALL | BlockFlags::FORCE_STATE,
                );
                true
            }
            Mode::Keep => {
                let old_state = world.get_block_state(&pos);
                if old_state.is_air() {
                    world.set_block_state(
                        &pos,
                        block_state_id,
                        BlockFlags::NOTIFY_ALL | BlockFlags::FORCE_STATE,
                    );
                    true
                } else {
                    false
                }
            }
            Mode::Strict => {
                world.set_block_state(
                    &pos,
                    block_state_id,
                    BlockFlags::NOTIFY_LISTENERS
                        | BlockFlags::SKIP_BLOCK_ADDED_CALLBACK
                        | BlockFlags::FORCE_STATE,
                );
                true
            }
        };

        if success {
            apply_block_nbt(world, pos, input);
            world.flush_block_updates();
            context.source.send_feedback(
                TextComponent::translate_cross(
                    pumpkin_data::translation::java::COMMANDS_SETBLOCK_SUCCESS,
                    pumpkin_data::translation::bedrock::COMMANDS_SETBLOCK_SUCCESS,
                    [
                        TextComponent::text(pos.0.x.to_string()),
                        TextComponent::text(pos.0.y.to_string()),
                        TextComponent::text(pos.0.z.to_string()),
                    ],
                ),
                true,
            );
            Ok(1)
        } else {
            Err(ERROR_FAILED.create_without_context())
        }
    }
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    dispatcher.register(
        command("setblock", DESCRIPTION).requires(PERMISSION).then(
            argument("pos", BlockPosArgumentType).then(
                argument("block", BlockStateArgumentType)
                    .executes(SetBlockExecutor(Mode::Replace))
                    .then(literal("destroy").executes(SetBlockExecutor(Mode::Destroy)))
                    .then(literal("keep").executes(SetBlockExecutor(Mode::Keep)))
                    .then(literal("replace").executes(SetBlockExecutor(Mode::Replace)))
                    .then(literal("strict").executes(SetBlockExecutor(Mode::Strict))),
            ),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::commands::fill;
    use crate::command::context::command_source::CommandSource;
    use crate::world::tests::TestWorld;
    use pumpkin_util::math::position::BlockPos;
    use pumpkin_world::chunk::ChunkData;
    use std::sync::Arc;

    #[tokio::test]
    async fn inline_profiles_reach_block_entity_updates_for_setblock_and_fill() {
        let fixture = TestWorld::new();
        let chunk = BlockPos::new(1, 64, 1).chunk_position();
        fixture
            .level
            .loaded_chunks
            .insert(chunk, ChunkData::empty_sync(chunk.x, chunk.y));
        let source = Arc::new(CommandSource::dummy().with_world(fixture.world.clone()));
        let mut dispatcher = CommandDispatcher::new();
        let registry = PermissionRegistry::default();
        register(&mut dispatcher, &registry);
        fill::register(&mut dispatcher, &registry);
        for (command, positions, name) in [
            (
                r#"setblock 1 64 1 minecraft:player_head[rotation=4]{profile:"Dinnerbone",x:12,id:"minecraft:chest"}"#,
                1..=1,
                "Dinnerbone",
            ),
            (
                r#"fill 2 64 1 3 64 1 player_wall_head[facing=north]{profile:{name:"jeb_"}} strict"#,
                2..=3,
                "jeb_",
            ),
            (
                r#"fill 2 64 1 3 64 1 player_wall_head[facing=north]{profile:{name:"Notch"}} replace"#,
                2..=3,
                "Notch",
            ),
        ] {
            assert_eq!(
                dispatcher.execute_input(command, &source).unwrap(),
                positions.clone().count() as i32
            );
            for x in positions {
                let pos = BlockPos::new(x, 64, 1);
                let entity = fixture.world.get_block_entity(&pos).unwrap();
                assert_eq!(entity.get_position(), pos);
                assert_eq!(entity.resource_location(), "minecraft:skull");
                let update = entity.chunk_data_nbt().unwrap();
                assert_eq!(
                    update
                        .get_compound("profile")
                        .and_then(|p| p.get_string("name")),
                    Some(name)
                );
            }
        }
        assert!(
            dispatcher
                .execute_input(
                    r#"setblock 1 64 1 player_head{profile:"wrong"} keep"#,
                    &source
                )
                .is_err()
        );
        let saved = fixture
            .world
            .get_block_entity_nbt(&BlockPos::new(1, 64, 1))
            .unwrap();
        assert_eq!(
            saved
                .get_compound("profile")
                .and_then(|p| p.get_string("name")),
            Some("Dinnerbone")
        );
        fixture.shutdown().await;
    }
}
