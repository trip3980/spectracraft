// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

use crate::PlayerError;

// ============================================================================
// SECTION 8A: Embedded Transparent `VECTRA CRAFT` Emblem & WarmClusterSolidTheme
// ============================================================================

pub const PLAYER_APP_NAME: &str = "VectraCraft VX Player";
pub const PLAYER_VERSION: &str = "0.8.0";
pub const MIRRORED_STUDIO_NAME: &str = "VectraCraft VX Studio";
pub const MIRRORED_STUDIO_COMMIT_ANCHOR: &str = "61fb030";
pub const MIRRORED_LICENSE_ID: &str = "LicenseRef-VectraCraft-Source-Available-1.0";

pub const EMBEDDED_EMBLEM_WIDTH: u32 = 192;
pub const EMBEDDED_EMBLEM_HEIGHT: u32 = 192;

pub const EMBEDDED_VECTRACRAFT_VX_EMBLEM_RLE_B64: &str = concat!(
    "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",
    "IBQvHRHQFi8cEXAYLxlQFB4vFJARHS8YUBUvHIAYLxkAABEaHxswFB8SFB8bEBIdHxYwGS8YMBQfGyAVHB0XEBof",
    "FRAcGIATLxQQEx8XEBQfHBASFxMRHB8XQBQTERAUHx0hExEdHxUQFx8dESAaHBsfFdARGy8XcBIdLxUwERwvGbAW",
    "Lx4TMBIdLxVwEx4fHRIAABASHh8VQBQRFR8bEBIcHxUgER0ZHx0RIBUfGxASFSIREBsfFhATEpAbHxkQFx4REBQf",
    "HhgcHiEdHxWAFB8cESARHR8YFx4fFyARHiUfGuAULx0ScBYvHBEgGC8dEsAaLxsRIBgvGoAaLxcAABEULxRgFR8c",
    "FhofGxEgFh0RHB8VIBUfHRgsQBsfFcAWHx4SHBkgFB8eGx0eIR4fFYAUHxwRIBEdHx4vGDAVHyUfHhPgGi8YcBEd",
    "LxQQEx4vFtATHi8WEBEdLxVwFC8dEgAAERUvFGAVHx4vHBEwHBsTGh8ZIBUfHhwfHREwGh8VwBIdHxkeFCAUHxwQ",
    "EhgiHR8XMBESMBUfHREgER0fFhsfGjAZHiweHxjgEx4fHhNgFy8bIRovGxHgFy8dEhAZLxsRUBEcLxYAABITHh8V",
    "QBIQFR8cFh8eFCATHz0fHRIQFR8cERYZQBofFtAZHx4cMBQfHDAaFxgfHDARHBYgFB8cMBEdHxMULxUQER0XIRcf",
    "HBHgGC8aUBMeHx4TEBYvHhLwERwvGhESHC8WUBcvGwAAExEcHxowEh0SFB8cEBofHBEQGB0SERIcHxYQFB8bcBof",
    "FdAULxcgERcfHSQYHxUSHh8aIxofFCAWHx4TIBQeHxYQGx8eFBcfEyAUHh8XEdASHS8UQBsvGBARHS8XAAARFD8U",
    "EBUvHRMwER0vFAAAFBYvGRQXHR8TFx8dEhMeHxkTHRowGh8dExYfHRNQEhwfGBHQGh4TIBIdPh0eHRMQFBwfHi8Z",
    "ERATHS4aIBouHBEULi0eGSAXPhTgFi8bESAWLx0SEBgvHBEAABIZLxwREBovGjAYLxoAABYWHD8eGRUdLhcQGC4c",
    "Hh0UEBEcLhscLhlQGT4V0BESQHIwERIkEkAyESARMiBiIBEyEeARHC8WEBIdLxUQFB4vFJARkBIdLxgQEh4vFRAT",
    "Hh8eEwAAGBMkEhARMhEgUhEgchFQETIRAABOFS8dERkvGhARHC8ZkBIcFZAVLx4TEBcvHREZLxgAAI4aLxoeHx4T",
    "EBcvHRGQGR8cEZAaLxshHC8bHh8eEQAAXSEAAC8UXxcQEx4vFpAUPxiQEx4vFhAUHk8XAABeExwSAAAvGT8cERAa",
    "LxoRgBEcPx4UgBEXLx0SEBk/HBEAAC4RGxQAAC0THxQAAC8SHi8UEBYvHhOQF18boBwvGRASHS8VAAAvEx8VAAAt",
    "Eh8VAAAwFx8YEBIdLxiQEh4vFx0vFpAUPxUQFR8bAAAwFB4TAAAtER4XAAAwERgSEBkvHBGQGy8bEBcvHRKQGS8c",
    "ERAYFAAAMBUeEQAALhwZAAAzFD8UkBYvHhIQERwvGZASHS8XAAAzGB0AAC8aHAAAMhEcLxmQEh0vFzAUHi8VkBUv",
    "HhMRAAAxGxwAAC8VHxcAADEYLx0RkBkvHBFAGC8cEZAaLxsSAAAwFB4XAAAvER0bAAAwEx4vFpAUPxRQER0vF5AT",
    "Hi8WAAAwFx8UAAAvFB8aEwAALxovGhARcBEdLxlwFS8eFJAXLx0SAAAuEhgfGAAALxIZHx0RAAAtFi8eEpAYLx0R",
    "gBovG5ARHC8aEQAALRsfGhIAADAYHhgAAC0RHS8WkBMeLxWQEh4vFpATHi8VEBEAACsVHRoRAAAvFR8eGxwUAAAr",
    "GS8ckBEcLxqwFy8dEpAYLxwSAAAqERobHB8YAAAvERUYLhMAACoVPxSQFy8eE6AREBsvGhGAER0vGAAAKxwfGhYT",
    "AAAwFBwdFxQSAAAoERwvGZATHi8WIBYTUBEXERATHi8VkBUvHhMAACgRFBYbHhcAADARHh8dHh8ZAAAoGC8dEpAa",
    "LxsREBIfG1AWHxYgGC8dEZAaLxsRAAAnFR8eHB4fEgAALxETFBodGhEAACcTHi8VkBYvHhMQERovFTARHR8eEhAR",
    "HC8YkBMeLxcAACgYHhsVEhEAADEbHxwYFQAAJxsvGpASHS8YERAWPxswFz8aIBYeHx4UkBcvHhIAACYUFxsfHBIA",
    "ADERPB8cAAAmFy8eEpAZLxwREBIeTxYQEh5PFSAZLxwRgBEbLxoAACYbHx0cHRMAADMTHR4XEgAAJBIdLxeQFD8U",
    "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",
    "AKQREhMVFhOwEiUTEgAP/wAA1A==",
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbaColor(pub [u8; 4]);

impl RgbaColor {
    pub const fn from_hex(rgb24: u32) -> Self {
        Self([
            ((rgb24 >> 16) & 0xFF) as u8,
            ((rgb24 >> 8) & 0xFF) as u8,
            (rgb24 & 0xFF) as u8,
            255,
        ])
    }

    pub const fn with_alpha(self, alpha: u8) -> Self {
        Self([self.0[0], self.0[1], self.0[2], alpha])
    }

    pub const fn to_hex_u32(self) -> u32 {
        ((self.0[0] as u32) << 16) | ((self.0[1] as u32) << 8) | (self.0[2] as u32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeaderEmblemSpec {
    pub width_dip: u32,
    pub height_dip: u32,
    pub opacity: u8,
    pub backing_circle: bool,
    pub bevel_ring: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CenterRibbonSealSpec {
    pub width_dip: u32,
    pub height_dip: u32,
    pub opacity: u8,
    pub normalized_anchor: (f32, f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarmClusterSolidTheme {
    pub bg_canvas: RgbaColor,
    pub surface_shell: RgbaColor,
    pub surface_menubar: RgbaColor,
    pub surface_elevated: RgbaColor,
    pub surface_well: RgbaColor,
    pub cluster_core: RgbaColor,
    pub cluster_hover: RgbaColor,
    pub drab_core: RgbaColor,
    pub drab_hover: RgbaColor,
    pub gold_champagne: RgbaColor,
    pub gold_luminous: RgbaColor,
    pub border_subtle: RgbaColor,
    pub border_cluster: RgbaColor,
    pub ink_vellum: RgbaColor,
    pub ink_sand: RgbaColor,
    pub ink_muted: RgbaColor,
    pub ink_on_gold: RgbaColor,
    pub uses_backdrop_blur: bool,
    pub window_radius_dip: f32,
    pub deck_radius_dip: f32,
    pub well_radius_dip: f32,
    pub pill_radius_dip: f32,
    pub header_emblem: HeaderEmblemSpec,
    pub ribbon_center_seal: CenterRibbonSealSpec,
}

impl Default for WarmClusterSolidTheme {
    fn default() -> Self {
        Self::canonical()
    }
}

impl WarmClusterSolidTheme {
    pub const fn canonical() -> Self {
        Self {
            bg_canvas: RgbaColor::from_hex(0x140F0D),
            surface_shell: RgbaColor::from_hex(0x211916),
            surface_menubar: RgbaColor::from_hex(0x1B1412),
            surface_elevated: RgbaColor::from_hex(0x2B211D),
            surface_well: RgbaColor::from_hex(0x17110F),
            cluster_core: RgbaColor::from_hex(0x453630),
            cluster_hover: RgbaColor::from_hex(0x524039),
            drab_core: RgbaColor::from_hex(0x9B7E4B),
            drab_hover: RgbaColor::from_hex(0xAD8E57),
            gold_champagne: RgbaColor::from_hex(0xC8A464),
            gold_luminous: RgbaColor::from_hex(0xDFC088),
            border_subtle: RgbaColor::from_hex(0x382C27),
            border_cluster: RgbaColor::from_hex(0x614D44),
            ink_vellum: RgbaColor::from_hex(0xFAF6F0),
            ink_sand: RgbaColor::from_hex(0xD8C8B2),
            ink_muted: RgbaColor::from_hex(0xA6927B),
            ink_on_gold: RgbaColor::from_hex(0x16100D),
            uses_backdrop_blur: false,
            window_radius_dip: 14.0,
            deck_radius_dip: 11.0,
            well_radius_dip: 9.0,
            pill_radius_dip: 6.0,
            header_emblem: HeaderEmblemSpec {
                width_dip: 46,
                height_dip: 46,
                opacity: 255,
                backing_circle: false,
                bevel_ring: false,
            },
            ribbon_center_seal: CenterRibbonSealSpec {
                width_dip: 96,
                height_dip: 96,
                opacity: 36,
                normalized_anchor: (0.5, 0.5),
            },
        }
    }
}

fn decode_base64_clean(input: &str) -> Result<Vec<u8>, PlayerError> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        if b.is_ascii_whitespace() || b == b'=' {
            continue;
        }
        let val: u32 = match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a' + 26) as u32,
            b'0'..=b'9' => (b - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(PlayerError::InvalidEmblemAsset),
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

fn encode_base64_bytes(data: &[u8]) -> String {
    const LUT: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    let mut i = 0;
    while i + 3 <= data.len() {
        let n = ((data[i] as u32) << 16) | ((data[i + 1] as u32) << 8) | (data[i + 2] as u32);
        out.push(LUT[((n >> 18) & 63) as usize] as char);
        out.push(LUT[((n >> 12) & 63) as usize] as char);
        out.push(LUT[((n >> 6) & 63) as usize] as char);
        out.push(LUT[(n & 63) as usize] as char);
        i += 3;
    }
    let rem = data.len() - i;
    if rem == 1 {
        let n = (data[i] as u32) << 16;
        out.push(LUT[((n >> 18) & 63) as usize] as char);
        out.push(LUT[((n >> 12) & 63) as usize] as char);
        out.push('=');
        out.push('=');
    } else if rem == 2 {
        let n = ((data[i] as u32) << 16) | ((data[i + 1] as u32) << 8);
        out.push(LUT[((n >> 18) & 63) as usize] as char);
        out.push(LUT[((n >> 12) & 63) as usize] as char);
        out.push(LUT[((n >> 6) & 63) as usize] as char);
        out.push('=');
    }
    out
}

pub fn decode_embedded_emblem_rgba(opacity_scale: u8) -> Result<Vec<u8>, PlayerError> {
    let rle = decode_base64_clean(EMBEDDED_VECTRACRAFT_VX_EMBLEM_RLE_B64)?;
    let total_px = (EMBEDDED_EMBLEM_WIDTH as usize) * (EMBEDDED_EMBLEM_HEIGHT as usize);
    let mut rgba = Vec::with_capacity(total_px * 4);
    let mut k = 0usize;
    let mut emitted_px = 0usize;

    while k < rle.len() {
        let b = rle[k];
        k += 1;
        let (run, a4): (usize, u8) = if b == 0x00 {
            let hi = *rle.get(k).ok_or(PlayerError::InvalidEmblemAsset)? as usize;
            let lo = *rle.get(k + 1).ok_or(PlayerError::InvalidEmblemAsset)? as usize;
            k += 2;
            ((hi << 8) | lo, 0)
        } else {
            (((b >> 4) & 0x0F) as usize, b & 0x0F)
        };

        if run == 0
            || emitted_px
                .checked_add(run)
                .ok_or(PlayerError::InvalidEmblemAsset)?
                > total_px
        {
            return Err(PlayerError::InvalidEmblemAsset);
        }

        if a4 == 0 {
            for _ in 0..run {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            }
        } else {
            let a8 = ((a4 as u32) * 17 * (opacity_scale as u32) + 127) / 255;
            let r = (218u32 + ((a4 as u32) * 34) / 15).min(255) as u8;
            let g = (182u32 + ((a4 as u32) * 42) / 15).min(255) as u8;
            let bl = (120u32 + ((a4 as u32) * 46) / 15).min(255) as u8;
            let px = [r, g, bl, a8.min(255) as u8];
            for _ in 0..run {
                rgba.extend_from_slice(&px);
            }
        }
        emitted_px += run;
    }

    if emitted_px != total_px {
        return Err(PlayerError::InvalidEmblemAsset);
    }
    Ok(rgba)
}

fn png_crc32(chunk_type_and_data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in chunk_type_and_data {
        crc ^= byte as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn zlib_adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65_521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + (byte as u32)) % MOD_ADLER;
        b = (b + a) % MOD_ADLER;
    }
    (b << 16) | a
}

fn push_png_chunk(dst: &mut Vec<u8>, chunk_type: [u8; 4], payload: &[u8]) {
    let len = payload.len() as u32;
    dst.extend_from_slice(&len.to_be_bytes());
    let start = dst.len();
    dst.extend_from_slice(&chunk_type);
    dst.extend_from_slice(payload);
    let crc = png_crc32(&dst[start..]);
    dst.extend_from_slice(&crc.to_be_bytes());
}

pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, PlayerError> {
    let row_bytes = (width as usize)
        .checked_mul(4)
        .ok_or(PlayerError::InvalidEmblemAsset)?;
    let expected = row_bytes
        .checked_mul(height as usize)
        .ok_or(PlayerError::InvalidEmblemAsset)?;
    if width == 0 || height == 0 || rgba.len() != expected {
        return Err(PlayerError::InvalidEmblemAsset);
    }

    let mut raw_scanlines = Vec::with_capacity((row_bytes + 1) * (height as usize));
    for row in 0..(height as usize) {
        raw_scanlines.push(0x00);
        let start = row * row_bytes;
        raw_scanlines.extend_from_slice(&rgba[start..start + row_bytes]);
    }

    let mut zlib = Vec::with_capacity(raw_scanlines.len() + 64);
    zlib.extend_from_slice(&[0x78, 0x01]);
    let total = raw_scanlines.len();
    let mut offset = 0usize;
    while offset < total {
        let chunk_len = (total - offset).min(65_535);
        let is_final = offset + chunk_len == total;
        zlib.push(if is_final { 0x01 } else { 0x00 });
        let len_u16 = chunk_len as u16;
        let nlen_u16 = !len_u16;
        zlib.extend_from_slice(&len_u16.to_le_bytes());
        zlib.extend_from_slice(&nlen_u16.to_le_bytes());
        zlib.extend_from_slice(&raw_scanlines[offset..offset + chunk_len]);
        offset += chunk_len;
    }
    zlib.extend_from_slice(&zlib_adler32(&raw_scanlines).to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 6;
    push_png_chunk(&mut png, *b"IHDR", &ihdr);
    push_png_chunk(&mut png, *b"IDAT", &zlib);
    push_png_chunk(&mut png, *b"IEND", &[]);
    Ok(png)
}

pub fn header_emblem_png_bytes() -> Result<Vec<u8>, PlayerError> {
    let theme = WarmClusterSolidTheme::canonical();
    let rgba = decode_embedded_emblem_rgba(theme.header_emblem.opacity)?;
    encode_rgba_png(EMBEDDED_EMBLEM_WIDTH, EMBEDDED_EMBLEM_HEIGHT, &rgba)
}

pub fn ribbon_etched_seal_png_bytes() -> Result<Vec<u8>, PlayerError> {
    let theme = WarmClusterSolidTheme::canonical();
    let rgba = decode_embedded_emblem_rgba(theme.ribbon_center_seal.opacity)?;
    encode_rgba_png(EMBEDDED_EMBLEM_WIDTH, EMBEDDED_EMBLEM_HEIGHT, &rgba)
}

pub fn header_emblem_data_uri() -> Result<String, PlayerError> {
    let png = header_emblem_png_bytes()?;
    let mut uri = String::from("data:image/png;base64,");
    uri.push_str(&encode_base64_bytes(&png));
    Ok(uri)
}
