# 台灣公車資訊平台（taiwan-bus-info）

[繁體中文](#繁體中文) | [English](#english)

## 繁體中文

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-bus-info)](https://github.com/thorughbred78ai-svg/taiwan-bus-info/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/) [![Taiwan Open Data](https://img.shields.io/badge/Taiwan-Open%20Data-0d6e9f)](https://github.com/thorughbred78ai-svg/taiwan-bus-info)

![主畫面截圖 Screenshot](docs/screenshot.png)

**一行啟動 / Quick start：** `git clone https://github.com/thorughbred78ai-svg/taiwan-bus-info.git && cd taiwan-bus-info && cargo run --release`，然後開啟 <http://127.0.0.1:8921>。預編譯 binary（Linux x86_64）見 [Releases](https://github.com/thorughbred78ai-svg/taiwan-bus-info/releases)。

創作者：HHHuang。授權：MIT（見 LICENSE）。無 header logo、無內建金鑰、無個人資料。

> **非官方發布。** 行程時間為估算，非官方時刻表；即時位置與到站預估以 TDX／業者資料為準，查無即時資料時不假造。程式／AI 輸出須經專業判斷，不得作為行政處分之唯一依據。

Rust axum 單一服務（綁 `127.0.0.1:8921`、前端內嵌、mimalloc、systemd socket activation＋600 秒閒置退出），提供全台公車 GIS 圖台（站牌／路線／班次）、即時公車位置、到站預估、附近站牌，以及「出發地址＋時間 → 到達地址」快速搜尋合適班次、鄰近站牌與預估搭乘到達時間（直達＋一次轉乘）。

## 資料來源（2026-12-25 實測）

| 來源 | 上游 | 金鑰／登入 | 實測結果 | 本服務 API |
|---|---|---|---|---|
| 臺北市公車動態資訊開放資料（data.taipei） | `tcgbusfs.blob.core.windows.net/blobbus/GetStop.gz` 等五檔 | 免 | 200：站序 28,798 列／416 條路線／5,377 個站位；路線 791 列；即時車輛 1,449 輛（18:22）；到站預估 29,415 列。涵蓋臺北市核准路線（含延伸新北市路段），非新北市自有市區公車全集 | `city=TaipeiOpen`（預設） |
| 交通部 TDX 運輸資料流通服務 | `tdx.transportdata.tw/api/basic/v2/Bus/...` | 使用者自填 Client Id/Secret；訪客模式每 IP 每日 50 次 | 訪客模式實測取得臺北／新北／桃園／臺中／臺南／高雄／基隆／新竹／嘉義／宜蘭／花蓮／臺東／澎湖／金門／連江站牌，及臺北路線／即時位置／到站預估／班距；配額用盡後回 429/401（本平台如實顯示，不假造） | `city=Taipei`…`LienchiangCounty`、`InterCity`（公路客運） |
| OpenStreetMap Nominatim | `nominatim.openstreetmap.org` | 免 | 地標／站名可定位（如台北101、桃園車站）；門牌地址常查無結果（如桃園市桃園區縣府路1號回空） | `GET /api/geocode`（另含站牌名稱比對） |

TDX 金鑰處理：使用者在頁面自填（只保存在頁面記憶體），經本機服務以 OAuth client_credentials 換 token（token 只快取於記憶體），不儲存、不記錄、不傳往 TDX 以外任何地方；亦可改用環境變數 `TDX_CLIENT_ID`／`TDX_CLIENT_SECRET`。申請金鑰：<https://tdx.transportdata.tw/> 註冊會員後於會員中心取得。

靜態資料快取 6 小時、即時位置／到站預估快取 30 秒；上游失敗保留舊資料並標 `error`，不把失敗講成無公車。

## 功能

- **GIS 圖台**：國土測繪中心底圖＋OSM 疊加；視野內站牌、路線線形與站序、即時公車位置（可每 30 秒自動更新）；點地圖查附近站牌與各路線到站預估。
- **路線／班次**：路線搜尋、起訖站、業者、首末班（去／返程）、尖離峰班距、票價、逐站到站預估、該路線即時車輛數。
- **行程規劃**：輸入出發／到達地址、地標或站牌名（或地圖點選）＋出發時間＋鄰近半徑，快速搜尋直達與一次轉乘方案：鄰近站牌與步行距離、候車（即時預估或班距估算）、乘車站數與時間、預估到達時刻；首末班外會警告。
- **全台範圍**：預設免金鑰臺北開放資料；填 TDX 金鑰後可切換 22 縣市市區公車與公路客運。
- **匯出**：站牌 GeoJSON、路線 CSV。雙語介面（繁體中文／English）。

## 行程估算方法（誠實標示）

步行 80 m/min × 1.2 路徑係數；候車：出發時間接近現在時用即時到站預估，否則用平均班距／2（無班距資料時預設 8 分並標示）；乘車：站序直線距離 × 1.25 ÷ 18 km/h ＋每站停靠 0.3 分。皆為估算，實際以業者／TDX 即時資訊為準。

## 限制

- 免金鑰預設僅臺北核准路線；其他縣市需 TDX 金鑰（訪客模式配額極低，僅供試看）。
- 門牌地址定位受 OpenStreetMap 資料完整度限制；查無時請用地標、站牌名或地圖點選。
- TDX 路線資料未含班距時，候車以預設值估算並標示來源。
- 本平台為本機服務（127.0.0.1），未含帳號與雲端同步。

## 開發

```bash
cargo test            # 8 個單元測試（解析、規劃、班距、座標）
cargo build --release # binary 約 1.8 MB
PORT=8921 IDLE_TIMEOUT_SECS=0 ./target/release/taiwan-bus-info
# systemd socket activation 範例見 systemd/
```

文件：[docs/API.md](docs/API.md)、[SKILL.md](SKILL.md)、[mcp/README.md](mcp/README.md)、[examples/](examples/)。

---

## English

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-bus-info)](https://github.com/thorughbred78ai-svg/taiwan-bus-info/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![Screenshot](docs/screenshot.png)

**Quick start:** `git clone https://github.com/thorughbred78ai-svg/taiwan-bus-info.git && cd taiwan-bus-info && cargo run --release`, then open <http://127.0.0.1:8921>. A prebuilt Linux x86_64 binary is on [Releases](https://github.com/thorughbred78ai-svg/taiwan-bus-info/releases).

Creator: HHHuang. License: MIT. No header logo, no bundled keys, no personal data.

> **Unofficial.** Trip times are estimates, not an official timetable. Realtime positions and arrival estimates follow TDX/operator data; nothing is fabricated when live data is unavailable.

A single Rust axum service (binds `127.0.0.1:8921`, embedded frontend, mimalloc, systemd socket activation with 600-second idle exit) providing a Taiwan-wide bus GIS map (stops, routes, headways), realtime bus positions, arrival estimates, nearby stops, and address-to-address trip planning with a departure time: suitable buses, nearby boarding/alighting stops, and estimated arrival time (direct plus one transfer).

## Data sources (verified 2026-12-25)

| Source | Upstream | Key | Verified result | API |
|---|---|---|---|---|
| Taipei City bus open data (data.taipei) | `tcgbusfs.blob.core.windows.net/blobbus/GetStop.gz` and siblings | None | HTTP 200: 28,798 stop-on-route rows, 416 routes, 5,377 stations; 791 route rows; 1,449 realtime buses; 29,415 ETA rows. Taipei-licensed routes including extensions into New Taipei; not the full New Taipei city network | `city=TaipeiOpen` (default) |
| MOTC TDX transport data service | `tdx.transportdata.tw/api/basic/v2/Bus/...` | User-supplied Client Id/Secret; guest mode 50 requests/day/IP | Guest mode returned stops for Taipei, New Taipei, Taoyuan, Taichung, Tainan, Kaohsiung, Keelung, Hsinchu, Chiayi, Yilan, Hualien, Taitung, Penghu, Kinmen and Lienchiang, plus Taipei routes, realtime positions, arrival estimates and headways; HTTP 429/401 after the quota, shown honestly | `city=Taipei` ... `LienchiangCounty`, `InterCity` |
| OpenStreetMap Nominatim | `nominatim.openstreetmap.org` | None | Landmarks and station names resolve; many house-number addresses return no result | `GET /api/geocode` (plus stop-name matching) |

TDX key handling: the user types the key into the page (page memory only); the local service exchanges it for an OAuth token (cached in memory only). It is never stored, logged, or sent anywhere except TDX. Environment variables `TDX_CLIENT_ID` / `TDX_CLIENT_SECRET` are also supported. Register at <https://tdx.transportdata.tw/> to get a key.

Static data is cached for 6 hours; realtime positions and ETAs for 30 seconds. Upstream failures keep stale data and surface an `error` field instead of pretending there are no buses.

## Features

- **GIS map**: NLSC basemap with an OSM overlay; stops in view, route geometry and stop sequence, realtime bus positions (optional 30-second auto-refresh); click the map for nearby stops with per-route arrival estimates.
- **Routes and headways**: route search, terminals, operator, first/last bus (both directions), peak/off-peak headway, fare, per-stop arrival estimates, live bus count per route.
- **Trip planner**: origin/destination address, landmark or stop name (or map clicks) plus departure time and nearby-stop radius; direct and one-transfer options with walking distance, wait (live ETA or headway estimate), stops passed, ride time and estimated arrival clock; warnings outside first/last bus hours.
- **Nationwide**: no-key Taipei open data by default; with a TDX key, all 22 cities/counties plus intercity highway buses.
- **Export**: stops GeoJSON and routes CSV. Bilingual UI (Traditional Chinese / English).

## Estimation method (labelled honestly)

Walking at 80 m/min with a 1.2 path factor; waiting from the live arrival estimate when departing around now, otherwise half the average headway (8-minute default, labelled, when headway data is missing); riding from stop-sequence distance x1.25 at 18 km/h plus 0.3 minutes dwell per stop. Estimates only; operator/TDX realtime data prevails.

## Limitations

- The no-key default covers Taipei-licensed routes only; other cities need a TDX key (guest quota is tiny, for preview only).
- House-number geocoding depends on OpenStreetMap coverage; use a landmark, a stop name, or a map click when it fails.
- When TDX route data has no headway, waiting time uses a labelled default.
- Local service only (127.0.0.1); no accounts or cloud sync.

## Development

```bash
cargo test            # 8 unit tests (parsing, planning, headway, geo)
cargo build --release # ~1.8 MB binary
PORT=8921 IDLE_TIMEOUT_SECS=0 ./target/release/taiwan-bus-info
# systemd socket activation units are in systemd/
```

Docs: [docs/API.md](docs/API.md), [SKILL.md](SKILL.md), [mcp/README.md](mcp/README.md), [examples/](examples/).

## 資料涵蓋範圍 / Data coverage

- 免金鑰預設僅臺北即時資料（416 路線、5,377 站位、即時車輛）。
- 全台各縣市路線/站牌/即時位置需 TDX 金鑰（使用者自填、不儲存）；訪客配額用盡時誠實顯示錯誤。
- Keyless default covers Taipei only. Nationwide coverage requires a user-supplied TDX key (never stored).
