//! PMTiles v3 archive writer (batch1 2026-12-31).
//! Spec: https://github.com/protomaps/PMTiles/blob/main/spec/v3/spec.md
//! Single-file archive of MVT tiles: 127-byte header, root directory
//! (varint entries, Hilbert tile ids), JSON metadata, tile data.
//! No compression (internal=none, tile=none); identical tile contents
//! are deduplicated. Generated on demand from live collection features;
//! features without geometry are excluded, never guessed (cannot_judge
//! is reported by the HTTP layer when nothing is judgeable).

use axum::{
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use std::collections::HashMap;

pub const PMTILES_MAX_ZOOM: u32 = 14;
pub const PMTILES_DEFAULT_MAX_ZOOM: u32 = 10;
pub const PMTILES_MAX_TILES: usize = 8192;

/// Hilbert-curve tile id (PMTiles v3 zxy_to_tileid).
pub fn zxy_to_tile_id(z: u32, x: u32, y: u32) -> u64 {
    if z == 0 {
        return 0;
    }
    let acc: u64 = ((1u64 << (2 * z)) - 1) / 3;
    let n = 1i64 << z;
    let (mut x, mut y) = (i64::from(x), i64::from(y));
    let mut d: u64 = 0;
    let mut s = n / 2;
    while s > 0 {
        let rx = if x & s != 0 { 1 } else { 0 };
        let ry = if y & s != 0 { 1 } else { 0 };
        d += (s as u64) * (s as u64) * ((3 * rx) ^ ry) as u64;
        if ry == 0 {
            if rx == 1 {
                x = s - 1 - (x & (s - 1));
                y = s - 1 - (y & (s - 1));
            }
            std::mem::swap(&mut x, &mut y);
        }
        s /= 2;
    }
    acc + d
}

fn varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            break;
        }
        out.push(b | 0x80);
    }
}

struct Entry {
    tile_id: u64,
    offset: u64,
    length: u64,
    run_length: u64,
}

fn serialize_directory(entries: &[Entry]) -> Vec<u8> {
    let mut out = Vec::new();
    varint(&mut out, entries.len() as u64);
    let mut last_id = 0u64;
    for e in entries {
        varint(&mut out, e.tile_id - last_id);
        last_id = e.tile_id;
    }
    for e in entries {
        varint(&mut out, e.run_length);
    }
    for e in entries {
        varint(&mut out, e.length);
    }
    for (i, e) in entries.iter().enumerate() {
        if i > 0 && e.offset == entries[i - 1].offset + entries[i - 1].length {
            varint(&mut out, 0);
        } else {
            varint(&mut out, e.offset + 1);
        }
    }
    out
}

/// Build a PMTiles v3 archive from (z, x, y, mvt_bytes) tiles.
/// `bbox` is CRS84 [min_lon, min_lat, max_lon, max_lat].
pub fn build_pmtiles(
    mut tiles: Vec<(u32, u32, u32, Vec<u8>)>,
    metadata_json: &str,
    bbox: [f64; 4],
    min_zoom: u32,
    max_zoom: u32,
) -> Vec<u8> {
    tiles.sort_by_key(|(z, x, y, _)| zxy_to_tile_id(*z, *x, *y));
    let addressed = tiles.len() as u64;
    // Deduplicate identical contents; merge consecutive tile ids that
    // share the same content into run_length entries.
    let mut contents: Vec<&[u8]> = Vec::new();
    let mut content_index: HashMap<&[u8], usize> = HashMap::new();
    let mut entries: Vec<Entry> = Vec::new();
    let mut offsets: Vec<u64> = Vec::new();
    let mut tile_data_len: u64 = 0;
    for (z, x, y, bytes) in &tiles {
        let idx = *content_index.entry(bytes.as_slice()).or_insert_with(|| {
            contents.push(bytes.as_slice());
            offsets.push(tile_data_len);
            tile_data_len += bytes.len() as u64;
            contents.len() - 1
        });
        let tile_id = zxy_to_tile_id(*z, *x, *y);
        if let Some(last) = entries.last_mut() {
            if last.offset == offsets[idx]
                && last.length == bytes.len() as u64
                && last.tile_id + last.run_length == tile_id
            {
                last.run_length += 1;
                continue;
            }
        }
        entries.push(Entry {
            tile_id,
            offset: offsets[idx],
            length: bytes.len() as u64,
            run_length: 1,
        });
    }
    let root_dir = serialize_directory(&entries);
    let metadata = metadata_json.as_bytes();
    let header_len: u64 = 127;
    let root_off = header_len;
    let meta_off = root_off + root_dir.len() as u64;
    let leaf_off = meta_off + metadata.len() as u64;
    let tile_off = leaf_off;
    let e7 = |v: f64| (v * 10_000_000.0).round() as i32;
    let center_lon = (bbox[0] + bbox[2]) / 2.0;
    let center_lat = (bbox[1] + bbox[3]) / 2.0;
    let mut out = Vec::with_capacity((tile_off + tile_data_len) as usize);
    out.extend_from_slice(b"PMTiles");
    out.push(3); // spec version
    for v in [
        root_off,
        root_dir.len() as u64,
        meta_off,
        metadata.len() as u64,
        leaf_off,
        0, // leaf directories length (none; root holds all entries)
        tile_off,
        tile_data_len,
        addressed,
        entries.len() as u64,
        contents.len() as u64,
    ] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.push(1); // clustered
    out.push(1); // internal compression: none
    out.push(1); // tile compression: none (raw MVT)
    out.push(1); // tile type: MVT
    out.push(min_zoom as u8);
    out.push(max_zoom as u8);
    for v in [e7(bbox[0]), e7(bbox[1]), e7(bbox[2]), e7(bbox[3])] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.push(max_zoom.min(10) as u8); // center zoom
    out.extend_from_slice(&e7(center_lon).to_le_bytes());
    out.extend_from_slice(&e7(center_lat).to_le_bytes());
    debug_assert_eq!(out.len(), 127);
    out.extend_from_slice(&root_dir);
    out.extend_from_slice(metadata);
    for c in &contents {
        out.extend_from_slice(c);
    }
    out
}

/// Tile x/y range covering `bbox` at zoom `z` (XYZ / WebMercatorQuad).
pub fn tile_range(bbox: [f64; 4], z: u32) -> (u32, u32, u32, u32) {
    let n = f64::from(1u32 << z);
    let tx = |lon: f64| (((lon + 180.0) / 360.0 * n).floor()).clamp(0.0, n - 1.0) as u32;
    let ty = |lat: f64| {
        let r = lat.clamp(-85.051_128_78, 85.051_128_78).to_radians();
        (((1.0 - (r.tan() + 1.0 / r.cos()).ln() / std::f64::consts::PI) / 2.0 * n).floor())
            .clamp(0.0, n - 1.0) as u32
    };
    (tx(bbox[0]), ty(bbox[3]), tx(bbox[2]), ty(bbox[1]))
}

/// HTTP response for a generated archive, with single-range support so
/// PMTiles clients (pmtiles.js / MapLibre protocol) can stream it.
pub fn pmtiles_response(bytes: Vec<u8>, filename: &str, headers: &HeaderMap) -> Response {
    let total = bytes.len();
    let range = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("bytes="))
        .and_then(|v| v.split_once('-'));
    let mut h = HeaderMap::new();
    h.insert(
        header::CONTENT_TYPE,
        "application/vnd.pmtiles".parse().unwrap(),
    );
    h.insert(header::ACCEPT_RANGES, "bytes".parse().unwrap());
    if let Ok(v) = format!("attachment; filename=\"{filename}\"").parse() {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    if let Some((start_s, end_s)) = range {
        let parsed = if start_s.is_empty() {
            end_s
                .parse::<usize>()
                .ok()
                .map(|suffix| (total.saturating_sub(suffix), total - 1))
        } else {
            start_s.parse::<usize>().ok().map(|start| {
                let end = end_s
                    .parse::<usize>()
                    .unwrap_or(total - 1)
                    .min(total - 1);
                (start, end)
            })
        };
        match parsed {
            Some((start, end)) if start < total && start <= end => {
                if let Ok(v) = format!("bytes {start}-{end}/{total}").parse() {
                    h.insert(header::CONTENT_RANGE, v);
                }
                return (StatusCode::PARTIAL_CONTENT, h, bytes[start..=end].to_vec())
                    .into_response();
            }
            _ => {
                if let Ok(v) = format!("bytes */{total}").parse() {
                    h.insert(header::CONTENT_RANGE, v);
                }
                return (StatusCode::RANGE_NOT_SATISFIABLE, h, Vec::new()).into_response();
            }
        }
    }
    (h, bytes).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_ids_match_spec_examples() {
        // PMTiles v3 spec worked examples.
        assert_eq!(zxy_to_tile_id(0, 0, 0), 0);
        assert_eq!(zxy_to_tile_id(1, 0, 0), 1);
        assert_eq!(zxy_to_tile_id(1, 0, 1), 2);
        assert_eq!(zxy_to_tile_id(1, 1, 1), 3);
        assert_eq!(zxy_to_tile_id(1, 1, 0), 4);
        assert_eq!(zxy_to_tile_id(2, 0, 0), 5);
    }

    #[test]
    fn archive_header_and_layout() {
        let tiles = vec![
            (0, 0, 0, vec![1u8, 2, 3]),
            (1, 1, 0, vec![1u8, 2, 3]), // duplicate content -> dedup
            (1, 1, 1, vec![9u8]),
        ];
        let arc = build_pmtiles(tiles, "{\"name\":\"t\"}", [119.0, 21.5, 122.5, 25.5], 0, 1);
        assert_eq!(&arc[0..7], b"PMTiles");
        assert_eq!(arc[7], 3);
        let u64le = |off: usize| u64::from_le_bytes(arc[off..off + 8].try_into().unwrap());
        assert_eq!(u64le(8), 127); // root dir offset
        let tile_off = u64le(56) as usize;
        let tile_len = u64le(64) as usize;
        assert_eq!(tile_len, 4); // 3 + 1 after dedup
        assert_eq!(u64le(72), 3); // addressed tiles
        assert_eq!(u64le(88), 2); // unique contents
        assert_eq!(arc.len(), tile_off + tile_len);
        assert_eq!(arc[96], 1); // clustered
        assert_eq!(arc[99], 1); // tile type MVT
        assert_eq!(arc[100], 0); // min zoom
        assert_eq!(arc[101], 1); // max zoom
    }

    #[test]
    fn tile_range_taiwan() {
        let (x0, y0, x1, y1) = tile_range([119.0, 21.5, 122.5, 25.5], 10);
        assert!(x0 <= x1 && y0 <= y1);
        assert!((x1 - x0) < 20 && (y1 - y0) < 20);
    }
}
