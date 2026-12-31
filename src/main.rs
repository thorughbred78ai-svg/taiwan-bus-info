// 台灣公車資訊平台 / Taiwan Bus Information Platform
// Creator: HHHuang. License: MIT.
//
// 資料來源（2026-12-25 實測）：
//   1. 臺北市公車動態資訊開放資料（data.taipei，免金鑰）
//      https://tcgbusfs.blob.core.windows.net/blobbus/GetStop.gz 等
//      實測：GetStop 28,798 列（416 條路線、5,377 個站位）、GetRoute 791 列
//      （416 條路線）、GetBusData 即時車輛 1,449 輛、GetEstimateTime 29,415 列，
//      更新時間為當日即時。涵蓋臺北市政府核准路線（含延伸新北市路段），
//      非新北市自有市區公車全集。
//   2. 交通部 TDX 運輸資料流通服務（全台 22 縣市市區公車＋公路客運 InterCity）
//      https://tdx.transportdata.tw/api/basic/v2/Bus/...
//      實測：訪客模式（無金鑰）可讀基礎服務，但每 IP 每日上限 50 次，
//      超限回 429/401；正式使用請使用者自填 TDX Client Id/Secret。
//      金鑰只經本機服務換取 token（記憶體快取），不儲存、不記錄、不外傳
//      至 TDX 以外任何地方；亦可用環境變數 TDX_CLIENT_ID/TDX_CLIENT_SECRET。
//      實測訪客模式取得：臺北/新北/桃園/臺中/臺南/高雄/基隆/新竹/嘉義/
//      宜蘭/花蓮/臺東/澎湖/金門/連江站牌、臺北路線/即時位置/到站預估/班距。
//   2b. 新北市公車動態資訊開放資料（data.ntpc.gov.tw，免金鑰，v1.1.0 新增）
//      https://tcgbusfs.blob.core.windows.net/ntpcbus/GetStop.gz 等，
//      與臺北同型態 .gz。2026-12-25 18:41 實測：GetStop 33,435 列
//      （640 條路線、8,799 個站位）、GetRoute 1,122 列（640 條路線）、
//      GetBusData 即時車輛 1,177 輛、GetEstimateTime 34,481 列，皆 HTTP 200
//      且更新時間為當日即時。涵蓋新北市政府核准路線（含延伸臺北市路段）。
//   2c. 桃園市資料開放平台（v1.2.0 串接，免金鑰，city=TaoyuanOpen）：
//      「桃園市市區公車路線資料」資料集（政府資料開放授權第1版、每日更新）
//      https://opendata.tycg.gov.tw/datalist/6d80b18f-94fd-4811-bac2-a48d72395328
//      2026-12-25 實測實際資源端點：路線資訊 XML 469 列（457 個不重複
//      路線 ID、T 開頭桃小巴 74 列、RouteType=免費巴士 77 列）但無站序/
//      座標/班距/首末班；線型 XML 僅 2 條（1A 去/返程，86+122 個座標點）；
//      拓撲僅 104 條邊（站 ID 無名稱座標）；「市區公車動態」資料集已下架
//      （頁面 404）；data.tycg.gov.tw 文件主機 DNS 無法解析。故 TaoyuanOpen
//      只做免金鑰路線清單/搜尋、桃小巴（T 路線）與免費巴士標示、已有線型
//      的 GIS 繪製，如實標示無站序/無即時，不假裝完整路網。
//   2d. 桃園完整站序/GIS/即時（city=Taoyuan，TDX 金鑰路徑，v1.2.0 強化）：
//      StopOfRoute 站序座標、Route 路線、Shape 線型 Geometry、
//      RouteFare 票價 IsFreeBus（免費巴士）、RealTimeByFrequency 即時位置、
//      EstimatedTimeOfArrival 到站預估。桃小巴以路線名 T 開頭標示（官方
//      2026-12-02 公告全市 108 條；開放路線資訊僅含 74 列 T 路線，覆蓋
//      落差如實標示）。Shape/RouteFare 抓取失敗不阻斷站序/ETA，只標 error。
//      2026-12-25 訪客配額已用盡，TDX 桃園探測回 429/401，筆數未於當日重驗。
//   3. 地址定位：OpenStreetMap Nominatim（免金鑰）。實測地標/站名可定位，
//      門牌地址常查無結果——此時請改用地標、站牌名稱或地圖點選，不假造座標。
//
// 行程規劃為估算：步行 80m/min×1.2 路徑係數、候車用即時到站預估或班距/2、
// 乘車以站序直線距離×1.25÷18km/h＋每站停靠 0.3 分。非官方時刻表，
// 實際到達時間以業者/TDX 即時資訊為準。
//
// 上游抓取以系統 curl 子程序進行（與同系列專案一致）；靜態資料快取 6 小時、
// 即時位置/到站預估快取 30 秒；抓取失敗保留舊資料並標 stale/error。

#[cfg(feature = "mimalloc")]
service_core::define_global_allocator!();

use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Json, Response},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod ai_feature;
mod ai_status;
#[allow(dead_code)]
mod pmtiles;
const INDEX: &str = include_str!("index.html");
const ICON_192: &[u8] = include_bytes!("icon-192.png");
const ICON_512: &[u8] = include_bytes!("icon-512.png");
const ICON_MASKABLE_512: &[u8] = include_bytes!("icon-maskable-512.png");

/// PWA manifest (v1.4.0). Bilingual name; icons are original generated PNGs
/// (no external logo). lang zh-Hant with the English name in `name` too so
/// installers in either language show a meaningful title.
const MANIFEST: &str = r##"{
  "name": "台灣公車資訊平台 Taiwan Bus Information Platform",
  "short_name": "台灣公車 Bus TW",
  "description": "GIS 站牌／路線／即時公車位置與到站預估。GIS stops, routes, realtime bus positions and arrival estimates for Taiwan.",
  "lang": "zh-Hant",
  "dir": "ltr",
  "id": "/",
  "start_url": "/",
  "scope": "/",
  "display": "standalone",
  "orientation": "any",
  "background_color": "#0b4f6c",
  "theme_color": "#0b4f6c",
  "categories": ["travel", "navigation", "utilities"],
  "icons": [
    {"src": "/icon-192.png", "sizes": "192x192", "type": "image/png", "purpose": "any"},
    {"src": "/icon-512.png", "sizes": "512x512", "type": "image/png", "purpose": "any"},
    {"src": "/icon-maskable-512.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable"}
  ]
}"##;

/// Offline fallback page (bilingual; shown by the service worker when a
/// navigation fails and no cached shell is available).
const OFFLINE_HTML: &str = r#"<!DOCTYPE html>
<html lang="zh-Hant"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>離線 Offline - 台灣公車資訊平台 Taiwan Bus Information Platform</title>
<style>body{font-family:system-ui,"Noto Sans TC",sans-serif;background:#f4f6f8;color:#17242e;margin:0;padding:40px 18px;text-align:center}main{max-width:560px;margin:auto;background:#fff;border:1px solid #d8e0e7;border-radius:12px;padding:28px}button{background:#0d6e9f;color:#fff;border:0;border-radius:7px;padding:9px 16px;font:inherit;cursor:pointer}.muted{color:#5b6b78;font-size:14px}</style>
</head><body><main>
<h1>目前離線</h1>
<p>無法連線到本機公車服務。先前快取的頁面與 API 資料仍可在主畫面開啟；即時車輛與到站預估在離線時無法更新，請勿把快取資料當作即時資訊。</p>
<h2 lang="en">You are offline</h2>
<p lang="en">The local bus service cannot be reached. Previously cached pages and API data remain available from the home screen; live bus positions and arrival estimates cannot update offline, so do not treat cached data as realtime.</p>
<p class="muted">cannot_judge: realtime data unavailable offline / 離線時即時資料無法判讀</p>
<button onclick="location.href='/'">重新連線 Retry</button>
</main></body></html>"#;

/// Service worker (v1.4.0): app-shell precache, stale-while-revalidate for
/// GET /api/* and same-origin static assets, network-first navigation with
/// cached-shell / offline-page fallback, Web Push display handler.
/// Map tiles are never cached (volume + freshness); POSTs pass through.
const SERVICE_WORKER: &str = r#"
const VERSION = 'taiwan-bus-v1.4.0';
const SHELL_CACHE = VERSION + '-shell';
const API_CACHE = VERSION + '-api';
const SHELL = ['/', '/offline.html', '/manifest.webmanifest', '/icon-192.png', '/icon-512.png', '/icon-maskable-512.png'];
self.addEventListener('install', (e) => {
  e.waitUntil(caches.open(SHELL_CACHE)
    .then((c) => Promise.allSettled(SHELL.map((u) => c.add(u))))
    .then(() => self.skipWaiting()));
});
self.addEventListener('activate', (e) => {
  e.waitUntil(caches.keys()
    .then((keys) => Promise.all(keys.filter((k) => !k.startsWith(VERSION)).map((k) => caches.delete(k))))
    .then(() => self.clients.claim()));
});
function staleWhileRevalidate(req, cacheName) {
  return caches.open(cacheName).then(async (cache) => {
    const cached = await cache.match(req);
    const network = fetch(req).then((res) => {
      if (res && res.ok) cache.put(req, res.clone());
      return res;
    }).catch(() => null);
    if (cached) { network.catch(() => {}); return cached; }
    const res = await network;
    if (res) return res;
    if (new URL(req.url).pathname.startsWith('/api/')) {
      return new Response(JSON.stringify({
        error: 'offline: no cached response; realtime data cannot be judged',
        status: 'cannot_judge',
        note_zh: '離線且無快取：即時資料無法判讀',
        note_en: 'Offline with no cache: realtime data cannot be judged'
      }), { status: 503, headers: { 'Content-Type': 'application/json' } });
    }
    return new Response('offline', { status: 503 });
  });
}
self.addEventListener('fetch', (e) => {
  const req = e.request;
  if (req.method !== 'GET') return;
  const url = new URL(req.url);
  if (req.mode === 'navigate') {
    e.respondWith(fetch(req).then((res) => {
      const copy = res.clone();
      caches.open(SHELL_CACHE).then((c) => c.put('/', copy));
      return res;
    }).catch(async () => (await caches.match('/')) || caches.match('/offline.html')));
    return;
  }
  if (url.origin === self.location.origin) {
    e.respondWith(staleWhileRevalidate(req, url.pathname.startsWith('/api/') ? API_CACHE : SHELL_CACHE));
    return;
  }
  // Cross-origin: only the MapLibre library (app shell dependency) is
  // stale-while-revalidate cached; map tiles and data pass through.
  if (url.hostname === 'unpkg.com' && url.pathname.includes('maplibre-gl')) {
    e.respondWith(staleWhileRevalidate(req, SHELL_CACHE));
  }
});
self.addEventListener('push', (e) => {
  let data = {};
  try { data = e.data ? e.data.json() : {}; } catch (_) {
    data = { body: e.data ? e.data.text() : '' };
  }
  const title = data.title || '台灣公車資訊平台 Taiwan Bus';
  const options = {
    body: data.body || '有新的公車資訊。New bus information is available.',
    icon: '/icon-192.png',
    badge: '/icon-192.png',
    data: { url: data.url || '/' }
  };
  e.waitUntil(self.registration.showNotification(title, options));
});
self.addEventListener('notificationclick', (e) => {
  e.notification.close();
  const url = (e.notification.data && e.notification.data.url) || '/';
  e.waitUntil(clients.matchAll({ type: 'window', includeUncontrolled: true }).then((list) => {
    for (const c of list) { if ('focus' in c) { c.navigate(url); return c.focus(); } }
    return clients.openWindow(url);
  }));
});
"#;

/// VAPID public key from the environment (never embedded, never generated
/// here). Absent/blank means Web Push is not enabled: status cannot_judge.
fn vapid_public_key() -> Option<String> {
    std::env::var("VAPID_PUBLIC_KEY")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn push_status_json(stored: usize) -> Value {
    match vapid_public_key() {
        Some(key) => json!({
            "enabled": true,
            "status": "enabled",
            "vapid_public_key": key,
            "subscriptions_stored": stored,
            "sender": "not_implemented",
            "note_zh": "已設定 VAPID 公鑰，可訂閱；本服務僅儲存訂閱（記憶體），不外送推播，實際發送需另行部署寄送端（VAPID 私鑰勿入 repo／聊天）。",
            "note_en": "VAPID public key is set, so subscriptions are accepted; this service only stores subscriptions in memory and sends nothing. A separate sender holding the VAPID private key is required to deliver push."
        }),
        None => json!({
            "enabled": false,
            "status": "cannot_judge",
            "vapid_public_key": null,
            "subscriptions_stored": stored,
            "sender": "not_implemented",
            "note_zh": "未設定環境變數 VAPID_PUBLIC_KEY：Web Push 未啟用（cannot_judge），不會假造推播成功。訂閱端點仍可儲存訂閱（記憶體、不外送），供日後啟用。",
            "note_en": "VAPID_PUBLIC_KEY is not set: Web Push is not enabled (cannot_judge) and no delivery is faked. The subscribe endpoint still stores subscriptions in memory without sending, ready for later enablement."
        }),
    }
}

/// Validate a browser PushSubscription JSON. Returns the endpoint on success.
fn validate_push_subscription(v: &Value) -> Result<String, &'static str> {
    let endpoint = v.get("endpoint").and_then(|e| e.as_str()).unwrap_or("").trim();
    if !endpoint.starts_with("https://") || endpoint.len() > 2048 {
        return Err("endpoint must be an https URL");
    }
    let keys = v.get("keys");
    let p256dh = keys.and_then(|k| k.get("p256dh")).and_then(|x| x.as_str()).unwrap_or("");
    let auth = keys.and_then(|k| k.get("auth")).and_then(|x| x.as_str()).unwrap_or("");
    if p256dh.is_empty() || auth.is_empty() || p256dh.len() > 512 || auth.len() > 512 {
        return Err("keys.p256dh and keys.auth are required");
    }
    Ok(endpoint.to_string())
}

const STATIC_TTL_SECS: u64 = 6 * 3600;
const REALTIME_TTL_SECS: u64 = 30;
const TAIPEI_BASE: &str = "https://tcgbusfs.blob.core.windows.net/blobbus";
const NEW_TAIPEI_BASE: &str = "https://tcgbusfs.blob.core.windows.net/ntpcbus";

/// Keyless open-data datasets sharing the Taipei/New Taipei .gz schema.
/// Returns the upstream base URL for a dataset code, if it is keyless.
fn open_base(city: &str) -> Option<&'static str> {
    match city {
        "TaipeiOpen" => Some(TAIPEI_BASE),
        "NewTaipeiOpen" => Some(NEW_TAIPEI_BASE),
        _ => None,
    }
}

/// Taoyuan open-data resource downloads (verified 2026-12-25, HTTP 200 XML).
/// Route-info dataset d7a0513d-...; route/shape dataset 6d80b18f-... (the
/// dataset Frank named). Resource IDs are part of the published download URL.
const TAOYUAN_ROUTE_INFO_URL: &str = "https://opendata.tycg.gov.tw/api/dataset/d7a0513d-1a91-4ae6-a06f-fbf83190ab2a/resource/06073bd9-7ce3-4107-899a-ae63d29e0267/download";
const TAOYUAN_SHAPE_URL: &str = "https://opendata.tycg.gov.tw/api/dataset/6d80b18f-94fd-4811-bac2-a48d72395328/resource/e19274bc-558d-4f83-8db2-56ef279eecfb/download";

/// Datasets usable without a TDX key. TaoyuanOpen is keyless static only
/// (routes + available shapes; no stop sequence, no realtime).
fn is_keyless(city: &str) -> bool {
    open_base(city).is_some() || city == "TaoyuanOpen"
}

/// Honest per-dataset limitation note (zh, en), empty when not applicable.
fn dataset_limitations(city: &str) -> (&'static str, &'static str) {
    match city {
        "TaoyuanOpen" => (
            "桃園開放資料免金鑰靜態串接：路線清單、桃小巴（T 路線）／免費巴士標示與上游已有線型（實測僅 1A 雙向 2 條）。上游無站序座標、班距、首末班與即時資料，故站牌查詢、附近站牌、行程規劃與 ETA 需改用 city=Taoyuan（TDX 金鑰）或桃園官方公車動態網站；開放路線資訊含 74 列 T 路線，官方公告桃小巴全市 108 條，覆蓋落差以上游為準。",
            "Keyless Taoyuan open-data static integration: route list, Tao Xiao Ba (T-route) / free-bus badges, and upstream shapes where present (verified: only route 1A, both directions). Upstream has no stop-sequence coordinates, headways, first/last bus or realtime data, so stop search, nearby stops, trip planning and ETAs need city=Taoyuan (TDX key) or the official Taoyuan bus site. The open route list contains 74 T-route rows versus 108 Tao Xiao Ba routes announced by the city; upstream coverage prevails.",
        ),
        "Taoyuan" => (
            "桃園完整站序／GIS 線型／票價 IsFreeBus／即時位置與 ETA 經 TDX（使用者金鑰；訪客配額極低）。桃小巴以 T 開頭路線名標示，免費巴士以 RouteFare IsFreeBus 標示；Shape／RouteFare 抓取失敗時只標 error，不阻斷站序與 ETA。",
            "Full Taoyuan stop sequence, GIS shapes, RouteFare IsFreeBus, realtime positions and ETAs come via TDX (user key; tiny guest quota). Tao Xiao Ba is badged by T-prefixed route name and free buses by RouteFare IsFreeBus; Shape/RouteFare failures are flagged in error without blocking stops or ETAs.",
        ),
        _ => ("", ""),
    }
}
const TDX_BASE: &str = "https://tdx.transportdata.tw/api/basic";
const TDX_TOKEN_URL: &str =
    "https://tdx.transportdata.tw/auth/realms/TDXConnect/protocol/openid-connect/token";
const BROWSER_UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36";
const APP_UA: &str = "taiwan-bus-info/1.2 (open source; contact via GitHub)";

// (code, zh, en, center lat, center lon)
const CITIES: &[(&str, &str, &str, f64, f64)] = &[
    ("TaipeiOpen", "臺北公車開放資料（免金鑰）", "Taipei open data (no key)", 25.033, 121.565),
    ("NewTaipeiOpen", "新北公車開放資料（免金鑰）", "New Taipei open data (no key)", 25.012, 121.465),
    ("TaoyuanOpen", "桃園公車開放資料（免金鑰靜態：路線／桃小巴／線型）", "Taoyuan open data (keyless static: routes / Tao Xiao Ba / shapes)", 24.994, 121.301),
    ("Taipei", "臺北市（TDX）", "Taipei (TDX)", 25.033, 121.565),
    ("NewTaipei", "新北市（TDX）", "New Taipei (TDX)", 25.012, 121.465),
    ("Taoyuan", "桃園市（TDX：站序／GIS／即時 ETA）", "Taoyuan (TDX: stops / GIS / realtime ETA)", 24.994, 121.301),
    ("Taichung", "臺中市（TDX）", "Taichung (TDX)", 24.138, 120.686),
    ("Tainan", "臺南市（TDX）", "Tainan (TDX)", 22.999, 120.227),
    ("Kaohsiung", "高雄市（TDX）", "Kaohsiung (TDX)", 22.627, 120.301),
    ("Keelung", "基隆市（TDX）", "Keelung (TDX)", 25.128, 121.742),
    ("Hsinchu", "新竹市（TDX）", "Hsinchu City (TDX)", 24.804, 120.971),
    ("HsinchuCounty", "新竹縣（TDX）", "Hsinchu County (TDX)", 24.839, 121.012),
    ("MiaoliCounty", "苗栗縣（TDX）", "Miaoli County (TDX)", 24.560, 120.821),
    ("ChanghuaCounty", "彰化縣（TDX）", "Changhua County (TDX)", 24.052, 120.516),
    ("NantouCounty", "南投縣（TDX）", "Nantou County (TDX)", 23.961, 120.972),
    ("YunlinCounty", "雲林縣（TDX）", "Yunlin County (TDX)", 23.709, 120.431),
    ("ChiayiCounty", "嘉義縣（TDX）", "Chiayi County (TDX)", 23.452, 120.255),
    ("Chiayi", "嘉義市（TDX）", "Chiayi City (TDX)", 23.480, 120.449),
    ("PingtungCounty", "屏東縣（TDX）", "Pingtung County (TDX)", 22.551, 120.549),
    ("YilanCounty", "宜蘭縣（TDX）", "Yilan County (TDX)", 24.702, 121.737),
    ("HualienCounty", "花蓮縣（TDX）", "Hualien County (TDX)", 23.973, 121.601),
    ("TaitungCounty", "臺東縣（TDX）", "Taitung County (TDX)", 22.758, 121.144),
    ("PenghuCounty", "澎湖縣（TDX）", "Penghu County (TDX)", 23.571, 119.579),
    ("KinmenCounty", "金門縣（TDX）", "Kinmen County (TDX)", 24.437, 118.318),
    ("LienchiangCounty", "連江縣（TDX）", "Lienchiang County (TDX)", 26.160, 119.951),
    ("InterCity", "公路客運（TDX）", "Intercity highway bus (TDX)", 23.700, 120.900),
];

fn city_meta(code: &str) -> Option<&'static (&'static str, &'static str, &'static str, f64, f64)> {
    CITIES.iter().find(|c| c.0 == code)
}

// ---------- 22-county official directory ----------
// (county code, name_zh, name_en, dataset code in this platform,
//  access badges, official site name_zh, official URL, note_zh, note_en)
// Access badges: "keyless_live" = keyless realtime integration in this
// platform; "keyless_static" = keyless static routes/shapes only (no stop
// sequence or realtime, Taoyuan); "tdx_key" = in-platform via a
// user-supplied TDX key;
// "official_site" = official county query website (link only, no scraping
// of undocumented APIs). Official links were verified 2026-12-25 against
// the MOTC Highway Bureau city-bus directory
// (https://www.taiwanbus.tw/eBUSPage/link3.aspx) and fetched individually;
// the Tainan site (2384.tainan.gov.tw) reset direct fetches from the test
// host but is the URL published by both that directory and the Tainan
// Public Transportation Office.
type DirectoryEntry = (
    &'static str, &'static str, &'static str, &'static str,
    &'static [&'static str], &'static str, &'static str,
    &'static str, &'static str,
);
const DIRECTORY: &[DirectoryEntry] = &[
    ("Taipei", "臺北市", "Taipei City", "TaipeiOpen", &["keyless_live", "official_site"], "大臺北公車", "https://ebus.gov.taipei/", "免金鑰即時串接（臺北核准路線，含延伸新北路段）", "Keyless realtime integration (Taipei-licensed routes, incl. extensions into New Taipei)"),
    ("NewTaipei", "新北市", "New Taipei City", "NewTaipeiOpen", &["keyless_live", "official_site"], "新北市政府公車動態資訊系統", "https://e-bus.ntpc.gov.tw", "免金鑰即時串接（新北核准路線，含延伸臺北路段）", "Keyless realtime integration (New Taipei-licensed routes, incl. extensions into Taipei)"),
    ("Taoyuan", "桃園市", "Taoyuan City", "TaoyuanOpen", &["keyless_static", "tdx_key", "official_site"], "桃園市公車動態資訊系統", "https://ebus.tycg.gov.tw/ebus/", "免金鑰靜態串接桃園開放資料（city=TaoyuanOpen：469 列路線、桃小巴 T 路線／免費巴士標示、已有線型實測僅 1A 雙向）；站序／站牌 GIS／即時 ETA 用 city=Taoyuan（TDX 金鑰）或官方網站", "Keyless static Taoyuan open data (city=TaoyuanOpen: 469 route rows, Tao Xiao Ba T-route / free-bus badges, upstream shapes verified only for 1A both directions); stop sequence, stop GIS and realtime ETAs via city=Taoyuan (TDX key) or the official site"),
    ("Taichung", "臺中市", "Taichung City", "Taichung", &["tdx_key", "official_site"], "臺中即時公車動態資訊", "https://citybus.taichung.gov.tw/", "本平台需 TDX 金鑰；未授權不串接市府 API", "TDX key in this platform; city API not integrated without authorization"),
    ("Tainan", "臺南市", "Tainan City", "Tainan", &["tdx_key", "official_site"], "大臺南公車", "https://2384.tainan.gov.tw/NewTNBusWeb/", "本平台需 TDX 金鑰（臺南資料介接 TDX）", "TDX key in this platform (Tainan data feeds TDX)"),
    ("Kaohsiung", "高雄市", "Kaohsiung City", "Kaohsiung", &["tdx_key", "official_site"], "高雄市公車動態資訊", "https://ibusplus.tbkc.gov.tw/routeSearch", "本平台需 TDX 金鑰", "TDX key in this platform"),
    ("Keelung", "基隆市", "Keelung City", "Keelung", &["tdx_key", "official_site"], "基隆市公共汽車管理處", "https://www.klcba.gov.tw/", "本平台需 TDX 金鑰", "TDX key in this platform"),
    ("Hsinchu", "新竹市", "Hsinchu City", "Hsinchu", &["tdx_key", "official_site"], "竹塹交通資訊網", "https://hisatisfy.hccg.gov.tw/ibusWeb/", "本平台需 TDX 金鑰", "TDX key in this platform"),
    ("HsinchuCounty", "新竹縣", "Hsinchu County", "HsinchuCounty", &["tdx_key", "official_site"], "新竹縣智慧公車便民查詢網", "https://ibus.hsinchu.gov.tw/", "本平台需 TDX 金鑰", "TDX key in this platform"),
    ("MiaoliCounty", "苗栗縣", "Miaoli County", "MiaoliCounty", &["tdx_key", "official_site"], "苗栗縣政府交通工務處", "https://www.miaoli.gov.tw/public_works/", "本平台需 TDX 金鑰；官方連結為主管機關頁", "TDX key in this platform; official link is the authority page"),
    ("ChanghuaCounty", "彰化縣", "Changhua County", "ChanghuaCounty", &["tdx_key", "official_site"], "彰化公車-eBus動態資訊系統", "https://chbus.chcg.gov.tw/", "本平台需 TDX 金鑰", "TDX key in this platform"),
    ("NantouCounty", "南投縣", "Nantou County", "NantouCounty", &["tdx_key", "official_site"], "南投縣政府交通指南", "https://www.nantou.gov.tw/big5/introduction-transportation_guide.php", "本平台需 TDX 金鑰；官方連結為縣府交通指南", "TDX key in this platform; official link is the county transport guide"),
    ("YunlinCounty", "雲林縣", "Yunlin County", "YunlinCounty", &["tdx_key", "official_site"], "雲林縣公車動態系統", "https://ebus.yunlin.gov.tw/ibusWeb/", "本平台需 TDX 金鑰", "TDX key in this platform"),
    ("ChiayiCounty", "嘉義縣", "Chiayi County", "ChiayiCounty", &["tdx_key", "official_site"], "嘉義縣公共汽車管理處", "https://bus.cyhg.gov.tw/Default.aspx", "本平台需 TDX 金鑰", "TDX key in this platform"),
    ("Chiayi", "嘉義市", "Chiayi City", "Chiayi", &["tdx_key", "official_site"], "嘉義市政府交通處", "https://traffic.chiayi.gov.tw/cp.aspx?n=4138#bus-timely", "本平台需 TDX 金鑰", "TDX key in this platform"),
    ("PingtungCounty", "屏東縣", "Pingtung County", "PingtungCounty", &["tdx_key", "official_site"], "屏東縣政府即時交通資訊網", "https://ebus.pthg.gov.tw/", "本平台需 TDX 金鑰", "TDX key in this platform"),
    ("YilanCounty", "宜蘭縣", "Yilan County", "YilanCounty", &["tdx_key", "official_site"], "宜蘭縣政府交通處", "https://trp.e-land.gov.tw/", "本平台需 TDX 金鑰；官方連結為主管機關頁", "TDX key in this platform; official link is the authority page"),
    ("HualienCounty", "花蓮縣", "Hualien County", "HualienCounty", &["tdx_key", "official_site"], "花蓮交通E點通", "https://traffic.hl.gov.tw/", "本平台需 TDX 金鑰", "TDX key in this platform"),
    ("TaitungCounty", "臺東縣", "Taitung County", "TaitungCounty", &["tdx_key", "official_site"], "臺東縣觀光資訊網（交通）", "https://tour.taitung.gov.tw/zh-tw/traffic/taitung", "本平台需 TDX 金鑰", "TDX key in this platform"),
    ("PenghuCounty", "澎湖縣", "Penghu County", "PenghuCounty", &["tdx_key", "official_site"], "澎湖縣政府公共車船管理處", "https://www.penghu.gov.tw/phpto/index.jsp", "本平台需 TDX 金鑰", "TDX key in this platform"),
    ("KinmenCounty", "金門縣", "Kinmen County", "KinmenCounty", &["tdx_key", "official_site"], "金門縣政府公共車船管理處", "https://bus.kinmen.gov.tw/", "本平台需 TDX 金鑰", "TDX key in this platform"),
    ("LienchiangCounty", "連江縣", "Lienchiang County", "LienchiangCounty", &["tdx_key", "official_site"], "縣營馬祖日報社網站（時刻表）", "https://www.matsu-news.gov.tw", "本平台需 TDX 金鑰；官方時刻表見馬祖日報社網站", "TDX key in this platform; official timetable via the Matsu Daily News site"),
];

// ---------- model ----------

#[derive(Clone, Debug, Serialize)]
struct StopOnRoute {
    stop_id: String,
    station_id: String,
    name_zh: String,
    name_en: String,
    lat: f64,
    lon: f64,
    address: String,
    route_id: String,
    direction: i64, // 0 outbound, 1 return, 2 loop/unknown
    seq: i64,
}

#[derive(Clone, Debug, Serialize)]
struct RouteInfo {
    route_id: String,
    name_zh: String,
    name_en: String,
    departure_zh: String,
    departure_en: String,
    destination_zh: String,
    destination_en: String,
    operator_zh: String,
    first_bus: String,  // "HH:MM" outbound (may be empty)
    last_bus: String,
    first_bus_back: String,
    last_bus_back: String,
    headway_text: String,
    headway_avg_mins: Option<f64>,
    ticket_zh: String,
    ticket_en: String,
    /// Free bus: Taoyuan open RouteType=免費巴士, or TDX RouteFare IsFreeBus.
    is_free_bus: bool,
    /// Tao Xiao Ba (桃小巴): Taoyuan T-prefixed route name.
    is_taoyuan_minibus: bool,
    route_type: String,
    #[serde(skip)]
    subroute_ids: Vec<String>,
}

/// Route shape polyline (WKT LINESTRING parsed to lat/lon points).
#[derive(Clone, Debug, Serialize)]
struct RouteShape {
    route_id: String,
    subroute_id: String,
    direction: i64,
    points: Vec<(f64, f64)>, // (lat, lon)
}

#[derive(Clone, Debug, Serialize)]
struct BusPos {
    plate: String,
    route_id: String,
    subroute_id: String,
    route_name_zh: String,
    direction: i64,
    lat: f64,
    lon: f64,
    speed: f64,
    azimuth: f64,
    time: String,
    duty: String,
}

#[derive(Clone, Debug, Serialize)]
struct Eta {
    route_id: String,
    stop_id: String,
    direction: i64,
    estimate_secs: Option<i64>,
    status_code: i64,
}

#[derive(Clone)]
struct Dataset {
    city: String,
    source: String, // taipei_open | new_taipei_open | taoyuan_open | tdx | tdx_guest
    static_at: Instant,
    static_time_text: String,
    stops: Vec<StopOnRoute>,
    routes: Vec<RouteInfo>,
    shapes: Vec<RouteShape>,
    realtime: Vec<BusPos>,
    eta: Vec<Eta>,
    realtime_at: Option<Instant>,
    realtime_time_text: String,
    error: String,
    // (route_id, direction) -> indices into stops sorted by seq
    index: HashMap<(String, i64), Vec<usize>>,
}

impl Dataset {
    fn build_index(&mut self) {
        let mut idx: HashMap<(String, i64), Vec<usize>> = HashMap::new();
        for (i, s) in self.stops.iter().enumerate() {
            idx.entry((s.route_id.clone(), s.direction)).or_default().push(i);
        }
        for v in idx.values_mut() {
            v.sort_by_key(|&i| self.stops[i].seq);
            v.dedup_by(|a, b| self.stops[*a].stop_id == self.stops[*b].stop_id && self.stops[*a].seq == self.stops[*b].seq);
        }
        self.index = idx;
    }
    fn route(&self, route_id: &str) -> Option<&RouteInfo> {
        self.routes.iter().find(|r| r.route_id == route_id)
    }
    fn summary(&self) -> Value {
        let stations: HashSet<&str> = self.stops.iter().map(|s| s.station_id.as_str()).filter(|s| !s.is_empty()).collect();
        let names: HashSet<&str> = self.stops.iter().map(|s| s.name_zh.as_str()).collect();
        json!({
            "city": self.city,
            "source": self.source,
            "static_time": self.static_time_text,
            "realtime_time": self.realtime_time_text,
            "counts": {
                "stop_on_route": self.stops.len(),
                "stations": stations.len(),
                "stop_names": names.len(),
                "routes": self.routes.len(),
                "shapes": self.shapes.len(),
                "shape_points": self.shapes.iter().map(|s| s.points.len()).sum::<usize>(),
                "free_bus_routes": self.routes.iter().filter(|r| r.is_free_bus).count(),
                "taoyuan_minibus_routes": self.routes.iter().filter(|r| r.is_taoyuan_minibus).count(),
                "realtime_buses": self.realtime.len(),
                "eta_rows": self.eta.len(),
            },
            "limitations_zh": dataset_limitations(&self.city).0,
            "limitations_en": dataset_limitations(&self.city).1,
            "error": self.error,
        })
    }
}

#[derive(Clone)]
struct App {
    cache: Arc<Mutex<HashMap<String, Arc<Dataset>>>>,
    tokens: Arc<Mutex<HashMap<u64, (String, Instant)>>>,
    geocode_cache: Arc<Mutex<HashMap<String, Value>>>,
    /// Web Push subscriptions (endpoint -> subscription JSON), memory only.
    /// Stored for a future sender; this service never sends push itself.
    push_subs: Arc<Mutex<HashMap<String, Value>>>,
}

fn now_epoch() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Minutes since midnight, Asia/Taipei (UTC+8, no DST).
fn taipei_now_mins() -> i64 {
    ((now_epoch() + 8 * 3600).rem_euclid(86400)) / 60
}

fn fmt_clock(total_mins: f64) -> String {
    let m = total_mins.round() as i64;
    let day = m.div_euclid(1440);
    let mm = m.rem_euclid(1440);
    if day > 0 {
        format!("{:02}:{:02}+{}d", mm / 60, mm % 60, day)
    } else {
        format!("{:02}:{:02}", mm / 60, mm % 60)
    }
}

fn parse_hhmm(s: &str) -> Option<i64> {
    let s = s.trim();
    if let Some((h, m)) = s.split_once(':') {
        return Some(h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?);
    }
    if s.len() == 4 && s.chars().all(|c| c.is_ascii_digit()) {
        return Some(s[..2].parse::<i64>().ok()? * 60 + s[2..].parse::<i64>().ok()?);
    }
    None
}

fn fmt_hhmm4(s: &str) -> String {
    match parse_hhmm(s) {
        Some(m) => format!("{:02}:{:02}", m / 60, m % 60),
        None => String::new(),
    }
}

fn haversine_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6_371_000.0;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().asin()
}

/// Taipei headway code "0406" means every 4-6 minutes; "0715" = 7-15.
fn parse_headway_code(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.len() == 4 && s.chars().all(|c| c.is_ascii_digit()) {
        let a: f64 = s[..2].parse().ok()?;
        let b: f64 = s[2..].parse().ok()?;
        if a > 0.0 && b >= a {
            return Some((a + b) / 2.0);
        }
    }
    None
}

fn eta_label(code: i64) -> (&'static str, &'static str) {
    // Taipei EstimateTime negative codes / TDX StopStatus share similar meaning.
    match code {
        -1 | 1 => ("尚未發車", "Not departed yet"),
        -2 | 2 => ("交管不停靠", "Skipped due to traffic control"),
        -3 | 3 => ("末班車已過", "Last bus has passed"),
        -4 | 4 => ("今日未營運", "Not in service today"),
        _ => ("無預估", "No estimate"),
    }
}

// ---------- upstream fetch via curl ----------

fn curl_config_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ")
}

/// Fetch URL with curl. Headers/post data go through a stdin config file so
/// credentials never appear in the process argument list.
async fn curl_fetch(url: &str, headers: &[(&str, &str)], post_data: Option<&str>, timeout_secs: u64) -> Result<(u16, Vec<u8>), String> {
    let mut cfg = String::new();
    cfg.push_str("silent\nshow-error\nlocation\n");
    cfg.push_str(&format!("max-time = {}\n", timeout_secs));
    cfg.push_str(&format!("user-agent = \"{}\"\n", curl_config_escape(BROWSER_UA)));
    cfg.push_str("write-out = \"\\n__HTTP_STATUS__:%{http_code}\"\n");
    for (k, v) in headers {
        cfg.push_str(&format!("header = \"{}: {}\"\n", curl_config_escape(k), curl_config_escape(v)));
    }
    if let Some(data) = post_data {
        cfg.push_str(&format!("data = \"{}\"\n", curl_config_escape(data)));
    }
    cfg.push_str(&format!("url = \"{}\"\n", curl_config_escape(url)));
    let mut child = tokio::process::Command::new("curl")
        .args(["-K", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl spawn failed: {e}"))?;
    {
        use tokio::io::AsyncWriteExt;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(cfg.as_bytes()).await;
        }
    }
    let out = child.wait_with_output().await.map_err(|e| format!("curl wait failed: {e}"))?;
    let mut body = out.stdout;
    let marker = b"\n__HTTP_STATUS__:";
    let mut status: u16 = 0;
    if let Some(pos) = body.windows(marker.len()).rposition(|w| w == marker) {
        let tail = String::from_utf8_lossy(&body[pos + marker.len()..]).trim().to_string();
        status = tail.parse().unwrap_or(0);
        body.truncate(pos);
    }
    if body.is_empty() && status == 0 {
        return Err(format!(
            "upstream empty response (curl exit {:?}): {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok((status, body))
}

async fn curl_json(url: &str, headers: &[(&str, &str)]) -> Result<Value, String> {
    let (status, body) = curl_fetch(url, headers, None, 60).await?;
    if status != 200 {
        let text = String::from_utf8_lossy(&body);
        let hint = if status == 429 || status == 401 {
            " (TDX guest limit is 50 requests/day/IP; supply your own TDX Client Id/Secret)"
        } else {
            ""
        };
        return Err(format!("upstream HTTP {status}{hint}: {}", text.chars().take(200).collect::<String>()));
    }
    serde_json::from_slice(&body).map_err(|e| format!("upstream json parse: {e}"))
}

async fn curl_gzip_json(url: &str) -> Result<Value, String> {
    let (status, body) = curl_fetch(url, &[], None, 90).await?;
    if status != 200 {
        return Err(format!("upstream HTTP {status} for {url}"));
    }
    let mut dec = flate2::read::GzDecoder::new(&body[..]);
    let mut text = String::new();
    dec.read_to_string(&mut text).map_err(|e| format!("gzip decode: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("upstream json parse: {e}"))
}

fn v_str(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}
fn v_f64(v: &Value, key: &str) -> f64 {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0.0),
        _ => 0.0,
    }
}
fn v_i64(v: &Value, key: &str) -> i64 {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}
fn name_pair(v: &Value, key: &str) -> (String, String) {
    match v.get(key) {
        Some(obj) => (v_str(obj, "Zh_tw"), v_str(obj, "En")),
        None => (String::new(), String::new()),
    }
}

// ---------- Taipei open data (no key) ----------

fn parse_taipei_static(stop_json: &Value, route_json: &Value) -> (Vec<StopOnRoute>, Vec<RouteInfo>, String) {
    let update = stop_json
        .get("EssentialInfo")
        .map(|e| v_str(e, "UpdateTime"))
        .unwrap_or_default();
    let mut stops = Vec::new();
    if let Some(rows) = stop_json.get("BusInfo").and_then(|v| v.as_array()) {
        for r in rows {
            let lat = v_f64(r, "latitude");
            let lon = v_f64(r, "longitude");
            if lat == 0.0 || lon == 0.0 {
                continue;
            }
            stops.push(StopOnRoute {
                stop_id: v_str(r, "Id"),
                station_id: v_str(r, "stopLocationId"),
                name_zh: v_str(r, "nameZh"),
                name_en: v_str(r, "nameEn"),
                lat,
                lon,
                address: v_str(r, "address"),
                route_id: v_str(r, "routeId"),
                direction: v_i64(r, "goBack"),
                seq: v_i64(r, "seqNo"),
            });
        }
    }
    let mut routes: Vec<RouteInfo> = Vec::new();
    let mut by_id: HashMap<String, usize> = HashMap::new();
    if let Some(rows) = route_json.get("BusInfo").and_then(|v| v.as_array()) {
        for r in rows {
            let rid = v_str(r, "Id");
            let sub = v_str(r, "pathAttributeId");
            if let Some(&i) = by_id.get(&rid) {
                if !sub.is_empty() && !routes[i].subroute_ids.contains(&sub) {
                    routes[i].subroute_ids.push(sub);
                }
                // Fill fields the first variant may lack (e.g. headway).
                if routes[i].headway_avg_mins.is_none() {
                    let peak = parse_headway_code(&v_str(r, "peakHeadway"));
                    let off = parse_headway_code(&v_str(r, "offPeakHeadway"));
                    routes[i].headway_avg_mins = match (peak, off) {
                        (Some(a), Some(b)) => Some((a + b) / 2.0),
                        (a, b) => a.or(b),
                    };
                }
                if routes[i].headway_text.is_empty() && !v_str(r, "headwayDesc").is_empty() {
                    routes[i].headway_text = v_str(r, "headwayDesc");
                }
                if routes[i].first_bus.is_empty() {
                    routes[i].first_bus = fmt_hhmm4(&v_str(r, "goFirstBusTime"));
                }
                if routes[i].last_bus.is_empty() {
                    routes[i].last_bus = fmt_hhmm4(&v_str(r, "goLastBusTime"));
                }
                continue;
            }
            let peak = parse_headway_code(&v_str(r, "peakHeadway"));
            let off = parse_headway_code(&v_str(r, "offPeakHeadway"));
            let headway_avg = match (peak, off) {
                (Some(a), Some(b)) => Some((a + b) / 2.0),
                (a, b) => a.or(b),
            };
            let headway_text = {
                let p = v_str(r, "peakHeadway");
                let o = v_str(r, "offPeakHeadway");
                let desc = v_str(r, "headwayDesc");
                let mut t = String::new();
                if p.len() == 4 {
                    t.push_str(&format!("尖峰 {}-{} 分", &p[..2], &p[2..]));
                }
                if o.len() == 4 {
                    if !t.is_empty() { t.push_str("；"); }
                    t.push_str(&format!("離峰 {}-{} 分", &o[..2], &o[2..]));
                }
                if !desc.is_empty() {
                    if !t.is_empty() { t.push_str("；"); }
                    t.push_str(&desc);
                }
                t
            };
            by_id.insert(rid.clone(), routes.len());
            routes.push(RouteInfo {
                route_id: rid,
                name_zh: v_str(r, "nameZh"),
                name_en: v_str(r, "nameEn"),
                departure_zh: v_str(r, "departureZh"),
                departure_en: v_str(r, "departureEn"),
                destination_zh: v_str(r, "destinationZh"),
                destination_en: v_str(r, "destinationEn"),
                operator_zh: v_str(r, "providerName"),
                first_bus: fmt_hhmm4(&v_str(r, "goFirstBusTime")),
                last_bus: fmt_hhmm4(&v_str(r, "goLastBusTime")),
                first_bus_back: fmt_hhmm4(&v_str(r, "backFirstBusTime")),
                last_bus_back: fmt_hhmm4(&v_str(r, "backLastBusTime")),
                headway_text,
                headway_avg_mins: headway_avg,
                ticket_zh: v_str(r, "ticketPriceDescriptionZh"),
                ticket_en: v_str(r, "ticketPriceDescriptionEn"),
                is_free_bus: false,
                is_taoyuan_minibus: false,
                route_type: String::new(),
                subroute_ids: if sub.is_empty() { vec![] } else { vec![sub] },
            });
        }
    }
    routes.sort_by(|a, b| a.name_zh.cmp(&b.name_zh));
    (stops, routes, update)
}

fn parse_taipei_realtime(
    bus_json: &Value,
    eta_json: &Value,
    sub_to_route: &HashMap<String, String>,
    stop_dir: &HashMap<(String, String), i64>,
) -> (Vec<BusPos>, Vec<Eta>, String) {
    let update = bus_json
        .get("EssentialInfo")
        .map(|e| v_str(e, "UpdateTime"))
        .unwrap_or_default();
    let mut buses = Vec::new();
    if let Some(rows) = bus_json.get("BusInfo").and_then(|v| v.as_array()) {
        for r in rows {
            let lat = v_f64(r, "Latitude");
            let lon = v_f64(r, "Longitude");
            if lat == 0.0 || lon == 0.0 {
                continue;
            }
            let sub = v_str(r, "RouteID");
            let route_id = sub_to_route.get(&sub).cloned().unwrap_or_else(|| sub.clone());
            buses.push(BusPos {
                plate: v_str(r, "BusID"),
                route_id,
                subroute_id: sub,
                route_name_zh: String::new(),
                direction: v_i64(r, "GoBack"),
                lat,
                lon,
                speed: v_f64(r, "Speed"),
                azimuth: v_f64(r, "Azimuth"),
                time: v_str(r, "DataTime"),
                duty: v_str(r, "DutyStatus"),
            });
        }
    }
    let mut eta = Vec::new();
    if let Some(rows) = eta_json.get("BusInfo").and_then(|v| v.as_array()) {
        for r in rows {
            let est = v_i64(r, "EstimateTime");
            // EstimateTime GoBack is not a pure direction: 0 outbound,
            // 1 return, 2 not departed yet, 3 last bus departed (official
            // API doc), and live rows also carry 2 with a positive estimate
            // and 0 on return stops. The stop-on-route record has exactly
            // one direction, so derive direction from it when known.
            let route_id = v_str(r, "RouteID");
            let stop_id = v_str(r, "StopID");
            let go_back = v_i64(r, "GoBack");
            let direction = stop_dir
                .get(&(route_id.clone(), stop_id.clone()))
                .copied()
                .unwrap_or(if go_back == 0 || go_back == 1 { go_back } else { 2 });
            eta.push(Eta {
                route_id,
                stop_id,
                direction,
                estimate_secs: if est >= 0 { Some(est) } else { None },
                status_code: if est >= 0 { 0 } else { est },
            });
        }
    }
    (buses, eta, update)
}

async fn load_open_static(base: &str) -> Result<(Vec<StopOnRoute>, Vec<RouteInfo>, String), String> {
    let stop_json = curl_gzip_json(&format!("{base}/GetStop.gz")).await?;
    let route_json = curl_gzip_json(&format!("{base}/GetRoute.gz")).await?;
    Ok(parse_taipei_static(&stop_json, &route_json))
}

async fn load_open_realtime(
    base: &str,
    routes: &[RouteInfo],
    stops: &[StopOnRoute],
) -> Result<(Vec<BusPos>, Vec<Eta>, String), String> {
    let mut sub_to_route: HashMap<String, String> = HashMap::new();
    for r in routes {
        for s in &r.subroute_ids {
            sub_to_route.insert(s.clone(), r.route_id.clone());
        }
    }
    let stop_dir: HashMap<(String, String), i64> = stops
        .iter()
        .map(|s| ((s.route_id.clone(), s.stop_id.clone()), s.direction))
        .collect();
    let bus_json = curl_gzip_json(&format!("{base}/GetBusData.gz")).await?;
    let eta_json = curl_gzip_json(&format!("{base}/GetEstimateTime.gz")).await?;
    Ok(parse_taipei_realtime(&bus_json, &eta_json, &sub_to_route, &stop_dir))
}

// ---------- Taoyuan open data (keyless static, v1.2.0) ----------

/// Tao Xiao Ba (桃小巴) routes are T-prefixed (T101, T302, T512A, ...).
fn is_taoyuan_minibus_name(name: &str) -> bool {
    let mut chars = name.trim().chars();
    matches!(chars.next(), Some('T')) && matches!(chars.next(), Some(c) if c.is_ascii_digit())
}

/// Parse a WKT LINESTRING / MULTILINESTRING geometry ("lon lat,lon lat,...")
/// into (lat, lon) points. Invalid or empty geometry yields no points.
fn parse_linestring(geometry: &str) -> Vec<(f64, f64)> {
    let mut points = Vec::new();
    // Keep only the coordinate payload inside the outermost parentheses.
    let inner = match (geometry.find('('), geometry.rfind(')')) {
        (Some(a), Some(b)) if b > a => &geometry[a + 1..b],
        _ => geometry,
    };
    for pair in inner.split(',') {
        let nums: Vec<f64> = pair
            .trim_matches(|c| c == '(' || c == ')' || c == ' ')
            .split_whitespace()
            .filter_map(|t| t.parse::<f64>().ok())
            .collect();
        if nums.len() >= 2 {
            let (lon, lat) = (nums[0], nums[1]);
            if lat != 0.0 && lon != 0.0 && (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon) {
                points.push((lat, lon));
            }
        }
    }
    points
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Text of the first `<tag>...</tag>` in a block (no nested same-tag support;
/// the Taoyuan XML resources are flat records, verified 2026-12-25).
fn xml_tag(block: &str, tag: &str) -> String {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    match (block.find(&open), block.find(&close)) {
        (Some(a), Some(b)) if b > a + open.len() => {
            xml_unescape(block[a + open.len()..b].trim())
        }
        _ => String::new(),
    }
}

/// Split flat XML records: `<Route>...</Route>` etc.
fn xml_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(a) = rest.find(&open) {
        let after = &rest[a + open.len()..];
        match after.find(&close) {
            Some(b) => {
                out.push(&after[..b]);
                rest = &after[b + close.len()..];
            }
            None => break,
        }
    }
    out
}

/// Parse Taoyuan route-info XML (469 rows verified) + shape XML (2 shapes).
/// Duplicate route IDs (same route, different ProviderId) are merged, keeping
/// the first record. No stops: upstream has no stop-sequence coordinates.
fn parse_taoyuan_open(route_xml: &str, shape_xml: &str) -> (Vec<RouteInfo>, Vec<RouteShape>) {
    let mut routes: Vec<RouteInfo> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for block in xml_blocks(route_xml, "Route") {
        let route_id = xml_tag(block, "ID");
        let name = xml_tag(block, "nameZh");
        if route_id.is_empty() || name.is_empty() || !seen.insert(route_id.clone()) {
            continue;
        }
        let route_type = xml_tag(block, "RouteType");
        let is_free = route_type == "免費巴士";
        let is_minibus = is_taoyuan_minibus_name(&name);
        let provider = xml_tag(block, "ProviderId");
        routes.push(RouteInfo {
            route_id,
            name_zh: name.clone(),
            name_en: name,
            departure_zh: xml_tag(block, "departureZh"),
            departure_en: String::new(),
            destination_zh: xml_tag(block, "destinationZh"),
            destination_en: String::new(),
            // Upstream gives only a numeric ProviderId; do not invent a name.
            operator_zh: if provider.is_empty() { String::new() } else { format!("業者代碼 {provider}") },
            first_bus: String::new(),
            last_bus: String::new(),
            first_bus_back: String::new(),
            last_bus_back: String::new(),
            headway_text: String::new(),
            headway_avg_mins: None,
            ticket_zh: if is_free {
                "免費巴士".to_string()
            } else if is_minibus {
                "桃小巴（市民卡免費優惠以官方公告為準）".to_string()
            } else {
                String::new()
            },
            ticket_en: if is_free {
                "Free bus".to_string()
            } else if is_minibus {
                "Tao Xiao Ba (citizen-card free offer per official announcement)".to_string()
            } else {
                String::new()
            },
            is_free_bus: is_free,
            is_taoyuan_minibus: is_minibus,
            route_type,
            subroute_ids: vec![],
        });
    }
    routes.sort_by(|a, b| a.name_zh.cmp(&b.name_zh));
    let mut shapes = Vec::new();
    for block in xml_blocks(shape_xml, "Shape") {
        let points = parse_linestring(&xml_tag(block, "Geometry"));
        if points.len() < 2 {
            continue;
        }
        shapes.push(RouteShape {
            route_id: xml_tag(block, "RouteID"),
            subroute_id: xml_tag(block, "SubRouteID"),
            direction: xml_tag(block, "Direction").parse().unwrap_or(0),
            points,
        });
    }
    (routes, shapes)
}

async fn load_taoyuan_open() -> Result<(Vec<RouteInfo>, Vec<RouteShape>, String), String> {
    let (status, body) = curl_fetch(TAOYUAN_ROUTE_INFO_URL, &[], None, 60).await?;
    if status != 200 {
        return Err(format!("Taoyuan route-info upstream HTTP {status}"));
    }
    let route_xml = String::from_utf8_lossy(&body).to_string();
    // Shape failure must not block the route list; surface it as a note.
    let (shape_xml, note) = match curl_fetch(TAOYUAN_SHAPE_URL, &[], None, 60).await {
        Ok((200, b)) => (String::from_utf8_lossy(&b).to_string(), String::new()),
        Ok((status, _)) => (String::new(), format!("Taoyuan shape upstream HTTP {status}")),
        Err(e) => (String::new(), e),
    };
    let (routes, shapes) = parse_taoyuan_open(&route_xml, &shape_xml);
    if routes.is_empty() {
        return Err("Taoyuan route-info upstream returned no routes".to_string());
    }
    Ok((routes, shapes, note))
}

// ---------- TDX (user-supplied key, or guest with low quota) ----------

fn fnv_hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn tdx_credentials(headers: &HeaderMap) -> Option<(String, String)> {
    let id = headers.get("x-tdx-client-id").and_then(|v| v.to_str().ok()).unwrap_or("").trim().to_string();
    let secret = headers.get("x-tdx-client-secret").and_then(|v| v.to_str().ok()).unwrap_or("").trim().to_string();
    if !id.is_empty() && !secret.is_empty() {
        return Some((id, secret));
    }
    let env_id = std::env::var("TDX_CLIENT_ID").unwrap_or_default();
    let env_secret = std::env::var("TDX_CLIENT_SECRET").unwrap_or_default();
    if !env_id.trim().is_empty() && !env_secret.trim().is_empty() {
        return Some((env_id.trim().to_string(), env_secret.trim().to_string()));
    }
    None
}

async fn tdx_token(app: &App, id: &str, secret: &str) -> Result<String, String> {
    let key = fnv_hash(&format!("{id}\u{0}{secret}"));
    {
        let cache = app.tokens.lock().unwrap();
        if let Some((tok, exp)) = cache.get(&key) {
            if *exp > Instant::now() {
                return Ok(tok.clone());
            }
        }
    }
    let form = format!(
        "grant_type=client_credentials&client_id={}&client_secret={}",
        url_encode(id),
        url_encode(secret)
    );
    let (status, body) = curl_fetch(
        TDX_TOKEN_URL,
        &[("Content-Type", "application/x-www-form-urlencoded")],
        Some(&form),
        30,
    )
    .await?;
    if status != 200 {
        return Err(format!(
            "TDX token HTTP {status}: {}",
            String::from_utf8_lossy(&body).chars().take(200).collect::<String>()
        ));
    }
    let v: Value = serde_json::from_slice(&body).map_err(|e| format!("TDX token json: {e}"))?;
    let tok = v_str(&v, "access_token");
    if tok.is_empty() {
        return Err("TDX token response has no access_token".to_string());
    }
    let expires = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(86400);
    let ttl = Duration::from_secs(expires.saturating_sub(300).max(60));
    app.tokens.lock().unwrap().insert(key, (tok.clone(), Instant::now() + ttl));
    Ok(tok)
}

fn url_encode(s: &str) -> String {
    tw_data_utils::url_encode(s)
}

async fn tdx_get(app: &App, headers: &HeaderMap, path: &str) -> Result<Value, String> {
    let url = format!("{TDX_BASE}{path}");
    match tdx_credentials(headers) {
        Some((id, secret)) => {
            let tok = tdx_token(app, &id, &secret).await?;
            let auth = format!("Bearer {tok}");
            curl_json(&url, &[("Authorization", &auth), ("Accept", "application/json")]).await
        }
        None => curl_json(&url, &[("Accept", "application/json")]).await,
    }
}

fn tdx_path(city: &str, kind: &str) -> String {
    // kind: Stop | Route | StopOfRoute | Shape | RouteFare | RealTimeByFrequency | EstimatedTimeOfArrival | Schedule
    if city == "InterCity" {
        format!("/v2/Bus/{kind}/InterCity?$top=100000&$format=JSON")
    } else {
        format!("/v2/Bus/{kind}/City/{city}?$top=100000&$format=JSON")
    }
}

fn v_bool(v: &Value, key: &str) -> bool {
    match v.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
        Some(Value::String(s)) => matches!(s.trim(), "true" | "True" | "1"),
        _ => false,
    }
}

/// TDX static: StopOfRoute + Route, plus optional Shape (Geometry) and
/// RouteFare (IsFreeBus) for Taoyuan. `is_taoyuan` gates 桃小巴 badging.
fn parse_tdx_static(
    stop_of_route: &Value,
    route_json: &Value,
    shape_json: Option<&Value>,
    fare_json: Option<&Value>,
    is_taoyuan: bool,
) -> (Vec<StopOnRoute>, Vec<RouteInfo>, Vec<RouteShape>, String) {
    let mut stops = Vec::new();
    let mut update = String::new();
    if let Some(rows) = stop_of_route.as_array() {
        for r in rows {
            let route_id = v_str(r, "RouteUID");
            let direction = v_i64(r, "Direction");
            if update.is_empty() {
                update = v_str(r, "UpdateTime");
            }
            if let Some(list) = r.get("Stops").and_then(|v| v.as_array()) {
                for s in list {
                    let pos = s.get("StopPosition").cloned().unwrap_or(json!({}));
                    let lat = v_f64(&pos, "PositionLat");
                    let lon = v_f64(&pos, "PositionLon");
                    if lat == 0.0 || lon == 0.0 {
                        continue;
                    }
                    let (name_zh, name_en) = name_pair(s, "StopName");
                    stops.push(StopOnRoute {
                        stop_id: v_str(s, "StopUID"),
                        station_id: v_str(s, "StationID"),
                        name_zh,
                        name_en,
                        lat,
                        lon,
                        address: String::new(),
                        route_id: route_id.clone(),
                        direction,
                        seq: v_i64(s, "StopSequence"),
                    });
                }
            }
        }
    }
    let mut routes = Vec::new();
    if let Some(rows) = route_json.as_array() {
        for r in rows {
            let (name_zh, name_en) = name_pair(r, "RouteName");
            let (dep_zh, dep_en) = name_pair(r, "DepartureStopName");
            let (dst_zh, dst_en) = name_pair(r, "DestinationStopName");
            let operator = r
                .get("Operators")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .map(|o| name_pair(o, "OperatorName").0)
                .unwrap_or_default();
            let mut first = String::new();
            let mut last = String::new();
            let mut first_back = String::new();
            let mut last_back = String::new();
            let mut subs = Vec::new();
            if let Some(list) = r.get("SubRoutes").and_then(|v| v.as_array()) {
                for s in list {
                    subs.push(v_str(s, "SubRouteUID"));
                    let dir = v_i64(s, "Direction");
                    let f = fmt_hhmm4(&v_str(s, "FirstBusTime"));
                    let l = fmt_hhmm4(&v_str(s, "LastBusTime"));
                    if dir == 1 {
                        if first_back.is_empty() { first_back = f; }
                        if last_back.is_empty() { last_back = l; }
                    } else {
                        if first.is_empty() { first = f; }
                        if last.is_empty() { last = l; }
                    }
                }
            }
            let is_minibus = is_taoyuan && is_taoyuan_minibus_name(&name_zh);
            routes.push(RouteInfo {
                route_id: v_str(r, "RouteUID"),
                name_zh,
                name_en,
                departure_zh: dep_zh,
                departure_en: dep_en,
                destination_zh: dst_zh,
                destination_en: dst_en,
                operator_zh: operator,
                first_bus: first,
                last_bus: last,
                first_bus_back: first_back,
                last_bus_back: last_back,
                headway_text: String::new(),
                headway_avg_mins: None,
                ticket_zh: v_str(r, "TicketPriceDescription"),
                ticket_en: String::new(),
                is_free_bus: false,
                is_taoyuan_minibus: is_minibus,
                route_type: String::new(),
                subroute_ids: subs,
            });
        }
    }
    // RouteFare IsFreeBus -> free-bus badge (any fare row for the route).
    if let Some(rows) = fare_json.and_then(|v| v.as_array()) {
        let free_ids: HashSet<String> = rows
            .iter()
            .filter(|r| v_bool(r, "IsFreeBus"))
            .map(|r| v_str(r, "RouteUID"))
            .filter(|id| !id.is_empty())
            .collect();
        for route in routes.iter_mut() {
            if free_ids.contains(&route.route_id) {
                route.is_free_bus = true;
                if route.ticket_zh.is_empty() {
                    route.ticket_zh = "免費巴士（TDX RouteFare IsFreeBus）".to_string();
                    route.ticket_en = "Free bus (TDX RouteFare IsFreeBus)".to_string();
                }
            }
        }
    }
    // Shape Geometry -> GIS polylines per route/direction.
    let mut shapes = Vec::new();
    if let Some(rows) = shape_json.and_then(|v| v.as_array()) {
        for r in rows {
            let points = parse_linestring(&v_str(r, "Geometry"));
            if points.len() < 2 {
                continue;
            }
            shapes.push(RouteShape {
                route_id: v_str(r, "RouteUID"),
                subroute_id: v_str(r, "SubRouteUID"),
                direction: v_i64(r, "Direction"),
                points,
            });
        }
    }
    routes.sort_by(|a, b| a.name_zh.cmp(&b.name_zh));
    (stops, routes, shapes, update)
}

fn parse_tdx_realtime(bus_json: &Value, eta_json: &Value) -> (Vec<BusPos>, Vec<Eta>, String) {
    let mut buses = Vec::new();
    let mut update = String::new();
    if let Some(rows) = bus_json.as_array() {
        for r in rows {
            let pos = r.get("BusPosition").cloned().unwrap_or(json!({}));
            let lat = v_f64(&pos, "PositionLat");
            let lon = v_f64(&pos, "PositionLon");
            if lat == 0.0 || lon == 0.0 {
                continue;
            }
            if update.is_empty() {
                update = v_str(r, "SrcUpdateTime");
            }
            buses.push(BusPos {
                plate: v_str(r, "PlateNumb"),
                route_id: v_str(r, "RouteUID"),
                subroute_id: v_str(r, "SubRouteUID"),
                route_name_zh: name_pair(r, "RouteName").0,
                direction: v_i64(r, "Direction"),
                lat,
                lon,
                speed: v_f64(r, "Speed"),
                azimuth: v_f64(r, "Azimuth"),
                time: v_str(r, "GPSTime"),
                duty: v_str(r, "DutyStatus"),
            });
        }
    }
    let mut eta = Vec::new();
    if let Some(rows) = eta_json.as_array() {
        for r in rows {
            let status = v_i64(r, "StopStatus");
            let est = r.get("EstimateTime").and_then(|v| v.as_i64());
            eta.push(Eta {
                route_id: v_str(r, "RouteUID"),
                stop_id: v_str(r, "StopUID"),
                direction: v_i64(r, "Direction"),
                estimate_secs: if status == 0 { est } else { None },
                status_code: status,
            });
        }
    }
    (buses, eta, update)
}

async fn load_dataset(app: &App, headers: &HeaderMap, city: &str, want_realtime: bool) -> Result<Arc<Dataset>, String> {
    if city_meta(city).is_none() {
        return Err(format!("unknown city: {city}"));
    }
    let cached = {
        let cache = app.cache.lock().unwrap();
        cache.get(city).cloned()
    };
    let static_fresh = cached
        .as_ref()
        .map(|d| d.static_at.elapsed().as_secs() < STATIC_TTL_SECS)
        .unwrap_or(false);
    let realtime_fresh = cached
        .as_ref()
        .map(|d| d.realtime_at.map(|t| t.elapsed().as_secs() < REALTIME_TTL_SECS).unwrap_or(false))
        .unwrap_or(false);
    if static_fresh && (!want_realtime || realtime_fresh) {
        return Ok(cached.unwrap());
    }

    let open = open_base(city);
    let has_key = tdx_credentials(headers).is_some();
    let mut error = String::new();

    // Static part: (stops, routes, shapes, static_time, source, static_error)
    let (stops, routes, shapes, static_time, source, static_error) = if static_fresh {
        let d = cached.as_ref().unwrap();
        (
            d.stops.clone(),
            d.routes.clone(),
            d.shapes.clone(),
            d.static_time_text.clone(),
            d.source.clone(),
            String::new(),
        )
    } else {
        let loaded = if let Some(base) = open {
            let source = if city == "NewTaipeiOpen" { "new_taipei_open" } else { "taipei_open" };
            load_open_static(base)
                .await
                .map(|(s, r, t)| (s, r, Vec::new(), t, source.to_string(), String::new()))
        } else if city == "TaoyuanOpen" {
            // Keyless static only: routes + shapes, no stops/realtime upstream.
            load_taoyuan_open().await.map(|(r, shapes, note)| {
                (Vec::new(), r, shapes, String::new(), "taoyuan_open".to_string(), note)
            })
        } else {
            let sor = tdx_get(app, headers, &tdx_path(city, "StopOfRoute")).await;
            match sor {
                Ok(sor) => {
                    let route_json = tdx_get(app, headers, &tdx_path(city, "Route")).await?;
                    // Taoyuan v1.2.0: Shape + RouteFare (IsFreeBus). Optional:
                    // failure is flagged, never blocks stops/ETA, and other
                    // cities do not spend guest quota on them.
                    let (shape_json, fare_json, mut note) = if city == "Taoyuan" {
                        let shape = tdx_get(app, headers, &tdx_path(city, "Shape")).await;
                        let fare = tdx_get(app, headers, &tdx_path(city, "RouteFare")).await;
                        let mut notes = Vec::new();
                        let shape = match shape {
                            Ok(v) => Some(v),
                            Err(e) => { notes.push(format!("TDX Shape unavailable: {e}")); None }
                        };
                        let fare = match fare {
                            Ok(v) => Some(v),
                            Err(e) => { notes.push(format!("TDX RouteFare unavailable: {e}")); None }
                        };
                        (shape, fare, notes.join("; "))
                    } else {
                        (None, None, String::new())
                    };
                    let (s, r, shapes, t) = parse_tdx_static(
                        &sor,
                        &route_json,
                        shape_json.as_ref(),
                        fare_json.as_ref(),
                        city == "Taoyuan",
                    );
                    let _ = &mut note;
                    Ok((
                        s,
                        r,
                        shapes,
                        t,
                        if has_key { "tdx".to_string() } else { "tdx_guest".to_string() },
                        note,
                    ))
                }
                Err(e) => Err(e),
            }
        };
        match loaded {
            Ok(v) => v,
            Err(e) => {
                if let Some(d) = &cached {
                    // Keep stale static data, surface the error.
                    let mut nd = (**d).clone();
                    nd.error = e;
                    let arc = Arc::new(nd);
                    app.cache.lock().unwrap().insert(city.to_string(), arc.clone());
                    return Ok(arc);
                }
                return Err(e);
            }
        }
    };

    if !static_error.is_empty() {
        error = static_error;
    }
    // Realtime part. TaoyuanOpen has no realtime upstream: ETA stays on the
    // TDX key path (city=Taoyuan), so return empty without an error.
    let (realtime, eta, realtime_time, realtime_at) = if city == "TaoyuanOpen" {
        (vec![], vec![], String::new(), Some(Instant::now()))
    } else if want_realtime && !realtime_fresh {
        let loaded = if let Some(base) = open {
            load_open_realtime(base, &routes, &stops).await
        } else {
            let bus = tdx_get(app, headers, &tdx_path(city, "RealTimeByFrequency")).await;
            match bus {
                Ok(bus) => {
                    let eta_json = tdx_get(app, headers, &tdx_path(city, "EstimatedTimeOfArrival"))
                        .await
                        .unwrap_or(json!([]));
                    Ok(parse_tdx_realtime(&bus, &eta_json))
                }
                Err(e) => Err(e),
            }
        };
        match loaded {
            Ok((b, e, t)) => (b, e, t, Some(Instant::now())),
            Err(e) => {
                error = if error.is_empty() { e } else { format!("{error}; {e}") };
                match &cached {
                    Some(d) => (d.realtime.clone(), d.eta.clone(), d.realtime_time_text.clone(), d.realtime_at),
                    None => (vec![], vec![], String::new(), None),
                }
            }
        }
    } else if let Some(d) = &cached {
        (d.realtime.clone(), d.eta.clone(), d.realtime_time_text.clone(), d.realtime_at)
    } else {
        (vec![], vec![], String::new(), None)
    };

    let mut ds = Dataset {
        city: city.to_string(),
        source,
        static_at: if static_fresh { cached.as_ref().unwrap().static_at } else { Instant::now() },
        static_time_text: static_time,
        stops,
        routes,
        shapes,
        realtime,
        eta,
        realtime_at,
        realtime_time_text: realtime_time,
        error,
        index: HashMap::new(),
    };
    ds.build_index();
    let arc = Arc::new(ds);
    app.cache.lock().unwrap().insert(city.to_string(), arc.clone());
    Ok(arc)
}

// ---------- trip planning (estimates, labelled as such) ----------

#[derive(Clone, Debug, Deserialize)]
struct PlanPoint {
    lat: f64,
    lon: f64,
    #[serde(default)]
    label: String,
}

#[derive(Clone, Debug, Deserialize)]
struct PlanReq {
    city: String,
    from: PlanPoint,
    to: PlanPoint,
    #[serde(default)]
    depart: String, // "HH:MM" Taipei; empty = now
    #[serde(default)]
    radius_m: Option<f64>,
}

fn nearby_stops(ds: &Dataset, lat: f64, lon: f64, radius: f64) -> Vec<(usize, f64)> {
    let mut out: Vec<(usize, f64)> = ds
        .stops
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let d = haversine_m(lat, lon, s.lat, s.lon);
            if d <= radius { Some((i, d)) } else { None }
        })
        .collect();
    out.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn ride_mins(ds: &Dataset, route_id: &str, direction: i64, from_seq: i64, to_seq: i64) -> Option<(f64, i64, f64)> {
    let idx = ds.index.get(&(route_id.to_string(), direction))?;
    let mut dist = 0.0;
    let mut prev: Option<&StopOnRoute> = None;
    let mut stops_passed = 0i64;
    for &i in idx {
        let s = &ds.stops[i];
        if s.seq < from_seq || s.seq > to_seq {
            continue;
        }
        if let Some(p) = prev {
            dist += haversine_m(p.lat, p.lon, s.lat, s.lon);
            stops_passed += 1;
        }
        prev = Some(s);
    }
    if prev.is_none() || stops_passed == 0 {
        return None;
    }
    // Road factor 1.25, average bus speed 18 km/h, dwell 0.3 min/stop.
    let mins = dist * 1.25 / 1000.0 / 18.0 * 60.0 + stops_passed as f64 * 0.3;
    Some((mins, stops_passed, dist))
}

fn wait_estimate(ds: &Dataset, route_id: &str, stop_id: &str, direction: i64, depart_mins: i64, now_mins: i64) -> (f64, &'static str) {
    // Live ETA only makes sense when departing around now.
    if (depart_mins - now_mins).abs() <= 30 {
        let mut best: Option<i64> = None;
        for e in &ds.eta {
            if e.route_id == route_id && e.stop_id == stop_id && e.direction == direction {
                if let Some(secs) = e.estimate_secs {
                    let wait = secs as f64 / 60.0 - (depart_mins - now_mins) as f64;
                    if wait >= -1.0 {
                        let w = wait.max(0.0) as i64;
                        best = Some(best.map(|b| b.min(w)).unwrap_or(w));
                    }
                }
            }
        }
        if let Some(w) = best {
            return (w as f64, "eta");
        }
    }
    if let Some(r) = ds.route(route_id) {
        if let Some(h) = r.headway_avg_mins {
            return (h / 2.0, "headway");
        }
    }
    (8.0, "default")
}

fn service_warning(route: &RouteInfo, direction: i64, depart_mins: i64) -> String {
    let (first, last) = if direction == 1 {
        (&route.first_bus_back, &route.last_bus_back)
    } else {
        (&route.first_bus, &route.last_bus)
    };
    let mut w = String::new();
    if let Some(f) = parse_hhmm(first) {
        if depart_mins < f {
            w = format!("before_first_bus {first}");
        }
    }
    if let Some(l) = parse_hhmm(last) {
        // Last bus times past midnight are stored as e.g. 00:30; treat <04:00 as next day.
        let l2 = if l < 240 { l + 1440 } else { l };
        if depart_mins > l2 {
            w = format!("after_last_bus {last}");
        }
    }
    w
}

fn leg_json(
    ds: &Dataset,
    route_id: &str,
    direction: i64,
    board: &StopOnRoute,
    alight: &StopOnRoute,
    depart_mins: i64,
    now_mins: i64,
) -> Option<Value> {
    let (ride, stops_passed, dist) = ride_mins(ds, route_id, direction, board.seq, alight.seq)?;
    let (wait, wait_source) = wait_estimate(ds, route_id, &board.stop_id, direction, depart_mins, now_mins);
    let route = ds.route(route_id);
    Some(json!({
        "route_id": route_id,
        "route_name_zh": route.map(|r| r.name_zh.clone()).unwrap_or_default(),
        "route_name_en": route.map(|r| r.name_en.clone()).unwrap_or_default(),
        "operator_zh": route.map(|r| r.operator_zh.clone()).unwrap_or_default(),
        "is_free_bus": route.map(|r| r.is_free_bus).unwrap_or(false),
        "is_taoyuan_minibus": route.map(|r| r.is_taoyuan_minibus).unwrap_or(false),
        "direction": direction,
        "towards_zh": if direction == 1 { route.map(|r| r.departure_zh.clone()).unwrap_or_default() } else { route.map(|r| r.destination_zh.clone()).unwrap_or_default() },
        "towards_en": if direction == 1 { route.map(|r| r.departure_en.clone()).unwrap_or_default() } else { route.map(|r| r.destination_en.clone()).unwrap_or_default() },
        "board_stop": {"stop_id": board.stop_id, "name_zh": board.name_zh, "name_en": board.name_en, "lat": board.lat, "lon": board.lon},
        "alight_stop": {"stop_id": alight.stop_id, "name_zh": alight.name_zh, "name_en": alight.name_en, "lat": alight.lat, "lon": alight.lon},
        "stops_passed": stops_passed,
        "ride_distance_m": dist.round(),
        "wait_mins": (wait * 10.0).round() / 10.0,
        "wait_source": wait_source,
        "ride_mins": (ride * 10.0).round() / 10.0,
        "warning": route.map(|r| service_warning(r, direction, depart_mins)).unwrap_or_default(),
    }))
}

fn plan_trips(ds: &Dataset, req: &PlanReq) -> Value {
    let radius = req.radius_m.unwrap_or(800.0).clamp(200.0, 2000.0);
    let now_mins = taipei_now_mins();
    let depart_mins = parse_hhmm(&req.depart).unwrap_or(now_mins);
    let origin = nearby_stops(ds, req.from.lat, req.from.lon, radius);
    let dest = nearby_stops(ds, req.to.lat, req.to.lon, radius);

    let walk_mins = |d: f64| d * 1.2 / 80.0;

    // Direct options
    let mut dest_by_route: HashMap<(String, i64), Vec<(usize, f64)>> = HashMap::new();
    for &(i, d) in &dest {
        let s = &ds.stops[i];
        dest_by_route.entry((s.route_id.clone(), s.direction)).or_default().push((i, d));
    }
    let mut options: Vec<Value> = Vec::new();
    let mut seen: HashSet<(String, i64, String, String)> = HashSet::new();
    for &(oi, od) in origin.iter().take(400) {
        let o = &ds.stops[oi];
        if let Some(cands) = dest_by_route.get(&(o.route_id.clone(), o.direction)) {
            for &(di, dd) in cands {
                let dstop = &ds.stops[di];
                if dstop.seq <= o.seq {
                    continue;
                }
                let key = (o.route_id.clone(), o.direction, o.stop_id.clone(), dstop.stop_id.clone());
                if !seen.insert(key) {
                    continue;
                }
                if let Some(leg) = leg_json(ds, &o.route_id, o.direction, o, dstop, depart_mins, now_mins) {
                    let total = walk_mins(od) + leg["wait_mins"].as_f64().unwrap_or(0.0)
                        + leg["ride_mins"].as_f64().unwrap_or(0.0) + walk_mins(dd);
                    options.push(json!({
                        "kind": "direct",
                        "walk_from_m": od.round(),
                        "walk_to_m": dd.round(),
                        "walk_from_mins": (walk_mins(od) * 10.0).round() / 10.0,
                        "walk_to_mins": (walk_mins(dd) * 10.0).round() / 10.0,
                        "legs": [leg],
                        "total_mins": (total * 10.0).round() / 10.0,
                        "depart_clock": fmt_clock(depart_mins as f64),
                        "arrive_clock": fmt_clock(depart_mins as f64 + total),
                    }));
                }
            }
        }
    }
    options.sort_by(|a, b| {
        a["total_mins"].as_f64().partial_cmp(&b["total_mins"].as_f64()).unwrap_or(std::cmp::Ordering::Equal)
    });
    // Keep best option per route+direction for direct list.
    let mut direct: Vec<Value> = Vec::new();
    let mut route_seen: HashSet<String> = HashSet::new();
    for o in options {
        let leg = &o["legs"][0];
        let key = format!("{}:{}", leg["route_id"].as_str().unwrap_or(""), leg["direction"]);
        if route_seen.insert(key) {
            direct.push(o);
        }
        if direct.len() >= 10 {
            break;
        }
    }

    // One-transfer options when direct choices are scarce.
    let mut transfers: Vec<Value> = Vec::new();
    if direct.len() < 5 {
        // Destination route-directions indexed by station key of their stops
        // that come before a destination stop.
        let dest_routes: HashSet<(String, i64)> = dest_by_route.keys().cloned().collect();
        // station_key -> Vec<(route,dir,stop_idx)> boarding points for dest routes
        let mut board_points: HashMap<String, Vec<(String, i64, usize)>> = HashMap::new();
        for (route_id, dir) in &dest_routes {
            if let Some(idx) = ds.index.get(&(route_id.clone(), *dir)) {
                // earliest destination seq on this route-direction
                let min_dest_seq = dest_by_route
                    .get(&(route_id.clone(), *dir))
                    .map(|v| v.iter().map(|&(i, _)| ds.stops[i].seq).min().unwrap_or(i64::MAX))
                    .unwrap_or(i64::MAX);
                for &i in idx {
                    let s = &ds.stops[i];
                    if s.seq >= min_dest_seq {
                        continue;
                    }
                    let key = if !s.station_id.is_empty() && s.station_id != "0" {
                        format!("st:{}", s.station_id)
                    } else {
                        format!("nm:{}", s.name_zh)
                    };
                    board_points.entry(key).or_default().push((route_id.clone(), *dir, i));
                }
            }
        }
        let mut origin_routes: Vec<(String, i64, usize, f64)> = Vec::new();
        let mut or_seen: HashSet<(String, i64)> = HashSet::new();
        for &(oi, od) in &origin {
            let o = &ds.stops[oi];
            if or_seen.insert((o.route_id.clone(), o.direction)) {
                origin_routes.push((o.route_id.clone(), o.direction, oi, od));
            }
            if origin_routes.len() >= 40 {
                break;
            }
        }
        let mut cand: Vec<Value> = Vec::new();
        let mut t_seen: HashSet<String> = HashSet::new();
        for (route_a, dir_a, oi, od) in &origin_routes {
            let o = &ds.stops[*oi];
            let idx_a = match ds.index.get(&(route_a.clone(), *dir_a)) {
                Some(v) => v.clone(),
                None => continue,
            };
            for &mi in &idx_a {
                let m = &ds.stops[mi];
                if m.seq <= o.seq {
                    continue;
                }
                let key = if !m.station_id.is_empty() && m.station_id != "0" {
                    format!("st:{}", m.station_id)
                } else {
                    format!("nm:{}", m.name_zh)
                };
                if let Some(points) = board_points.get(&key) {
                    for (route_b, dir_b, bi) in points.iter().take(6) {
                        if route_b == route_a {
                            continue;
                        }
                        let bstop = &ds.stops[*bi];
                        // destination stop on route B after boarding
                        let dest_cands = match dest_by_route.get(&(route_b.clone(), *dir_b)) {
                            Some(v) => v,
                            None => continue,
                        };
                        for &(di, dd) in dest_cands.iter().take(3) {
                            let dstop = &ds.stops[di];
                            if dstop.seq <= bstop.seq {
                                continue;
                            }
                            let tkey = format!("{route_a}:{dir_a}>{route_b}:{dir_b}@{}", m.name_zh);
                            if !t_seen.insert(tkey) {
                                continue;
                            }
                            let leg1 = leg_json(ds, route_a, *dir_a, o, m, depart_mins, now_mins);
                            let leg2 = leg_json(ds, route_b, *dir_b, bstop, dstop, depart_mins, now_mins);
                            if let (Some(l1), Some(l2)) = (leg1, leg2) {
                                let transfer_walk = haversine_m(m.lat, m.lon, bstop.lat, bstop.lon);
                                let total = walk_mins(*od)
                                    + l1["wait_mins"].as_f64().unwrap_or(0.0)
                                    + l1["ride_mins"].as_f64().unwrap_or(0.0)
                                    + walk_mins(transfer_walk)
                                    + l2["wait_mins"].as_f64().unwrap_or(0.0)
                                    + l2["ride_mins"].as_f64().unwrap_or(0.0)
                                    + walk_mins(dd);
                                cand.push(json!({
                                    "kind": "transfer",
                                    "walk_from_m": od.round(),
                                    "walk_to_m": dd.round(),
                                    "walk_from_mins": (walk_mins(*od) * 10.0).round() / 10.0,
                                    "walk_to_mins": (walk_mins(dd) * 10.0).round() / 10.0,
                                    "transfer_at_zh": m.name_zh,
                                    "transfer_at_en": m.name_en,
                                    "transfer_walk_m": transfer_walk.round(),
                                    "legs": [l1, l2],
                                    "total_mins": (total * 10.0).round() / 10.0,
                                    "depart_clock": fmt_clock(depart_mins as f64),
                                    "arrive_clock": fmt_clock(depart_mins as f64 + total),
                                }));
                            }
                        }
                    }
                }
            }
        }
        cand.sort_by(|a, b| {
            a["total_mins"].as_f64().partial_cmp(&b["total_mins"].as_f64()).unwrap_or(std::cmp::Ordering::Equal)
        });
        transfers = cand.into_iter().take(5).collect();
    }

    let nearby_json = |list: &[(usize, f64)]| -> Vec<Value> {
        let mut seen_names: HashSet<String> = HashSet::new();
        let mut out = Vec::new();
        for &(i, d) in list {
            let s = &ds.stops[i];
            let key = format!("{}:{}", s.station_id, s.name_zh);
            if seen_names.insert(key) {
                out.push(json!({
                    "stop_id": s.stop_id, "station_id": s.station_id,
                    "name_zh": s.name_zh, "name_en": s.name_en,
                    "lat": s.lat, "lon": s.lon, "address": s.address,
                    "distance_m": d.round(),
                }));
            }
            if out.len() >= 15 {
                break;
            }
        }
        out
    };

    json!({
        "city": ds.city,
        "source": ds.source,
        "depart_clock": fmt_clock(depart_mins as f64),
        "radius_m": radius,
        "from": {"lat": req.from.lat, "lon": req.from.lon, "label": req.from.label},
        "to": {"lat": req.to.lat, "lon": req.to.lon, "label": req.to.label},
        "nearby_from": nearby_json(&origin),
        "nearby_to": nearby_json(&dest),
        "direct": direct,
        "transfers": transfers,
        "estimate_note": "walk 80m/min x1.2; wait from live ETA or headway/2; ride = stop-sequence distance x1.25 at 18km/h + 0.3min/stop dwell. Estimates only, not an official timetable.",
        "limitations_zh": dataset_limitations(&ds.city).0,
        "limitations_en": dataset_limitations(&ds.city).1,
        "realtime_time": ds.realtime_time_text,
        "error": ds.error,
    })
}

// ---------- API ----------

fn err_response(status: StatusCode, msg: &str) -> Response {
    (status, Json(json!({"error": msg}))).into_response()
}

async fn health(State(app): State<App>) -> Json<Value> {
    let stored = app.push_subs.lock().map(|m| m.len()).unwrap_or(0);
    Json(json!({"ok": true, "service": "taiwan-bus-info", "version": env!("CARGO_PKG_VERSION"), "port": 8921,
        "pwa": {"manifest": "/manifest.webmanifest", "service_worker": "/sw.js", "offline": "/offline.html"},
        "push": push_status_json(stored)}))
}

async fn manifest() -> Response {
    ([(header::CONTENT_TYPE, "application/manifest+json; charset=utf-8"),
      (header::CACHE_CONTROL, "public, max-age=3600")], MANIFEST).into_response()
}

async fn service_worker() -> Response {
    ([(header::CONTENT_TYPE, "application/javascript; charset=utf-8"),
      (header::CACHE_CONTROL, "no-cache"),
      (header::HeaderName::from_static("service-worker-allowed"), "/")], SERVICE_WORKER).into_response()
}

async fn offline_page() -> Html<&'static str> {
    Html(OFFLINE_HTML)
}

async fn icon_192() -> Response {
    ([(header::CONTENT_TYPE, "image/png"), (header::CACHE_CONTROL, "public, max-age=86400")], ICON_192).into_response()
}

async fn icon_512() -> Response {
    ([(header::CONTENT_TYPE, "image/png"), (header::CACHE_CONTROL, "public, max-age=86400")], ICON_512).into_response()
}

async fn icon_maskable_512() -> Response {
    ([(header::CONTENT_TYPE, "image/png"), (header::CACHE_CONTROL, "public, max-age=86400")], ICON_MASKABLE_512).into_response()
}

async fn push_config_api(State(app): State<App>) -> Json<Value> {
    let stored = app.push_subs.lock().map(|m| m.len()).unwrap_or(0);
    Json(push_status_json(stored))
}

/// Store a Web Push subscription (memory only, deduplicated by endpoint,
/// capped). Never sends anything; when VAPID is unset the response says
/// cannot_judge / not enabled instead of pretending delivery will happen.
async fn push_subscribe_api(State(app): State<App>, axum::Json(body): axum::Json<Value>) -> Response {
    let endpoint = match validate_push_subscription(&body) {
        Ok(e) => e,
        Err(m) => return err_response(StatusCode::BAD_REQUEST, m),
    };
    let stored = {
        let mut map = match app.push_subs.lock() {
            Ok(m) => m,
            Err(_) => return err_response(StatusCode::INTERNAL_SERVER_ERROR, "subscription store unavailable"),
        };
        if !map.contains_key(&endpoint) && map.len() >= 1000 {
            return err_response(StatusCode::TOO_MANY_REQUESTS, "subscription store full (1000)");
        }
        map.insert(endpoint, body);
        map.len()
    };
    let mut out = push_status_json(stored);
    out["ok"] = json!(true);
    out["stored"] = json!(true);
    out["sent"] = json!(false);
    Json(out).into_response()
}

async fn push_unsubscribe_api(State(app): State<App>, axum::Json(body): axum::Json<Value>) -> Response {
    let endpoint = body.get("endpoint").and_then(|e| e.as_str()).unwrap_or("");
    let (removed, stored) = match app.push_subs.lock() {
        Ok(mut map) => (map.remove(endpoint).is_some(), map.len()),
        Err(_) => (false, 0),
    };
    let mut out = push_status_json(stored);
    out["ok"] = json!(true);
    out["removed"] = json!(removed);
    out["sent"] = json!(false);
    Json(out).into_response()
}

async fn cities_api() -> Json<Value> {
    let cities: Vec<Value> = CITIES
        .iter()
        .map(|c| json!({"code": c.0, "name_zh": c.1, "name_en": c.2, "lat": c.3, "lon": c.4, "needs_key": !is_keyless(c.0)}))
        .collect();
    Json(json!({"cities": cities}))
}

async fn directory_api() -> Json<Value> {
    let counties: Vec<Value> = DIRECTORY
        .iter()
        .map(|d| json!({
            "code": d.0, "name_zh": d.1, "name_en": d.2,
            "dataset": d.3, "access": d.4,
            "official_name_zh": d.5, "official_url": d.6,
            "note_zh": d.7, "note_en": d.8,
        }))
        .collect();
    Json(json!({
        "counties": counties,
        "count": DIRECTORY.len(),
        "access_legend": {
            "keyless_live": "keyless realtime integration in this platform",
            "keyless_static": "keyless static routes/shapes only in this platform (no stop sequence or realtime; Taoyuan)",
            "tdx_key": "in-platform with a user-supplied TDX key (never stored)",
            "official_site": "official county query website (link only)"
        },
        "verified": "2026-12-25: official links cross-checked against the MOTC Highway Bureau city-bus directory (taiwanbus.tw/eBUSPage/link3.aspx) and fetched individually (HTTP 200 except Tainan 2384.tainan.gov.tw, which reset direct fetches; that URL is published by the directory and the Tainan Public Transportation Office). Nantou and Miaoli/Yilan links are the county authority pages listed there / by the county government.",
        "directory_source": "https://www.taiwanbus.tw/eBUSPage/link3.aspx"
    }))
}

async fn sources_api() -> Json<Value> {
    Json(json!({
        "sources": [
            {
                "id": "taipei_open",
                "name_zh": "臺北市公車動態資訊開放資料（data.taipei）",
                "name_en": "Taipei City bus open data (data.taipei)",
                "url": "https://tcgbusfs.blob.core.windows.net/blobbus/",
                "key": "none",
                "verified": "2026-12-25: GetStop 28798 rows / 416 routes / 5377 stations, GetRoute 791 rows, GetBusData 1449 realtime buses, GetEstimateTime 29415 rows",
                "scope_zh": "臺北市政府核准路線（含延伸新北市路段），非新北市自有市區公車全集",
                "scope_en": "Taipei-licensed routes including extensions into New Taipei; not the full New Taipei city network"
            },
            {
                "id": "new_taipei_open",
                "name_zh": "新北市公車動態資訊開放資料（data.ntpc.gov.tw）",
                "name_en": "New Taipei City bus open data (data.ntpc.gov.tw)",
                "url": "https://tcgbusfs.blob.core.windows.net/ntpcbus/",
                "key": "none",
                "verified": "2026-12-25 18:41: GetStop 33435 rows / 640 routes / 8799 stations, GetRoute 1122 rows, GetBusData 1177 realtime buses, GetEstimateTime 34481 rows; same .gz schema as Taipei",
                "scope_zh": "新北市政府核准路線（含延伸臺北市路段），非臺北市自有市區公車全集",
                "scope_en": "New Taipei-licensed routes including extensions into Taipei; not the full Taipei city network"
            },
            {
                "id": "taoyuan_open",
                "name_zh": "桃園市資料開放平台（免金鑰靜態串接，v1.2.0）",
                "name_en": "Taoyuan open data platform (keyless static integration, v1.2.0)",
                "url": "https://opendata.tycg.gov.tw/datalist/6d80b18f-94fd-4811-bac2-a48d72395328",
                "key": "none",
                "verified": "2026-12-25: dataset page HTTP 200 (daily update, Government Open Data License v1, last updated 2026-12-25 13:17); route-info resource XML 469 rows / 457 unique route IDs / 74 T-route (Tao Xiao Ba) rows / 77 RouteType=free-bus rows, without stop sequence, coordinates, headways or first/last bus; shape resource XML only 2 shapes (route 1A both directions, 86+122 points, LINESTRING); topology only 104 edges (station IDs without names/coordinates); city-bus dynamic dataset removed (HTTP 404); data.tycg.gov.tw API-doc host did not resolve in DNS",
                "scope_zh": "city=TaoyuanOpen：免金鑰路線清單/搜尋、桃小巴（T 路線）與免費巴士標示、已有線型 GIS。無站序/即時，站牌查詢與 ETA 用 city=Taoyuan（TDX 金鑰）或官方網站。官方公告桃小巴 108 條（2026-12-02），開放路線資訊僅 74 列 T 路線",
                "scope_en": "city=TaoyuanOpen: keyless route list/search, Tao Xiao Ba (T-route) and free-bus badges, GIS for upstream shapes present. No stop sequence or realtime; stop search and ETAs via city=Taoyuan (TDX key) or the official site. The city announced 108 Tao Xiao Ba routes (2026-12-02); the open route list holds 74 T-route rows"
            },
            {
                "id": "tdx",
                "name_zh": "交通部 TDX 運輸資料流通服務（全台市區公車＋公路客運）",
                "name_en": "MOTC TDX transport data service (city buses nationwide + intercity)",
                "url": "https://tdx.transportdata.tw/",
                "key": "user-supplied Client Id/Secret (guest mode limited to 50 requests/day/IP)",
                "verified": "2026-12-25 guest mode: stops for Taipei/NewTaipei/Taoyuan/Taichung/Tainan/Kaohsiung/Keelung/Hsinchu/Chiayi/Yilan/Hualien/Taitung/Penghu/Kinmen/Lienchiang; Taipei routes, realtime positions, arrival estimates and headways; then HTTP 429/401 after quota. Taoyuan v1.2.0 also reads TDX Shape (Geometry) and RouteFare (IsFreeBus); on 2026-12-25 the guest quota was already exhausted (Taoyuan Shape/StopOfRoute/Route probes returned HTTP 429/401), so Taoyuan TDX counts were not re-verified that day",
                "scope_zh": "22 縣市市區公車與公路客運；金鑰由使用者自填，只經本機換 token，不儲存不記錄",
                "scope_en": "22 cities/counties plus intercity; key supplied by the user, exchanged locally for a token, never stored or logged"
            },
            {
                "id": "nominatim",
                "name_zh": "OpenStreetMap Nominatim 地址定位",
                "name_en": "OpenStreetMap Nominatim geocoding",
                "url": "https://nominatim.openstreetmap.org/",
                "key": "none",
                "verified": "2026-12-25: landmarks and station names resolve; many house-number addresses return no result",
                "scope_zh": "門牌地址常查無結果，請改用地標、站牌名稱或地圖點選",
                "scope_en": "House-number addresses often return nothing; use a landmark, stop name, or map click"
            }
        ],
        "cache": {"static_secs": STATIC_TTL_SECS, "realtime_secs": REALTIME_TTL_SECS},
        "disclaimer_zh": "非官方發布。行程時間為估算，非官方時刻表；即時位置與到站預估以 TDX／業者公告為準。",
        "disclaimer_en": "Unofficial. Trip times are estimates, not an official timetable; realtime positions and arrival estimates follow TDX/operator data."
    }))
}

#[derive(Deserialize)]
struct CityQuery {
    #[serde(default = "default_city")]
    city: String,
    #[serde(default)]
    q: String,
    #[serde(default)]
    route_id: String,
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    bbox: String, // minLon,minLat,maxLon,maxLat
    #[serde(default)]
    lat: Option<f64>,
    #[serde(default)]
    lon: Option<f64>,
    #[serde(default)]
    radius: Option<f64>,
}
fn default_city() -> String {
    "TaipeiOpen".to_string()
}

async fn summary_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    match load_dataset(&app, &headers, &q.city, true).await {
        Ok(ds) => Json(ds.summary()).into_response(),
        Err(e) => err_response(StatusCode::BAD_GATEWAY, &e),
    }
}

async fn routes_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let ds = match load_dataset(&app, &headers, &q.city, false).await {
        Ok(d) => d,
        Err(e) => return err_response(StatusCode::BAD_GATEWAY, &e),
    };
    let query = q.q.trim().to_lowercase();
    let limit = q.limit.unwrap_or(500).min(2000);
    let routes: Vec<Value> = ds
        .routes
        .iter()
        .filter(|r| {
            query.is_empty()
                || r.name_zh.to_lowercase().contains(&query)
                || r.name_en.to_lowercase().contains(&query)
                || r.departure_zh.contains(&q.q)
                || r.destination_zh.contains(&q.q)
                || ((q.q.contains("桃小巴") || query.contains("minibus") || query.contains("tao xiao ba"))
                    && r.is_taoyuan_minibus)
                || ((q.q.contains("免費") || query == "free") && r.is_free_bus)
        })
        .take(limit)
        .map(|r| serde_json::to_value(r).unwrap_or(json!({})))
        .collect();
    Json(json!({"city": ds.city, "source": ds.source, "total": ds.routes.len(), "routes": routes, "limitations_zh": dataset_limitations(&ds.city).0, "limitations_en": dataset_limitations(&ds.city).1, "error": ds.error})).into_response()
}

async fn stops_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let ds = match load_dataset(&app, &headers, &q.city, false).await {
        Ok(d) => d,
        Err(e) => return err_response(StatusCode::BAD_GATEWAY, &e),
    };
    let limit = q.limit.unwrap_or(1000).min(5000);
    let bbox: Option<(f64, f64, f64, f64)> = {
        let parts: Vec<f64> = q.bbox.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        if parts.len() == 4 { Some((parts[0], parts[1], parts[2], parts[3])) } else { None }
    };
    let query = q.q.trim().to_string();
    // Deduplicate physical stations for map display.
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<Value> = Vec::new();
    for s in &ds.stops {
        if !query.is_empty() && !s.name_zh.contains(&query) && !s.name_en.to_lowercase().contains(&query.to_lowercase()) {
            continue;
        }
        if let Some((min_lon, min_lat, max_lon, max_lat)) = bbox {
            if s.lon < min_lon || s.lon > max_lon || s.lat < min_lat || s.lat > max_lat {
                continue;
            }
        }
        let key = if !s.station_id.is_empty() && s.station_id != "0" {
            format!("st:{}", s.station_id)
        } else {
            format!("{}:{:.5}:{:.5}", s.name_zh, s.lat, s.lon)
        };
        if !seen.insert(key) {
            continue;
        }
        out.push(json!({
            "stop_id": s.stop_id, "station_id": s.station_id,
            "name_zh": s.name_zh, "name_en": s.name_en,
            "lat": s.lat, "lon": s.lon, "address": s.address,
        }));
        if out.len() >= limit {
            break;
        }
    }
    Json(json!({"city": ds.city, "source": ds.source, "stops": out, "truncated": out.len() >= limit, "limitations_zh": dataset_limitations(&ds.city).0, "limitations_en": dataset_limitations(&ds.city).1, "error": ds.error})).into_response()
}

async fn route_detail_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let ds = match load_dataset(&app, &headers, &q.city, true).await {
        Ok(d) => d,
        Err(e) => return err_response(StatusCode::BAD_GATEWAY, &e),
    };
    let route = match ds.route(&q.route_id) {
        Some(r) => r.clone(),
        None => return err_response(StatusCode::NOT_FOUND, "route not found"),
    };
    let mut directions: Vec<Value> = Vec::new();
    for dir in [0i64, 1, 2] {
        let shape_points: Vec<Value> = ds
            .shapes
            .iter()
            .filter(|sh| sh.route_id == q.route_id && sh.direction == dir)
            .flat_map(|sh| sh.points.iter().map(|(lat, lon)| json!([lat, lon])).collect::<Vec<_>>())
            .collect();
        let empty_idx: Vec<usize> = Vec::new();
        if let Some(idx) = ds.index.get(&(q.route_id.clone(), dir)).or(if shape_points.is_empty() { None } else { Some(&empty_idx) }) {
            if idx.is_empty() && shape_points.is_empty() {
                continue;
            }
            let stops: Vec<Value> = idx
                .iter()
                .map(|&i| {
                    let s = &ds.stops[i];
                    let eta = ds
                        .eta
                        .iter()
                        .find(|e| e.route_id == q.route_id && e.stop_id == s.stop_id && e.direction == dir);
                    let (eta_secs, eta_status) = match eta {
                        Some(e) => (e.estimate_secs, e.status_code),
                        None => (None, 0),
                    };
                    let (label_zh, label_en) = eta_label(eta_status);
                    json!({
                        "stop_id": s.stop_id, "station_id": s.station_id, "seq": s.seq,
                        "name_zh": s.name_zh, "name_en": s.name_en,
                        "lat": s.lat, "lon": s.lon, "address": s.address,
                        "eta_secs": eta_secs,
                        "eta_status": eta_status,
                        "eta_label_zh": if eta_secs.is_some() { String::new() } else { label_zh.to_string() },
                        "eta_label_en": if eta_secs.is_some() { String::new() } else { label_en.to_string() },
                    })
                })
                .collect();
            directions.push(json!({"direction": dir, "stops": stops, "shape": shape_points}));
        }
    }
    let buses: Vec<Value> = ds
        .realtime
        .iter()
        .filter(|b| b.route_id == q.route_id)
        .map(|b| serde_json::to_value(b).unwrap_or(json!({})))
        .collect();
    Json(json!({
        "city": ds.city, "source": ds.source,
        "route": serde_json::to_value(&route).unwrap_or(json!({})),
        "directions": directions,
        "realtime_buses": buses,
        "realtime_time": ds.realtime_time_text,
        "limitations_zh": dataset_limitations(&ds.city).0,
        "limitations_en": dataset_limitations(&ds.city).1,
        "error": ds.error,
    }))
    .into_response()
}

async fn realtime_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let ds = match load_dataset(&app, &headers, &q.city, true).await {
        Ok(d) => d,
        Err(e) => return err_response(StatusCode::BAD_GATEWAY, &e),
    };
    let limit = q.limit.unwrap_or(2000).min(5000);
    let buses: Vec<Value> = ds
        .realtime
        .iter()
        .filter(|b| q.route_id.is_empty() || b.route_id == q.route_id)
        .take(limit)
        .map(|b| {
            let mut v = serde_json::to_value(b).unwrap_or(json!({}));
            if b.route_name_zh.is_empty() {
                if let Some(r) = ds.route(&b.route_id) {
                    v["route_name_zh"] = json!(r.name_zh);
                }
            }
            v
        })
        .collect();
    Json(json!({
        "city": ds.city, "source": ds.source,
        "total": ds.realtime.len(), "buses": buses,
        "realtime_time": ds.realtime_time_text, "error": ds.error,
    }))
    .into_response()
}

async fn nearby_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let (lat, lon) = match (q.lat, q.lon) {
        (Some(a), Some(o)) => (a, o),
        _ => return err_response(StatusCode::BAD_REQUEST, "lat and lon are required"),
    };
    let ds = match load_dataset(&app, &headers, &q.city, true).await {
        Ok(d) => d,
        Err(e) => return err_response(StatusCode::BAD_GATEWAY, &e),
    };
    let radius = q.radius.unwrap_or(800.0).clamp(100.0, 3000.0);
    let list = nearby_stops(&ds, lat, lon, radius);
    // Group by station, attach serving routes and soonest ETA per route.
    let mut groups: Vec<Value> = Vec::new();
    let mut pos: HashMap<String, usize> = HashMap::new();
    for (i, dist) in list {
        let s = &ds.stops[i];
        let key = if !s.station_id.is_empty() && s.station_id != "0" {
            format!("st:{}", s.station_id)
        } else {
            format!("{}:{:.5}:{:.5}", s.name_zh, s.lat, s.lon)
        };
        let gi = *pos.entry(key).or_insert_with(|| {
            groups.push(json!({
                "station_id": s.station_id, "name_zh": s.name_zh, "name_en": s.name_en,
                "lat": s.lat, "lon": s.lon, "address": s.address,
                "distance_m": dist.round(), "routes": [],
            }));
            groups.len() - 1
        });
        let route_name = ds.route(&s.route_id).map(|r| r.name_zh.clone()).unwrap_or_default();
        let eta = ds.eta.iter().find(|e| e.route_id == s.route_id && e.stop_id == s.stop_id && e.direction == s.direction);
        let route_flags = ds.route(&s.route_id);
        let entry = json!({
            "route_id": s.route_id, "route_name_zh": route_name, "direction": s.direction,
            "is_free_bus": route_flags.map(|r| r.is_free_bus).unwrap_or(false),
            "is_taoyuan_minibus": route_flags.map(|r| r.is_taoyuan_minibus).unwrap_or(false),
            "stop_id": s.stop_id,
            "eta_secs": eta.and_then(|e| e.estimate_secs),
            "eta_status": eta.map(|e| e.status_code).unwrap_or(0),
        });
        if let Some(arr) = groups[gi]["routes"].as_array_mut() {
            if !arr.iter().any(|x| x["route_id"] == entry["route_id"] && x["direction"] == entry["direction"]) {
                arr.push(entry);
            }
        }
        if groups.len() >= 30 {
            break;
        }
    }
    Json(json!({"city": ds.city, "source": ds.source, "radius_m": radius, "stations": groups, "realtime_time": ds.realtime_time_text, "limitations_zh": dataset_limitations(&ds.city).0, "limitations_en": dataset_limitations(&ds.city).1, "error": ds.error})).into_response()
}

async fn geocode_api(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let query = q.q.trim().to_string();
    if query.is_empty() {
        return err_response(StatusCode::BAD_REQUEST, "q is required");
    }
    // 1) Matching bus stops in the selected city dataset (exact local names).
    let mut stop_matches: Vec<Value> = Vec::new();
    if let Ok(ds) = load_dataset(&app, &headers, &q.city, false).await {
        let mut seen: HashSet<String> = HashSet::new();
        for s in &ds.stops {
            if s.name_zh.contains(&query) || s.address.contains(&query) {
                let key = format!("{}:{:.5}:{:.5}", s.name_zh, s.lat, s.lon);
                if seen.insert(key) {
                    stop_matches.push(json!({
                        "label": format!("{}（站牌）", s.name_zh),
                        "label_en": format!("{} (bus stop)", s.name_en),
                        "lat": s.lat, "lon": s.lon, "kind": "bus_stop",
                    }));
                }
            }
            if stop_matches.len() >= 8 {
                break;
            }
        }
    }
    // 2) Nominatim (cached).
    let cache_key = query.to_lowercase();
    let cached = { app.geocode_cache.lock().unwrap().get(&cache_key).cloned() };
    let nominatim = match cached {
        Some(v) => v,
        None => {
            let url = format!(
                "https://nominatim.openstreetmap.org/search?format=jsonv2&limit=5&countrycodes=tw&accept-language=zh-TW&q={}",
                url_encode(&query)
            );
            let fetched = curl_fetch(&url, &[("Accept", "application/json")], None, 20).await;
            // Nominatim policy: identify the application.
            let _ = APP_UA;
            let value = match fetched {
                Ok((200, body)) => {
                    let parsed: Value = serde_json::from_slice(&body).unwrap_or(json!([]));
                    let mut out = Vec::new();
                    if let Some(rows) = parsed.as_array() {
                        for r in rows {
                            out.push(json!({
                                "label": v_str(r, "display_name"),
                                "lat": v_f64(r, "lat"), "lon": v_f64(r, "lon"),
                                "kind": "nominatim",
                            }));
                        }
                    }
                    json!(out)
                }
                Ok((status, _)) => json!({"error": format!("nominatim HTTP {status}")}),
                Err(e) => json!({"error": e}),
            };
            app.geocode_cache.lock().unwrap().insert(cache_key, value.clone());
            value
        }
    };
    Json(json!({
        "query": query,
        "stop_matches": stop_matches,
        "nominatim": nominatim,
        "note_zh": "門牌地址在 OpenStreetMap 常查無結果；可改用地標、站牌名稱或地圖點選。",
        "note_en": "House-number addresses often return no OpenStreetMap result; try a landmark, a stop name, or clicking the map.",
    }))
    .into_response()
}

async fn plan_api(State(app): State<App>, headers: HeaderMap, axum::Json(req): axum::Json<PlanReq>) -> Response {
    let ds = match load_dataset(&app, &headers, &req.city, true).await {
        Ok(d) => d,
        Err(e) => return err_response(StatusCode::BAD_GATEWAY, &e),
    };
    Json(plan_trips(&ds, &req)).into_response()
}

async fn stops_geojson(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let ds = match load_dataset(&app, &headers, &q.city, false).await {
        Ok(d) => d,
        Err(e) => return err_response(StatusCode::BAD_GATEWAY, &e),
    };
    let limit = q.limit.unwrap_or(5000).min(20000);
    let mut seen: HashSet<String> = HashSet::new();
    let mut features = Vec::new();
    for s in &ds.stops {
        let key = if !s.station_id.is_empty() && s.station_id != "0" {
            format!("st:{}", s.station_id)
        } else {
            format!("{}:{:.5}:{:.5}", s.name_zh, s.lat, s.lon)
        };
        if !seen.insert(key) {
            continue;
        }
        features.push(json!({
            "type": "Feature",
            "geometry": {"type": "Point", "coordinates": [s.lon, s.lat]},
            "properties": {"stop_id": s.stop_id, "station_id": s.station_id, "name_zh": s.name_zh, "name_en": s.name_en, "address": s.address, "city": ds.city, "source": ds.source}
        }));
        if features.len() >= limit {
            break;
        }
    }
    let body = json!({"type": "FeatureCollection", "features": features}).to_string();
    (
        [(header::CONTENT_TYPE, "application/geo+json; charset=utf-8")],
        body,
    )
        .into_response()
}

fn csv_escape(s: &str) -> String {
    tw_data_utils::csv_escape(s)
}

async fn routes_csv(State(app): State<App>, headers: HeaderMap, Query(q): Query<CityQuery>) -> Response {
    let ds = match load_dataset(&app, &headers, &q.city, false).await {
        Ok(d) => d,
        Err(e) => return err_response(StatusCode::BAD_GATEWAY, &e),
    };
    let mut out = String::from("route_id,name_zh,name_en,departure_zh,destination_zh,operator_zh,first_bus,last_bus,first_bus_back,last_bus_back,headway_text,is_free_bus,is_taoyuan_minibus,route_type,city,source\n");
    for r in &ds.routes {
        out.push_str(&[
            csv_escape(&r.route_id), csv_escape(&r.name_zh), csv_escape(&r.name_en),
            csv_escape(&r.departure_zh), csv_escape(&r.destination_zh), csv_escape(&r.operator_zh),
            csv_escape(&r.first_bus), csv_escape(&r.last_bus),
            csv_escape(&r.first_bus_back), csv_escape(&r.last_bus_back),
            csv_escape(&r.headway_text),
            r.is_free_bus.to_string(), r.is_taoyuan_minibus.to_string(),
            csv_escape(&r.route_type), csv_escape(&ds.city), csv_escape(&ds.source),
        ].join(","));
        out.push('\n');
    }
    (
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"routes.csv\""),
        ],
        out,
    )
        .into_response()
}

#[derive(Deserialize)]
struct TokenReq {
    client_id: String,
    client_secret: String,
}

async fn tdx_check_api(State(app): State<App>, axum::Json(req): axum::Json<TokenReq>) -> Response {
    // Validate user-supplied credentials by exchanging a token. The secret is
    // used only for this exchange and the in-memory token cache; it is never
    // stored on disk or logged.
    match tdx_token(&app, req.client_id.trim(), req.client_secret.trim()).await {
        Ok(_) => Json(json!({"ok": true, "note": "token obtained and cached in memory only"})).into_response(),
        Err(e) => err_response(StatusCode::UNAUTHORIZED, &e),
    }
}

// ---------- server bootstrap (socket activation + idle exit) ----------



// ---- Batch B flagship rollout: local AI gate + evidence + PMTiles info ----
fn ai_gate_b() -> &'static std::sync::atomic::AtomicBool {
    static GATE: std::sync::OnceLock<std::sync::atomic::AtomicBool> = std::sync::OnceLock::new();
    GATE.get_or_init(|| std::sync::atomic::AtomicBool::new(
        std::env::var("AI_ENABLED").map(|v| v.trim() != "0").unwrap_or(true)))
}
fn ai_enabled_b() -> bool { ai_gate_b().load(std::sync::atomic::Ordering::Relaxed) }
async fn ai_status_h() -> axum::Json<serde_json::Value> {
    axum::Json(ai_feature::status(ai_enabled_b(), "127.0.0.1:11434"))
}
async fn ai_start_h() -> axum::Json<serde_json::Value> {
    ai_gate_b().store(true, std::sync::atomic::Ordering::Relaxed);
    axum::Json(ai_feature::status(ai_enabled_b(), "127.0.0.1:11434"))
}
async fn ai_stop_h() -> axum::Json<serde_json::Value> {
    ai_gate_b().store(false, std::sync::atomic::Ordering::Relaxed);
    axum::Json(ai_feature::status(false, "127.0.0.1:11434"))
}
async fn ai_task_h(axum::Json(req): axum::Json<serde_json::Value>) -> axum::Json<serde_json::Value> {
    let enabled = ai_enabled_b();
    axum::Json(tokio::task::spawn_blocking(move || {
        ai_feature::run_task(enabled, &req, "bus routes, stops, realtime ETA and trip planning", "127.0.0.1:11434")
    }).await.unwrap_or_else(|_| serde_json::json!({"status":"cannot_judge","cannot_judge":true,"reason":"task_panicked"})))
}
async fn evidence_h() -> axum::Json<serde_json::Value> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs()).unwrap_or(0);
    axum::Json(serde_json::json!({
        "service": "taiwan-bus-info",
        "evidence_status": "partial",
        "provenance_zh": "資料來源清單見 README.md 與 docs/API.md；本服務未儲存逐筆來源紀錄，未記錄者為 cannot_judge，不代表安全/正常/合格",
        "provenance_en": "Sources are listed in README.md and docs/API.md; per-record provenance is not stored by this service and unrecorded provenance is cannot_judge, never safe",
        "per_record_provenance": "cannot_judge",
        "ai_status_endpoint": "/api/ai/status",
        "generated_at_unix": now
    }))
}

async fn pmtiles_info_h() -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({
        "service": "taiwan-bus-info", "status": "cannot_judge", "judgeable": false,
        "format": "PMTiles v3 (MVT, uncompressed)",
        "reason_zh": "PMTiles v3 writer 已納入 src/pmtiles.rs（含單元測試），但本批尚未將本服務 collection 接上封存產生；回 cannot_judge，絕不回空檔或臆測幾何",
        "reason_en": "PMTiles v3 writer is included (src/pmtiles.rs, unit-tested) but no collection of this service is wired to archive generation in this batch; cannot_judge, never an empty or guessed archive",
        "existing_geo_endpoints": ["/api/export/stops.geojson"],
        "max_zoom_range": [0, 14],
        "languages": ["zh-TW", "en", "ja", "ko", "fr", "de"],
        "i18n_note": "Homepage main copy only in six languages; untranslated content remains zh-TW/en (partial, labelled in UI)"
    }))
}

#[tokio::main]
async fn main() {
    let app_state = App {
        cache: Arc::new(Mutex::new(HashMap::new())),
        tokens: Arc::new(Mutex::new(HashMap::new())),
        geocode_cache: Arc::new(Mutex::new(HashMap::new())),
        push_subs: Arc::new(Mutex::new(HashMap::new())),
    };
    let app = Router::new()
        .route("/", get(|| async { Html(INDEX) }))
        .route("/api/ai/status", axum::routing::get(ai_status_h))
        .route("/api/ai/start", axum::routing::post(ai_start_h))
        .route("/api/ai/stop", axum::routing::post(ai_stop_h))
        .route("/api/ai/task", axum::routing::post(ai_task_h))
        .route("/api/evidence", axum::routing::get(evidence_h))
        .route("/api/pmtiles", axum::routing::get(pmtiles_info_h))
        .route("/manifest.webmanifest", get(manifest))
        .route("/sw.js", get(service_worker))
        .route("/offline.html", get(offline_page))
        .route("/icon-192.png", get(icon_192))
        .route("/icon-512.png", get(icon_512))
        .route("/icon-maskable-512.png", get(icon_maskable_512))
        .route("/api/health", get(health))
        .route("/api/push/config", get(push_config_api))
        .route("/api/push/subscribe", post(push_subscribe_api))
        .route("/api/push/unsubscribe", post(push_unsubscribe_api))
        .route("/api/cities", get(cities_api))
        .route("/api/sources", get(sources_api))
        .route("/api/directory", get(directory_api))
        .route("/api/summary", get(summary_api))
        .route("/api/routes", get(routes_api))
        .route("/api/stops", get(stops_api))
        .route("/api/route", get(route_detail_api))
        .route("/api/realtime", get(realtime_api))
        .route("/api/nearby", get(nearby_api))
        .route("/api/geocode", get(geocode_api))
        .route("/api/plan", post(plan_api))
        .route("/api/tdx/check", post(tdx_check_api))
        .route("/api/export/stops.geojson", get(stops_geojson))
        .route("/api/export/routes.csv", get(routes_csv))
        .with_state(app_state)
        ;
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8921);
    let addr = service_core::resolve_bind(std::env::var("BIND_ADDR").ok().as_deref(), None, port);
    println!("taiwan-bus-info listening on http://{addr}");
    let listener = match service_core::runtime::make_listener(&addr).await {
        Ok(v) => v,
        Err(e) => { eprintln!("error: cannot bind {addr}: {e} (address already in use or invalid; set PORT or BIND_ADDR to a free address)"); std::process::exit(1); }
    };
    let activity = std::sync::Arc::new(service_core::Activity::new());
    let idle_secs = service_core::idle_secs_from_env();
    let app = service_core::runtime::with_activity_tracking(app, activity.clone());
    if let Err(e) = axum::serve(listener, app)
        .with_graceful_shutdown(service_core::runtime::shutdown_signal(activity, idle_secs))
        .await { eprintln!("error: server failed: {e }"); std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cities_cover_taiwan() {
        // TaipeiOpen + NewTaipeiOpen + TaoyuanOpen + 22 TDX cities/counties + InterCity
        assert_eq!(CITIES.len(), 26);
        assert!(open_base("TaipeiOpen").is_some());
        assert!(open_base("NewTaipeiOpen").is_some());
        assert!(open_base("Taoyuan").is_none());
        assert!(is_keyless("TaoyuanOpen"));
        assert!(!is_keyless("Taoyuan"));
        assert!(city_meta("Taoyuan").is_some());
        assert!(city_meta("TaoyuanOpen").is_some());
        assert!(city_meta("InterCity").is_some());
        assert!(city_meta("Nowhere").is_none());
    }

    #[test]
    fn headway_and_clock() {
        assert_eq!(parse_headway_code("0406"), Some(5.0));
        assert_eq!(parse_headway_code("0715"), Some(11.0));
        assert_eq!(parse_headway_code(""), None);
        assert_eq!(parse_hhmm("05:10"), Some(310));
        assert_eq!(parse_hhmm("0510"), Some(310));
        assert_eq!(fmt_clock(1500.0), "01:00+1d");
        assert_eq!(fmt_hhmm4("2210"), "22:10");
    }

    #[test]
    fn haversine_taipei_taoyuan() {
        let d = haversine_m(25.0478, 121.5170, 24.9893, 121.3136);
        assert!(d > 19_000.0 && d < 23_000.0, "d={d}");
    }

    #[test]
    fn parse_taipei_sample() {
        let stops = json!({"EssentialInfo": {"UpdateTime": "2026/12/25 17:42:55"}, "BusInfo": [
            {"Id": 10000, "routeId": 10443, "nameZh": "蘆洲總站", "nameEn": "Luzhou Bus Terminal", "seqNo": 9, "longitude": "121.465804", "latitude": "25.089056", "goBack": "0", "address": "中正路333號", "stopLocationId": 3698}
        ]});
        let routes = json!({"BusInfo": [
            {"Id": 10443, "providerName": "三重客運", "nameZh": "508", "nameEn": "508", "pathAttributeId": 104430, "departureZh": "蘆洲", "destinationZh": "大同", "goFirstBusTime": "0500", "goLastBusTime": "2210", "backFirstBusTime": "0500", "backLastBusTime": "2200", "peakHeadway": "0715", "offPeakHeadway": "1220", "headwayDesc": "", "ticketPriceDescriptionZh": "一段票", "ticketPriceDescriptionEn": "1 segment"},
            {"Id": 10443, "providerName": "三重客運", "nameZh": "508", "nameEn": "508", "pathAttributeId": 104431, "departureZh": "蘆洲", "destinationZh": "大同", "goFirstBusTime": "0500", "goLastBusTime": "2210", "backFirstBusTime": "0500", "backLastBusTime": "2200", "peakHeadway": "0715", "offPeakHeadway": "1220", "headwayDesc": "", "ticketPriceDescriptionZh": "一段票", "ticketPriceDescriptionEn": "1 segment"}
        ]});
        let (stops, routes, update) = parse_taipei_static(&stops, &routes);
        assert_eq!(stops.len(), 1);
        assert_eq!(routes.len(), 1);
        assert_eq!(routes[0].subroute_ids.len(), 2);
        assert_eq!(routes[0].first_bus, "05:00");
        assert!(routes[0].headway_avg_mins.unwrap() > 10.0);
        assert_eq!(update, "2026/12/25 17:42:55");
    }

    #[test]
    fn parse_tdx_sample() {
        let sor = json!([{
            "RouteUID": "TAO101", "Direction": 0, "UpdateTime": "2026-12-25T17:56:59+08:00",
            "Stops": [
                {"StopUID": "TAO1", "StationID": "3435", "StopName": {"Zh_tw": "水汴頭", "En": "ShueiBianTou"}, "StopPosition": {"PositionLat": 25.026746, "PositionLon": 121.305556}, "StopSequence": 1},
                {"StopUID": "TAO2", "StationID": "3436", "StopName": {"Zh_tw": "下一站", "En": "Next"}, "StopPosition": {"PositionLat": 25.020000, "PositionLon": 121.300000}, "StopSequence": 2}
            ]
        }]);
        let routes = json!([{
            "RouteUID": "TAO101", "RouteName": {"Zh_tw": "101", "En": "101"},
            "DepartureStopName": {"Zh_tw": "水汴頭", "En": "ShueiBianTou"},
            "DestinationStopName": {"Zh_tw": "終點", "En": "Terminal"},
            "Operators": [{"OperatorName": {"Zh_tw": "桃園客運", "En": "Taoyuan Bus"}}],
            "SubRoutes": [{"SubRouteUID": "TAO1010", "Direction": 0, "FirstBusTime": "0600", "LastBusTime": "2200"}]
        }]);
        let shape = json!([{
            "RouteUID": "TAO101", "SubRouteUID": "TAO1010", "Direction": 0,
            "Geometry": "LINESTRING(121.305556 25.026746,121.300000 25.020000)"
        }]);
        let fare = json!([{"RouteUID": "TAO101", "IsFreeBus": true, "FarePricingType": 0}]);
        let (stops, routes, shapes, _) =
            parse_tdx_static(&sor, &routes, Some(&shape), Some(&fare), true);
        assert_eq!(stops.len(), 2);
        assert_eq!(routes[0].name_zh, "101");
        assert_eq!(routes[0].first_bus, "06:00");
        assert!(routes[0].is_free_bus);
        assert!(!routes[0].is_taoyuan_minibus);
        assert_eq!(shapes.len(), 1);
        assert_eq!(shapes[0].points.len(), 2);
        assert!((shapes[0].points[0].0 - 25.026746).abs() < 1e-9);
        let bus = json!([{"PlateNumb": "ABC-123", "RouteUID": "TAO101", "SubRouteUID": "TAO1010", "RouteName": {"Zh_tw": "101", "En": "101"}, "Direction": 0, "BusPosition": {"PositionLat": 25.02, "PositionLon": 121.30}, "Speed": 30, "Azimuth": 90, "GPSTime": "2026-12-25T18:00:00+08:00", "DutyStatus": 1}]);
        let eta = json!([{"RouteUID": "TAO101", "StopUID": "TAO1", "Direction": 0, "StopStatus": 0, "EstimateTime": 300}]);
        let (buses, eta, _) = parse_tdx_realtime(&bus, &eta);
        assert_eq!(buses.len(), 1);
        assert_eq!(eta[0].estimate_secs, Some(300));
    }

    fn synthetic_dataset() -> Dataset {
        let mk = |id: &str, name: &str, lat: f64, lon: f64, seq: i64| StopOnRoute {
            stop_id: id.into(),
            station_id: format!("st-{id}"),
            name_zh: name.into(),
            name_en: name.into(),
            lat,
            lon,
            address: String::new(),
            route_id: "R1".into(),
            direction: 0,
            seq,
        };
        let mut ds = Dataset {
            city: "TaipeiOpen".into(),
            source: "taipei_open".into(),
            static_at: Instant::now(),
            static_time_text: String::new(),
            stops: vec![
                mk("s1", "A", 25.0000, 121.5000, 1),
                mk("s2", "B", 25.0050, 121.5050, 2),
                mk("s3", "C", 25.0100, 121.5100, 3),
                mk("s4", "D", 25.0150, 121.5150, 4),
            ],
            routes: vec![RouteInfo {
                route_id: "R1".into(),
                name_zh: "1".into(),
                name_en: "1".into(),
                departure_zh: "A".into(),
                departure_en: "A".into(),
                destination_zh: "D".into(),
                destination_en: "D".into(),
                operator_zh: "Op".into(),
                first_bus: "05:00".into(),
                last_bus: "22:00".into(),
                first_bus_back: "05:00".into(),
                last_bus_back: "22:00".into(),
                headway_text: String::new(),
                headway_avg_mins: Some(10.0),
                ticket_zh: String::new(),
                ticket_en: String::new(),
                is_free_bus: false,
                is_taoyuan_minibus: false,
                route_type: String::new(),
                subroute_ids: vec![],
            }],
            shapes: vec![],
            realtime: vec![],
            eta: vec![],
            realtime_at: None,
            realtime_time_text: String::new(),
            error: String::new(),
            index: HashMap::new(),
        };
        ds.build_index();
        ds
    }

    #[test]
    fn plan_direct_synthetic() {
        let ds = synthetic_dataset();
        let req = PlanReq {
            city: "TaipeiOpen".into(),
            from: PlanPoint { lat: 25.0001, lon: 121.5001, label: "from".into() },
            to: PlanPoint { lat: 25.0151, lon: 121.5151, label: "to".into() },
            depart: "10:00".into(),
            radius_m: Some(800.0),
        };
        let out = plan_trips(&ds, &req);
        let direct = out["direct"].as_array().unwrap();
        assert_eq!(direct.len(), 1);
        assert_eq!(direct[0]["legs"][0]["route_name_zh"], "1");
        assert_eq!(direct[0]["legs"][0]["board_stop"]["name_zh"], "A");
        assert_eq!(direct[0]["legs"][0]["alight_stop"]["name_zh"], "D");
        assert!(direct[0]["total_mins"].as_f64().unwrap() > 5.0);
        assert_eq!(direct[0]["depart_clock"], "10:00");
    }

    #[test]
    fn plan_reverse_no_direct() {
        let ds = synthetic_dataset();
        let req = PlanReq {
            city: "TaipeiOpen".into(),
            from: PlanPoint { lat: 25.0151, lon: 121.5151, label: "from".into() },
            to: PlanPoint { lat: 25.0001, lon: 121.5001, label: "to".into() },
            depart: "10:00".into(),
            radius_m: Some(300.0),
        };
        let out = plan_trips(&ds, &req);
        assert!(out["direct"].as_array().unwrap().is_empty());
    }

    #[test]
    fn directory_covers_22_counties() {
        assert_eq!(DIRECTORY.len(), 22);
        let codes: HashSet<&str> = DIRECTORY.iter().map(|d| d.0).collect();
        assert_eq!(codes.len(), 22);
        for d in DIRECTORY {
            assert!(d.6.starts_with("https://"), "{} official url", d.0);
            assert!(city_meta(d.3).is_some(), "{} dataset", d.0);
            assert!(d.4.contains(&"official_site"), "{} official badge", d.0);
        }
        let keyless: Vec<&str> = DIRECTORY
            .iter()
            .filter(|d| d.4.contains(&"keyless_live"))
            .map(|d| d.0)
            .collect();
        assert_eq!(keyless, vec!["Taipei", "NewTaipei"]);
        let taoyuan = DIRECTORY.iter().find(|d| d.0 == "Taoyuan").unwrap();
        assert!(taoyuan.4.contains(&"keyless_static"));
        assert!(taoyuan.4.contains(&"tdx_key"));
        assert!(!taoyuan.4.contains(&"keyless_live"));
        assert_eq!(taoyuan.3, "TaoyuanOpen");
    }

    #[test]
    fn eta_direction_from_stop_record() {
        // GoBack 2 (not departed) and GoBack 0 on a return stop must both
        // resolve to the stop-on-route direction.
        let bus = json!({"EssentialInfo": {"UpdateTime": "2026/12/25 18:41:10"}, "BusInfo": []});
        let eta = json!({"BusInfo": [
            {"RouteID": 16591, "StopID": 216344, "EstimateTime": "-1", "GoBack": "2"},
            {"RouteID": 16591, "StopID": 999, "EstimateTime": "300", "GoBack": "0"}
        ]});
        let mut stop_dir = HashMap::new();
        stop_dir.insert(("16591".to_string(), "216344".to_string()), 0i64);
        stop_dir.insert(("16591".to_string(), "999".to_string()), 1i64);
        let (_, eta, _) = parse_taipei_realtime(&bus, &eta, &HashMap::new(), &stop_dir);
        assert_eq!(eta[0].direction, 0);
        assert_eq!(eta[0].status_code, -1);
        assert_eq!(eta[1].direction, 1);
        assert_eq!(eta[1].estimate_secs, Some(300));
    }

    #[test]
    fn parse_taoyuan_open_sample() {
        // Shapes/names mirror the verified 2026-12-25 upstream XML records.
        let route_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<BusInfo>
<Route><ID>3020</ID><ProviderId>1</ProviderId><nameZh>1A</nameZh><ddesc>中壢分局 - 桃園巨蛋</ddesc><departureZh>中壢分局</departureZh><destinationZh>桃園巨蛋</destinationZh><gxcode>3020</gxcode><RouteType>RTY</RouteType></Route>
<Route><ID>7302</ID><ProviderId>29</ProviderId><nameZh>T302</nameZh><ddesc>捷運山鼻站 - 大古山遊客中心</ddesc><departureZh>捷運山鼻站</departureZh><destinationZh>大古山遊客中心</destinationZh><gxcode>7302</gxcode><RouteType>RTY</RouteType></Route>
<Route><ID>608</ID><ProviderId>19</ProviderId><nameZh>L608</nameZh><departureZh>甲</departureZh><destinationZh>乙</destinationZh><RouteType>免費巴士</RouteType></Route>
<Route><ID>3020</ID><ProviderId>2</ProviderId><nameZh>1A</nameZh><departureZh>中壢分局</departureZh><destinationZh>桃園巨蛋</destinationZh><RouteType>RTY</RouteType></Route>
</BusInfo>"#;
        let shape_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<BusShapeList><Shape><RouteID>3020</RouteID><Zh_tw>1A</Zh_tw><En>1A</En><SubRouteID>3020</SubRouteID><Direction>0</Direction><Geometry>LINESTRING(121.22202 24.95368,121.32502 24.99349)</Geometry></Shape></BusShapeList>"#;
        let (routes, shapes) = parse_taoyuan_open(route_xml, shape_xml);
        assert_eq!(routes.len(), 3, "duplicate route ID merged");
        let t302 = routes.iter().find(|r| r.name_zh == "T302").unwrap();
        assert!(t302.is_taoyuan_minibus);
        assert!(!t302.is_free_bus);
        let l608 = routes.iter().find(|r| r.name_zh == "L608").unwrap();
        assert!(l608.is_free_bus);
        assert!(!l608.is_taoyuan_minibus);
        assert_eq!(shapes.len(), 1);
        assert_eq!(shapes[0].route_id, "3020");
        assert_eq!(shapes[0].points.len(), 2);
        assert!(is_taoyuan_minibus_name("T512A"));
        assert!(!is_taoyuan_minibus_name("T"));
        assert!(!is_taoyuan_minibus_name("307"));
    }

    #[test]
    fn linestring_parsing() {
        assert_eq!(parse_linestring("LINESTRING(121.0 25.0,121.1 25.1)").len(), 2);
        assert_eq!(parse_linestring("MULTILINESTRING((121.0 25.0,121.1 25.1))").len(), 2);
        assert!(parse_linestring("").is_empty());
        assert!(parse_linestring("LINESTRING(0 0)").is_empty());
    }

    #[test]
    fn pwa_manifest_and_sw() {
        let m: Value = serde_json::from_str(MANIFEST).unwrap();
        assert!(m["name"].as_str().unwrap().contains("Taiwan Bus"));
        assert!(m["name"].as_str().unwrap().chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        assert_eq!(m["display"], "standalone");
        assert_eq!(m["start_url"], "/");
        let icons = m["icons"].as_array().unwrap();
        assert_eq!(icons.len(), 3);
        assert!(icons.iter().any(|i| i["sizes"] == "192x192"));
        assert!(icons.iter().any(|i| i["purpose"] == "maskable"));
        // PNG magic + non-trivial size for the generated icons.
        for icon in [ICON_192, ICON_512, ICON_MASKABLE_512] {
            assert_eq!(&icon[..8], b"\x89PNG\r\n\x1a\n");
            assert!(icon.len() > 500);
        }
        // Service worker: shell precache, SWR, offline fallback, push.
        for needle in ["staleWhileRevalidate", "/offline.html", "addEventListener('push'",
                       "addEventListener('notificationclick'", "cannot_judge", "skipWaiting"] {
            assert!(SERVICE_WORKER.contains(needle), "sw missing {needle}");
        }
        assert!(OFFLINE_HTML.contains("cannot_judge"));
        assert!(OFFLINE_HTML.contains("You are offline"));
    }

    #[test]
    fn push_subscription_validation() {
        let ok = json!({"endpoint": "https://push.example.com/abc",
                        "keys": {"p256dh": "BPk", "auth": "secret-auth"}});
        assert_eq!(validate_push_subscription(&ok).unwrap(), "https://push.example.com/abc");
        assert!(validate_push_subscription(&json!({"endpoint": "http://x", "keys": {"p256dh": "a", "auth": "b"}})).is_err());
        assert!(validate_push_subscription(&json!({"endpoint": "https://x"})).is_err());
        assert!(validate_push_subscription(&json!({"endpoint": "https://x", "keys": {"p256dh": "", "auth": "b"}})).is_err());
        // Status shape is honest in both branches (env-dependent enabled flag).
        let st = push_status_json(2);
        assert_eq!(st["subscriptions_stored"], 2);
        assert_eq!(st["sender"], "not_implemented");
        if st["enabled"] == json!(false) {
            assert_eq!(st["status"], "cannot_judge");
            assert!(st["vapid_public_key"].is_null());
        } else {
            assert_eq!(st["status"], "enabled");
        }
    }

    #[test]
    fn eta_labels() {
        assert_eq!(eta_label(-4).1, "Not in service today");
        assert_eq!(eta_label(1).0, "尚未發車");
    }
}
