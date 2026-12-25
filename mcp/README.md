# MCP 整合說明 / MCP Integration

本專案未內建 MCP server；其 HTTP API 可直接由 MCP client 以工具形式包裝。
This project does not bundle an MCP server; its HTTP API can be wrapped as MCP
tools directly.

建議工具對照 / Suggested tool mapping（base `http://127.0.0.1:8921`）：

| MCP tool | HTTP | 說明 / Description |
|---|---|---|
| `bus_directory` | `GET /api/directory` | 22 縣市官方目錄與查詢方式 |
| `bus_summary` | `GET /api/summary?city=` | 路線/站牌/即時車輛筆數 |
| `bus_routes` | `GET /api/routes?city=&q=` | 路線與班距搜尋 |
| `bus_route_detail` | `GET /api/route?city=&route_id=` | 站序、逐站 ETA、即時車輛 |
| `bus_realtime` | `GET /api/realtime?city=&route_id=` | 即時公車位置 |
| `bus_nearby` | `GET /api/nearby?city=&lat=&lon=&radius=` | 附近站牌 |
| `bus_geocode` | `GET /api/geocode?city=&q=` | 地址/地標/站名定位 |
| `bus_plan` | `POST /api/plan` | 地址到地址行程規劃（估算） |

TDX 金鑰若需使用，由 MCP client 以 `X-TDX-Client-Id` /
`X-TDX-Client-Secret` 標頭傳入；本服務不儲存金鑰。預設 `city=TaipeiOpen`，`city=NewTaipeiOpen` 亦免金鑰即時，`city=TaoyuanOpen` 免金鑰靜態（桃園路線／桃小巴／線型，無站序與即時）；桃園站序／ETA 用 `city=Taoyuan` TDX 金鑰。行程時間為估算，引用時須標示非官方時刻表。

If a TDX key is used, the MCP client passes it via the `X-TDX-Client-Id` /
`X-TDX-Client-Secret` headers; this service never stores it. The default `city=TaipeiOpen` and
`city=NewTaipeiOpen` need no key (realtime); `city=TaoyuanOpen` is keyless
static (Taoyuan routes / Tao Xiao Ba / shapes, no stops or realtime), while
Taoyuan stops/ETAs use `city=Taoyuan` with a TDX key. Trip times are
estimates and must be labelled as unofficial when quoted.
