//! The bar menu: `/酒單` shows what's on offer, `/點單` orders a drink.
//! Everything here is static, so there is nothing to store.

use rand::seq::IndexedRandom;
use serenity::all::{
    CommandInteraction, CommandOptionType, Context, CreateCommand,
    CreateCommandOption, CreateEmbed, CreateInteractionResponseMessage, ResolvedValue,
};
use serenity::async_trait;

use crate::feature::respond;
use crate::Feature;

struct Drink {
    key: &'static str,
    name: &'static str,
    emoji: &'static str,
    lines: &'static [&'static str],
}

const DRINKS: &[Drink] = &[
    Drink {
        key: "beer",
        name: "啤酒",
        emoji: "🍺",
        lines: &["冰鎮好的啤酒來了，泡沫剛剛好。", "一杯生啤，今天辛苦了。"],
    },
    Drink {
        key: "whisky",
        name: "威士忌",
        emoji: "🥃",
        lines: &["要加冰還是純飲？我就當你選純飲。", "慢慢喝，這杯不急。"],
    },
    Drink {
        key: "gin",
        name: "琴酒通寧",
        emoji: "🍸",
        lines: &["杜松子的香氣配上氣泡，很清爽。"],
    },
    Drink {
        key: "wine",
        name: "紅酒",
        emoji: "🍷",
        lines: &["先醒一下，十分鐘後口感會更好。"],
    },
    Drink {
        key: "soda",
        name: "檸檬蘇打",
        emoji: "🍋",
        lines: &["無酒精，但照樣有故事。"],
    },
    Drink {
        key: "cocoa",
        name: "熱可可",
        emoji: "☕",
        lines: &["今晚適合來杯熱的。"],
    },
    Drink {
        key: "bubble",
        name: "珍珠奶茶",
        emoji: "🧋",
        lines: &["珍珠剛煮好，小心燙。"],
    },
];

pub struct Menu;

/// Picks the drink and a flavour line. Kept sync so no RNG handle is held across an `.await`.
fn pick(key: Option<&str>) -> (&'static Drink, &'static str) {
    let mut rng = rand::rng();
    let drink = key
        .and_then(|k| DRINKS.iter().find(|d| d.key == k))
        .unwrap_or_else(|| DRINKS.choose(&mut rng).expect("DRINKS is non-empty"));
    let line = drink.lines.choose(&mut rng).copied().unwrap_or("請慢用。");
    (drink, line)
}

fn string_option<'a>(command: &'a CommandInteraction, name: &str) -> Option<&'a str> {
    command
        .data
        .options()
        .into_iter()
        .find(|o| o.name == name)
        .and_then(|o| match o.value {
            ResolvedValue::String(s) => Some(s),
            _ => None,
        })
}

fn menu_embed() -> CreateEmbed {
    let drinks = DRINKS
        .iter()
        .map(|d| format!("{} {}", d.emoji, d.name))
        .collect::<Vec<_>>()
        .join("　");
    CreateEmbed::new()
        .title("🍸 今日酒單")
        .description("歡迎光臨！想喝點什麼？用 `/點單` 點一杯，不指定的話我來推薦。")
        .field("酒水", drinks, false)
        .field("小遊戲", "`/骰子`　`/擲硬幣`　`/猜拳`", false)
}

#[async_trait]
impl Feature for Menu {
    fn name(&self) -> &'static str {
        "menu"
    }

    fn commands(&self) -> Vec<CreateCommand> {
        let mut drink = CreateCommandOption::new(CommandOptionType::String, "飲品", "想喝哪一種（不選就由酒保推薦）")
            .required(false);
        for d in DRINKS {
            drink = drink.add_string_choice(format!("{} {}", d.emoji, d.name), d.key);
        }
        vec![
            CreateCommand::new("酒單").description("看看今天有什麼酒"),
            CreateCommand::new("點單")
                .description("點一杯酒")
                .add_option(drink),
        ]
    }

    async fn on_command(&self, ctx: &Context, command: &CommandInteraction) {
        match command.data.name.as_str() {
            "酒單" => {
                let message = CreateInteractionResponseMessage::new().embed(menu_embed());
                respond(ctx, command, message).await;
            }
            "點單" => {
                let (drink, line) = pick(string_option(command, "飲品"));
                let content = format!(
                    "<@{}> 點了一杯 {} {}。\n{}",
                    command.user.id, drink.emoji, drink.name, line
                );
                respond(ctx, command, CreateInteractionResponseMessage::new().content(content)).await;
            }
            _ => {}
        }
    }
}
