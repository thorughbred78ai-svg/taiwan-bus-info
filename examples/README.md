# 範例 / Examples

- `plan.sh`：台北101 → 板橋車站行程規劃（免金鑰臺北；新北改 `city=NewTaipeiOpen`），及 TDX 金鑰用法註解。桃園免金鑰靜態：`curl -s 'http://127.0.0.1:8921/api/routes?city=TaoyuanOpen&q=桃小巴'`。22 縣市目錄：`curl -s http://127.0.0.1:8921/api/directory`。
- 服務啟動：`cargo run --release` 後開啟 http://127.0.0.1:8921
