# Web Push / VAPID setup

## Current state (honest limits)

This app ships the **subscription framework only**:

- `GET /api/push/config` reports `enabled:false` / `status:cannot_judge`
  until `VAPID_PUBLIC_KEY` is set, and `sender:"not_implemented"` either way.
- `POST /api/push/subscribe` / `unsubscribe` store browser subscriptions
  (storage location and file mode: see this app's README) and send nothing.
- No push notification is delivered today. Delivery needs a separately
  deployed **sender** implementing RFC 8291 (payload encryption) and
  RFC 8292 (VAPID JWT signing) holding the private key, plus an
  **HTTPS origin** (browsers only allow Push on HTTPS or `localhost`;
  this service binds `127.0.0.1:8921` by default).

## 1. Generate keys (operator, once)

```sh
python3 scripts/generate-vapid-keys.py --subject mailto:you@example.com
```

This writes, **outside the repo** (default `~/.config/taiwan-open/vapid/`):

| File | Mode | Contents |
|---|---|---|
| `taiwan-bus-info.private.pem` | 600 | VAPID private key. Sender host only. Never commit it, never paste it into chat/issues. Back it up in your password manager. |
| `taiwan-bus-info.env` | 600 | `VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY_FILE` (path only), `VAPID_SUBJECT` |

The script refuses to overwrite existing keys: rotating the key pair
invalidates every existing browser subscription. One key pair may be
shared by several of these apps, or generate one per app; either is
valid VAPID, per-app keys limit blast radius if one leaks.

## 2. Give the app the public key

The app reads only `VAPID_PUBLIC_KEY`. With the bundled systemd user unit:

```sh
mkdir -p ~/.config/systemd/user/taiwan-bus-info.service.d
cat > ~/.config/systemd/user/taiwan-bus-info.service.d/vapid.conf <<'EOF'
[Service]
EnvironmentFile=%h/.config/taiwan-open/vapid/taiwan-bus-info.env
EOF
systemctl --user daemon-reload
systemctl --user restart taiwan-bus-info.service   # or let socket activation restart it
curl -s http://127.0.0.1:8921/api/push/config
```

Expect `"enabled":true` with your public key — and still
`"sender":"not_implemented"`. Browsers on `localhost`/HTTPS can now
subscribe; nothing is sent yet.

## 3. Sender (not yet implemented)

A future sender must: read the stored subscriptions, build a VAPID JWT
(`aud` = push service origin, `exp` <= 24h, `sub` = `VAPID_SUBJECT`)
signed ES256 with the private key, encrypt the payload per RFC 8291
with each subscription's `p256dh`/`auth`, POST to the subscription
endpoint, and drop subscriptions returning 404/410. Until that exists
and is tested end to end, treat push as **cannot_judge**, not working.

---

# Web Push / VAPID 設定（繁體中文）

## 現況（誠實限制）

本套目前只有**訂閱框架**：未設定 `VAPID_PUBLIC_KEY` 時
`GET /api/push/config` 回 `enabled:false`／`status:cannot_judge`，
設定後仍為 `sender:"not_implemented"`；訂閱僅儲存（位置與權限見本套 README）、
**不外送任何推播**。實際發送需另行部署持有私鑰的寄送端
（RFC 8291 加密＋RFC 8292 VAPID JWT），且瀏覽器只允許
HTTPS 或 `localhost` 來源訂閱（本服務預設綁 `127.0.0.1:8921`）。

## 1. 產生金鑰（操作者執行一次）

```sh
python3 scripts/generate-vapid-keys.py --subject mailto:you@example.com
```

寫入 repo 外的 `~/.config/taiwan-open/vapid/`：`taiwan-bus-info.private.pem`
（600，私鑰只放寄送端、勿入 repo／聊天、請備份至密碼管理器）與
`taiwan-bus-info.env`（600，含公鑰、私鑰路徑、`VAPID_SUBJECT`）。
腳本拒絕覆寫既有金鑰——換鑰會使既有訂閱全部失效。
多套可共用一組或各套一組；各套一組外洩影響較小。

## 2. 把公鑰給服務

本套只讀 `VAPID_PUBLIC_KEY`。systemd user unit 用 drop-in
`EnvironmentFile` 指向上述 env（指令見英文版），重啟後
`curl http://127.0.0.1:8921/api/push/config` 應回
`"enabled":true`，但 `sender` 仍為 `not_implemented`：
可訂閱、尚未發送。

## 3. 寄送端（尚未實作）

未來寄送端需讀取已儲存訂閱，依 RFC 8292 簽 VAPID JWT
（`aud`／`exp`／`sub`）、依 RFC 8291 以訂閱的 `p256dh`/`auth`
加密、POST 至訂閱 endpoint，並清除回 404/410 的訂閱。
在端到端實測完成前，推播狀態一律視為 **cannot_judge**。
