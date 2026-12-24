use pumpkin_data::{
    BlockState,
    material_rule::{
        MaterialCondition, MaterialRule, OreVeinMaterialRule, VerticalGradientMaterialCondition,
    },
};
use pumpkin_util::random::{RandomImpl, xoroshiro128::XoroshiroSplitter};

use super::MaterialRuleContext;
use crate::generation::surface::gradient_chance;

enum UndergroundRule {
    Gradient {
        true_at: i32,
        false_at: i32,
        splitter: XoroshiroSplitter,
        state: &'static BlockState,
    },
    Vein(&'static OreVeinMaterialRule),
}

impl UndergroundRule {
    const fn highest_y(&self) -> i32 {
        match self {
            Self::Gradient { false_at, .. } => *false_at - 1,
            Self::Vein(vein) => vein.max_y - 1,
        }
    }

    fn gradient(
        condition: &VerticalGradientMaterialCondition,
        state: &'static BlockState,
        context: &MaterialRuleContext,
    ) -> Self {
        let bottom_y = i16::from(context.min_y);
        Self::Gradient {
            true_at: condition.true_at_and_below.get_y(bottom_y, context.height),
            false_at: condition.false_at_and_above.get_y(bottom_y, context.height),
            splitter: context
                .random_deriver
                .from_lo_and_hi(condition.random_lo, condition.random_hi)
                .next_splitter(),
            state,
        }
    }
}

pub struct UndergroundRules {
    rules: Vec<UndergroundRule>,
    highest_y: i32,
}

impl UndergroundRules {
    #[must_use]
    pub fn compile(rule: &'static MaterialRule, context: &MaterialRuleContext) -> Option<Self> {
        if context.legacy_random_source {
            return None;
        }
        let mut rules = Vec::new();
        collect(rule, context, &mut rules).then(|| Self {
            highest_y: rules
                .iter()
                .map(UndergroundRule::highest_y)
                .max()
                .unwrap_or(i32::MIN),
            rules,
        })
    }

    #[must_use]
    pub const fn highest_y(&self) -> i32 {
        self.highest_y
    }

    pub fn apply(
        &self,
        context: &mut MaterialRuleContext,
        block_y: i32,
    ) -> Option<&'static BlockState> {
        context.block_pos_y = block_y;
        self.rules.iter().find_map(|rule| match rule {
            UndergroundRule::Gradient {
                true_at,
                false_at,
                splitter,
                state,
            } => {
                let holds = block_y <= *true_at
                    || (block_y < *false_at
                        && splitter
                            .split_pos(context.block_pos_x, block_y, context.block_pos_z)
                            .next_f32()
                            < gradient_chance(block_y, *true_at, *false_at));
                holds.then_some(*state)
            }
            UndergroundRule::Vein(vein) => context.try_apply_ore_vein(vein),
        })
    }
}

fn collect(
    rule: &'static MaterialRule,
    context: &MaterialRuleContext,
    rules: &mut Vec<UndergroundRule>,
) -> bool {
    match rule {
        MaterialRule::Sequence(sequence) => sequence
            .sequence
            .iter()
            .all(|rule| collect(rule, context, rules)),
        MaterialRule::OreVein(vein) => {
            rules.push(UndergroundRule::Vein(vein));
            true
        }
        MaterialRule::Condition(condition) => match (&condition.if_true, condition.then_run) {
            (MaterialCondition::AbovePreliminarySurface(_), _) => true,
            (MaterialCondition::Biome(biome), _) => context.surface_biomes.is_some_and(|nearby| {
                !biome
                    .biome_is
                    .iter()
                    .any(|biome| nearby.contains_biome(biome.id))
            }),
            (MaterialCondition::VerticalGradient(gradient), MaterialRule::Block(block)) => {
                rules.push(UndergroundRule::gradient(
                    gradient,
                    block.result_state,
                    context,
                ));
                true
            }
            _ => false,
        },
        MaterialRule::Block(_) | MaterialRule::Badlands(_) => false,
    }
}
