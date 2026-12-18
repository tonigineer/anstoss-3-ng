//! The game's JPEGs as its own decoder shows them: baseline Huffman
//! JPEGs whose colour planes are repeated over the pixels they cover rather
//! than smoothed between them (what `djpeg -nosmooth` gives) — which shows
//! on sharp colour edges, as the calculations' backgrounds have them.
//! Anything else (progressive, arithmetic, twelve bits) is left to another
//! decoder.

use image::{Rgb, RgbImage};

const SOI: u8 = 0xd8;
const EOI: u8 = 0xd9;
const SOS: u8 = 0xda;
const DQT: u8 = 0xdb;
const DHT: u8 = 0xc4;
const DRI: u8 = 0xdd;
/// Baseline and extended sequential Huffman frames.
const SOF0: u8 = 0xc0;
const SOF1: u8 = 0xc1;
const RST0: u8 = 0xd0;
const RST7: u8 = 0xd7;

/// The order the coefficients come in.
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

struct Component {
    id: u8,
    h: usize,
    v: usize,
    table: usize,
    /// Its samples, a whole number of blocks wide and high.
    width: usize,
    height: usize,
    samples: Vec<u8>,
    dc_table: usize,
    ac_table: usize,
    predictor: i32,
}

/// Codes up to this long are looked up at once.
const LOOKUP_BITS: u32 = 9;

#[derive(Clone, Default)]
struct Huffman {
    /// By code length: the codes' first value and index, and the values.
    max_code: [i32; 18],
    val_offset: [i32; 18],
    values: Vec<u8>,
    /// By the next [`LOOKUP_BITS`] bits, the length of the code they start
    /// with in the high byte and its value in the low one; 0 where that
    /// code is longer.
    lookup: Vec<u16>,
}

impl Huffman {
    fn new(counts: &[u8; 16], values: Vec<u8>) -> Self {
        let mut h = Huffman { values, ..Huffman::default() };
        let (mut code, mut k) = (0i32, 0i32);
        for len in 1..=16 {
            let n = i32::from(counts[len - 1]);
            h.val_offset[len] = k - code;
            code += n;
            k += n;
            h.max_code[len] = if n > 0 { code - 1 } else { -1 };
            code <<= 1;
        }
        h.max_code[17] = i32::MAX;
        // The table holds what the search by length finds.
        h.lookup = (0..1u32 << LOOKUP_BITS)
            .map(|bits| {
                let found = (1..=LOOKUP_BITS as usize).find_map(|len| {
                    let code = (bits >> (LOOKUP_BITS as usize - len)) as i32;
                    (code <= h.max_code[len]).then(|| (len, code + h.val_offset[len]))
                });
                match found {
                    Some((len, at)) => match h.values.get(at as usize) {
                        Some(&value) => (len as u16) << 8 | u16::from(value),
                        None => 0,
                    },
                    None => 0,
                }
            })
            .collect();
        h
    }
}

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    /// The bits read ahead, the next one highest of the `count` lowest.
    acc: u64,
    count: u32,
}

impl Bits<'_> {
    /// Reads ahead up to the next marker, past which it pads with ones, as
    /// decoders do; at the end of the data it stops short.
    fn fill(&mut self) {
        while self.count <= 56 {
            let Some(&byte) = self.data.get(self.pos) else { return };
            if byte == 0xff {
                let Some(&next) = self.data.get(self.pos + 1) else { return };
                if next == 0 {
                    self.pos += 2;
                }
            } else {
                self.pos += 1;
            }
            self.acc = self.acc << 8 | u64::from(byte);
            self.count += 8;
        }
    }

    fn bits(&mut self, n: u32) -> Option<i32> {
        if n > 32 {
            // Only a broken file asks for more than 32 bits. Read a bit at
            // a time, they keep the last 32, as the tests' plain reader does.
            let mut v = 0i32;
            for _ in 0..n {
                v = v.wrapping_shl(1) | self.bits(1)?;
            }
            return Some(v);
        }
        if self.count < n {
            self.fill();
            if self.count < n {
                return None;
            }
        }
        self.count -= n;
        Some(((self.acc >> self.count) & ((1u64 << n) - 1)) as u32 as i32)
    }

    fn decode(&mut self, h: &Huffman) -> Option<u8> {
        if self.count < 16 {
            self.fill();
        }
        if self.count >= LOOKUP_BITS {
            let next = (self.acc >> (self.count - LOOKUP_BITS)) as usize & ((1 << LOOKUP_BITS) - 1);
            let found = h.lookup.get(next).copied().unwrap_or(0);
            if found != 0 {
                self.count -= u32::from(found >> 8);
                return Some(found as u8);
            }
        }
        let mut code = 0i32;
        for len in 1..=16 {
            code = (code << 1) | self.bits(1)?;
            if code <= h.max_code[len] {
                return h.values.get((code + h.val_offset[len]) as usize).copied();
            }
        }
        None
    }

    /// A restart marker: the bits left over dropped, the marker passed.
    fn restart(&mut self) {
        self.count = 0;
        while self.pos + 1 < self.data.len() {
            if self.data[self.pos] == 0xff && (RST0..=RST7).contains(&self.data[self.pos + 1]) {
                self.pos += 2;
                return;
            }
            self.pos += 1;
        }
    }
}

fn extend(v: i32, bits: u32) -> i32 {
    if bits == 0 {
        0
    } else if v < 1 << (bits - 1) {
        v - (1 << bits) + 1
    } else {
        v
    }
}

/// The inverse DCT's cosines, by sample and frequency, the first frequency's
/// scaled by its factor.
fn cosines() -> [[f32; 8]; 8] {
    let c = |u: usize| if u == 0 { std::f32::consts::FRAC_1_SQRT_2 } else { 1.0 };
    let mut cos = [[0f32; 8]; 8];
    for (x, row) in cos.iter_mut().enumerate() {
        for (u, v) in row.iter_mut().enumerate() {
            *v = c(u) * (((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI) / 16.0).cos();
        }
    }
    cos
}

/// The inverse DCT of a block, into its samples (level-shifted, clamped).
/// Every sum adds its terms in the formula's order, which the pictures'
/// bytes depend on; the eight sums of a row or a column run side by side,
/// so that none waits for the one before.
fn idct(cos: &[[f32; 8]; 8], coefficients: &[i32; 64], out: &mut [u8], stride: usize) {
    let mut tmp = [[0f32; 8]; 8];
    for (y, row) in tmp.iter_mut().enumerate() {
        // Minus zero adds nothing, as the sum of an iterator starts.
        *row = [-0.0; 8];
        for u in 0..8 {
            let k = coefficients[y * 8 + u] as f32;
            for x in 0..8 {
                row[x] += cos[x][u] * k;
            }
        }
    }
    for y in 0..8 {
        let mut column = [-0.0f32; 8];
        for (v, row) in tmp.iter().enumerate() {
            for x in 0..8 {
                column[x] += cos[y][v] * row[x];
            }
        }
        for x in 0..8 {
            out[y * stride + x] = (round(column[x] / 4.0) + 128).clamp(0, 255) as u8;
        }
    }
}

/// `v.round() as i32` without the call into libm `f32::round` makes, a
/// tenth of the decoding's time: half away from zero, from the whole part
/// and the rest, which is exact below 2^23.
fn round(v: f32) -> i32 {
    let whole = v as i32;
    let rest = v - whole as f32;
    whole + i32::from(rest >= 0.5) - i32::from(rest <= -0.5)
}

/// Decodes a baseline JPEG; `None` for anything else.
pub fn decode(data: &[u8]) -> Option<RgbImage> {
    decode_with(data, decode_scan)
}

/// What decodes a scan: [`decode_scan`], or the plain decoder of the
/// formula that the tests hold it to, byte for byte.
type ScanDecoder = fn(
    &[u8],
    &mut [Component],
    &[usize],
    (&[[u16; 64]; 4], &[Huffman], &[Huffman]),
    (usize, usize, usize, usize),
    usize,
) -> Option<usize>;

fn decode_with(data: &[u8], scan_decoder: ScanDecoder) -> Option<RgbImage> {
    if data.get(..2)? != [0xff, SOI] {
        return None;
    }
    let mut pos = 2;
    let mut tables = [[0u16; 64]; 4];
    let mut dc = vec![Huffman::default(); 4];
    let mut ac = vec![Huffman::default(); 4];
    let mut components: Vec<Component> = Vec::new();
    let (mut width, mut height) = (0usize, 0usize);
    let mut restart_interval = 0usize;
    let (mut hmax, mut vmax) = (1, 1);
    loop {
        while *data.get(pos)? == 0xff && *data.get(pos + 1)? == 0xff {
            pos += 1;
        }
        if *data.get(pos)? != 0xff {
            return None;
        }
        let marker = *data.get(pos + 1)?;
        pos += 2;
        if marker == EOI {
            break;
        }
        let len = usize::from(u16::from_be_bytes([*data.get(pos)?, *data.get(pos + 1)?]));
        let segment = data.get(pos + 2..pos + len)?;
        match marker {
            DQT => {
                let mut s = segment;
                while !s.is_empty() {
                    let (precision, id) = (s[0] >> 4, usize::from(s[0] & 3));
                    s = &s[1..];
                    for k in 0..64 {
                        tables[id][ZIGZAG[k]] = if precision == 0 {
                            u16::from(*s.get(k)?)
                        } else {
                            u16::from_be_bytes([*s.get(2 * k)?, *s.get(2 * k + 1)?])
                        };
                    }
                    s = &s[if precision == 0 { 64 } else { 128 }..];
                }
            }
            DHT => {
                let mut s = segment;
                while !s.is_empty() {
                    let (class, id) = (s[0] >> 4, usize::from(s[0] & 3));
                    let counts: [u8; 16] = s.get(1..17)?.try_into().ok()?;
                    let n: usize = counts.iter().map(|&c| usize::from(c)).sum();
                    let values = s.get(17..17 + n)?.to_vec();
                    let table = Huffman::new(&counts, values);
                    if class == 0 {
                        dc[id] = table
                    } else {
                        ac[id] = table
                    }
                    s = &s[17 + n..];
                }
            }
            DRI => restart_interval = usize::from(u16::from_be_bytes([segment[0], segment[1]])),
            SOF0 | SOF1 => {
                if segment[0] != 8 {
                    return None;
                }
                height = usize::from(u16::from_be_bytes([segment[1], segment[2]]));
                width = usize::from(u16::from_be_bytes([segment[3], segment[4]]));
                let n = usize::from(segment[5]);
                for k in 0..n {
                    let c = segment.get(6 + 3 * k..9 + 3 * k)?;
                    let (h, v) = (usize::from(c[1] >> 4), usize::from(c[1] & 15));
                    components.push(Component {
                        id: c[0],
                        h,
                        v,
                        table: usize::from(c[2] & 3),
                        width: 0,
                        height: 0,
                        samples: Vec::new(),
                        dc_table: 0,
                        ac_table: 0,
                        predictor: 0,
                    });
                }
                hmax = components.iter().map(|c| c.h).max()?;
                vmax = components.iter().map(|c| c.v).max()?;
                let (mcus_x, mcus_y) = (width.div_ceil(8 * hmax), height.div_ceil(8 * vmax));
                for c in &mut components {
                    c.width = mcus_x * c.h * 8;
                    c.height = mcus_y * c.v * 8;
                    c.samples = vec![0; c.width * c.height];
                }
            }
            // Progressive, lossless, arithmetic: another decoder's.
            0xc2 | 0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => return None,
            SOS => {
                let n = usize::from(segment[0]);
                let mut scan = Vec::new();
                for k in 0..n {
                    let (id, t) = (segment[1 + 2 * k], segment[2 + 2 * k]);
                    let index = components.iter().position(|c| c.id == id)?;
                    components[index].dc_table = usize::from(t >> 4);
                    components[index].ac_table = usize::from(t & 15);
                    scan.push(index);
                }
                let start = pos + len;
                let used = scan_decoder(
                    data.get(start..)?,
                    &mut components,
                    &scan,
                    (&tables, &dc, &ac),
                    (width, height, hmax, vmax),
                    restart_interval,
                )?;
                pos = start + used;
                continue;
            }
            _ => {}
        }
        pos += len;
    }
    let mut image = RgbImage::new(width as u32, height as u32);
    let sample =
        |c: &Component, x: usize, y: usize| c.samples[(y * c.v / vmax) * c.width + x * c.h / hmax];
    for y in 0..height {
        for x in 0..width {
            let pixel = match components.as_slice() {
                [luma] => {
                    let l = sample(luma, x, y);
                    [l, l, l]
                }
                [luma, cb, cr] => {
                    ycc_to_rgb(sample(luma, x, y), sample(cb, x, y), sample(cr, x, y))
                }
                _ => return None,
            };
            image.put_pixel(x as u32, y as u32, Rgb(pixel));
        }
    }
    Some(image)
}

/// A scan's entropy-coded data into the components' samples; how many
/// bytes it took, up to the next marker.
fn decode_scan(
    data: &[u8],
    components: &mut [Component],
    scan: &[usize],
    (tables, dc, ac): (&[[u16; 64]; 4], &[Huffman], &[Huffman]),
    (width, height, hmax, vmax): (usize, usize, usize, usize),
    restart_interval: usize,
) -> Option<usize> {
    let mut bits = Bits { data, pos: 0, acc: 0, count: 0 };
    for &i in scan {
        components[i].predictor = 0;
    }
    // One component alone runs through its own blocks; several by MCUs.
    let units: Vec<(usize, usize, usize)> = if let [i] = scan {
        let c = &components[*i];
        let (bw, bh) = ((width * c.h).div_ceil(8 * hmax), (height * c.v).div_ceil(8 * vmax));
        (0..bh).flat_map(|by| (0..bw).map(move |bx| (*i, bx, by))).collect()
    } else {
        let (mcus_x, mcus_y) = (width.div_ceil(8 * hmax), height.div_ceil(8 * vmax));
        let mut units = Vec::new();
        for my in 0..mcus_y {
            for mx in 0..mcus_x {
                for &i in scan {
                    let c = &components[i];
                    for v in 0..c.v {
                        for h in 0..c.h {
                            units.push((i, mx * c.h + h, my * c.v + v));
                        }
                    }
                }
            }
        }
        units
    };
    let per_unit = if let [_] = scan {
        1
    } else {
        scan.iter().map(|&i| components[i].h * components[i].v).sum()
    };
    let cos = cosines();
    let mut block = [0i32; 64];
    for (k, &(i, bx, by)) in units.iter().enumerate() {
        if restart_interval > 0 && k > 0 && k % (restart_interval * per_unit) == 0 {
            bits.restart();
            for &j in scan {
                components[j].predictor = 0;
            }
        }
        block.fill(0);
        let c = &mut components[i];
        let quant = &tables[c.table];
        let size = u32::from(bits.decode(&dc[c.dc_table])?);
        c.predictor += extend(bits.bits(size)?, size);
        block[0] = c.predictor * i32::from(quant[0]);
        let mut z = 1;
        while z < 64 {
            let rs = bits.decode(&ac[c.ac_table])?;
            let (run, size) = (usize::from(rs >> 4), u32::from(rs & 15));
            if size == 0 {
                if run == 15 {
                    z += 16;
                    continue;
                }
                break;
            }
            z += run;
            if z >= 64 {
                break;
            }
            let at = ZIGZAG[z];
            block[at] = extend(bits.bits(size)?, size) * i32::from(quant[at]);
            z += 1;
        }
        if bx * 8 < c.width && by * 8 < c.height {
            let stride = c.width;
            idct(&cos, &block, &mut c.samples[by * 8 * stride + bx * 8..], stride);
        }
    }
    // Up to the next marker.
    let mut pos = bits.pos;
    while pos + 1 < data.len()
        && !(data[pos] == 0xff && data[pos + 1] != 0 && !(RST0..=RST7).contains(&data[pos + 1]))
    {
        pos += 1;
    }
    Some(pos)
}

/// YCbCr to RGB as libjpeg reckons it, in sixteen-bit fixed point
/// (`jdcolor.c`).
fn ycc_to_rgb(y: u8, cb: u8, cr: u8) -> [u8; 3] {
    const SCALE: i32 = 16;
    const HALF: i32 = 1 << (SCALE - 1);
    let fix = |x: f64| (x * f64::from(1 << SCALE) + 0.5) as i32;
    let (y, cb, cr) = (i32::from(y), i32::from(cb) - 128, i32::from(cr) - 128);
    let r = y + ((fix(1.40200) * cr + HALF) >> SCALE);
    let g = y + ((-fix(0.34414) * cb - fix(0.71414) * cr + HALF) >> SCALE);
    let b = y + ((fix(1.77200) * cb + HALF) >> SCALE);
    [r, g, b].map(|v| v.clamp(0, 255) as u8)
}

#[cfg(test)]
mod tests {
    use image::codecs::jpeg::JpegEncoder;

    use super::*;
    use crate::cpr::Archive;

    #[test]
    fn a_baseline_picture_decodes_as_another_decoder_has_it() {
        // Grey steps: no colour edges, so smoothing the colour planes or
        // not makes no difference.
        let picture = RgbImage::from_fn(40, 24, |x, y| {
            let v = ((x / 8) * 40 + (y / 8) * 10) as u8;
            Rgb([v, v, v])
        });
        let mut bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut bytes, 90).encode_image(&picture).unwrap();
        let ours = decode(&bytes).unwrap();
        let theirs = image::load_from_memory(&bytes).unwrap().to_rgb8();
        assert_eq!(ours.dimensions(), theirs.dimensions());
        let worst = ours.as_raw().iter().zip(theirs.as_raw()).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(worst.unwrap() <= 2, "{worst:?}");
    }

    #[test]
    fn only_a_jpeg_is_taken() {
        assert!(decode(b"GIF89a").is_none());
    }

    /// The plain reader: a byte at a time, a bit at a time.
    struct PlainBits<'a> {
        data: &'a [u8],
        pos: usize,
        acc: u32,
        count: u32,
    }

    impl PlainBits<'_> {
        fn bit(&mut self) -> Option<u32> {
            if self.count == 0 {
                let byte = *self.data.get(self.pos)?;
                if byte == 0xff {
                    let next = *self.data.get(self.pos + 1)?;
                    if next == 0 {
                        self.pos += 2;
                    }
                    self.acc = 0xff;
                } else {
                    self.pos += 1;
                    self.acc = u32::from(byte);
                }
                self.count = 8;
            }
            self.count -= 1;
            Some((self.acc >> self.count) & 1)
        }

        fn bits(&mut self, n: u32) -> Option<i32> {
            let mut v = 0;
            for _ in 0..n {
                v = (v << 1) | self.bit()?;
            }
            Some(v as i32)
        }

        fn decode(&mut self, h: &Huffman) -> Option<u8> {
            let mut code = 0i32;
            for len in 1..=16 {
                code = (code << 1) | self.bit()? as i32;
                if code <= h.max_code[len] {
                    return h.values.get((code + h.val_offset[len]) as usize).copied();
                }
            }
            None
        }

        fn restart(&mut self) {
            self.count = 0;
            while self.pos + 1 < self.data.len() {
                if self.data[self.pos] == 0xff && (RST0..=RST7).contains(&self.data[self.pos + 1]) {
                    self.pos += 2;
                    return;
                }
                self.pos += 1;
            }
        }
    }

    /// The inverse DCT by the formula, each sum in its order.
    fn plain_idct(coefficients: &[i32; 64], out: &mut [u8], stride: usize) {
        let cos = cosines();
        let mut tmp = [0f32; 64];
        for y in 0..8 {
            for x in 0..8 {
                tmp[y * 8 + x] = (0..8).map(|u| cos[x][u] * coefficients[y * 8 + u] as f32).sum();
            }
        }
        for x in 0..8 {
            for y in 0..8 {
                let v: f32 = (0..8).map(|v| cos[y][v] * tmp[v * 8 + x]).sum::<f32>() / 4.0;
                out[y * stride + x] = (v.round() as i32 + 128).clamp(0, 255) as u8;
            }
        }
    }

    /// The plain decoder of a scan, which [`decode_scan`] matches byte for
    /// byte: a byte at a time, a code a bit at a time, the formula's sums one
    /// after another, rounded by `f32::round`.
    fn plain_scan(
        data: &[u8],
        components: &mut [Component],
        scan: &[usize],
        (tables, dc, ac): (&[[u16; 64]; 4], &[Huffman], &[Huffman]),
        (width, height, hmax, vmax): (usize, usize, usize, usize),
        restart_interval: usize,
    ) -> Option<usize> {
        let mut bits = PlainBits { data, pos: 0, acc: 0, count: 0 };
        for &i in scan {
            components[i].predictor = 0;
        }
        // One component alone runs through its own blocks; several by MCUs.
        let units: Vec<(usize, usize, usize)> = if let [i] = scan {
            let c = &components[*i];
            let (bw, bh) = ((width * c.h).div_ceil(8 * hmax), (height * c.v).div_ceil(8 * vmax));
            (0..bh).flat_map(|by| (0..bw).map(move |bx| (*i, bx, by))).collect()
        } else {
            let (mcus_x, mcus_y) = (width.div_ceil(8 * hmax), height.div_ceil(8 * vmax));
            let mut units = Vec::new();
            for my in 0..mcus_y {
                for mx in 0..mcus_x {
                    for &i in scan {
                        let c = &components[i];
                        for v in 0..c.v {
                            for h in 0..c.h {
                                units.push((i, mx * c.h + h, my * c.v + v));
                            }
                        }
                    }
                }
            }
            units
        };
        let per_unit = if let [_] = scan {
            1
        } else {
            scan.iter().map(|&i| components[i].h * components[i].v).sum()
        };
        let mut block = [0i32; 64];
        for (k, &(i, bx, by)) in units.iter().enumerate() {
            if restart_interval > 0 && k > 0 && k % (restart_interval * per_unit) == 0 {
                bits.restart();
                for &j in scan {
                    components[j].predictor = 0;
                }
            }
            block.fill(0);
            let c = &mut components[i];
            let quant = &tables[c.table];
            let size = u32::from(bits.decode(&dc[c.dc_table])?);
            c.predictor += extend(bits.bits(size)?, size);
            block[0] = c.predictor * i32::from(quant[0]);
            let mut z = 1;
            while z < 64 {
                let rs = bits.decode(&ac[c.ac_table])?;
                let (run, size) = (usize::from(rs >> 4), u32::from(rs & 15));
                if size == 0 {
                    if run == 15 {
                        z += 16;
                        continue;
                    }
                    break;
                }
                z += run;
                if z >= 64 {
                    break;
                }
                let at = ZIGZAG[z];
                block[at] = extend(bits.bits(size)?, size) * i32::from(quant[at]);
                z += 1;
            }
            if bx * 8 < c.width && by * 8 < c.height {
                let stride = c.width;
                plain_idct(&block, &mut c.samples[by * 8 * stride + bx * 8..], stride);
            }
        }
        // Up to the next marker.
        let mut pos = bits.pos;
        while pos + 1 < data.len()
            && !(data[pos] == 0xff && data[pos + 1] != 0 && !(RST0..=RST7).contains(&data[pos + 1]))
        {
            pos += 1;
        }
        Some(pos)
    }

    /// A colour picture of noise from a fixed seed, at a size that leaves
    /// part blocks at its edges.
    fn noise(seed: u64) -> RgbImage {
        let mut state = seed;
        RgbImage::from_fn(77, 45, |x, _| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let [r, g, b, ..] = (state >> 32).to_le_bytes();
            // Smooth stretches beside the noise, for the short codes too.
            if x < 30 { Rgb([r / 8 + 100, g / 8 + 60, b / 8 + 20]) } else { Rgb([r, g, b]) }
        })
    }

    #[test]
    fn a_noisy_picture_decodes_as_the_plain_formula_has_it() {
        for (seed, quality) in [(1, 10), (2, 50), (3, 75), (4, 90), (5, 100)] {
            let mut bytes = Vec::new();
            JpegEncoder::new_with_quality(&mut bytes, quality).encode_image(&noise(seed)).unwrap();
            let ours = decode(&bytes).unwrap();
            assert!(ours == decode_with(&bytes, plain_scan).unwrap(), "quality {quality}");
        }
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn every_game_jpeg_decodes_as_the_plain_formula_has_it() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut decoded = 0;
        for name in ["grafik.cpr", "grafik1.cpr", "flaggen.cpr"] {
            let mut archive = Archive::open(&dir.join("Archives").join(name)).unwrap();
            let files: Vec<String> = archive.names().map(str::to_owned).collect();
            for file in files {
                let bytes = archive.read(&file).unwrap();
                if !bytes.starts_with(&[0xff, SOI]) {
                    continue;
                }
                let ours = decode(&bytes);
                assert!(ours == decode_with(&bytes, plain_scan), "{name}: {file}");
                decoded += usize::from(ours.is_some());
            }
        }
        assert!(decoded > 0);
    }

    #[test]
    fn rounding_halves_away_from_zero_as_f32_round_does() {
        let halves = [0.5f32, 1.5, 2.5, -0.5, -1.5, -2.5, 4_194_303.5, -4_194_303.5];
        let around = halves.into_iter().flat_map(|v| [v.next_down(), v, v.next_up()]);
        let sweep = (-4096 * 64..=4096 * 64).map(|k| k as f32 / 64.0);
        for v in around.chain(sweep) {
            assert_eq!(round(v), v.round() as i32, "{v}");
        }
    }
}
