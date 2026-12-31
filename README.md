# Taiwan Bus Info — Routes, live buses and arrival estimates

> **Pain point:** Bus riders need arrivals, not timetables. This GIS platform shows stops, routes, realtime positions and trip planning.

[English](#english) | [繁體中文](#zh-tw)

**One-line install:** `git clone https://github.com/thorughbred78ai-svg/taiwan-bus-info && cd taiwan-bus-info && cargo run --release → http://127.0.0.1:8921`

![screenshot](docs/screenshot.png)

**Ecosystem:** [Taiwan GIS AI](https://github.com/thorughbred78ai-svg/taiwan-gis-ai) · [Gov Data MCP](https://github.com/thorughbred78ai-svg/taiwan-gov-data-mcp) · [Showcase](https://thorughbred78ai-svg.github.io/)

---

<a id="zh-tw"></a>

# 台灣公車資訊平台（taiwan-bus-info）

[繁體中文](#繁體中文) | [English](#english)

## 繁體中文

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-bus-info)](https://github.com/thorughbred78ai-svg/taiwan-bus-info/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/) [![Taiwan Open Data](https://img.shields.io/badge/Taiwan-Open%20Data-0d6e9f)](https://github.com/thorughbred78ai-svg/taiwan-bus-info)

![主畫面截圖 Screenshot](docs/screenshot.png)

**一行啟動 / Quick start：** `git clone https://github.com/thorughbred78ai-svg/taiwan-bus-info.git && cd taiwan-bus-info && cargo run --release`，然後開啟 <http://127.0.0.1:8921>。預編譯 binary（Linux x86_64）見 [Releases](https://github.com/thorughbred78ai-svg/taiwan-bus-info/releases)。

創作者：HHHuang。授權：MIT（見 LICENSE）。無 header logo、無內建金鑰、無個人資料。

> **非官方發布。** 行程時間為估算，非官方時刻表；即時位置與到站預估以 TDX／業者資料為準，查無即時資料時不假造。程式／AI 輸出須經專業判斷，不得作為行政處分之唯一依據。

Rust axum 單一服務（綁 `127.0.0.1:8921`、前端內嵌、mimalloc、systemd socket activation＋600 秒閒置退出），提供全台公車 GIS 圖台（站牌／路線／班次）、即時公車位置、到站預估、附近站牌，以及「出發地址＋時間 → 到達地址」快速搜尋合適班次、鄰近站牌與預估搭乘到達時間（直達＋一次轉乘）。免金鑰即時串接臺北與新北（v1.1.0 新增新北）；v1.2.0 新增桃園免金鑰靜態串接（`city=TaoyuanOpen`：路線清單、桃小巴 T 路線／免費巴士標示、已有線型 GIS），桃園完整站序／站牌 GIS／即時 ETA 維持 TDX 金鑰路徑（`city=Taoyuan`，含 Shape 線型與 RouteFare `IsFreeBus`）。22 縣市另有官方公車查詢連結目錄（平台「縣市目錄」分頁／`GET /api/directory`），其餘縣市在本平台需使用者自填 TDX 金鑰，或改用官方網站查詢。

## 資料來源（2026-12-25 實測）

| 來源 | 上游 | 金鑰／登入 | 實測結果 | 本服務 API |
|---|---|---|---|---|
| 臺北市公車動態資訊開放資料（data.taipei） | `tcgbusfs.blob.core.windows.net/blobbus/GetStop.gz` 等五檔 | 免 | 200：站序 28,798 列／416 條路線／5,377 個站位；路線 791 列；即時車輛 1,449 輛（18:22）；到站預估 29,415 列。涵蓋臺北市核准路線（含延伸新北市路段），非新北市自有市區公車全集 | `city=TaipeiOpen`（預設） |
| 新北市公車動態資訊開放資料（data.ntpc.gov.tw） | `tcgbusfs.blob.core.windows.net/ntpcbus/GetStop.gz` 等同型態五檔 | 免 | 2026-12-25 18:41 實測 200：站序 33,435 列／640 條路線／8,799 個站位；路線 1,122 列；即時車輛 1,177 輛；到站預估 34,481 列。涵蓋新北市核准路線（含延伸臺北市路段），非臺北市自有市區公車全集。ETA 方向以站序紀錄為準（上游 GoBack 含 2=尚未發車、3=末班已駛離，非純方向） | `city=NewTaipeiOpen` |
| 桃園市資料開放平台（opendata.tycg.gov.tw）「桃園市市區公車路線資料」 | 資料集頁 https://opendata.tycg.gov.tw/datalist/6d80b18f-94fd-4811-bac2-a48d72395328 ；路線資訊／線型 XML 資源下載（政府資料開放授權第1版、每日更新） | 免 | 2026-12-25 實測實際端點 200：路線資訊 469 列／457 個不重複路線 ID／T 開頭桃小巴 74 列／`RouteType=免費巴士` 77 列，但無站序／座標／班距／首末班；線型僅 2 條（1A 去／返程，86+122 點 `LINESTRING`）；拓撲僅 104 條邊（站 ID 無名稱座標）；「市區公車動態」資料集已下架（404）；文件主機 data.tycg.gov.tw DNS 無法解析。官方公告桃小巴全市 108 條（2026-12-02），開放路線資訊覆蓋落差如實標示 | `city=TaoyuanOpen`（免金鑰靜態：路線／桃小巴／免費巴士／已有線型）；站序／ETA 用 `city=Taoyuan`（TDX） |
| 交通部 TDX 運輸資料流通服務 | `tdx.transportdata.tw/api/basic/v2/Bus/...` | 使用者自填 Client Id/Secret；訪客模式每 IP 每日 50 次 | 訪客模式實測取得臺北／新北／桃園／臺中／臺南／高雄／基隆／新竹／嘉義／宜蘭／花蓮／臺東／澎湖／金門／連江站牌，及臺北路線／即時位置／到站預估／班距；配額用盡後回 429/401（本平台如實顯示，不假造）。桃園 v1.2.0 另讀 TDX `Shape`（線型 Geometry）與 `RouteFare`（`IsFreeBus` 免費巴士）；2026-12-25 訪客配額已用盡，桃園 Shape／StopOfRoute／Route 探測回 429/401，當日未重驗 TDX 桃園筆數 | `city=Taipei`…`LienchiangCounty`、`InterCity`（公路客運） |
| OpenStreetMap Nominatim | `nominatim.openstreetmap.org` | 免 | 地標／站名可定位（如台北101、桃園車站）；門牌地址常查無結果（如桃園市桃園區縣府路1號回空） | `GET /api/geocode`（另含站牌名稱比對） |

TDX 金鑰處理：使用者在頁面自填（只保存在頁面記憶體），經本機服務以 OAuth client_credentials 換 token（token 只快取於記憶體），不儲存、不記錄、不傳往 TDX 以外任何地方；亦可改用環境變數 `TDX_CLIENT_ID`／`TDX_CLIENT_SECRET`。申請金鑰：<https://tdx.transportdata.tw/> 註冊會員後於會員中心取得。

靜態資料快取 6 小時、即時位置／到站預估快取 30 秒；上游失敗保留舊資料並標 `error`，不把失敗講成無公車。

## 功能

- **GIS 圖台**：國土測繪中心底圖＋OSM 疊加；視野內站牌、路線線形與站序、即時公車位置（可每 30 秒自動更新）；點地圖查附近站牌與各路線到站預估。
- **路線／班次**：路線搜尋、起訖站、業者、首末班（去／返程）、尖離峰班距、票價、逐站到站預估、該路線即時車輛數。
- **行程規劃**：輸入出發／到達地址、地標或站牌名（或地圖點選）＋出發時間＋鄰近半徑，快速搜尋直達與一次轉乘方案：鄰近站牌與步行距離、候車（即時預估或班距估算）、乘車站數與時間、預估到達時刻；首末班外會警告。
- **全台範圍**：免金鑰臺北＋新北開放資料（縣市切換、GIS、路線、即時車輛、ETA、行程規劃共用同一介面）；填 TDX 金鑰後可切換 22 縣市市區公車與公路客運。
- **桃園（v1.2.0）**：`TaoyuanOpen` 免金鑰路線搜尋（可搜「桃小巴」／「免費」）、桃小巴（T 路線）與免費巴士徽章、已有線型 GIS 繪製（上游實測僅 1A 雙向）；`Taoyuan`（TDX 金鑰）站序／站牌查詢、附近站牌、Shape 線型、RouteFare `IsFreeBus` 標示、即時車輛與 ETA、行程規劃。Shape／RouteFare 抓取失敗只標 `error`，不阻斷站序與 ETA。
- **22 縣市官方目錄**：「縣市目錄」分頁逐縣市標示免金鑰即時串接／免金鑰靜態串接（桃園）／需 TDX 金鑰／官方網站查詢，附官方連結（2026-12-25 對照公路局市區公車目錄逐一驗證；臺南 2384 站直接抓取被重置，連結為公路局目錄與臺南公共運輸處公布之官方網址）與一鍵載入該縣市資料集。
- **匯出**：站牌 GeoJSON、路線 CSV。雙語介面（繁體中文／English）。
- **PWA 離線＋推播框架（v1.4.0）**：`manifest.webmanifest`（雙語名稱、原創產生 PNG icons、standalone）、service worker 快取 app shell、GET `/api/*` stale-while-revalidate、離線頁（`/offline.html`）與離線橫幅、安裝提示 UI。地圖圖磚不快取，POST 不快取；離線即時資料標 `cannot_judge`，不把快取當即時。Web Push：VAPID 公鑰由環境變數 `VAPID_PUBLIC_KEY` 讀取，未設定時 `/api/push/config` 誠實回 `enabled:false`／`status:cannot_judge`；`POST /api/push/subscribe` 僅把訂閱存於記憶體（上限 1000、重啟清除）、不外送，實際發送需另行部署持有 VAPID 私鑰的寄送端（私鑰勿入 repo／聊天）。 金鑰產生與寄送端現況見 [docs/VAPID.md](docs/VAPID.md)。

## 行程估算方法（誠實標示）

步行 80 m/min × 1.2 路徑係數；候車：出發時間接近現在時用即時到站預估，否則用平均班距／2（無班距資料時預設 8 分並標示）；乘車：站序直線距離 × 1.25 ÷ 18 km/h ＋每站停靠 0.3 分。皆為估算，實際以業者／TDX 即時資訊為準。

## 限制

- 免金鑰即時僅臺北與新北核准路線（兩者互有延伸路段，但皆非對方市區公車全集；跨雙北行程請分別查詢或用 TDX）。
- 桃園免金鑰僅靜態路線／標示／已有線型（見上表）：上游無站序座標、班距、首末班與即時資料，`TaoyuanOpen` 不提供站牌查詢、附近站牌、行程規劃與 ETA；桃園站序／GIS／即時查詢請用 `city=Taoyuan`（TDX 金鑰）或官方網站。開放路線資訊含 74 列 T 路線，官方公告桃小巴 108 條，覆蓋以上游為準。其他縣市需 TDX 金鑰（訪客模式配額極低，僅供試看），或用目錄中的官方網站。未授權縣市 API 不串接、不爬未公開 API。
- 門牌地址定位受 OpenStreetMap 資料完整度限制；查無時請用地標、站牌名或地圖點選。
- TDX 路線資料未含班距時，候車以預設值估算並標示來源。
- 本平台為本機服務（127.0.0.1），未含帳號與雲端同步。

## Telegram Bot 範例

[telegram/](telegram/) 附 Python 標準函式庫（零相依）Telegram Bot 範例：
以指令查詢本機 API（`/routes`、`/route`、`/eta`、`/nearby`、`/plan`、
`/directory` 等），並支援訂閱某路線在某站、預估門檻分鐘內到站時推播
（`/subscribe`、`/subscriptions`、`/unsubscribe`）。Token 只經環境變數
`TELEGRAM_BOT_TOKEN` 注入、不入 repo，並以 `TELEGRAM_ALLOWED_CHAT_IDS`
chat id 白名單限制查詢與推播；附免 token 的 mock／dry-run 測試。詳見
[telegram/README.md](telegram/README.md)。

## 開發

```bash
cargo test            # 12 個單元測試（解析、規劃、班距、座標、目錄、ETA 方向、桃園開放資料、線型）
cargo build --release # binary 約 1.8 MB
PORT=8921 IDLE_TIMEOUT_SECS=0 ./target/release/taiwan-bus-info
# systemd socket activation 範例見 systemd/
```

文件：[docs/API.md](docs/API.md)、[SKILL.md](SKILL.md)、[mcp/README.md](mcp/README.md)、[examples/](examples/)、[telegram/README.md](telegram/README.md)。

## 涵蓋範圍表（22 縣市，2026-12-25 實測）

狀態說明：**免金鑰即時串接**＝本平台直接載入即時車輛／ETA；**免金鑰靜態串接**＝路線／線型（桃園，無站序與即時）；**需 TDX 金鑰**＝在本平台填使用者自己的 TDX 金鑰查詢（不儲存），訪客模式配額極低；**官方網站查詢**＝下表官方連結（僅連結導向）。公路客運另以 `city=InterCity`（TDX）查詢。

| 縣市 | 本平台 | 官方網站查詢 | 來源／即時性／限制 |
|---|---|---|---|
| 臺北市 | 免金鑰即時串接（`city=TaipeiOpen`） | [大臺北公車](https://ebus.gov.taipei/) | 免金鑰即時串接（臺北核准路線，含延伸新北路段） |
| 新北市 | 免金鑰即時串接（`city=NewTaipeiOpen`） | [新北市政府公車動態資訊系統](https://e-bus.ntpc.gov.tw) | 免金鑰即時串接（新北核准路線，含延伸臺北路段） |
| 桃園市 | 免金鑰靜態串接（`city=TaoyuanOpen`）＋需 TDX 金鑰（`city=Taoyuan` 站序／ETA） | [桃園市公車動態資訊系統](https://ebus.tycg.gov.tw/ebus/) | 桃園開放資料 469 列路線、桃小巴 T 路線 74 列／免費巴士 77 列、線型實測僅 1A 雙向；站序／站牌 GIS／即時 ETA 用 TDX 金鑰或官方網站 |
| 臺中市 | 需 TDX 金鑰（`city=Taichung`） | [臺中即時公車動態資訊](https://citybus.taichung.gov.tw/) | 本平台需 TDX 金鑰；未授權不串接市府 API |
| 臺南市 | 需 TDX 金鑰（`city=Tainan`） | [大臺南公車](https://2384.tainan.gov.tw/NewTNBusWeb/) | 本平台需 TDX 金鑰（臺南資料介接 TDX） |
| 高雄市 | 需 TDX 金鑰（`city=Kaohsiung`） | [高雄市公車動態資訊](https://ibusplus.tbkc.gov.tw/routeSearch) | 本平台需 TDX 金鑰 |
| 基隆市 | 需 TDX 金鑰（`city=Keelung`） | [基隆市公共汽車管理處](https://www.klcba.gov.tw/) | 本平台需 TDX 金鑰 |
| 新竹市 | 需 TDX 金鑰（`city=Hsinchu`） | [竹塹交通資訊網](https://hisatisfy.hccg.gov.tw/ibusWeb/) | 本平台需 TDX 金鑰 |
| 新竹縣 | 需 TDX 金鑰（`city=HsinchuCounty`） | [新竹縣智慧公車便民查詢網](https://ibus.hsinchu.gov.tw/) | 本平台需 TDX 金鑰 |
| 苗栗縣 | 需 TDX 金鑰（`city=MiaoliCounty`） | [苗栗縣政府交通工務處](https://www.miaoli.gov.tw/public_works/) | 本平台需 TDX 金鑰；官方連結為主管機關頁 |
| 彰化縣 | 需 TDX 金鑰（`city=ChanghuaCounty`） | [彰化公車-eBus動態資訊系統](https://chbus.chcg.gov.tw/) | 本平台需 TDX 金鑰 |
| 南投縣 | 需 TDX 金鑰（`city=NantouCounty`） | [南投縣政府交通指南](https://www.nantou.gov.tw/big5/introduction-transportation_guide.php) | 本平台需 TDX 金鑰；官方連結為縣府交通指南 |
| 雲林縣 | 需 TDX 金鑰（`city=YunlinCounty`） | [雲林縣公車動態系統](https://ebus.yunlin.gov.tw/ibusWeb/) | 本平台需 TDX 金鑰 |
| 嘉義縣 | 需 TDX 金鑰（`city=ChiayiCounty`） | [嘉義縣公共汽車管理處](https://bus.cyhg.gov.tw/Default.aspx) | 本平台需 TDX 金鑰 |
| 嘉義市 | 需 TDX 金鑰（`city=Chiayi`） | [嘉義市政府交通處](https://traffic.chiayi.gov.tw/cp.aspx?n=4138#bus-timely) | 本平台需 TDX 金鑰 |
| 屏東縣 | 需 TDX 金鑰（`city=PingtungCounty`） | [屏東縣政府即時交通資訊網](https://ebus.pthg.gov.tw/) | 本平台需 TDX 金鑰 |
| 宜蘭縣 | 需 TDX 金鑰（`city=YilanCounty`） | [宜蘭縣政府交通處](https://trp.e-land.gov.tw/) | 本平台需 TDX 金鑰；官方連結為主管機關頁 |
| 花蓮縣 | 需 TDX 金鑰（`city=HualienCounty`） | [花蓮交通E點通](https://traffic.hl.gov.tw/) | 本平台需 TDX 金鑰 |
| 臺東縣 | 需 TDX 金鑰（`city=TaitungCounty`） | [臺東縣觀光資訊網（交通）](https://tour.taitung.gov.tw/zh-tw/traffic/taitung) | 本平台需 TDX 金鑰 |
| 澎湖縣 | 需 TDX 金鑰（`city=PenghuCounty`） | [澎湖縣政府公共車船管理處](https://www.penghu.gov.tw/phpto/index.jsp) | 本平台需 TDX 金鑰 |
| 金門縣 | 需 TDX 金鑰（`city=KinmenCounty`） | [金門縣政府公共車船管理處](https://bus.kinmen.gov.tw/) | 本平台需 TDX 金鑰 |
| 連江縣 | 需 TDX 金鑰（`city=LienchiangCounty`） | [縣營馬祖日報社網站（時刻表）](https://www.matsu-news.gov.tw) | 本平台需 TDX 金鑰；官方時刻表見馬祖日報社網站 |

---

## English

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-bus-info)](https://github.com/thorughbred78ai-svg/taiwan-bus-info/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![Screenshot](docs/screenshot.png)

**Quick start:** `git clone https://github.com/thorughbred78ai-svg/taiwan-bus-info.git && cd taiwan-bus-info && cargo run --release`, then open <http://127.0.0.1:8921>. A prebuilt Linux x86_64 binary is on [Releases](https://github.com/thorughbred78ai-svg/taiwan-bus-info/releases).

Creator: HHHuang. License: MIT. No header logo, no bundled keys, no personal data.

> **Unofficial.** Trip times are estimates, not an official timetable. Realtime positions and arrival estimates follow TDX/operator data; nothing is fabricated when live data is unavailable.

A single Rust axum service (binds `127.0.0.1:8921`, embedded frontend, mimalloc, systemd socket activation with 600-second idle exit) providing a Taiwan-wide bus GIS map (stops, routes, headways), realtime bus positions, arrival estimates, nearby stops, and address-to-address trip planning with a departure time: suitable buses, nearby boarding/alighting stops, and estimated arrival time (direct plus one transfer). Keyless realtime integration covers Taipei and New Taipei (New Taipei added in v1.1.0); v1.2.0 adds keyless static Taoyuan integration (`city=TaoyuanOpen`: route list, Tao Xiao Ba T-route / free-bus badges, GIS for upstream shapes present), while full Taoyuan stop sequence, stop GIS and realtime ETAs stay on the TDX key path (`city=Taoyuan`, including Shape geometry and RouteFare `IsFreeBus`). All 22 cities/counties also have an official-link directory (County Directory tab / `GET /api/directory`), and other counties need a user-supplied TDX key here or their official website.

## Data sources (verified 2026-12-25)

| Source | Upstream | Key | Verified result | API |
|---|---|---|---|---|
| Taipei City bus open data (data.taipei) | `tcgbusfs.blob.core.windows.net/blobbus/GetStop.gz` and siblings | None | HTTP 200: 28,798 stop-on-route rows, 416 routes, 5,377 stations; 791 route rows; 1,449 realtime buses; 29,415 ETA rows. Taipei-licensed routes including extensions into New Taipei; not the full New Taipei city network | `city=TaipeiOpen` (default) |
| New Taipei City bus open data (data.ntpc.gov.tw) | `tcgbusfs.blob.core.windows.net/ntpcbus/GetStop.gz` and siblings, same schema as Taipei | None | Verified 2026-12-25 18:41, HTTP 200: 33,435 stop-on-route rows, 640 routes, 8,799 stations; 1,122 route rows; 1,177 realtime buses; 34,481 ETA rows. New Taipei-licensed routes including extensions into Taipei; not the full Taipei network. ETA direction is derived from the stop-on-route record (upstream GoBack also encodes not-departed / last-bus-departed) | `city=NewTaipeiOpen` |
| Taoyuan open data platform (opendata.tycg.gov.tw), Taoyuan city bus route data | Dataset page https://opendata.tycg.gov.tw/datalist/6d80b18f-94fd-4811-bac2-a48d72395328 ; route-info / shape XML resource downloads (Government Open Data License v1, daily) | None | Verified 2026-12-25, HTTP 200: route-info 469 rows / 457 unique route IDs / 74 T-route (Tao Xiao Ba) rows / 77 `RouteType`=free-bus rows, with no stop sequence, coordinates, headways or first/last bus; only 2 shapes (route 1A both directions, 86+122 `LINESTRING` points); topology only 104 edges (station IDs without names/coordinates); the city-bus dynamic dataset was removed (HTTP 404); the data.tycg.gov.tw doc host did not resolve in DNS. The city announced 108 Tao Xiao Ba routes (2026-12-02); the open-list coverage gap is labelled honestly | `city=TaoyuanOpen` (keyless static: routes / Tao Xiao Ba / free bus / shapes present); stops/ETAs via `city=Taoyuan` (TDX) |
| MOTC TDX transport data service | `tdx.transportdata.tw/api/basic/v2/Bus/...` | User-supplied Client Id/Secret; guest mode 50 requests/day/IP | Guest mode returned stops for Taipei, New Taipei, Taoyuan, Taichung, Tainan, Kaohsiung, Keelung, Hsinchu, Chiayi, Yilan, Hualien, Taitung, Penghu, Kinmen and Lienchiang, plus Taipei routes, realtime positions, arrival estimates and headways; HTTP 429/401 after the quota, shown honestly. Taoyuan v1.2.0 also reads TDX `Shape` (geometry) and `RouteFare` (`IsFreeBus`); on 2026-12-25 the guest quota was already exhausted (Taoyuan Shape/StopOfRoute/Route probes returned HTTP 429/401), so Taoyuan TDX counts were not re-verified that day | `city=Taipei` ... `LienchiangCounty`, `InterCity` |
| OpenStreetMap Nominatim | `nominatim.openstreetmap.org` | None | Landmarks and station names resolve; many house-number addresses return no result | `GET /api/geocode` (plus stop-name matching) |

TDX key handling: the user types the key into the page (page memory only); the local service exchanges it for an OAuth token (cached in memory only). It is never stored, logged, or sent anywhere except TDX. Environment variables `TDX_CLIENT_ID` / `TDX_CLIENT_SECRET` are also supported. Register at <https://tdx.transportdata.tw/> to get a key.

Static data is cached for 6 hours; realtime positions and ETAs for 30 seconds. Upstream failures keep stale data and surface an `error` field instead of pretending there are no buses.

## Features

- **GIS map**: NLSC basemap with an OSM overlay; stops in view, route geometry and stop sequence, realtime bus positions (optional 30-second auto-refresh); click the map for nearby stops with per-route arrival estimates.
- **Routes and headways**: route search, terminals, operator, first/last bus (both directions), peak/off-peak headway, fare, per-stop arrival estimates, live bus count per route.
- **Trip planner**: origin/destination address, landmark or stop name (or map clicks) plus departure time and nearby-stop radius; direct and one-transfer options with walking distance, wait (live ETA or headway estimate), stops passed, ride time and estimated arrival clock; warnings outside first/last bus hours.
- **Nationwide**: keyless Taipei and New Taipei open data (shared city switch, GIS, routes, live buses, ETAs and trip planner); with a TDX key, all 22 cities/counties plus intercity highway buses.
- **Taoyuan (v1.2.0)**: `TaoyuanOpen` keyless route search (try the Tao Xiao Ba / free keywords), Tao Xiao Ba (T-route) and free-bus badges, and GIS drawing for upstream shapes present (verified: only 1A both directions); `Taoyuan` (TDX key) stop sequence and stop search, nearby stops, Shape geometry, RouteFare `IsFreeBus` badges, live buses, ETAs and trip planning. Shape/RouteFare failures are flagged in `error` without blocking stops or ETAs.
- **22-county official directory**: the County Directory tab labels each county as keyless realtime / keyless static (Taoyuan) / TDX key required / official website, with official links (verified 2026-12-25 against the MOTC Highway Bureau city-bus directory, fetched individually; the Tainan 2384 site reset direct fetches, and its URL is the one published by that directory and the Tainan Public Transportation Office) and one-click dataset loading.
- **Export**: stops GeoJSON and routes CSV. Bilingual UI (Traditional Chinese / English).
- **Offline PWA + push framework (v1.4.0)**: `manifest.webmanifest` (bilingual name, original generated PNG icons, standalone), service-worker app-shell cache, stale-while-revalidate for GET `/api/*`, offline page (`/offline.html`) and offline banner, install-prompt UI. Map tiles and POSTs are never cached; offline realtime data is labelled `cannot_judge`, never presented as live. Web Push: the VAPID public key comes from the `VAPID_PUBLIC_KEY` environment variable; when unset, `/api/push/config` honestly returns `enabled:false` / `status:cannot_judge`. `POST /api/push/subscribe` only stores subscriptions in memory (cap 1000, cleared on restart) and sends nothing; delivery requires a separately deployed sender holding the VAPID private key (never commit it or paste it in chat). Key generation and honest sender status: [docs/VAPID.md](docs/VAPID.md).

## Estimation method (labelled honestly)

Walking at 80 m/min with a 1.2 path factor; waiting from the live arrival estimate when departing around now, otherwise half the average headway (8-minute default, labelled, when headway data is missing); riding from stop-sequence distance x1.25 at 18 km/h plus 0.3 minutes dwell per stop. Estimates only; operator/TDX realtime data prevails.

## Limitations

- Keyless realtime coverage is Taipei- and New Taipei-licensed routes only (each extends into the other city, but neither is the other's full network; query both, or use TDX, for cross-city trips).
- Keyless Taoyuan is static routes/badges/shapes-present only (see table above): upstream has no stop-sequence coordinates, headways, first/last bus or realtime data, so `TaoyuanOpen` offers no stop search, nearby stops, trip planning or ETAs; use `city=Taoyuan` (TDX key) or the official site for Taoyuan stops/GIS/realtime. The open route list holds 74 T-route rows versus 108 announced Tao Xiao Ba routes; upstream coverage prevails. Other counties need a TDX key (guest quota is tiny, for preview only) or their official website from the directory. Unauthorized city APIs are not integrated and undocumented APIs are not scraped.
- House-number geocoding depends on OpenStreetMap coverage; use a landmark, a stop name, or a map click when it fails.
- When TDX route data has no headway, waiting time uses a labelled default.
- Local service only (127.0.0.1); no accounts or cloud sync.

## Telegram bot example

[telegram/](telegram/) contains a Python-standard-library-only Telegram
bot example: query the local API by command (`/routes`, `/route`, `/eta`,
`/nearby`, `/plan`, `/directory`, ...), plus ETA subscriptions that push
when a subscribed route is due at a subscribed stop within a threshold
(`/subscribe`, `/subscriptions`, `/unsubscribe`). The token comes only from
the `TELEGRAM_BOT_TOKEN` environment variable (never committed), and a
`TELEGRAM_ALLOWED_CHAT_IDS` chat-id allowlist gates queries and pushes.
Token-free mock/dry-run tests are included. See
[telegram/README.md](telegram/README.md).

## Development

```bash
cargo test            # 12 unit tests (parsing, planning, headway, geo, directory, ETA direction, Taoyuan open data, linestring)
cargo build --release # ~1.8 MB binary
PORT=8921 IDLE_TIMEOUT_SECS=0 ./target/release/taiwan-bus-info
# systemd socket activation units are in systemd/
```

Docs: [docs/API.md](docs/API.md), [SKILL.md](SKILL.md), [mcp/README.md](mcp/README.md), [examples/](examples/), [telegram/README.md](telegram/README.md).

## Coverage table (22 cities/counties, verified 2026-12-25)

Status key: **Keyless realtime** = this platform loads live buses/ETAs directly; **Keyless static** = routes/shapes only (Taoyuan, no stop sequence or realtime); **TDX key required** = query here with your own TDX key (never stored; guest quota is tiny); **Official website** = the official link below (link only). Intercity highway buses use `city=InterCity` (TDX).

| City / County | In this platform | Official website | Source / realtime / limitation |
|---|---|---|---|
| Taipei City | Keyless realtime (`city=TaipeiOpen`) | [Official site](https://ebus.gov.taipei/) | Keyless realtime integration (Taipei-licensed routes, incl. extensions into New Taipei) |
| New Taipei City | Keyless realtime (`city=NewTaipeiOpen`) | [Official site](https://e-bus.ntpc.gov.tw) | Keyless realtime integration (New Taipei-licensed routes, incl. extensions into Taipei) |
| Taoyuan City | Keyless static (`city=TaoyuanOpen`) + TDX key required (`city=Taoyuan` stops/ETAs) | [Official site](https://ebus.tycg.gov.tw/ebus/) | Taoyuan open data: 469 route rows, 74 Tao Xiao Ba T-route rows / 77 free-bus rows, shapes verified only for 1A both directions; stop sequence, stop GIS and realtime ETAs via TDX key or the official site |
| Taichung City | TDX key required (`city=Taichung`) | [Official site](https://citybus.taichung.gov.tw/) | TDX key in this platform; city API not integrated without authorization |
| Tainan City | TDX key required (`city=Tainan`) | [Official site](https://2384.tainan.gov.tw/NewTNBusWeb/) | TDX key in this platform (Tainan data feeds TDX) |
| Kaohsiung City | TDX key required (`city=Kaohsiung`) | [Official site](https://ibusplus.tbkc.gov.tw/routeSearch) | TDX key in this platform |
| Keelung City | TDX key required (`city=Keelung`) | [Official site](https://www.klcba.gov.tw/) | TDX key in this platform |
| Hsinchu City | TDX key required (`city=Hsinchu`) | [Official site](https://hisatisfy.hccg.gov.tw/ibusWeb/) | TDX key in this platform |
| Hsinchu County | TDX key required (`city=HsinchuCounty`) | [Official site](https://ibus.hsinchu.gov.tw/) | TDX key in this platform |
| Miaoli County | TDX key required (`city=MiaoliCounty`) | [Official site](https://www.miaoli.gov.tw/public_works/) | TDX key in this platform; official link is the authority page |
| Changhua County | TDX key required (`city=ChanghuaCounty`) | [Official site](https://chbus.chcg.gov.tw/) | TDX key in this platform |
| Nantou County | TDX key required (`city=NantouCounty`) | [Official site](https://www.nantou.gov.tw/big5/introduction-transportation_guide.php) | TDX key in this platform; official link is the county transport guide |
| Yunlin County | TDX key required (`city=YunlinCounty`) | [Official site](https://ebus.yunlin.gov.tw/ibusWeb/) | TDX key in this platform |
| Chiayi County | TDX key required (`city=ChiayiCounty`) | [Official site](https://bus.cyhg.gov.tw/Default.aspx) | TDX key in this platform |
| Chiayi City | TDX key required (`city=Chiayi`) | [Official site](https://traffic.chiayi.gov.tw/cp.aspx?n=4138#bus-timely) | TDX key in this platform |
| Pingtung County | TDX key required (`city=PingtungCounty`) | [Official site](https://ebus.pthg.gov.tw/) | TDX key in this platform |
| Yilan County | TDX key required (`city=YilanCounty`) | [Official site](https://trp.e-land.gov.tw/) | TDX key in this platform; official link is the authority page |
| Hualien County | TDX key required (`city=HualienCounty`) | [Official site](https://traffic.hl.gov.tw/) | TDX key in this platform |
| Taitung County | TDX key required (`city=TaitungCounty`) | [Official site](https://tour.taitung.gov.tw/zh-tw/traffic/taitung) | TDX key in this platform |
| Penghu County | TDX key required (`city=PenghuCounty`) | [Official site](https://www.penghu.gov.tw/phpto/index.jsp) | TDX key in this platform |
| Kinmen County | TDX key required (`city=KinmenCounty`) | [Official site](https://bus.kinmen.gov.tw/) | TDX key in this platform |
| Lienchiang County | TDX key required (`city=LienchiangCounty`) | [Official site](https://www.matsu-news.gov.tw) | TDX key in this platform; official timetable via the Matsu Daily News site |

## 地圖引擎 / Map engine

- 繁體中文：互動地圖使用 MapLibre GL JS 4.7.1 與 OpenFreeMap 向量圖磚（OpenStreetMap 資料）；NLSC 臺灣通用電子地圖與 WMS 疊圖仍可切換。縮放、拖曳、popup 與搜尋行為維持不變；無資料或無法判讀時不標示安全。
- English: Interactive maps use MapLibre GL JS 4.7.1 with OpenFreeMap vector tiles (OpenStreetMap data); NLSC e-Map raster and WMS overlays remain switchable. Zoom, pan, popups and search are preserved; missing or cannot-judge data is never shown as safe.

## Bind address / 綁定位址

By default the server binds `127.0.0.1` on its default port. Set `PORT` to change the port, or `BIND_ADDR=host:port` to override the full bind address (e.g. `BIND_ADDR=127.0.0.1:9000`). If the address is already in use, the program prints an error and exits non-zero. Binding a non-loopback address exposes the service to your network — do so only intentionally.

預設綁定 `127.0.0.1` 與預設埠。可用 `PORT` 改埠，或以 `BIND_ADDR=host:port` 覆寫完整綁定位址（例如 `BIND_ADDR=127.0.0.1:9000`）。位址已被占用時，程式會印出錯誤並以非零狀態退出。綁定非 loopback 位址會將服務暴露於網路，請僅在有意為之時使用。

## 日夜主題／六語／本機 AI（批次 B）/ Theme, six languages, local AI

- Primer+Linear 日間／夜間切換（hh-theme-v1，附加 CSS/JS，不改原操作；地圖圖磚/canvas/狀態色維持原色，深色非全頁）。
- 六語 UI（繁中/English/日本語/한국어/Français/Deutsch，`?lang=ja|ko|fr|de`）：部分翻譯，僅主要文案，未譯處維持繁中/英文並於 UI 標示。
- 本機 AI：摘要/分類/問答/異常偵測/報告草稿，Ollama qwen 優先、信心<0.80或複雜才升級雲端（機密永不升級、無雲端金鑰 cannot_judge、高風險人工確認、負載與 90°C 溫度降載/延後、啟停閘門）。詳見 [docs/AI.md](docs/AI.md)。
- 證據：`GET /api/evidence`，未記錄逐筆來源為 cannot_judge，不代表安全。PMTiles：`GET /api/pmtiles` 目前 cannot_judge（writer 已納入、collection 未接線，絕不回空檔）。
- 離線行為見上方離線小節；主題/六語/AI 卡為本機附加資源，AI 推論需本機 Ollama，雲端升級需操作者自備金鑰（mode 600，勿入 repo）。
- 截圖缺口：`docs/screenshot.png` 為改版前畫面（未含日夜切換與 AI 卡），待實機重拍，未偽造新圖。
