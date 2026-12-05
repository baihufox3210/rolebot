//! The marriage game. `/今日老婆` draws a partner once a day, `/強娶` takes one by force,
//! `/我的老婆` shows the current partner. Every interaction adds affection, and affection
//! sets the relationship level. Each result also carries the partner's avatar as a PNG card.
//! Draws pick from members who spoke in the last 30 days, so no privileged intent is needed.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rand::Rng;
use rolebot_core::models::FixedCouple;
use rolebot_core::repo::MarriageRepo;
use serenity::all::{
    Colour, CommandInteraction, CommandOptionType, Context, CreateAttachment, CreateCommand,
    CreateCommandOption, CreateEmbed, CreateInteractionResponseMessage, Emoji, GatewayIntents,
    GuildId, Http, Message, Ready, ResolvedValue, UserId,
};
use serenity::async_trait;

use crate::card;
use crate::feature::respond;
use crate::Feature;

/// Members who spoke within this many days can be drawn.
const ACTIVE_DAYS: i64 = 30;
/// Affection gained per interaction.
const GAIN: i64 = 1;
const CARD_COLOUR: u32 = 0xF48FB1;
const CARD_FILE: &str = "card.png";
const FAILED: &str = "發生錯誤，請稍後再試。";

/// (points needed, name). A member's level is the last threshold they reached.
const LEVELS: &[(i64, &str)] = &[
    (0, "NPC"),
    (2, "偶爾打字"),
    (6, "常常聊天"),
    (10, "聊得還行"),
    (20, "很熟"),
    (40, "摯友"),
];

pub struct Marriage {
    repo: MarriageRepo,
    http: reqwest::Client,
    /// Permanently married couples; they are written into every guild on ready.
    fixed: Vec<FixedCouple>,
}

impl Marriage {
    pub fn new(repo: MarriageRepo, fixed: Vec<FixedCouple>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap_or_default();
        Self { repo, http, fixed }
    }
}

/// What a command answers with.
enum Outcome {
    Card {
        embed: Box<CreateEmbed>,
        png: Option<Vec<u8>>,
    },
    Text(String),
}

fn text(s: &str) -> Outcome {
    Outcome::Text(s.to_owned())
}

/// Index into `LEVELS` for a point total.
fn level(points: i64) -> usize {
    LEVELS
        .iter()
        .rposition(|(min, _)| points >= *min)
        .unwrap_or(0)
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Days since the epoch in Taipei time, so "once a day" resets at local midnight.
fn today() -> i64 {
    (unix_now() + 8 * 3600).div_euclid(86_400)
}

/// Emoji shown in the relationship line. Custom emoji are used when this server has them.
struct Icons {
    hearts: String,
    chat: String,
}

impl Icons {
    fn from_list(list: &[Emoji]) -> Self {
        Self {
            hearts: lookup(list, "ui_hearts", "💌"),
            chat: lookup(list, "ui_chat", "💬"),
        }
    }
}

fn lookup(list: &[Emoji], name: &str, fallback: &str) -> String {
    list.iter()
        .find(|e| e.name == name && e.available)
        .map(|e| {
            let animated = if e.animated { "a" } else { "" };
            format!("<{animated}:{}:{}>", e.name, e.id)
        })
        .unwrap_or_else(|| fallback.to_owned())
}

/// `:ui_hearts: 目前關係：:ui_chat: 聊得還行（Lv.3） • 好感度 +1 → 13`,
/// with a level-up line when the level changed.
fn gain_line(icons: &Icons, before: i64, after: i64) -> String {
    let (before_lv, after_lv) = (level(before), level(after));
    let name = LEVELS[after_lv].1;
    let mut line = format!(
        "{} 目前關係：{} {name}（Lv.{after_lv}） • 好感度 +{} → {after}",
        icons.hearts,
        icons.chat,
        after - before
    );
    if after_lv > before_lv {
        line.push_str(&format!("\n🎉 關係升級！{} → {name}", LEVELS[before_lv].1));
    }
    line
}

/// Same line without a gain, for `/我的老婆`.
fn status_line(icons: &Icons, points: i64) -> String {
    let name = LEVELS[level(points)].1;
    format!(
        "{} 目前關係：{} {name}（Lv.{}） • 好感度 {points}",
        icons.hearts,
        icons.chat,
        level(points)
    )
}

/// The fixed partner of `id`, if `id` is in one of the couples.
fn fixed_partner(couples: &[FixedCouple], id: u64) -> Option<u64> {
    couples.iter().find_map(|c| {
        if c.a == id {
            Some(c.b)
        } else if c.b == id {
            Some(c.a)
        } else {
            None
        }
    })
}

/// Members of a couple that is not allowed into the draw. Nobody can draw them.
fn undrawable(couples: &[FixedCouple], id: u64) -> bool {
    couples
        .iter()
        .any(|c| !c.draw && (c.a == id || c.b == id))
}

/// Pick a random member from a non-empty pool. Sync, so no RNG handle is held across `.await`.
fn pick_one(pool: &[u64]) -> u64 {
    pool[rand::rng().random_range(0..pool.len())]
}

impl Marriage {
    /// This server's emoji, resolved to the text Discord expects in a message.
    async fn icons(&self, http: &Http, guild: u64) -> Icons {
        let list = GuildId::new(guild).emojis(http).await.unwrap_or_default();
        Icons::from_list(&list)
    }

    /// Display name and avatar bytes for a member. Either may be missing.
    async fn profile(&self, http: &Http, id: u64) -> (String, Option<Vec<u8>>) {
        let Ok(user) = http.get_user(UserId::new(id)).await else {
            return (format!("成員 {id}"), None);
        };
        let name = user.global_name.clone().unwrap_or_else(|| user.name.clone());
        let avatar = match self.http.get(format!("{}?size=256", user.face())).send().await {
            Ok(resp) => resp.bytes().await.ok().map(|b| b.to_vec()),
            Err(_) => None,
        };
        (name, avatar)
    }

    /// Build the reply for `target`: the text embed plus the avatar card.
    async fn card(&self, http: &Http, target: u64, title: &str, body: String, relation: String) -> Outcome {
        let (_, avatar) = self.profile(http, target).await;
        let png = match tokio::task::spawn_blocking(move || card::render(avatar.as_deref())).await {
            Ok(Ok(bytes)) => Some(bytes),
            Ok(Err(err)) => {
                tracing::warn!(%err, "failed to render marriage card");
                None
            }
            Err(err) => {
                tracing::warn!(%err, "card render task failed");
                None
            }
        };

        let mut embed = CreateEmbed::new()
            .title(title)
            .description(format!("{body}\n\n{relation}"))
            .colour(Colour::new(CARD_COLOUR));
        if png.is_some() {
            embed = embed.image(format!("attachment://{CARD_FILE}"));
        }
        Outcome::Card {
            embed: Box::new(embed),
            png,
        }
    }

    /// Draw today's partner from active members. One draw per member per day.
    async fn draw(&self, http: &Http, guild: u64, me: u64) -> Outcome {
        if fixed_partner(&self.fixed, me).is_some() {
            return self.status(http, guild, me).await;
        }
        let day = today();
        let Ok(active) = self.repo.active_members(guild, day - ACTIVE_DAYS).await else {
            return text(FAILED);
        };
        let pool: Vec<u64> = active
            .into_iter()
            .filter(|id| *id != me && !undrawable(&self.fixed, *id))
            .collect();
        if pool.is_empty() {
            return text("還沒有可以抽的成員，大家多聊聊天吧。");
        }
        match self.repo.claim(guild, me, day, "daily").await {
            Ok(true) => {}
            Ok(false) => {
                return match self.repo.spouse(guild, me).await {
                    Ok(Some(t)) => text(&format!("你今天已經抽過了，目前的老婆是 <@{t}>。")),
                    _ => text("你今天已經抽過了。"),
                };
            }
            Err(_) => return text(FAILED),
        }

        let target = pick_one(&pool);
        let Ok(before) = self.repo.affection(guild, me, target).await else {
            return text(FAILED);
        };
        let Ok(after) = self.repo.add_affection(guild, me, target, GAIN).await else {
            return text(FAILED);
        };
        if self
            .repo
            .set_spouse(guild, me, target, "daily", unix_now())
            .await
            .is_err()
        {
            return text(FAILED);
        }
        let icons = self.icons(http, guild).await;
        self.card(
            http,
            target,
            "今日老婆",
            format!("今天的老婆是：<@{target}>\n要好好對待她哦"),
            gain_line(&icons, before, after),
        )
        .await
    }

    /// Take `target` as your partner by force. Once a day, always succeeds.
    async fn force(&self, http: &Http, guild: u64, me: u64, target: u64, target_is_bot: bool) -> Outcome {
        if target == me {
            return text("不能強娶自己。");
        }
        if target_is_bot {
            return text("不能強娶機器人。");
        }
        if fixed_partner(&self.fixed, me).is_some() {
            return text("你已經有固定伴侶，不能強娶。");
        }
        if fixed_partner(&self.fixed, target).is_some() {
            return text("對方已經有固定伴侶，不能強娶。");
        }
        match self.repo.claim(guild, me, today(), "forced").await {
            Ok(true) => {}
            Ok(false) => return text("你今天已經強娶過了。"),
            Err(_) => return text(FAILED),
        }
        let Ok(before) = self.repo.affection(guild, me, target).await else {
            return text(FAILED);
        };
        let Ok(after) = self.repo.add_affection(guild, me, target, GAIN).await else {
            return text(FAILED);
        };
        if self
            .repo
            .set_spouse(guild, me, target, "forced", unix_now())
            .await
            .is_err()
        {
            return text(FAILED);
        }
        let icons = self.icons(http, guild).await;
        self.card(
            http,
            target,
            "強娶成功",
            format!("今天強娶了：<@{target}>\n就算是用搶的，也要好好對待她哦"),
            gain_line(&icons, before, after),
        )
        .await
    }

    /// Show your partner, how you feel about them, and how many members picked you.
    async fn status(&self, http: &Http, guild: u64, me: u64) -> Outcome {
        let spouse = match self.repo.spouse(guild, me).await {
            Ok(s) => s,
            Err(_) => return text(FAILED),
        };
        let admirers = self.repo.admirers(guild, me).await.unwrap_or(0);
        match spouse {
            None => text(&format!(
                "你還沒有老婆，用 `/今日老婆` 抽一個吧。\n💘 有 {admirers} 人把你當老婆。"
            )),
            Some(t) => {
                let points = self.repo.affection(guild, me, t).await.unwrap_or(0);
                let icons = self.icons(http, guild).await;
                self.card(
                    http,
                    t,
                    "我的老婆",
                    format!("你的老婆是：<@{t}>\n💘 有 {admirers} 人把你當老婆"),
                    status_line(&icons, points),
                )
                .await
            }
        }
    }
}

#[async_trait]
impl Feature for Marriage {
    fn name(&self) -> &'static str {
        "marriage"
    }

    fn intents(&self) -> GatewayIntents {
        GatewayIntents::GUILD_MESSAGES
    }

    fn commands(&self) -> Vec<CreateCommand> {
        vec![
            CreateCommand::new("今日老婆").description("抽今天的老婆（每天一次）"),
            CreateCommand::new("強娶")
                .description("強娶一位成員（每天一次）")
                .add_option(
                    CreateCommandOption::new(CommandOptionType::User, "對象", "要強娶的人")
                        .required(true),
                ),
            CreateCommand::new("我的老婆").description("看看你的老婆與好感度"),
        ]
    }

    async fn on_ready(&self, _ctx: &Context, ready: &Ready) {
        let now = unix_now();
        for guild in &ready.guilds {
            for couple in &self.fixed {
                for (me, partner) in [(couple.a, couple.b), (couple.b, couple.a)] {
                    if let Err(err) = self
                        .repo
                        .set_spouse(guild.id.get(), me, partner, "fixed", now)
                        .await
                    {
                        tracing::warn!(%err, "failed to write fixed marriage");
                    }
                }
            }
        }
        if !self.fixed.is_empty() {
            tracing::info!(couples = self.fixed.len(), "fixed marriages applied");
        }
    }

    async fn on_message(&self, _ctx: &Context, message: &Message) {
        if message.author.bot {
            return;
        }
        let Some(guild) = message.guild_id else {
            return;
        };
        if let Err(err) = self
            .repo
            .touch_member(guild.get(), message.author.id.get(), today())
            .await
        {
            tracing::warn!(%err, "failed to record member activity");
        }
    }

    async fn on_command(&self, ctx: &Context, command: &CommandInteraction) {
        let Some(guild) = command.guild_id.map(|g| g.get()) else {
            return;
        };
        let me = command.user.id.get();
        let outcome = match command.data.name.as_str() {
            "今日老婆" => self.draw(&ctx.http, guild, me).await,
            "強娶" => {
                let target = command.data.options().into_iter().find_map(|o| match o.value {
                    ResolvedValue::User(user, _) => Some((user.id.get(), user.bot)),
                    _ => None,
                });
                match target {
                    Some((id, is_bot)) => self.force(&ctx.http, guild, me, id, is_bot).await,
                    None => text("請選擇要強娶的對象。"),
                }
            }
            "我的老婆" => self.status(&ctx.http, guild, me).await,
            _ => return,
        };
        let message = match outcome {
            Outcome::Card { embed, png } => {
                let mut message = CreateInteractionResponseMessage::new().embed(*embed);
                if let Some(bytes) = png {
                    message = message.add_file(CreateAttachment::bytes(bytes, CARD_FILE));
                }
                message
            }
            Outcome::Text(t) => CreateInteractionResponseMessage::new().content(t),
        };
        respond(ctx, command, message).await;
    }
}

#[cfg(test)]
mod tests {
    use super::{fixed_partner, gain_line, level, status_line, undrawable, Icons};
    use rolebot_core::models::FixedCouple;

    fn icons() -> Icons {
        Icons {
            hearts: ":H:".into(),
            chat: ":C:".into(),
        }
    }

    #[test]
    fn levels_follow_thresholds() {
        assert_eq!(level(0), 0);
        assert_eq!(level(1), 0);
        assert_eq!(level(2), 1);
        assert_eq!(level(13), 3);
        assert_eq!(level(40), 5);
        assert_eq!(level(999), 5);
    }

    #[test]
    fn gain_line_matches_the_requested_format() {
        assert_eq!(
            gain_line(&icons(), 12, 13),
            ":H: 目前關係：:C: 聊得還行（Lv.3） • 好感度 +1 → 13"
        );
    }

    #[test]
    fn level_up_is_announced_only_on_change() {
        assert!(gain_line(&icons(), 1, 2).contains("關係升級"));
        assert!(!gain_line(&icons(), 2, 3).contains("關係升級"));
    }

    #[test]
    fn status_line_has_no_gain() {
        assert_eq!(
            status_line(&icons(), 13),
            ":H: 目前關係：:C: 聊得還行（Lv.3） • 好感度 13"
        );
    }

    #[test]
    fn fixed_partner_works_both_ways() {
        let couples = [FixedCouple { a: 1, b: 2, draw: false }, FixedCouple { a: 3, b: 4, draw: true }];
        assert_eq!(fixed_partner(&couples, 1), Some(2));
        assert_eq!(fixed_partner(&couples, 2), Some(1));
        assert_eq!(fixed_partner(&couples, 9), None);
    }

    #[test]
    fn only_members_of_non_drawable_couples_are_excluded_from_draws() {
        let couples = [FixedCouple { a: 1, b: 2, draw: false }, FixedCouple { a: 3, b: 4, draw: true }];
        assert!(undrawable(&couples, 1));
        assert!(undrawable(&couples, 2));
        assert!(!undrawable(&couples, 3));
        assert!(!undrawable(&couples, 9));
    }
}
