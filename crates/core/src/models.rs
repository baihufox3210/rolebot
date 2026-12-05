//! Domain types. Discord ids are kept as `u64` here; front-ends decide how to
//! serialise them (the web API sends them as strings for JavaScript's sake).

#[derive(Clone, Debug)]
pub struct Panel {
    pub id: i64,
    pub guild_id: u64,
    pub channel_id: u64,
    pub message_id: u64,
    pub title: String,
    pub description: String,
    pub color: Option<u32>,
    pub created_by: u64,
    pub created_at: String,
    pub entries: Vec<PanelEntry>,
}

#[derive(Clone, Debug)]
pub struct PanelEntry {
    /// Text form sent to Discord: "🎮" or "<:name:id>".
    pub emoji: String,
    /// Normalised key used to match incoming reactions.
    pub emoji_key: String,
    pub role_id: u64,
    /// Text on the button beside the emoji; empty means emoji only.
    pub label: String,
}

/// One emoji → role mapping as typed in the dashboard.
#[derive(Clone, Debug)]
pub struct NewEntry {
    pub emoji: String,
    pub role_id: u64,
    pub label: String,
}

/// Input for creating a panel, before anything has been sent to Discord.
#[derive(Clone, Debug)]
pub struct NewPanel {
    pub guild_id: u64,
    pub channel_id: u64,
    pub title: String,
    pub description: String,
    pub color: Option<u32>,
    pub created_by: u64,
    pub entries: Vec<NewEntry>,
}

/// Two members who are permanently married to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedCouple {
    pub a: u64,
    pub b: u64,
    /// Whether other members may draw this couple's members as their partner.
    pub draw: bool,
}
