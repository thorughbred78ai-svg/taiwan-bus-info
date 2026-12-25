# Telegram Bot 範例 / Telegram Bot Example

[繁體中文](#繁體中文) | [English](#english)

## 繁體中文

以 Python 標準函式庫（零相依套件）寫成的 Telegram Bot 範例：查詢本機
taiwan-bus-info API（預設 `http://127.0.0.1:8921`）回答公車指令，並支援
「訂閱某路線在某站、預估 N 分鐘內到站時推播」。這是範例程式，不是官方
服務；行程與到站時間皆為估算，以業者／TDX 即時資訊為準。

### 安全原則（先讀）

- **Token 只放環境變數** `TELEGRAM_BOT_TOKEN`，不寫進程式、不進 repo、
  不印在 log。`.env` 已被根目錄 `.gitignore` 排除；若用檔案保存，請放在
  repo 外並設權限 `600`。
- **Chat id 白名單** `TELEGRAM_ALLOWED_CHAT_IDS`：不在名單內的 chat 只能
  用 `/start`、`/chatid` 看自己的 id，查詢與訂閱一律拒絕；白名單移除後
  既有訂閱也不再推播。
- 選填的 TDX 金鑰（`TDX_CLIENT_ID`／`TDX_CLIENT_SECRET`）只以標頭傳給
  本機 API，不傳給 Telegram、不儲存。
- Bot 只連本機 API 與 `api.telegram.org`；本機服務維持綁 `127.0.0.1`，
  不要為了 Bot 把 8921 對外開放。

### 快速開始

1. 先啟動本平台：`cargo run --release`（或既有 systemd socket activation），
   確認 `curl -s http://127.0.0.1:8921/api/health` 有回應。
2. 向 Telegram 的 @BotFather 建立 Bot 取得 token（不要貼進任何檔案或聊天）。
3. 設定環境變數後啟動（long polling，不需公開網址／webhook）：

```bash
export TELEGRAM_BOT_TOKEN='（由你的密鑰管理方式注入，勿寫入 repo）'
export TELEGRAM_ALLOWED_CHAT_IDS='123456789'   # 先用 /chatid 查自己的 id
python3 telegram/bot.py
```

不知道自己的 chat id 時，先只設 token 啟動，對 Bot 傳 `/chatid`，
把回覆的 id 填入白名單後重啟即可。

### 環境變數

| 變數 | 必填 | 說明 |
|---|---|---|
| `TELEGRAM_BOT_TOKEN` | 是（mock/dry-run 除外） | BotFather 給的 token，只經環境變數注入 |
| `TELEGRAM_ALLOWED_CHAT_IDS` | 強烈建議 | 逗號分隔的 chat id 白名單；空值＝只回 `/start`、`/chatid` |
| `BUS_API_BASE` | 否 | 本機 API 位址，預設 `http://127.0.0.1:8921` |
| `BUS_DEFAULT_CITY` | 否 | 預設縣市，預設 `TaipeiOpen`（臺北免金鑰） |
| `TDX_CLIENT_ID`／`TDX_CLIENT_SECRET` | 否 | 查 TDX 縣市時轉傳給本機 API 的自填金鑰 |
| `TELEGRAM_SUBSCRIPTIONS_FILE` | 否 | 訂閱儲存路徑，預設 `telegram/subscriptions.json`（已 gitignore） |
| `TELEGRAM_SUBSCRIPTION_INTERVAL_SECS` | 否 | 訂閱檢查間隔秒數，預設 60（最小 15） |
| `TELEGRAM_DRY_RUN` | 否 | 設 `1` 時推播/回覆只印出不送出（polling 仍需 token） |

範本見 [`.env.example`](.env.example)（只有佔位字串，沒有真實金鑰）。

### 指令

| 指令 | 說明 | 範例 |
|---|---|---|
| `/help` | 指令說明 | `/help` |
| `/chatid` | 顯示自己的 chat id（白名單外可用） | `/chatid` |
| `/health` | 本機服務狀態 | `/health` |
| `/summary [city]` | 路線／站位／即時車輛筆數 | `/summary NewTaipeiOpen` |
| `/routes <關鍵字>` | 搜尋路線、首末班、班距 | `/routes 307` |
| `/route <路線>` | 路線詳情、即時車輛數、最近到站 | `/route 307` |
| `/eta <路線> [站名]` | 到站預估（可只看含站名的站） | `/eta 307 台北車站` |
| `/nearby <lat> <lon> [半徑m]` | 附近站牌與各路線 ETA | `/nearby 25.0338 121.5645 800` |
| `/plan <出發> > <到達> [HH:MM]` | 行程規劃（直達＋一次轉乘，估算） | `/plan 台北101 > 板橋車站 18:30` |
| `/directory [關鍵字]` | 22 縣市官方查詢目錄 | `/directory 桃園` |
| `/subscribe <路線> <站名> [門檻分鐘]` | 訂閱到站推播（預設 5 分） | `/subscribe 307 台北車站 5` |
| `/subscriptions` | 列出我的訂閱 | `/subscriptions` |
| `/unsubscribe <id\|all>` | 取消訂閱 | `/unsubscribe 1` |

縣市切換：在任一查詢指令加 `city=NewTaipeiOpen` 查新北（免金鑰），例如
`/eta city=NewTaipeiOpen 307 台北車站`；其他縣市（如 `city=Taoyuan`）
需先設定 TDX 金鑰環境變數，否則本機 API 會回訪客配額錯誤，Bot 如實顯示。

### 訂閱推播如何運作

- `/subscribe` 先以本機 API 驗證路線與站名存在才建立訂閱，存入
  `subscriptions.json`（含 chat id，請勿提交進 repo）。
- Polling 模式下背景執行緒每 `TELEGRAM_SUBSCRIPTION_INTERVAL_SECS` 秒
  檢查一次：最接近的到站預估 ≤ 門檻時推播一次，之後不重複轟炸；
  ETA 回到門檻外或消失後重新武裝，下一班接近時再推播。
- 也可用排程代替常駐：`python3 telegram/bot.py --push-once` 檢查一次、
  送出到期推播後結束，適合 cron／systemd timer。上游失敗時該輪跳過，
  不假造到站資訊。

### Mock／Dry-run 測試（免 token、免網路）

```bash
python3 telegram/bot.py --mock                 # 內建假資料跑完整指令與推播去重
python3 telegram/test_bot.py                   # 單元測試（白名單、指令、訂閱）
python3 telegram/bot.py --dry-run "/routes 307"  # 查本機 API，只印回覆不送出
```

### systemd 範例（選用）

把 token 放在 repo 外的環境檔（權限 `600`），不要寫進 unit 檔或 repo：

```ini
[Unit]
Description=taiwan-bus-info telegram bot example
After=network-online.target

[Service]
WorkingDirectory=/path/to/taiwan-bus-info
EnvironmentFile=/path/outside/repo/telegram.env
ExecStart=/usr/bin/python3 telegram/bot.py
Restart=on-failure

[Install]
WantedBy=default.target
```

---

## English

A Telegram bot example written with the Python standard library only (no
dependencies). It queries the local taiwan-bus-info API (default
`http://127.0.0.1:8921`), answers bus commands, and supports ETA
subscriptions: "push me when route X is due at stop Y within N minutes."
This is example code, not an official service; trip and arrival times are
estimates and operator/TDX realtime data prevails.

### Security first

- **Token via environment only** (`TELEGRAM_BOT_TOKEN`): never hard-coded,
  committed, or logged. `.env` is gitignored at the repo root; if you keep
  secrets in a file, store it outside the repo with mode `600`.
- **Chat-id allowlist** (`TELEGRAM_ALLOWED_CHAT_IDS`): chats not on the list
  can only use `/start` and `/chatid` (which reveal their own id); queries
  and subscriptions are refused, and removing a chat also stops its pushes.
- Optional TDX credentials (`TDX_CLIENT_ID` / `TDX_CLIENT_SECRET`) are
  forwarded as headers to the local API only — never to Telegram, never
  stored.
- The bot talks only to the local API and `api.telegram.org`. Keep the
  service bound to `127.0.0.1`; do not expose port 8921 for the bot.

### Quick start

1. Start the platform (`cargo run --release`, or the existing systemd socket
   activation) and check `curl -s http://127.0.0.1:8921/api/health`.
2. Create a bot with @BotFather and get its token (never paste it into a
   file or chat).
3. Export the environment and run (long polling; no public URL/webhook):

```bash
export TELEGRAM_BOT_TOKEN='(inject from your secret store; never commit)'
export TELEGRAM_ALLOWED_CHAT_IDS='123456789'   # find yours via /chatid
python3 telegram/bot.py
```

If you do not know your chat id yet, start with only the token set, send
`/chatid` to the bot, then add the returned id to the allowlist and restart.

### Environment variables

| Variable | Required | Description |
|---|---|---|
| `TELEGRAM_BOT_TOKEN` | Yes (except mock/dry-run) | BotFather token, environment only |
| `TELEGRAM_ALLOWED_CHAT_IDS` | Strongly recommended | Comma-separated allowlist; empty = only `/start`, `/chatid` answer |
| `BUS_API_BASE` | No | Local API base, default `http://127.0.0.1:8921` |
| `BUS_DEFAULT_CITY` | No | Default city, default `TaipeiOpen` (keyless Taipei) |
| `TDX_CLIENT_ID` / `TDX_CLIENT_SECRET` | No | Your TDX key, forwarded to the local API |
| `TELEGRAM_SUBSCRIPTIONS_FILE` | No | Subscription store, default `telegram/subscriptions.json` (gitignored) |
| `TELEGRAM_SUBSCRIPTION_INTERVAL_SECS` | No | Subscription check interval, default 60 (min 15) |
| `TELEGRAM_DRY_RUN` | No | `1` prints replies/pushes instead of sending (polling still needs a token) |

See [`.env.example`](.env.example) for a placeholder-only template.

### Commands

| Command | Description | Example |
|---|---|---|
| `/help` | Command help | `/help` |
| `/chatid` | Show your chat id (works off-allowlist) | `/chatid` |
| `/health` | Local service health | `/health` |
| `/summary [city]` | Route/station/live-bus counts | `/summary NewTaipeiOpen` |
| `/routes <keyword>` | Search routes, first/last bus, headway | `/routes 307` |
| `/route <route>` | Route detail, live buses, soonest ETAs | `/route 307` |
| `/eta <route> [stop]` | Arrival estimates, optionally filtered by stop | `/eta 307 台北車站` |
| `/nearby <lat> <lon> [radius_m]` | Nearby stops with per-route ETAs | `/nearby 25.0338 121.5645 800` |
| `/plan <from> > <to> [HH:MM]` | Trip plan (direct + one transfer, estimate) | `/plan 台北101 > 板橋車站 18:30` |
| `/directory [keyword]` | 22-county official directory | `/directory 桃園` |
| `/subscribe <route> <stop> [threshold_min]` | ETA push subscription (default 5) | `/subscribe 307 台北車站 5` |
| `/subscriptions` | List my subscriptions | `/subscriptions` |
| `/unsubscribe <id\|all>` | Cancel a subscription | `/unsubscribe 1` |

City switching: add `city=NewTaipeiOpen` to any query for keyless New
Taipei, e.g. `/eta city=NewTaipeiOpen 307 台北車站`. Other cities (e.g.
`city=Taoyuan`) need the TDX key environment variables; otherwise the local
API returns its guest-quota error and the bot shows it as-is.

### How subscription pushes work

- `/subscribe` verifies the route and stop against the local API before
  saving to `subscriptions.json` (contains chat ids — never commit it).
- In polling mode a background thread checks every
  `TELEGRAM_SUBSCRIPTION_INTERVAL_SECS` seconds: it pushes once when the
  soonest ETA is within the threshold, stays quiet while the bus approaches,
  and re-arms after the ETA moves beyond the threshold or disappears.
- Or run it from a schedule instead of a daemon:
  `python3 telegram/bot.py --push-once` checks once, sends due pushes, and
  exits (cron / systemd timer friendly). Upstream failures skip that round;
  no arrival is ever fabricated.

### Mock / dry-run tests (no token, no network)

```bash
python3 telegram/bot.py --mock                   # canned data: commands + push dedup
python3 telegram/test_bot.py                     # unit tests (allowlist, commands, subs)
python3 telegram/bot.py --dry-run "/routes 307"  # query local API, print, send nothing
```

### systemd example (optional)

Keep the token in an environment file outside the repo (mode `600`), never
in the unit file or the repo:

```ini
[Unit]
Description=taiwan-bus-info telegram bot example
After=network-online.target

[Service]
WorkingDirectory=/path/to/taiwan-bus-info
EnvironmentFile=/path/outside/repo/telegram.env
ExecStart=/usr/bin/python3 telegram/bot.py
Restart=on-failure

[Install]
WantedBy=default.target
```
