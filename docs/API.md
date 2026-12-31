# API 文件 / API Reference

Base: `http://127.0.0.1:8921`（本機服務 / local service）

TDX 金鑰（選填）：在 TDX 縣市查詢時，於請求標頭帶 `X-TDX-Client-Id` 與
`X-TDX-Client-Secret`，或設定環境變數 `TDX_CLIENT_ID` / `TDX_CLIENT_SECRET`。
金鑰只用於向 TDX 換 token（記憶體快取），不儲存、不記錄。未帶金鑰時用 TDX
訪客模式（每 IP 每日 50 次，超限回 502 並附上游 429/401 訊息）。
`city=TaipeiOpen` 為臺北開放資料、`city=NewTaipeiOpen` 為新北開放資料，皆免金鑰（同型態 .gz，GIS/路線/即時/ETA/規劃共用）。`city=TaoyuanOpen` 為桃園開放資料免金鑰靜態串接（v1.2.0：路線清單、桃小巴 T 路線／免費巴士標示、已有線型；無站序/即時，回應含 `limitations_zh/en`）；桃園站序／站牌 GIS／即時 ETA 用 `city=Taoyuan`（TDX 金鑰，含 Shape 線型與 RouteFare `IsFreeBus`）。

Optional TDX key: send `X-TDX-Client-Id` and `X-TDX-Client-Secret` headers, or
set `TDX_CLIENT_ID` / `TDX_CLIENT_SECRET`. The key is only exchanged for a TDX
token (memory cache); never stored or logged. Without a key, TDX guest mode
applies (50 requests/day/IP; HTTP 502 with the upstream 429/401 message).
`city=TaipeiOpen` (Taipei) and `city=NewTaipeiOpen` (New Taipei) are keyless open data with the same .gz schema, sharing GIS/routes/realtime/ETA/planning. `city=TaoyuanOpen` is keyless static Taoyuan open data (v1.2.0: route list, Tao Xiao Ba T-route / free-bus badges, shapes present; no stop sequence or realtime, responses carry `limitations_zh/en`); Taoyuan stops, stop GIS and realtime ETAs use `city=Taoyuan` (TDX key, including Shape geometry and RouteFare `IsFreeBus`).

## Endpoints

| Method | Path | 說明 / Description |
|---|---|---|
| GET | `/` | 雙語 GIS 前端 / Bilingual GIS frontend |
| GET | `/api/health` | 健康檢查 / Health check |
| GET | `/manifest.webmanifest` | PWA manifest（雙語名稱／icons／standalone）/ PWA manifest |
| GET | `/sw.js` | Service worker（app shell 快取、API stale-while-revalidate、離線 fallback、push 顯示）/ Service worker |
| GET | `/offline.html` | 離線頁（雙語，cannot_judge）/ Offline page |
| GET | `/icon-192.png`, `/icon-512.png`, `/icon-maskable-512.png` | PWA icons（原創產生 PNG）/ PWA icons |
| GET | `/api/push/config` | Web Push 狀態：VAPID_PUBLIC_KEY 未設定回 enabled:false / status:cannot_judge / Web Push status |
| POST | `/api/push/subscribe` | 儲存 PushSubscription（記憶體、上限 1000、不外送、sent:false）/ Store subscription, sends nothing |
| POST | `/api/push/unsubscribe` | 移除訂閱 / Remove subscription |
| GET | `/api/cities` | 資料範圍清單（TaipeiOpen＋NewTaipeiOpen＋TaoyuanOpen＋22 縣市＋InterCity）/ Dataset list |
| GET | `/api/directory` | 22 縣市官方公車查詢目錄（免金鑰即時／免金鑰靜態／需 TDX 金鑰／官方網站）/ 22-county official directory |
| GET | `/api/sources` | 資料來源與實測紀錄 / Sources and verification notes |
| GET | `/api/summary?city=` | 筆數彙總（路線／站位／站名／站序／線型／桃小巴／免費巴士／即時車輛／ETA）/ Counts |
| GET | `/api/routes?city=&q=&limit=` | 路線清單與搜尋（含首末班、班距、票價、`is_free_bus`、`is_taoyuan_minibus`；`q=桃小巴`／`q=免費` 篩選）/ Routes |
| GET | `/api/stops?city=&q=&bbox=minLon,minLat,maxLon,maxLat&limit=` | 站牌（站位去重）/ Stops, deduplicated by station |
| GET | `/api/route?city=&route_id=` | 路線詳情：雙向站序、線型 `shape`（[lat,lon] 點列）、逐站 ETA、即時車輛 / Route detail |
| GET | `/api/realtime?city=&route_id=&limit=` | 即時公車位置 / Realtime bus positions |
| GET | `/api/nearby?city=&lat=&lon=&radius=` | 附近站牌＋各路線 ETA / Nearby stops with ETAs |
| GET | `/api/geocode?city=&q=` | 地址／地標定位（站牌名比對＋Nominatim）/ Geocoding |
| POST | `/api/plan` | 行程規劃（直達＋一次轉乘，估算）/ Trip planning |
| POST | `/api/tdx/check` | 驗證使用者 TDX 金鑰（換 token）/ Validate a TDX key |
| GET | `/api/export/stops.geojson?city=&limit=` | 站牌 GeoJSON 匯出 / Stops GeoJSON |
| GET | `/api/export/routes.csv?city=` | 路線 CSV 匯出 / Routes CSV |

## POST /api/plan

```json
{
  "city": "TaipeiOpen",
  "from": {"lat": 25.0338, "lon": 121.5645, "label": "Taipei 101"},
  "to": {"lat": 25.0143, "lon": 121.4637, "label": "Banqiao Station"},
  "depart": "18:30",
  "radius_m": 800
}
```

`depart` 為臺北時間 HH:MM，空字串＝現在。回傳 `nearby_from`、`nearby_to`
（鄰近站牌）、`direct` 與 `transfers` 方案（步行、候車與其來源
`eta|headway|default`、乘車、總時間、`depart_clock`、`arrive_clock`、
首末班警告），以及 `estimate_note` 估算方法說明。時間皆為估算。

`depart` is Taipei time HH:MM; empty means now. The response contains nearby
stops for both ends plus direct and one-transfer options with walking, waiting
(and its source), riding, total time, departure/arrival clocks and
first/last-bus warnings. All times are estimates.

## 資料新鮮度 / Freshness

靜態資料（站牌／路線）快取 6 小時；即時位置與 ETA 快取 30 秒。上游失敗時
保留舊資料並在回應 `error` 欄位標示；無快取且上游失敗回 HTTP 502。

Static data is cached for 6 hours; realtime positions and ETAs for 30 seconds.
On upstream failure, stale data is kept and flagged in `error`; with no cache,
HTTP 502 is returned.

## 日夜主題／六語／本機 AI（批次 B）/ Theme, six languages, local AI

- Primer+Linear 日間／夜間切換（hh-theme-v1，附加 CSS/JS，不改原操作；地圖圖磚/canvas/狀態色維持原色，深色非全頁）。
- 六語 UI（繁中/English/日本語/한국어/Français/Deutsch，`?lang=ja|ko|fr|de`）：部分翻譯，僅主要文案，未譯處維持繁中/英文並於 UI 標示。
- 本機 AI：摘要/分類/問答/異常偵測/報告草稿，Ollama qwen 優先、信心<0.80或複雜才升級雲端（機密永不升級、無雲端金鑰 cannot_judge、高風險人工確認、負載與 90°C 溫度降載/延後、啟停閘門）。詳見 [docs/AI.md](docs/AI.md)。
- 證據：`GET /api/evidence`，未記錄逐筆來源為 cannot_judge，不代表安全。PMTiles：`GET /api/pmtiles` 目前 cannot_judge（writer 已納入、collection 未接線，絕不回空檔）。
- 離線行為見上方離線小節；主題/六語/AI 卡為本機附加資源，AI 推論需本機 Ollama，雲端升級需操作者自備金鑰（mode 600，勿入 repo）。
- 截圖缺口：`docs/screenshot.png` 為改版前畫面（未含日夜切換與 AI 卡），待實機重拍，未偽造新圖。
