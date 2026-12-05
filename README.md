# Rolebot

一個 Rust 寫的 Discord 機器人，加上用 Discord 帳號登入的 Web 控制台。

- **反應身分組**：機器人在指定頻道發一則訊息，成員按下表情就會得到對應的身分組，取消反應就會移除。
- **酒單與點單**：`/酒單` 顯示今日酒單；`/點單` 點一杯酒（不指定就由酒保推薦）。
- **小遊戲**：`/骰子`（可指定面數）、`/擲硬幣`、`/猜拳`。
- **老婆系統**：`/今日老婆`（每天一次）、`/強娶`（每天一次）、`/我的老婆`。結果會附上頭像卡片，文字在訊息內。
- **控制台**：用 Discord 登入，列出你有「管理伺服器」或「管理員」權限的伺服器；可以邀請機器人、選頻道、設定表情與身分組的對應，並即時預覽訊息。

機器人和控制台在同一個程序裡執行，共用同一個 SQLite 資料庫。

## 設定 Discord 應用程式

1. 到 <https://discord.com/developers/applications> 建立應用程式。
2. **Bot** 分頁：按 Reset Token 取得 token，填到 `DISCORD_TOKEN`。不需要開啟任何 Privileged Gateway Intents。
3. **OAuth2** 分頁：
   - 複製 Client ID 與 Client Secret，填到 `DISCORD_CLIENT_ID`、`DISCORD_CLIENT_SECRET`。
   - 在 Redirects 加上 `PUBLIC_URL` 後面接 `/auth/callback`，例如 `http://localhost:7200/auth/callback`。

## 執行

```sh
cp .env.example .env
cargo run --release
```

打開 `http://localhost:7200`，用 Discord 登入。

斜線指令使用 `applications.commands` 權限，**已經邀請過機器人的伺服器要從控制台重新邀請一次**，指令才會出現。全域指令第一次註冊可能需要約一小時才會顯示。

請使用最新的穩定版 Rust（`rustup update`）。資料表會在啟動時自動建立（`crates/core/migrations`）。

正式上線時把 `PUBLIC_URL` 設成 `https://` 網址，cookie 就會自動加上 `Secure`。

卡片是頭像圖片，不需要字體。固定夫妻寫在 `fixed_marriages.json`（格式見 `fixed_marriages.example.json`，ID 要用字串）。這個檔案不進 git，部署到伺服器的 repo 目錄後，`docker-compose.yml` 會以唯讀方式掛到容器的 `/config/fixed_marriages.json`。每一對的 `draw` 決定其他人能不能抽到他們；雙方本人不能再抽或被強娶。表情使用伺服器上名為 `ui_hearts`、`ui_chat` 的自訂表情，找不到時改用 💌、💬。

## Docker 部署

容器名稱為 `baihu-discord-bot`，對外使用 port `7200`（容器內也是 `7200`）。

```sh
cp .env.example .env      # 填入 Discord 設定，PUBLIC_URL 改成實際對外網址
docker compose up -d --build
docker compose logs -f baihu-discord-bot
```

- SQLite 資料庫存在主機的 `./data/rolebot.db`（掛載到容器的 `/data`），重建容器不會遺失資料。
- 更新程式後重新執行 `docker compose up -d --build`。
- 停止：`docker compose down`（資料夾 `./data` 會保留）。

## 身分組順序（最常見的問題）

Discord 規定機器人只能發放**排在它自己最高身分組下面**的身分組。如果控制台裡某個身分組是灰色的，請到「伺服器設定 → 身分組」把機器人的身分組拖到上面。

控制台也不允許你發放排在**你自己**最高身分組之上的身分組（伺服器擁有者與管理員除外），避免有人透過面板拿到比自己還高的權限。

## 架構

```
crates/
├── core/   共用領域層：設定、資料庫、模型、repository、service
├── bot/    Gateway 機器人：Dispatcher 把事件分派給各個 Feature
├── web/    axum 控制台：OAuth 登入、JSON API、內嵌的前端
└── app/    執行檔：組裝依賴，同時啟動 bot 與 web
```

依賴方向只有一個：`app → bot / web → core`。bot 和 web 互不相依，兩邊都透過 core 的 repository 與 service 存取資料。

| 位置 | 內容 |
| --- | --- |
| `core/src/services/reaction_roles.rs` | 建立面板：發訊息、加反應、存檔；任何一步失敗都會把訊息刪掉 |
| `core/src/repo/reaction_roles.rs` | SQL 查詢；`find_role` 是成員按反應時的熱路徑 |
| `core/src/emoji.rs` | 把 Unicode 表情與自訂表情統一成同一種比對鍵 |
| `bot/src/feature.rs` | `Feature` trait，每個功能只覆寫自己需要的事件 |
| `bot/src/features/reaction_roles.rs` | 按反應給身分組、取消反應移除、訊息被刪就清掉紀錄 |
| `web/src/auth/` | OAuth2 流程、session、`CurrentUser` extractor 與伺服器權限檢查 |
| `web/src/discord.rs` | 用 bot token 讀頻道、身分組、表情 |
| `web/src/routes/` | 每個資源一個模組 |
| `web/static/` | 無建置步驟的前端（HTML/CSS/JS），編譯時嵌入執行檔 |

### API

| 方法 | 路徑 | 說明 |
| --- | --- | --- |
| GET | `/auth/login` | 導向 Discord 授權 |
| GET | `/auth/callback` | OAuth 回呼 |
| POST | `/auth/logout` | 登出 |
| GET | `/api/me` | 目前使用者 |
| GET | `/api/guilds` | 可管理的伺服器與機器人是否已加入（`?refresh=true` 強制向 Discord 重抓） |
| GET | `/api/guilds/{id}` | 頻道、可發放的身分組、自訂表情 |
| GET | `/api/guilds/{id}/panels` | 已發送的面板 |
| POST | `/api/guilds/{id}/panels` | 建立面板 |
| DELETE | `/api/guilds/{id}/panels/{panel_id}` | 刪除面板與 Discord 上的訊息 |

所有 `/api/guilds/{id}` 底下的路由都會先檢查你對該伺服器的權限，並在伺服器端驗證頻道與身分組確實屬於該伺服器。

## 新增一個功能

以「歡迎訊息」為例：

1. **core**：在 `migrations/` 加一個新的 SQL 檔，在 `repo/` 加 `WelcomeRepo`，需要的話在 `services/` 加 service。
2. **bot**：在 `features/welcome.rs` 實作 `Feature`，覆寫 `intents()` 與需要的事件（若需要新的事件，在 `Feature` 加一個預設空實作的方法，並在 `Dispatcher` 轉發），然後在 `bot/src/lib.rs` 的 `features()` 註冊。
3. **web**：在 `routes/` 加一個模組並掛到 `routes::router`，前端加一個區塊呼叫它。

之後如果要加斜線指令，可以直接在 bot 端呼叫同一個 `ReactionRoleService`，不用重寫邏輯。

## 已知限制

- Session 存在記憶體裡，重啟後要重新登入。要保留的話可以換成 `tower-sessions-sqlx-store`。
- 面板建立後目前只能刪除重建，還不能編輯。
- 只支援單一 shard，對一般規模的機器人（2,500 個伺服器以下）足夠。

## 測試

```sh
cargo test
cargo clippy --all-targets
```
