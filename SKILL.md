---
name: taiwan-bus-info
description: 台灣公車資訊平台（Rust axum, 127.0.0.1:8921）：GIS 站牌/路線/班次、即時公車位置、到站預估、附近站牌、地址到地址行程規劃。免金鑰臺北＋新北即時、桃園靜態路線/桃小巴/線型；22 縣市官方連結目錄；其餘縣市+公路客運需使用者自填 TDX 金鑰（不儲存）。Use for Taiwan bus stops, routes, realtime positions, arrival estimates and trip planning.
---

# 台灣公車資訊平台 / Taiwan Bus Information Platform

創作者 Creator: HHHuang。授權 License: MIT。非官方，行程時間為估算。

## 啟動 / Run

```bash
cargo run --release   # http://127.0.0.1:8921
# 或 systemd socket activation（systemd/ 目錄），閒置 600 秒自動退出
```

## 資料來源（2026-12-25 實測）/ Sources (verified 2026-12-25)

- `city=TaipeiOpen`（預設，免金鑰）：臺北市公車動態開放資料
  （tcgbusfs.blob.core.windows.net/blobbus/）。實測站序 28,798 列、416 路線、
  5,377 站位、即時車輛約 1,449 輛、ETA 29,415 列。僅臺北核准路線。
- `city=NewTaipeiOpen`（免金鑰，v1.1.0）：新北市公車動態開放資料
  （tcgbusfs.blob.core.windows.net/ntpcbus/，同型態 .gz）。2026-12-25 實測
  站序 33,435 列、640 路線、8,799 站位、即時車輛 1,177 輛、ETA 34,481 列。
  僅新北核准路線（含延伸臺北路段）。
- `city=TaoyuanOpen`（免金鑰靜態，v1.2.0）：桃園開放資料路線資訊
  469 列／457 路線 ID／桃小巴 T 路線 74 列／免費巴士 77 列＋線型實測
  僅 1A 雙向 2 條。無站序/班距/即時，站牌與 ETA 用 `city=Taoyuan`
  （TDX 金鑰，含 Shape 線型、RouteFare IsFreeBus）或官方網站
  ebus.tycg.gov.tw。官方公告桃小巴 108 條，開放清單覆蓋落差如實標示。
- `GET /api/directory`：22 縣市官方查詢目錄（免金鑰即時／需 TDX 金鑰／
  官方網站），連結 2026-12-25 逐一驗證。
- `city=Taipei|NewTaipei|Taoyuan|...|LienchiangCounty|InterCity`：交通部 TDX。
  使用者自填 Client Id/Secret（頁面記憶體或環境變數
  `TDX_CLIENT_ID`/`TDX_CLIENT_SECRET`），只換 token、不儲存不記錄。
  訪客模式每 IP 每日 50 次，超限 429/401 如實回報，不假造即時資料。
- 地址定位：站牌名稱比對＋OpenStreetMap Nominatim；門牌常查無，改用地標/站名/地圖點選。

## 常用 API / API

- `GET /api/directory` 22 縣市官方目錄
- `GET /api/summary?city=TaipeiOpen`（或 `NewTaipeiOpen`／`TaoyuanOpen`）筆數彙總
- `GET /api/routes?city=TaoyuanOpen&q=桃小巴` 桃小巴路線（`q=免費` 免費巴士）
- `GET /api/routes?city=&q=307` 路線/班次
- `GET /api/route?city=&route_id=` 雙向站序＋逐站 ETA＋即時車輛
- `GET /api/realtime?city=&route_id=` 即時位置
- `GET /api/nearby?city=&lat=&lon=&radius=800` 附近站牌
- `GET /api/geocode?city=&q=台北101` 定位
- `POST /api/plan` `{city,from:{lat,lon},to:{lat,lon},depart:"18:30",radius_m:800}`
  直達＋一次轉乘方案、鄰近站牌、預估到達時刻（估算方法見 README）
- `GET /api/export/stops.geojson`、`GET /api/export/routes.csv`

完整文件見 docs/API.md；MCP 整合說明見 mcp/README.md。
