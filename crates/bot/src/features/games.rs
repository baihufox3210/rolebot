//! Small games that need no state: dice, coin flip, rock-paper-scissors.

use rand::Rng;
use serenity::all::{
    CommandInteraction, CommandOptionType, Context, CreateCommand, CreateCommandOption,
    CreateInteractionResponseMessage, ResolvedValue,
};
use serenity::async_trait;

use crate::feature::respond;
use crate::Feature;

const DEFAULT_SIDES: i64 = 6;
const MAX_SIDES: i64 = 100;

pub struct Games;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hand {
    Rock,
    Paper,
    Scissors,
}

impl Hand {
    fn from_key(key: &str) -> Option<Self> {
        match key {
            "rock" => Some(Self::Rock),
            "paper" => Some(Self::Paper),
            "scissors" => Some(Self::Scissors),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Rock => "✊ 石頭",
            Self::Paper => "✋ 布",
            Self::Scissors => "✌️ 剪刀",
        }
    }
}

/// Synchronous so no RNG handle lives across an `.await`.
fn bot_hand() -> Hand {
    match rand::rng().random_range(0..3) {
        0 => Hand::Rock,
        1 => Hand::Paper,
        _ => Hand::Scissors,
    }
}

fn roll(sides: i64) -> i64 {
    rand::rng().random_range(1..=sides)
}

fn flip() -> &'static str {
    if rand::rng().random_bool(0.5) {
        "正面"
    } else {
        "反面"
    }
}

fn judge(player: Hand, bot: Hand) -> &'static str {
    if player == bot {
        "平手。"
    } else if matches!(
        (player, bot),
        (Hand::Rock, Hand::Scissors) | (Hand::Paper, Hand::Rock) | (Hand::Scissors, Hand::Paper)
    ) {
        "你贏了！"
    } else {
        "我贏了。"
    }
}

fn option<'a>(command: &'a CommandInteraction, name: &str) -> Option<ResolvedValue<'a>> {
    command
        .data
        .options()
        .into_iter()
        .find(|o| o.name == name)
        .map(|o| o.value)
}

#[async_trait]
impl Feature for Games {
    fn name(&self) -> &'static str {
        "games"
    }

    fn commands(&self) -> Vec<CreateCommand> {
        let sides = CreateCommandOption::new(CommandOptionType::Integer, "面數", "骰子的面數（預設 6）")
            .required(false)
            .min_int_value(2)
            .max_int_value(MAX_SIDES as u64);
        let hand = CreateCommandOption::new(CommandOptionType::String, "出拳", "你要出什麼")
            .required(true)
            .add_string_choice("✊ 石頭", "rock")
            .add_string_choice("✋ 布", "paper")
            .add_string_choice("✌️ 剪刀", "scissors");
        vec![
            CreateCommand::new("骰子")
                .description("擲骰子")
                .add_option(sides),
            CreateCommand::new("擲硬幣").description("擲一次硬幣"),
            CreateCommand::new("猜拳")
                .description("跟酒保猜拳")
                .add_option(hand),
        ]
    }

    async fn on_command(&self, ctx: &Context, command: &CommandInteraction) {
        let user = command.user.id;
        let content = match command.data.name.as_str() {
            "骰子" => {
                let sides = match option(command, "面數") {
                    Some(ResolvedValue::Integer(n)) => n.clamp(2, MAX_SIDES),
                    _ => DEFAULT_SIDES,
                };
                format!("<@{user}> 擲了 d{sides}，結果是 **{}**。", roll(sides))
            }
            "擲硬幣" => format!("<@{user}> 擲出了 **{}**。", flip()),
            "猜拳" => {
                let Some(player) = (match option(command, "出拳") {
                    Some(ResolvedValue::String(key)) => Hand::from_key(key),
                    _ => None,
                }) else {
                    return;
                };
                let bot = bot_hand();
                format!(
                    "<@{user}> 出 {}，我出 {}。{}",
                    player.label(),
                    bot.label(),
                    judge(player, bot)
                )
            }
            _ => return,
        };
        respond(ctx, command, CreateInteractionResponseMessage::new().content(content)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::{judge, Hand};

    #[test]
    fn rock_paper_scissors_outcomes() {
        assert_eq!(judge(Hand::Rock, Hand::Rock), "平手。");
        assert_eq!(judge(Hand::Rock, Hand::Scissors), "你贏了！");
        assert_eq!(judge(Hand::Paper, Hand::Rock), "你贏了！");
        assert_eq!(judge(Hand::Scissors, Hand::Paper), "你贏了！");
        assert_eq!(judge(Hand::Rock, Hand::Paper), "我贏了。");
        assert_eq!(judge(Hand::Scissors, Hand::Rock), "我贏了。");
    }
}
