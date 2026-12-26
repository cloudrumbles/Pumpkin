use pumpkin_data::translation;
use pumpkin_util::PermissionLvl;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;

use crate::command::argument_builder::{ArgumentBuilder, argument, command};
use crate::command::argument_types::function::FunctionArgumentType;
use crate::command::context::command_context::CommandContext;
use crate::command::errors::error_types::{CommandErrorType, LiteralCommandErrorType};
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::command::suggestion::provider::{SuggestionProvider, SuggestionProviderResult};
use crate::command::suggestion::suggestions::SuggestionsBuilder;
use crate::data::datapack::{FunctionRunError, is_nested_function_call};

const DESCRIPTION: &str = "Runs commands found in the corresponding function files.";
const PERMISSION: &str = "minecraft:command.function";

static ERROR_UNKNOWN_FUNCTION: CommandErrorType<1> = CommandErrorType::new(
    translation::java::ARGUMENTS_FUNCTION_UNKNOWN,
    translation::java::ARGUMENTS_FUNCTION_UNKNOWN,
);

static ERROR_CHAIN_LIMIT_EXCEEDED: LiteralCommandErrorType =
    LiteralCommandErrorType::new("Maximum number of nested function calls reached");

static ERROR_COMMAND_CHAIN_LIMIT_EXCEEDED: LiteralCommandErrorType =
    LiteralCommandErrorType::new("Maximum number of commands in a function chain reached");

struct FunctionSuggestionProvider;

impl SuggestionProvider for FunctionSuggestionProvider {
    fn suggest(
        &self,
        context: &CommandContext,
        mut builder: SuggestionsBuilder,
    ) -> SuggestionProviderResult {
        let server = context.server();
        let function_names = server.datapack_manager.get_function_names();
        for name in function_names {
            builder = builder.suggest(name);
        }
        builder.build()
    }
}

struct FunctionExecutor;

impl CommandExecutor for FunctionExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let name_str = FunctionArgumentType::get(context, "name")?;
        let server = context.server();

        let executed_count =
            match server
                .datapack_manager
                .execute_function(server, &context.source, name_str)
            {
                Ok(executed_count) => executed_count,
                Err(FunctionRunError::ChainLimitExceeded) => {
                    return Err(ERROR_CHAIN_LIMIT_EXCEEDED.create_without_context());
                }
                Err(FunctionRunError::CommandChainLimitExceeded) => {
                    return Err(ERROR_COMMAND_CHAIN_LIMIT_EXCEEDED.create_without_context());
                }
                Err(FunctionRunError::Unknown(_)) => {
                    return Err(ERROR_UNKNOWN_FUNCTION
                        .create_without_context(TextComponent::text(name_str.to_string())));
                }
            };

        // Only the outermost call reports a result, or unwinding prints one line per level.
        if !is_nested_function_call() {
            let success = if name_str.starts_with('#') {
                translation::java::COMMANDS_FUNCTION_SUCCESS_MULTIPLE
            } else {
                translation::java::COMMANDS_FUNCTION_SUCCESS_SINGLE
            };
            context.source.send_feedback(
                TextComponent::translate_cross(
                    success,
                    success,
                    [
                        TextComponent::text(executed_count.to_string()),
                        TextComponent::text(name_str.to_string()),
                    ],
                ),
                true,
            );
        }

        Ok(executed_count as i32)
    }
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    dispatcher.register(
        command("function", DESCRIPTION).requires(PERMISSION).then(
            argument("name", FunctionArgumentType)
                .suggests(FunctionSuggestionProvider)
                .executes(FunctionExecutor),
        ),
    );
}

#[cfg(test)]
mod tests {
    use crate::command::argument_types::argument_type::ArgumentType;
    use crate::command::argument_types::function::FunctionArgumentType;
    use crate::command::string_reader::StringReader;

    #[test]
    fn parses_namespaced_function_id() {
        let input = "ironore:bootstrap/main";
        let mut reader = StringReader::new(input);

        let parsed = FunctionArgumentType
            .parse(&mut reader)
            .expect("valid namespaced function");

        assert_eq!(parsed, input);
        assert_eq!(reader.cursor(), input.len());
    }

    #[test]
    fn adds_default_namespace_to_function_id() {
        let mut reader = StringReader::new("load/start");

        let parsed = FunctionArgumentType
            .parse(&mut reader)
            .expect("valid default-namespace function");

        assert_eq!(parsed, "minecraft:load/start");
    }

    #[test]
    fn preserves_function_tag_marker_while_normalizing_id() {
        let mut reader = StringReader::new("#load");

        let parsed = FunctionArgumentType
            .parse(&mut reader)
            .expect("valid function tag");

        assert_eq!(parsed, "#minecraft:load");
    }
}
