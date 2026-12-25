#!/bin/bash
# 行程規劃範例：台北101 -> 板橋車站（免金鑰臺北開放資料）
# Trip planning example: Taipei 101 -> Banqiao Station (no-key Taipei data)
curl -s -X POST http://127.0.0.1:8921/api/plan \
  -H 'Content-Type: application/json' \
  -d '{"city":"TaipeiOpen","from":{"lat":25.0338,"lon":121.5645,"label":"Taipei 101"},"to":{"lat":25.0143,"lon":121.4637,"label":"Banqiao Station"},"depart":"","radius_m":800}'
echo
# TDX 縣市（自填金鑰）/ TDX city with your own key:
# curl -s "http://127.0.0.1:8921/api/summary?city=Taoyuan" \
#   -H "X-TDX-Client-Id: $TDX_CLIENT_ID" -H "X-TDX-Client-Secret: $TDX_CLIENT_SECRET"
