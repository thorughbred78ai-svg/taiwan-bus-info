#!/usr/bin/env python3
"""Telegram bot example for taiwan-bus-info (Python standard library only).

The bot queries the local taiwan-bus-info HTTP API (default
http://127.0.0.1:8921) and answers commands in Telegram.  It also supports
per-chat ETA subscriptions: when a subscribed route is due at a subscribed
stop within a threshold, the bot pushes one message (and re-arms after the
ETA moves back beyond the threshold or disappears).

Security model
--------------
* The bot token is read only from the TELEGRAM_BOT_TOKEN environment
  variable.  It is never hard-coded, logged, or stored in this repository.
* Only chat ids listed in TELEGRAM_ALLOWED_CHAT_IDS may query or subscribe.
  Anyone else can only use /start and /chatid, which reveal their own chat
  id so the owner can add it to the allowlist.
* Optional TDX credentials (TDX_CLIENT_ID / TDX_CLIENT_SECRET) are forwarded
  as headers to the local API only; they are never sent to Telegram.

Try it without a token or network access:

    python3 telegram/bot.py --mock
    python3 telegram/bot.py --dry-run "/routes 307"   # uses the local API
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any, Callable, Iterable, Optional

DEFAULT_API_BASE = "http://127.0.0.1:8921"
DEFAULT_CITY = "TaipeiOpen"
MAX_MESSAGE_CHARS = 3800  # Telegram limit is 4096; keep headroom.

HELP_TEXT = """台灣公車資訊 Bot / Taiwan Bus Info Bot

指令 / Commands:
 /help — 本說明 / this help
 /chatid — 顯示你的 chat id / show your chat id
 /health — 本機服務狀態 / local service health
 /summary [city] — 資料筆數彙總 / dataset counts
 /routes <關鍵字> — 搜尋路線與班距 / search routes & headways
 /route <路線> — 路線詳情與即時車輛數 / route detail & live buses
 /eta <路線> [站名] — 到站預估 / arrival estimates
 /nearby <lat> <lon> [半徑m] — 附近站牌 / nearby stops
 /plan <出發> > <到達> [HH:MM] — 行程規劃（估算）/ trip plan (estimate)
 /directory [關鍵字] — 22 縣市官方目錄 / official county directory
 /subscribe <路線> <站名> [門檻分鐘] — 訂閱到站推播 / ETA push subscription
 /subscriptions — 我的訂閱 / my subscriptions
 /unsubscribe <id|all> — 取消訂閱 / cancel a subscription

縣市 / City: 預設 TaipeiOpen（臺北免金鑰）；加 city=NewTaipeiOpen 查新北，
例如 /eta city=NewTaipeiOpen 307 台北車站。其他縣市需 TDX 金鑰（環境變數）。
Default city is TaipeiOpen (keyless); add city=NewTaipeiOpen for New Taipei.
Other cities need a TDX key via environment variables.

非官方發布；行程與到站時間為估算，以業者／TDX 即時資訊為準。
Unofficial; times are estimates, operator/TDX realtime data prevails."""


# --------------------------------------------------------------------------
# Local taiwan-bus-info API client
# --------------------------------------------------------------------------
class BusApiError(RuntimeError):
    pass


class BusApi:
    """Thin client for the local taiwan-bus-info HTTP API."""

    def __init__(
        self,
        base_url: str = DEFAULT_API_BASE,
        tdx_client_id: str = "",
        tdx_client_secret: str = "",
        timeout: float = 20.0,
    ) -> None:
        self.base_url = base_url.rstrip("/")
        self.timeout = timeout
        self._headers = {"Accept": "application/json"}
        if tdx_client_id and tdx_client_secret:
            # Forwarded to the local service only, never to Telegram.
            self._headers["X-TDX-Client-Id"] = tdx_client_id
            self._headers["X-TDX-Client-Secret"] = tdx_client_secret

    def get(self, path: str, params: Optional[dict[str, Any]] = None) -> Any:
        url = self.base_url + path
        if params:
            url += "?" + urllib.parse.urlencode(params)
        return self._request(urllib.request.Request(url, headers=self._headers))

    def post(self, path: str, payload: dict[str, Any]) -> Any:
        headers = dict(self._headers, **{"Content-Type": "application/json"})
        req = urllib.request.Request(
            self.base_url + path,
            data=json.dumps(payload).encode("utf-8"),
            headers=headers,
            method="POST",
        )
        return self._request(req)

    def _request(self, req: urllib.request.Request) -> Any:
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except urllib.error.HTTPError as exc:
            detail = ""
            try:
                detail = json.loads(exc.read().decode("utf-8")).get("error", "")
            except Exception:
                pass
            raise BusApiError(f"local API HTTP {exc.code}: {detail}".strip()) from None
        except (urllib.error.URLError, TimeoutError, ValueError) as exc:
            raise BusApiError(f"local API unreachable at {self.base_url}: {exc}") from None


class MockBusApi:
    """Canned responses so `--mock` and the tests need no service or network."""

    def get(self, path: str, params: Optional[dict[str, Any]] = None) -> Any:
        params = params or {}
        if path == "/api/health":
            return {"ok": True, "service": "taiwan-bus-info", "version": "1.1.0", "port": 8921}
        if path == "/api/summary":
            return {
                "city": params.get("city", DEFAULT_CITY),
                "source": "mock",
                "counts": {"routes": 2, "stations": 3, "stop_names": 3,
                           "stop_on_route": 6, "realtime_buses": 2, "eta_rows": 4},
                "realtime_time": "mock",
                "error": "",
            }
        if path == "/api/routes":
            return {"city": params.get("city", DEFAULT_CITY), "total": 1, "error": "",
                    "routes": [self._route()]}
        if path == "/api/route":
            return {
                "city": params.get("city", DEFAULT_CITY), "source": "mock", "error": "",
                "route": self._route(),
                "directions": [
                    {"direction": 0, "stops": [
                        {"seq": 1, "name_zh": "板橋", "name_en": "Banqiao",
                         "eta_secs": 180, "eta_label_zh": "", "eta_label_en": ""},
                        {"seq": 2, "name_zh": "台北車站", "name_en": "Taipei Main Station",
                         "eta_secs": 240, "eta_label_zh": "", "eta_label_en": ""},
                    ]},
                    {"direction": 1, "stops": [
                        {"seq": 1, "name_zh": "台北車站", "name_en": "Taipei Main Station",
                         "eta_secs": None, "eta_label_zh": "尚未發車",
                         "eta_label_en": "Not departed yet"},
                    ]},
                ],
                "realtime_buses": [{"plate": "MOCK-001"}, {"plate": "MOCK-002"}],
                "realtime_time": "mock",
            }
        if path == "/api/nearby":
            return {"city": params.get("city", DEFAULT_CITY), "error": "", "stations": [
                {"name_zh": "台北101", "name_en": "Taipei 101", "distance_m": 120,
                 "routes": [{"route_name_zh": "307", "eta_secs": 300}]},
            ]}
        if path == "/api/geocode":
            q = str(params.get("q", ""))
            if "101" in q:
                return {"results": [{"label": "台北101", "lat": 25.0338, "lon": 121.5645}]}
            return {"results": [{"label": q, "lat": 25.0143, "lon": 121.4637}]}
        if path == "/api/directory":
            return {"count": 2, "counties": [
                {"code": "Taipei", "name_zh": "臺北市", "name_en": "Taipei City",
                 "access": ["keyless_live"], "official_url": "https://ebus.gov.taipei/"},
                {"code": "Taoyuan", "name_zh": "桃園市", "name_en": "Taoyuan City",
                 "access": ["tdx_key", "official_site"],
                 "official_url": "https://ebus.tycg.gov.tw/ebus/"},
            ]}
        raise BusApiError(f"mock: unknown path {path}")

    def post(self, path: str, payload: dict[str, Any]) -> Any:
        if path == "/api/plan":
            leg = {"route_name_zh": "307", "towards_zh": "板橋",
                   "board_stop": {"name_zh": "台北101"}, "alight_stop": {"name_zh": "板橋車站"},
                   "wait_mins": 4.0, "wait_source": "eta", "ride_mins": 35.0,
                   "stops_passed": 20, "warning": ""}
            return {"direct": [{"legs": [leg], "total_mins": 45.0,
                                "depart_clock": "18:30", "arrive_clock": "19:15"}],
                    "transfers": [], "error": "",
                    "estimate_note": "Estimates only, not an official timetable."}
        raise BusApiError(f"mock: unknown path {path}")

    @staticmethod
    def _route() -> dict[str, Any]:
        return {"route_id": "307", "name_zh": "307", "name_en": "307",
                "departure_zh": "板橋", "destination_zh": "撫遠街",
                "operator_zh": "首都客運", "first_bus": "05:30", "last_bus": "23:00",
                "first_bus_back": "05:30", "last_bus_back": "23:00",
                "headway_text": "尖峰 4-6 分", "ticket_zh": "一段票"}


# --------------------------------------------------------------------------
# Subscriptions (persisted outside git; see telegram/.gitignore)
# --------------------------------------------------------------------------
class SubscriptionStore:
    def __init__(self, path: Optional[Path] = None) -> None:
        self.path = path
        self._lock = threading.Lock()
        self.items: list[dict[str, Any]] = []
        if path and path.exists():
            try:
                data = json.loads(path.read_text(encoding="utf-8"))
                if isinstance(data, list):
                    self.items = [d for d in data if isinstance(d, dict)]
            except (OSError, ValueError):
                self.items = []

    def save(self) -> None:
        if not self.path:
            return
        self.path.parent.mkdir(parents=True, exist_ok=True)
        tmp = self.path.with_suffix(".tmp")
        tmp.write_text(json.dumps(self.items, ensure_ascii=False, indent=2),
                       encoding="utf-8")
        tmp.replace(self.path)

    def add(self, item: dict[str, Any]) -> dict[str, Any]:
        with self._lock:
            item["id"] = max([int(i.get("id", 0)) for i in self.items], default=0) + 1
            item.setdefault("notified", False)
            self.items.append(item)
            self.save()
            return item

    def remove(self, chat_id: int, sub_id: Optional[int]) -> int:
        with self._lock:
            before = len(self.items)
            self.items = [
                i for i in self.items
                if not (i.get("chat_id") == chat_id
                        and (sub_id is None or i.get("id") == sub_id))
            ]
            removed = before - len(self.items)
            if removed:
                self.save()
            return removed

    def for_chat(self, chat_id: int) -> list[dict[str, Any]]:
        return [i for i in self.items if i.get("chat_id") == chat_id]


# --------------------------------------------------------------------------
# Formatting helpers
# --------------------------------------------------------------------------
def eta_text(secs: Optional[float], label_zh: str = "") -> str:
    if secs is None:
        return label_zh or "無預估"
    if secs <= 60:
        return "即將進站"
    return f"約 {round(secs / 60)} 分"


def truncate(text: str) -> str:
    if len(text) <= MAX_MESSAGE_CHARS:
        return text
    return text[:MAX_MESSAGE_CHARS] + "\n…（已截斷 / truncated）"


def direction_text(direction: Any) -> str:
    return {0: "去程", 1: "返程"}.get(direction, "環狀/未知方向")


# --------------------------------------------------------------------------
# Bot logic (transport-independent, so it is unit-testable)
# --------------------------------------------------------------------------
class BusTelegramBot:
    def __init__(
        self,
        api: Any,
        allowed_chat_ids: Iterable[int] = (),
        default_city: str = DEFAULT_CITY,
        store: Optional[SubscriptionStore] = None,
    ) -> None:
        self.api = api
        self.allowed = set(allowed_chat_ids)
        self.default_city = default_city
        self.store = store or SubscriptionStore()

    # -- entry point -------------------------------------------------------
    def handle_message(self, chat_id: int, text: str) -> Optional[str]:
        text = (text or "").strip()
        if not text.startswith("/"):
            return None  # ignore plain chatter
        # Strip a possible @BotName suffix: /eta@MyBot 307
        head, _, rest = text.partition(" ")
        command = head.split("@", 1)[0].lower()
        args = rest.strip()

        if command in ("/start", "/chatid"):
            if chat_id in self.allowed:
                return HELP_TEXT if command == "/start" else f"你的 chat id：{chat_id}"
            return (f"你的 chat id 是 {chat_id}。\n"
                    "請管理員把它加入環境變數 TELEGRAM_ALLOWED_CHAT_IDS 後再使用查詢指令。\n"
                    f"Your chat id is {chat_id}. Ask the owner to add it to "
                    "TELEGRAM_ALLOWED_CHAT_IDS before using query commands.")
        if chat_id not in self.allowed:
            return ("未授權：此 chat id 不在白名單。用 /chatid 查看你的 id。\n"
                    "Not authorized: this chat id is not allowlisted. Use /chatid.")
        try:
            reply = self._dispatch(chat_id, command, args)
        except BusApiError as exc:
            reply = f"查詢失敗：{exc}\n請確認本機服務已啟動（{DEFAULT_API_BASE}）。"
        except ValueError as exc:
            reply = f"參數錯誤：{exc}\n輸入 /help 查看用法。"
        return truncate(reply) if reply else None

    def _dispatch(self, chat_id: int, command: str, args: str) -> str:
        city, args = self._extract_city(args)
        if command == "/help":
            return HELP_TEXT
        if command == "/health":
            d = self.api.get("/api/health")
            return (f"服務：{d.get('service')} v{d.get('version')} "
                    f"(port {d.get('port')}) ok={d.get('ok')}")
        if command == "/summary":
            return self._summary(args.split()[0] if args else city)
        if command == "/routes":
            return self._routes(city, args)
        if command == "/route":
            return self._route_detail(city, args)
        if command == "/eta":
            return self._eta(city, args)
        if command == "/nearby":
            return self._nearby(city, args)
        if command == "/plan":
            return self._plan(city, args)
        if command == "/directory":
            return self._directory(args)
        if command == "/subscribe":
            return self._subscribe(chat_id, city, args)
        if command == "/subscriptions":
            return self._subscriptions(chat_id)
        if command == "/unsubscribe":
            return self._unsubscribe(chat_id, args)
        return f"未知指令 {command}，輸入 /help 查看用法。"

    def _extract_city(self, args: str) -> tuple[str, str]:
        city = self.default_city
        kept = []
        for token in args.split():
            if token.lower().startswith("city=") and len(token) > 5:
                city = token[5:]
            else:
                kept.append(token)
        return city, " ".join(kept)

    # -- queries -----------------------------------------------------------
    def _summary(self, city: str) -> str:
        d = self.api.get("/api/summary", {"city": city})
        c = d.get("counts", {})
        lines = [f"{d.get('city', city)}（來源 {d.get('source', '')}）",
                 f"路線 {c.get('routes')}／站位 {c.get('stations')}／"
                 f"站名 {c.get('stop_names')}／站序 {c.get('stop_on_route')}",
                 f"即時車輛 {c.get('realtime_buses')}／ETA {c.get('eta_rows')} 列",
                 f"即時資料時間：{d.get('realtime_time') or '—'}"]
        if d.get("error"):
            lines.append(f"上游訊息：{d['error']}")
        return "\n".join(lines)

    def _find_route(self, city: str, query: str) -> Optional[dict[str, Any]]:
        if not query:
            raise ValueError("請提供路線名稱，例如 /route 307")
        d = self.api.get("/api/routes", {"city": city, "q": query, "limit": 20})
        routes = d.get("routes", [])
        for r in routes:  # prefer an exact match over a substring match
            if query in (r.get("name_zh"), r.get("name_en"), r.get("route_id")):
                return r
        return routes[0] if routes else None

    def _routes(self, city: str, query: str) -> str:
        if not query:
            raise ValueError("請提供關鍵字，例如 /routes 307")
        d = self.api.get("/api/routes", {"city": city, "q": query, "limit": 10})
        routes = d.get("routes", [])
        if not routes:
            return f"查無符合「{query}」的路線（{city}）。"
        lines = [f"路線搜尋「{query}」（{city}，顯示 {len(routes)} 條）："]
        for r in routes:
            lines.append(
                f"• {r.get('name_zh')}：{r.get('departure_zh')} → {r.get('destination_zh')}"
                f"｜首末班 {r.get('first_bus') or '—'}–{r.get('last_bus') or '—'}"
                f"｜{r.get('headway_text') or '班距未提供'}")
        return "\n".join(lines)

    def _route_detail(self, city: str, query: str) -> str:
        route = self._find_route(city, query)
        if not route:
            return f"查無路線「{query}」（{city}）。"
        d = self.api.get("/api/route", {"city": city, "route_id": route["route_id"]})
        r = d.get("route", route)
        lines = [f"{r.get('name_zh')}：{r.get('departure_zh')} → {r.get('destination_zh')}",
                 f"業者：{r.get('operator_zh') or '—'}｜票價：{r.get('ticket_zh') or '—'}",
                 f"首末班 去程 {r.get('first_bus') or '—'}–{r.get('last_bus') or '—'}；"
                 f"返程 {r.get('first_bus_back') or '—'}–{r.get('last_bus_back') or '—'}",
                 f"班距：{r.get('headway_text') or '未提供'}",
                 f"即時車輛：{len(d.get('realtime_buses', []))} 輛"
                 f"（{d.get('realtime_time') or '—'}）"]
        for direction in d.get("directions", []):
            stops = direction.get("stops", [])
            soon = [s for s in stops if s.get("eta_secs") is not None]
            soon.sort(key=lambda s: s["eta_secs"])
            preview = "、".join(
                f"{s.get('name_zh')} {eta_text(s.get('eta_secs'))}" for s in soon[:3])
            lines.append(f"{direction_text(direction.get('direction'))} {len(stops)} 站"
                         + (f"；最近到站：{preview}" if preview else "；目前無到站預估"))
        if d.get("error"):
            lines.append(f"上游訊息：{d['error']}")
        return "\n".join(lines)

    def _eta_rows(self, city: str, route_id: str,
                  stop_query: str = "") -> list[dict[str, Any]]:
        d = self.api.get("/api/route", {"city": city, "route_id": route_id})
        # Treat 台/臺 as equivalent: upstream stop names mix both forms.
        norm = lambda t: (t or "").replace("臺", "台")
        rows = []
        for direction in d.get("directions", []):
            for s in direction.get("stops", []):
                if stop_query and norm(stop_query) not in norm(s.get("name_zh")) \
                        and stop_query.lower() not in (s.get("name_en") or "").lower():
                    continue
                rows.append({**s, "direction": direction.get("direction")})
        return rows

    def _eta(self, city: str, args: str) -> str:
        parts = args.split()
        if not parts:
            raise ValueError("用法：/eta <路線> [站名]，例如 /eta 307 台北車站")
        route = self._find_route(city, parts[0])
        if not route:
            return f"查無路線「{parts[0]}」（{city}）。"
        stop_query = " ".join(parts[1:])
        rows = self._eta_rows(city, route["route_id"], stop_query)
        if not rows:
            return f"{route.get('name_zh')} 查無站名含「{stop_query}」的站牌。"
        rows.sort(key=lambda s: (s.get("eta_secs") is None, s.get("eta_secs") or 0))
        title = f"{route.get('name_zh')} 到站預估" + (f"（站名含「{stop_query}」）" if stop_query else "")
        lines = [title + "："]
        for s in rows[:12]:
            lines.append(f"• [{direction_text(s.get('direction'))}] {s.get('name_zh')}："
                         f"{eta_text(s.get('eta_secs'), s.get('eta_label_zh', ''))}")
        lines.append("即時預估以業者／TDX 資料為準。")
        return "\n".join(lines)

    def _nearby(self, city: str, args: str) -> str:
        parts = args.split()
        if len(parts) < 2:
            raise ValueError("用法：/nearby <lat> <lon> [半徑m]，例如 /nearby 25.0338 121.5645 800")
        lat, lon = float(parts[0]), float(parts[1])
        radius = float(parts[2]) if len(parts) > 2 else 800
        d = self.api.get("/api/nearby",
                         {"city": city, "lat": lat, "lon": lon, "radius": radius})
        stations = d.get("stations", [])
        if not stations:
            return f"半徑 {radius:.0f}m 內查無站牌（{city}）。"
        lines = [f"附近站牌（{city}，半徑 {radius:.0f}m）："]
        for st in stations[:10]:
            routes = "、".join(
                f"{r.get('route_name_zh')} {eta_text(r.get('eta_secs'))}"
                for r in st.get("routes", [])[:6])
            lines.append(f"• {st.get('name_zh')}（{st.get('distance_m')}m）"
                         + (f"：{routes}" if routes else ""))
        return "\n".join(lines)

    def _geocode_first(self, city: str, query: str) -> dict[str, Any]:
        d = self.api.get("/api/geocode", {"city": city, "q": query})
        results = d.get("results", [])
        if not results:
            raise ValueError(f"定位不到「{query}」，請改用地標或站牌名")
        return results[0]

    def _plan(self, city: str, args: str) -> str:
        if ">" not in args:
            raise ValueError("用法：/plan <出發> > <到達> [HH:MM]，例如 /plan 台北101 > 板橋車站 18:30")
        origin_text, _, rest = args.partition(">")
        depart = ""
        match = re.search(r"\b([01]?\d|2[0-3]):[0-5]\d\s*$", rest.strip())
        if match:
            depart = match.group(0).strip()
            rest = rest[:match.start()]
        origin_text, dest_text = origin_text.strip(), rest.strip()
        if not origin_text or not dest_text:
            raise ValueError("出發與到達都必填，例如 /plan 台北101 > 板橋車站")
        origin = self._geocode_first(city, origin_text)
        dest = self._geocode_first(city, dest_text)
        d = self.api.post("/api/plan", {
            "city": city,
            "from": {"lat": origin["lat"], "lon": origin["lon"], "label": origin_text},
            "to": {"lat": dest["lat"], "lon": dest["lon"], "label": dest_text},
            "depart": depart, "radius_m": 800,
        })
        options = (d.get("direct") or []) + (d.get("transfers") or [])
        if not options:
            return f"{origin_text} → {dest_text}：查無直達或一次轉乘方案（估算）。"
        lines = [f"{origin_text} → {dest_text} 行程規劃（估算，非官方時刻表）："]
        for opt in options[:5]:
            legs = " → ".join(
                f"{leg.get('route_name_zh')}（{leg.get('board_stop', {}).get('name_zh')}"
                f"→{leg.get('alight_stop', {}).get('name_zh')}，"
                f"候車 {leg.get('wait_mins')} 分、乘車 {leg.get('ride_mins')} 分）"
                for leg in opt.get("legs", []))
            lines.append(f"• {opt.get('depart_clock')} 出發，約 {opt.get('total_mins')} 分，"
                         f"{opt.get('arrive_clock')} 到達：{legs}")
        if d.get("estimate_note"):
            lines.append(d["estimate_note"])
        return "\n".join(lines)

    def _directory(self, query: str) -> str:
        d = self.api.get("/api/directory")
        counties = d.get("counties", [])
        if query:
            counties = [c for c in counties
                        if query in (c.get("name_zh") or "")
                        or query.lower() in (c.get("code") or "").lower()
                        or query.lower() in (c.get("name_en") or "").lower()]
        if not counties:
            return f"目錄查無「{query}」。"
        lines = ["22 縣市官方公車查詢目錄："]
        for c in counties[:22]:
            access = ",".join(c.get("access", []))
            lines.append(f"• {c.get('name_zh')} [{access}] {c.get('official_url')}")
        return "\n".join(lines)

    # -- subscriptions -----------------------------------------------------
    def _subscribe(self, chat_id: int, city: str, args: str) -> str:
        parts = args.split()
        if len(parts) < 2:
            raise ValueError("用法：/subscribe <路線> <站名> [門檻分鐘]，"
                             "例如 /subscribe 307 台北車站 5")
        threshold = 5.0
        if len(parts) >= 3:
            try:
                threshold = float(parts[-1])
                parts = parts[:-1]
            except ValueError:
                pass
        if not 1 <= threshold <= 60:
            raise ValueError("門檻分鐘需在 1–60 之間")
        route_query, stop_query = parts[0], " ".join(parts[1:])
        route = self._find_route(city, route_query)
        if not route:
            return f"查無路線「{route_query}」（{city}），未建立訂閱。"
        rows = self._eta_rows(city, route["route_id"], stop_query)
        if not rows:
            return (f"{route.get('name_zh')} 查無站名含「{stop_query}」的站牌，"
                    "未建立訂閱。請先用 /eta 確認站名。")
        sub = self.store.add({
            "chat_id": chat_id, "city": city,
            "route_id": route["route_id"], "route_name": route.get("name_zh"),
            "stop_query": stop_query, "threshold_mins": threshold,
        })
        return (f"已訂閱 #{sub['id']}：{route.get('name_zh')} 於「{stop_query}」"
                f"預估 {threshold:g} 分鐘內到站時推播（{city}）。\n"
                "用 /subscriptions 查看、/unsubscribe "
                f"{sub['id']} 取消。")

    def _subscriptions(self, chat_id: int) -> str:
        items = self.store.for_chat(chat_id)
        if not items:
            return "目前沒有訂閱。用 /subscribe <路線> <站名> [門檻分鐘] 新增。"
        lines = ["你的訂閱："]
        for i in items:
            lines.append(f"#{i.get('id')} {i.get('route_name')} @ {i.get('stop_query')}"
                         f"（{i.get('city')}，門檻 {i.get('threshold_mins'):g} 分）")
        return "\n".join(lines)

    def _unsubscribe(self, chat_id: int, args: str) -> str:
        arg = args.strip().lower()
        if arg == "all":
            return f"已取消 {self.store.remove(chat_id, None)} 筆訂閱。"
        if not arg.isdigit():
            raise ValueError("用法：/unsubscribe <id|all>")
        removed = self.store.remove(chat_id, int(arg))
        return f"已取消訂閱 #{arg}。" if removed else f"查無你的訂閱 #{arg}。"

    def check_subscriptions(self) -> list[tuple[int, str]]:
        """Return due push messages; each subscription fires once per approach."""
        due: list[tuple[int, str]] = []
        changed = False
        for sub in list(self.store.items):
            if sub.get("chat_id") not in self.allowed:
                continue  # allowlist revoked: never push
            try:
                rows = self._eta_rows(sub.get("city", self.default_city),
                                      sub["route_id"], sub.get("stop_query", ""))
            except (BusApiError, KeyError):
                continue  # upstream hiccup: retry next round, do not fabricate
            etas = [r for r in rows if r.get("eta_secs") is not None]
            soonest = min(etas, key=lambda r: r["eta_secs"]) if etas else None
            threshold_secs = float(sub.get("threshold_mins", 5)) * 60
            if soonest and soonest["eta_secs"] <= threshold_secs:
                if not sub.get("notified"):
                    sub["notified"] = True
                    changed = True
                    due.append((int(sub["chat_id"]),
                                f"🚌 {sub.get('route_name')} 即將到站："
                                f"[{direction_text(soonest.get('direction'))}] "
                                f"{soonest.get('name_zh')} "
                                f"{eta_text(soonest['eta_secs'])}"
                                f"（訂閱 #{sub.get('id')}，即時預估以業者資料為準）"))
            elif sub.get("notified"):
                sub["notified"] = False  # re-arm for the next bus
                changed = True
        if changed:
            self.store.save()
        return due


# --------------------------------------------------------------------------
# Telegram transport (long polling; token only from the environment)
# --------------------------------------------------------------------------
class TelegramClient:
    def __init__(self, token: str, dry_run: bool = False) -> None:
        self._token = token
        self.dry_run = dry_run

    def _call(self, method: str, payload: dict[str, Any],
              timeout: float = 40.0) -> Any:
        # The token appears only in this request URL; it is never logged.
        url = f"https://api.telegram.org/bot{self._token}/{method}"
        req = urllib.request.Request(
            url, data=json.dumps(payload).encode("utf-8"),
            headers={"Content-Type": "application/json"}, method="POST")
        try:
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                data = json.loads(resp.read().decode("utf-8"))
        except urllib.error.HTTPError as exc:
            raise RuntimeError(f"Telegram API {method} failed: HTTP {exc.code}") from None
        except (urllib.error.URLError, TimeoutError, ValueError) as exc:
            raise RuntimeError(f"Telegram API {method} failed: {type(exc).__name__}") from None
        if not data.get("ok"):
            raise RuntimeError(f"Telegram API {method} returned not-ok")
        return data.get("result")

    def send_message(self, chat_id: int, text: str) -> None:
        if self.dry_run:
            print(f"[dry-run -> chat {chat_id}]\n{text}\n")
            return
        self._call("sendMessage", {"chat_id": chat_id, "text": text,
                                   "disable_web_page_preview": True})

    def get_updates(self, offset: Optional[int]) -> list[dict[str, Any]]:
        payload: dict[str, Any] = {"timeout": 30, "allowed_updates": ["message"]}
        if offset is not None:
            payload["offset"] = offset
        return self._call("getUpdates", payload) or []


def parse_allowed_chat_ids(raw: str) -> set[int]:
    ids: set[int] = set()
    for part in re.split(r"[,\s]+", raw.strip()):
        if not part:
            continue
        try:
            ids.add(int(part))
        except ValueError:
            raise SystemExit(
                "TELEGRAM_ALLOWED_CHAT_IDS must be comma-separated integers") from None
    return ids


def build_bot_from_env(api_override: Any = None) -> BusTelegramBot:
    store_path = Path(os.environ.get(
        "TELEGRAM_SUBSCRIPTIONS_FILE",
        str(Path(__file__).with_name("subscriptions.json"))))
    api = api_override or BusApi(
        base_url=os.environ.get("BUS_API_BASE", DEFAULT_API_BASE),
        tdx_client_id=os.environ.get("TDX_CLIENT_ID", ""),
        tdx_client_secret=os.environ.get("TDX_CLIENT_SECRET", ""),
    )
    return BusTelegramBot(
        api=api,
        allowed_chat_ids=parse_allowed_chat_ids(
            os.environ.get("TELEGRAM_ALLOWED_CHAT_IDS", "")),
        default_city=os.environ.get("BUS_DEFAULT_CITY", DEFAULT_CITY),
        store=SubscriptionStore(store_path),
    )


def run_polling(bot: BusTelegramBot, client: TelegramClient,
                interval_secs: float) -> None:
    def push_loop() -> None:
        while True:
            try:
                for chat_id, text in bot.check_subscriptions():
                    client.send_message(chat_id, text)
            except Exception as exc:  # keep the example alive; never log secrets
                print(f"subscription check failed: {exc}", file=sys.stderr)
            time.sleep(interval_secs)

    threading.Thread(target=push_loop, daemon=True).start()
    print("taiwan-bus-info telegram bot polling (Ctrl+C to stop)", file=sys.stderr)
    offset: Optional[int] = None
    while True:
        try:
            updates = client.get_updates(offset)
        except RuntimeError as exc:
            print(str(exc), file=sys.stderr)
            time.sleep(5)
            continue
        for update in updates:
            offset = int(update["update_id"]) + 1
            message = update.get("message") or {}
            chat_id = (message.get("chat") or {}).get("id")
            text = message.get("text") or ""
            if chat_id is None or not text:
                continue
            reply = bot.handle_message(int(chat_id), text)
            if reply:
                try:
                    client.send_message(int(chat_id), reply)
                except RuntimeError as exc:
                    print(str(exc), file=sys.stderr)


def main(argv: Optional[list[str]] = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--mock", action="store_true",
                        help="offline demo with canned API data (no token needed)")
    parser.add_argument("--dry-run", nargs="?", const="/help", metavar="COMMAND",
                        help="run one command against the local API and print "
                             "the reply instead of sending it (no token needed)")
    parser.add_argument("--push-once", action="store_true",
                        help="check subscriptions once, send due pushes, exit "
                             "(for cron/systemd timers)")
    args = parser.parse_args(argv)

    if args.mock:
        bot = BusTelegramBot(MockBusApi(), allowed_chat_ids={1},
                             store=SubscriptionStore())
        for command in ("/help", "/health", "/routes 307", "/eta 307 台北車站",
                        "/nearby 25.0338 121.5645 800",
                        "/plan 台北101 > 板橋車站 18:30",
                        "/subscribe 307 台北車站 5", "/subscriptions"):
            print(f">>> {command}\n{bot.handle_message(1, command)}\n")
        for chat_id, text in bot.check_subscriptions():
            print(f"[mock push -> chat {chat_id}]\n{text}\n")
        print("[mock] second check (dedup, expect no push):",
              bot.check_subscriptions())
        return 0

    if args.dry_run is not None:
        # Local dry-run: pretend chat 1 is allowlisted; nothing is sent.
        bot = build_bot_from_env()
        bot.allowed.add(1)
        print(bot.handle_message(1, args.dry_run) or "(no reply)")
        return 0

    token = os.environ.get("TELEGRAM_BOT_TOKEN", "").strip()
    if not token:
        print("TELEGRAM_BOT_TOKEN is not set. Export it from your secret "
              "store; never commit it. See telegram/README.md.",
              file=sys.stderr)
        return 2
    bot = build_bot_from_env()
    if not bot.allowed:
        print("warning: TELEGRAM_ALLOWED_CHAT_IDS is empty; only /start and "
              "/chatid will answer until you allowlist a chat id.",
              file=sys.stderr)
    client = TelegramClient(
        token, dry_run=os.environ.get("TELEGRAM_DRY_RUN", "") == "1")
    if args.push_once:
        due = bot.check_subscriptions()
        for chat_id, text in due:
            client.send_message(chat_id, text)
        print(f"sent {len(due)} subscription push(es)")
        return 0
    interval = float(os.environ.get("TELEGRAM_SUBSCRIPTION_INTERVAL_SECS", "60"))
    try:
        run_polling(bot, client, max(15.0, interval))
    except KeyboardInterrupt:
        return 0
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
