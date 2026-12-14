//! Indeo 3 (`IV32`) frame decoding.
//!
//! The game hands whole `AVI` frame chunks over through [`crate::avi::Avi`];
//! the original ran them through VfW, whose `IV32` entry is Intel's Indeo 3
//! codec. There is no codec anywhere in the decompile, so what follows is a
//! clean-room port of the bitstream itself: a binary tree splits each plane
//! into cells, a cell either carries a motion vector into the other frame
//! buffer or stays INTRA, and cell contents are vector-quantised delta pairs
//! run-length packed onto 7-bit pixel planes.
//!
//! A frame chunk is 16 bytes of "FRMH" OS header, then the bitstream header
//! (version 32, frame flags, bit length, codebook offset, height/width, the
//! three plane offsets, alternate quantisers), then the plane data. Pixels
//! live as 7-bit values in two frame buffers per plane (one extra top line
//! per buffer carries the 0x40 INTRA prediction). [`Iv32::yuv`] emits the
//! current frame doubled to the 0..254 YUV410P range Indeo outputs, and
//! [`Iv32::rgb`] converts that. Empty chunks and the 16-byte "sync" frames
//! leave the previous frame standing, which is what the game's video player
//! shows again.

use std::io;

use crate::cpr::invalid;

mod tables;

use tables::{dyad_tables, requant_tab, wide_tables, VQ_TAB};

// Bitstream header flag bits, named as Intel's headers have them.
const BS_8BIT_PEL: u16 = 1 << 1;
#[allow(dead_code)] // documented flag set; only the sync check uses the header
const BS_KEYFRAME: u16 = 1 << 2;
const BS_MV_Y_HALF: u16 = 1 << 4;
const BS_MV_X_HALF: u16 = 1 << 5;
#[allow(dead_code)] // the player never drops frames the way AVDISCARD would
const BS_NONREF: u16 = 1 << 8;
const BS_BUFFER: u32 = 9;

// Run-length escape opcodes F9..FF.
const RLE_ESC_F9: u8 = 249;
const RLE_ESC_FA: u8 = 250;
const RLE_ESC_FB: u8 = 251;
const RLE_ESC_FC: u8 = 252;
const RLE_ESC_FD: u8 = 253;
const RLE_ESC_FE: u8 = 254;
const RLE_ESC_FF: u8 = 255;

// Binary tree codes: split horizontally, split vertically, cell without
// data, cell with data.
const H_SPLIT: u8 = 0;
const V_SPLIT: u8 = 1;
const INTRA_NULL: u8 = 2;
const INTER_DATA: u8 = 3;

// The original's CELL_STACK_MAX: the tree may nest twenty deep.
const CELL_STACK_MAX: i32 = 20;

// "FRMH", the OS header id the chunk checksum is seeded with.
const OS_HDR_ID: u32 = 0x4652_4D48;

/// One plane's working set. `buf` is the original's two frame buffers;
/// buffer `n`'s first `pitch` bytes are the prediction line (0x40) and
/// its pixels start at offset `pitch`.
struct Plane {
    width: usize,
    height: usize,
    pitch: usize,
    buf: [Vec<u8>; 2],
}

impl Plane {
    fn empty() -> Plane {
        Plane {
            width: 0,
            height: 0,
            pitch: 0,
            buf: [Vec::new(), Vec::new()],
        }
    }
}

#[derive(Clone, Copy)]
struct Cell {
    xpos: i32,
    ypos: i32,
    width: i32,
    height: i32,
    // false while still in the motion-vector tree, true in the VQ tree.
    tree: bool,
    // The original's mv_ptr; None marks an INTRA cell. (mv_y, mv_x).
    mv: Option<(i8, i8)>,
}

/// The original's per-plane decode state: where the motion-vector table
/// sits, the byte cursor that walks cell data (which shares the plane with
/// the tree-code bitstream), and the plane's end. All offsets are absolute
/// inside the plane slice.
struct PlaneCtx {
    num_vectors: usize,
    vectors: usize,
    bit_start: usize,
    next_cell: usize,
    last_byte: usize,
}

/// MSB-first reader over a plane's tree codes with the original's
/// skip_bits/need_resync bookkeeping: [`Bits::update_bitpos`] defers the
/// cell bytes just decoded, and they are only skipped once the reader sits
/// on a byte boundary again, so tree codes never straddle cell data. Reads
/// past the plane yield zero bits, as FFmpeg's padded buffers do.
struct Bits<'a> {
    data: &'a [u8],
    bit: usize,
    total: usize,
    skip: usize,
    resync: bool,
}

impl Bits<'_> {
    fn left(&self) -> i64 {
        self.total as i64 - self.bit as i64
    }

    fn get2(&mut self) -> u8 {
        let mut v = 0u8;
        for _ in 0..2 {
            let byte = *self.data.get(self.bit >> 3).unwrap_or(&0);
            v = (v << 1) | ((byte >> (7 - (self.bit & 7))) & 1);
            self.bit += 1;
        }
        v
    }

    fn resync(&mut self) {
        if self.resync && (self.bit & 7) == 0 {
            self.bit = self.bit.wrapping_add(self.skip);
            self.skip = 0;
            self.resync = false;
        }
    }

    fn update_bitpos(&mut self, n: usize) {
        self.skip += n;
        self.resync = true;
    }
}

fn le16_at(b: &[u8], at: usize) -> u16 {
    // bytestream2 answers short reads with zeros.
    if at + 2 <= b.len() {
        u16::from_le_bytes([b[at], b[at + 1]])
    } else {
        0
    }
}

fn le32_at(b: &[u8], at: usize) -> u32 {
    if at + 4 <= b.len() {
        u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
    } else {
        0
    }
}

fn read16(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn read32(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

fn read64(b: &[u8], i: usize) -> u64 {
    let mut v = [0u8; 8];
    v.copy_from_slice(&b[i..i + 8]);
    u64::from_le_bytes(v)
}

fn write16(b: &mut [u8], i: usize, v: u16) {
    b[i..i + 2].copy_from_slice(&v.to_le_bytes());
}

fn write32(b: &mut [u8], i: usize, v: u32) {
    b[i..i + 4].copy_from_slice(&v.to_le_bytes());
}

fn write64(b: &mut [u8], i: usize, v: u64) {
    b[i..i + 8].copy_from_slice(&v.to_le_bytes());
}

/// A 2-element dyad packed as the original's SWAR delta. The macro is
/// `PD(a,b) = b * 256 + a` in plain C arithmetic, so a negative `a` borrows
/// out of the high byte: (-54,-54) is 0xC9CA, not the byte pair 0xCACA.
fn pack_dyad(d: [i8; 2]) -> u16 {
    (i32::from(d[1]).wrapping_mul(256).wrapping_add(i32::from(d[0]))) as u16
}

/// The mode-10 codebooks widen each dyad to `b * 0x0101_0000 + a * 0x0101`
/// under the same signed `PD` macro (little-endian branch).
fn pack_wide(w: [i8; 4]) -> u32 {
    let a = i32::from(w[1]);
    let b = i32::from(w[2]);
    b.wrapping_mul(0x0101_0000)
        .wrapping_add(a.wrapping_mul(0x0101)) as u32
}

/// AVG_32: SWAR average of four 7-bit pixels. The carries of the plain
/// 32-bit add spill across byte lanes exactly as they do in C, and the
/// 0x7F7F7F7F mask keeps the result in the 7-bit domain.
fn avg32(v: u32, w: u32) -> u32 {
    ((v.wrapping_add(w) >> 1) & 0x7F7F_7F7F) as u32
}

/// AVG_64, eight pixels at a time.
fn avg64(v: u64, w: u64) -> u64 {
    ((v.wrapping_add(w) >> 1) & 0x7F7F_7F7F_7F7F_7F7F) as u64
}

/// replicate32: duplicate each byte of a halfword pair, (A,B) -> (A,A,B,B).
fn rep32(v: u32) -> u32 {
    let a = v & 0x00FF_00FF;
    a | (a << 8)
}

fn rep64(v: u64) -> u64 {
    let a = v & 0x00FF_00FF_00FF_00FF;
    a | (a << 8)
}

/// fill_64: stamp the same eight pixels down `count` rows of `stride`.
fn fill64(b: &mut [u8], at: usize, v: u64, count: usize, stride: usize) {
    for i in 0..count {
        write64(b, at + i * stride, v);
    }
}

/// copy_block4 from libavcodec's copy_block.h: four bytes per row, top
/// row first — that chain order matters when source and destination
/// overlap.
fn copy_block4(dst: &mut [u8], di: usize, dp: usize, src: &[u8], si: usize, sp: usize, h: usize) {
    let mut di = di;
    let mut si = si;
    for _ in 0..h {
        dst[di..di + 4].copy_from_slice(&src[si..si + 4]);
        di += dp;
        si += sp;
    }
}

/// Indeo 3 frame decoder. Feed it the raw frame chunks the `AVI` demuxer
/// hands out and read the picture back after each one.
pub struct Iv32 {
    width: usize,
    height: usize,
    planes: [Plane; 3],
    frame_flags: u16,
    cb_offset: u8,
    alt_quant: [u8; 16],
    buf_sel: usize,
    plane_off: [usize; 3],
    plane_size: [usize; 3],
    dyads: Vec<Vec<[i8; 2]>>,
    wides: Vec<Vec<[i8; 4]>>,
    requant: [[u8; 128]; 8],
}

impl Default for Iv32 {
    fn default() -> Self {
        Self::new()
    }
}

impl Iv32 {
    pub fn new() -> Iv32 {
        Iv32 {
            width: 0,
            height: 0,
            planes: [Plane::empty(), Plane::empty(), Plane::empty()],
            frame_flags: 0,
            cb_offset: 0,
            alt_quant: [0; 16],
            buf_sel: 0,
            plane_off: [0; 3],
            plane_size: [0; 3],
            dyads: dyad_tables(),
            wides: wide_tables(),
            requant: requant_tab(),
        }
    }

    /// Decode one frame chunk. Returns false for the empty chunks and the
    /// 16-byte sync frames, which keep the previous picture standing — the
    /// video player simply shows that one again.
    pub fn decode(&mut self, chunk: &[u8]) -> io::Result<bool> {
        if chunk.is_empty() {
            return Ok(false);
        }
        if !self.decode_headers(chunk)? {
            return Ok(false);
        }
        // The original uses BS_BUFFER for buffer switching.
        self.buf_sel = ((self.frame_flags >> BS_BUFFER) & 1) as usize;
        // Luma first, then the U and V planes as the header's offsets
        // address them; the strips are 40 cells wide for luma, 10 for
        // chroma.
        for (pi, strip) in [(0usize, 40usize), (1, 10), (2, 10)] {
            let off = self.plane_off[pi];
            let end = off + self.plane_size[pi];
            self.decode_plane(pi, &chunk[16 + off..16 + end], strip)?;
        }
        Ok(true)
    }

    /// Packed pixel size of the current frame.
    pub fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    /// The current frame as Y, U and V planes, doubled to the 0..254 range
    /// (`output_plane`'s `& 0x7F7F7F7F) << 1`), chroma at quarter size.
    pub fn yuv(&self) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let mut out = Vec::new();
        // output_plane's row/column counts: full luma, quarter-size chroma.
        let cols = [self.width, (self.width + 3) >> 2, (self.width + 3) >> 2];
        let rows = [self.height, (self.height + 3) >> 2, (self.height + 3) >> 2];
        for pi in 0..3 {
            let p = &self.planes[pi];
            let mut o = Vec::with_capacity(cols[pi] * rows[pi]);
            for y in 0..rows[pi] {
                for x in 0..cols[pi] {
                    o.push((p.buf[self.buf_sel][p.pitch + y * p.pitch + x] & 0x7F) << 1);
                }
            }
            out.push(o);
        }
        (out.remove(0), out.remove(0), out.remove(0))
    }

    /// The current frame as RGB, chroma taken from the nearest quarter-size
    /// sample. Indeo's own output is YUV410P; VfW's converter stretched it
    /// from there, so this picks plain nearest-sample 4:1:1 upscaling with
    /// the usual limited-range BT.601 integers.
    pub fn rgb(&self) -> Vec<u8> {
        let (y, u, v) = self.yuv();
        let (w, h) = (self.width, self.height);
        let cw = (w + 3) >> 2;
        let mut rgb = vec![0u8; w * h * 3];
        for py in 0..h {
            for px in 0..w {
                let yy = y[py * w + px] as i32 - 16;
                let ci = (py >> 2) * cw + (px >> 2);
                let uu = u[ci] as i32 - 128;
                let vv = v[ci] as i32 - 128;
                let r = (298 * yy + 459 * vv + 128) >> 8;
                let g = (298 * yy - 110 * uu - 228 * vv + 128) >> 8;
                let b = (298 * yy + 516 * uu + 128) >> 8;
                let o = (py * w + px) * 3;
                rgb[o] = r.clamp(0, 255) as u8;
                rgb[o + 1] = g.clamp(0, 255) as u8;
                rgb[o + 2] = b.clamp(0, 255) as u8;
            }
        }
        rgb
    }

    /// Parse the OS header and the bitstream header; true when the chunk
    /// carries real picture data. Field offsets as the original reads them:
    /// frame_num/word2/check_sum/data_size, then version 32, frame flags,
    /// bit size, codebook offset, height, width and the plane offsets.
    fn decode_headers(&mut self, chunk: &[u8]) -> io::Result<bool> {
        let frame_num = le32_at(chunk, 0);
        let word2 = le32_at(chunk, 4);
        let check_sum = le32_at(chunk, 8);
        let hdr_size = le32_at(chunk, 12);
        if (frame_num ^ word2 ^ hdr_size ^ OS_HDR_ID) != check_sum {
            return Err(invalid("iv32: OS header checksum mismatch"));
        }
        if le16_at(chunk, 16) != 32 {
            return Err(invalid("iv32: unsupported codec version"));
        }
        self.frame_flags = le16_at(chunk, 18);
        let mut data_size = ((le32_at(chunk, 20) + 7) >> 3) as i64;
        self.cb_offset = *chunk.get(24).unwrap_or(&0);
        if data_size == 16 {
            return Ok(false); // sync frame
        }
        data_size = data_size.min(chunk.len() as i64 - 16);
        let height = le16_at(chunk, 28) as usize;
        let width = le16_at(chunk, 30) as usize;
        if width == 0 || height == 0 || width * height > 1 << 24 {
            return Err(invalid("iv32: bad picture size"));
        }
        if width != self.width || height != self.height {
            // The original only accepts sensible sizes when the frame
            // changes the canvas: 16..640 by 16..480, both a multiple of
            // four.
            if width < 16
                || width > 640
                || height < 16
                || height > 480
                || width & 3 != 0
                || height & 3 != 0
            {
                return Err(invalid("iv32: invalid picture dimensions"));
            }
            self.allocate(width, height);
        }
        let y_off = le32_at(chunk, 32) as i64;
        let v_off = le32_at(chunk, 36) as i64;
        let u_off = le32_at(chunk, 40) as i64;
        // There is no common plane order in the container, so the original
        // derives each plane's size from the nearest larger offset (or the
        // end of the bitstream data).
        let starts = [y_off, v_off, u_off];
        let mut ends = [data_size; 3];
        for j in 0..3 {
            for i in (0..3).rev() {
                if starts[i] < ends[j] && starts[i] > starts[j] {
                    ends[j] = starts[i];
                }
            }
        }
        let min_off = y_off.min(v_off).min(u_off);
        let max_off = y_off.max(v_off).max(u_off);
        let sizes = [
            ends[0] - starts[0],
            ends[1] - starts[1],
            ends[2] - starts[2],
        ];
        if max_off >= data_size - 16
            || min_off < 48
            || sizes.iter().min().copied().unwrap_or(0) <= 0
        {
            return Err(invalid("iv32: invalid plane offsets"));
        }
        // alt_quant follows the header at chunk+48.
        for (i, b) in self.alt_quant.iter_mut().enumerate() {
            *b = *chunk.get(48 + i).unwrap_or(&0);
        }
        if data_size == 16 {
            return Ok(false); // sync frame
        }
        if self.frame_flags & BS_8BIT_PEL != 0 {
            return Err(invalid("iv32: 8-bit pixel format not supported"));
        }
        if self.frame_flags & (BS_MV_X_HALF | BS_MV_Y_HALF) != 0 {
            return Err(invalid("iv32: halfpel motion vectors not supported"));
        }
        // planes[1] is U, planes[2] is V, however the container orders them.
        self.plane_off = [y_off as usize, u_off as usize, v_off as usize];
        self.plane_size = [sizes[0] as usize, sizes[2] as usize, sizes[1] as usize];
        Ok(true)
    }

    /// allocate_frame_buffers: sizes get FFALIGN'ed up to even (luma) and
    /// to quarters (chroma) bounds, luma pitch to 16 bytes, and each buffer
    /// gains the prediction line under its pixels.
    fn allocate(&mut self, width: usize, height: usize) {
        let lw = (width + 1) & !1;
        let lh = (height + 1) & !1;
        if lw < 16 || lw > 640 || lh < 16 || lh > 480 || lw & 1 != 0 || lh & 1 != 0 {
            return;
        }
        let cw = (lw >> 2).div_ceil(4) * 4;
        let ch = (lh >> 2).div_ceil(4) * 4;
        let lp = (lw + 15) & !15;
        let cp = (cw + 15) & !15;
        self.width = lw;
        self.height = lh;
        self.planes = [
            Plane::alloc(lw, lh, lp),
            Plane::alloc(cw, ch, cp),
            Plane::alloc(cw, ch, cp),
        ];
    }

    fn decode_plane(&mut self, pi: usize, data: &[u8], strip: usize) -> io::Result<()> {
        // Each plane data starts with the motion-vector count, an optional
        // array of vectors, then the VQ/tree data.
        let num_vectors = le32_at(data, 0) as usize;
        if num_vectors > 256 {
            return Err(invalid("iv32: invalid number of motion vectors"));
        }
        if 4 + num_vectors * 2 > data.len() {
            return Err(invalid("iv32: motion vectors run past the plane"));
        }
        let mut pc = PlaneCtx {
            num_vectors,
            vectors: 4,
            bit_start: 4 + num_vectors * 2,
            next_cell: 4 + num_vectors * 2,
            last_byte: data.len(),
        };
        let mut bits = Bits {
            data: &data[pc.bit_start..],
            bit: 0,
            total: (data.len() - pc.bit_start) * 8,
            skip: 0,
            resync: false,
        };
        let mut root = Cell {
            xpos: 0,
            ypos: 0,
            width: (self.planes[pi].width >> 2) as i32,
            height: (self.planes[pi].height >> 2) as i32,
            tree: false, // start in the MC tree
            mv: None,
        };
        self.parse_bintree(pi, INTRA_NULL, &mut root, CELL_STACK_MAX, strip, &mut bits, data, &mut pc)
    }

    fn check_cell(&self, pi: usize, cur: Cell) -> io::Result<()> {
        let p = &self.planes[pi];
        if cur.xpos + cur.width > (p.width >> 2) as i32
            || cur.ypos + cur.height > (p.height >> 2) as i32
        {
            return Err(invalid("iv32: invalid cell"));
        }
        Ok(())
    }

    /// parse_bintree: walk the binary tree over the plane. The split codes
    /// carve the parent cell; INTRA_NULL and INTER_DATA switch between the
    /// motion-vector tree and the VQ tree. Child splits mutate the parent's
    /// remainder in place, exactly like the original's Cell pointers.
    fn parse_bintree(
        &mut self,
        pi: usize,
        code: u8,
        ref_cell: &mut Cell,
        depth: i32,
        strip: usize,
        bits: &mut Bits,
        plane: &[u8],
        pc: &mut PlaneCtx,
    ) -> io::Result<()> {
        if depth <= 0 {
            return Err(invalid("iv32: stack overflow (corrupted binary tree)"));
        }
        let mut cur = *ref_cell;
        if code == H_SPLIT {
            cur.height = if ref_cell.height > 2 {
                (ref_cell.height + 2) >> 2 << 1
            } else {
                1
            };
            ref_cell.ypos += cur.height;
            ref_cell.height -= cur.height;
            if ref_cell.height <= 0 || cur.height <= 0 {
                return Err(invalid("iv32: bad horizontal split"));
            }
        } else if code == V_SPLIT {
            if cur.width > strip as i32 {
                // split strip
                cur.width = (if cur.width <= (strip as i32) * 2 { 1 } else { 2 }) * (strip as i32);
            } else {
                cur.width = if ref_cell.width > 2 {
                    (ref_cell.width + 2) >> 2 << 1
                } else {
                    1
                };
            }
            ref_cell.xpos += cur.width;
            ref_cell.width -= cur.width;
            if ref_cell.width <= 0 || cur.width <= 0 {
                return Err(invalid("iv32: bad vertical split"));
            }
        }
        while bits.left() >= 2 {
            bits.resync();
            let code = bits.get2();
            match code {
                H_SPLIT | V_SPLIT => {
                    self.parse_bintree(pi, code, &mut cur, depth - 1, strip, bits, plane, pc)?;
                }
                INTRA_NULL => {
                    if !cur.tree {
                        // MC tree INTRA code: mark the cell INTRA and enter
                        // the VQ tree.
                        cur.mv = None;
                        cur.tree = true;
                    } else {
                        // VQ tree NULL code: copy the cell from the other
                        // buffer at its motion vector.
                        bits.resync();
                        let null_code = bits.get2();
                        if null_code >= 2 {
                            return Err(invalid("iv32: invalid VQ null code"));
                        }
                        if null_code == 1 {
                            // The original logs an unimplemented SkipCell
                            // procedure here and copies the cell anyway.
                        }
                        self.check_cell(pi, cur)?;
                        if cur.mv.is_none() {
                            return Err(invalid("iv32: null cell without motion vector"));
                        }
                        self.copy_cell(pi, cur)?;
                        return Ok(());
                    }
                }
                INTER_DATA => {
                    if !cur.tree {
                        // Motion-vector index read straight out of the
                        // plane's byte stream at the current cell cursor.
                        if !bits.resync {
                            pc.next_cell = pc.bit_start + ((bits.bit + 7) >> 3);
                        }
                        if pc.next_cell >= pc.last_byte {
                            return Err(invalid("iv32: motion vector out of array"));
                        }
                        let mv_idx = plane[pc.next_cell] as usize;
                        pc.next_cell += 1;
                        if mv_idx >= pc.num_vectors {
                            return Err(invalid("iv32: motion vector index out of range"));
                        }
                        cur.mv = Some((
                            plane[pc.vectors + mv_idx * 2] as i8,
                            plane[pc.vectors + mv_idx * 2 + 1] as i8,
                        ));
                        cur.tree = true;
                        bits.update_bitpos(8);
                    } else {
                        if !bits.resync {
                            pc.next_cell = pc.bit_start + ((bits.bit + 7) >> 3);
                        }
                        self.check_cell(pi, cur)?;
                        let used = self.decode_cell(pi, cur, plane, pc)?;
                        bits.update_bitpos(used * 8);
                        pc.next_cell += used;
                        return Ok(());
                    }
                }
                // The code is two bits wide, so the four cases above are
                // all the original's switch ever sees.
                _ => return Err(invalid("iv32: impossible binary tree code")),
            }
        }
        Err(invalid("iv32: corrupted binary tree"))
    }

    /// copy_cell: a NULL cell copies its block out of the other frame
    /// buffer at its motion vector (an identity copy when the vector is
    /// zero). Like the original, the copy runs in 16-, 8- or 4-pixel-wide
    /// columns chosen by the cell's byte alignment, each column a
    /// height-in-pixels tall rectangle, row by row top to bottom.
    fn copy_cell(&mut self, pi: usize, cur: Cell) -> io::Result<()> {
        let (mv_y, mv_x) = cur.mv.unwrap_or((0, 0));
        let p = &self.planes[pi];
        let pitch = p.pitch;
        // -1 because there is an extra line on top for prediction.
        if ((cur.ypos << 2) + mv_y as i32) < -1
            || ((cur.xpos << 2) + mv_x as i32) < 0
            || (((cur.ypos + cur.height) << 2) + mv_y as i32) > p.height as i32
            || (((cur.xpos + cur.width) << 2) + mv_x as i32) > p.width as i32
        {
            return Err(invalid("iv32: motion vector points out of the frame"));
        }
        let dst_base = pitch + ((cur.ypos << 2) as usize) * pitch + ((cur.xpos << 2) as usize);
        let src_base =
            (dst_base as isize + (mv_y as isize) * (pitch as isize) + mv_x as isize) as usize;
        let h = (cur.height << 2) as usize;
        let sel = self.buf_sel;
        let pl = &mut self.planes[pi];
        let (lo, hi) = pl.buf.split_at_mut(1);
        let (dstb, srcb): (&mut [u8], &[u8]) = if sel == 0 {
            (&mut lo[0][..], &hi[0][..])
        } else {
            (&mut hi[0][..], &lo[0][..])
        };
        let mut w = cur.width;
        let mut dx = dst_base;
        let mut sx = src_base;
        while w > 0 {
            // copy using 16xH blocks
            if ((cur.xpos << 2) & 15) == 0 && w >= 4 {
                while w >= 4 {
                    copy_columns(dstb, dx, pitch, srcb, sx, pitch, 16, h);
                    dx += 16;
                    sx += 16;
                    w -= 4;
                }
            }
            // copy using 8xH blocks
            if ((cur.xpos << 2) & 7) == 0 && w >= 2 {
                copy_columns(dstb, dx, pitch, srcb, sx, pitch, 8, h);
                dx += 8;
                sx += 8;
                w -= 2;
            } else if w >= 1 {
                copy_columns(dstb, dx, pitch, srcb, sx, pitch, 4, h);
                dx += 4;
                sx += 4;
                w -= 1;
            }
        }
        Ok(())
    }

    /// decode_cell: decode one vector-quantised cell from the plane's byte
    /// stream at the cell cursor. Returns the number of bytes consumed.
    fn decode_cell(&mut self, pi: usize, cur: Cell, plane: &[u8], pc: &PlaneCtx) -> io::Result<usize> {
        let start = pc.next_cell;
        // The original leans on FFmpeg's zero-padded buffers for this
        // first read; we refuse the run-off instead — a cell starting at
        // the plane end fails on its very next buffered read there too,
        // so no frame that ever decoded cleanly sees a difference.
        if start >= pc.last_byte {
            return Err(invalid("iv32: cell starts past the plane end"));
        }
        let code = plane[start];
        let mut pos = start + 1;
        let mode = (code >> 4) as i32;
        let vq_index = code & 0xF;

        let pitch = self.planes[pi].pitch;
        let pwidth = self.planes[pi].width as i32;
        let pheight = self.planes[pi].height as i32;
        let base = pitch + ((cur.ypos << 2) as usize) * pitch + ((cur.xpos << 2) as usize);

        // Setup output and reference: INTRA cells reference the previous
        // line in the same buffer; INTER modes 0..4 reference the same
        // cell displaced by the motion vector in the other buffer; modes
        // 10/11 INTER copy the predicted block up front instead.
        let mut ref_present = false;
        let ref_in_cur = cur.mv.is_none() || mode >= 10;
        let mut ref_base = 0usize;
        if cur.mv.is_none() {
            ref_present = true;
            ref_base = base - pitch;
        } else if mode < 10 {
            ref_present = true;
            let (mv_y, mv_x) = match cur.mv {
                Some(m) => m,
                None => (0, 0),
            };
            if ((cur.ypos << 2) + mv_y as i32) < -1
                || ((cur.xpos << 2) + mv_x as i32) < 0
                || (((cur.ypos + cur.height) << 2) + mv_y as i32) > pheight
                || (((cur.xpos + cur.width) << 2) + mv_x as i32) > pwidth
            {
                return Err(invalid("iv32: motion vector points out of the frame"));
            }
            ref_base =
                (base as isize + (mv_y as isize) * (pitch as isize) + mv_x as isize) as usize;
        } else {
            self.copy_cell(pi, cur)?;
        }

        // Modes 0 and 3 use only the primary table for all lines in a
        // block; modes 1 and 4 switch between primary and secondary on
        // alternate lines, taking the pair from the header's alternate
        // quantisers. cb_offset shifts every table index.
        let mut vq = vq_index as i32;
        let (prim, second) = if mode == 1 || mode == 4 {
            let aq = self.alt_quant[vq_index as usize];
            (
                (aq >> 4) as usize + self.cb_offset as usize,
                (aq & 0xF) as usize + self.cb_offset as usize,
            )
        } else {
            vq += self.cb_offset as i32;
            (vq as usize, vq as usize)
        };
        if prim >= 24 || second >= 24 {
            return Err(invalid("iv32: invalid vq table indexes"));
        }
        // delta[0] (even lines) = secondary, delta[1] (odd) = primary;
        // each 16+ codebook swaps the halves of its quads.
        let swap = [second >= 16, prim >= 16];

        // Requantise the prediction line if this cell's vq index differs
        // from the predicted cell's, in place, to avoid overflows. The
        // original skips this when its reference pointer is null, i.e.
        // for the INTER 10/11 path.
        if vq >= 8 && ref_present {
            let tab = &self.requant[(vq & 7) as usize];
            let n = (cur.width << 2) as usize;
            let sel = self.buf_sel;
            let pl = &mut self.planes[pi];
            let (lo, hi) = pl.buf.split_at_mut(1);
            let b: &mut [u8] = if ref_in_cur {
                if sel == 0 {
                    &mut lo[0][..]
                } else {
                    &mut hi[0][..]
                }
            } else if sel == 0 {
                &mut hi[0][..]
            } else {
                &mut lo[0][..]
            };
            for x in 0..n {
                let i = ref_base + x;
                b[i] = tab[(b[i] & 127) as usize];
            }
        }

        // Mode dispatch: 0/1 are 4x4 blocks, 3/4 4x8 INTRA, 10 8x8,
        // 11 4x8 INTER.
        let (h_zoom, v_zoom) = match mode {
            0 | 1 => (0usize, 0usize),
            3 | 4 => {
                if cur.mv.is_some() {
                    return Err(invalid("iv32: mode 3/4 on an INTER cell"));
                }
                (0, 1)
            }
            10 => (1, 1),
            11 => {
                if cur.mv.is_none() {
                    return Err(invalid("iv32: mode 11 on an INTRA cell"));
                }
                (0, 1)
            }
            _ => return Err(invalid("iv32: unsupported coding mode")),
        };

        let sel = self.buf_sel;
        let pl = &mut self.planes[pi];
        let (lo, hi) = pl.buf.split_at_mut(1);
        let (cur_b, other_b): (&mut [u8], &[u8]) = if sel == 0 {
            (&mut lo[0][..], &hi[0][..])
        } else {
            (&mut hi[0][..], &lo[0][..])
        };
        let other: Option<&[u8]> = if cur.mv.is_some() && mode < 10 {
            Some(other_b)
        } else {
            None
        };
        decode_cell_data(
            cur_b,
            other,
            base,
            ref_base,
            pitch,
            cur,
            h_zoom,
            v_zoom,
            mode,
            second,
            prim,
            swap,
            &self.dyads,
            &self.wides,
            plane,
            &mut pos,
            pc.last_byte,
        )?;
        Ok(pos - start)
    }
}

impl Plane {
    /// allocate_frame_buffers' per-plane shape: FFALIGN'd sizes, a pitch
    /// rounded up to 16 bytes, and the 0x40 prediction line under the
    /// pixels of both buffers.
    fn alloc(width: usize, height: usize, pitch: usize) -> Plane {
        let size = pitch * (height + 1);
        let mut bufs = [vec![0u8; size], vec![0u8; size]];
        for b in bufs.iter_mut() {
            b[..pitch].fill(0x40);
        }
        Plane {
            width,
            height,
            pitch,
            buf: bufs,
        }
    }
}

/// copy_block's rectangle copy: `wide` bytes a row, `h` rows, top row
/// first — the chain order matters wherever source and destination run
/// into each other in one buffer.
fn copy_columns(
    dst: &mut [u8],
    mut di: usize,
    dp: usize,
    src: &[u8],
    mut si: usize,
    sp: usize,
    wide: usize,
    h: usize,
) {
    for _ in 0..h {
        dst[di..di + wide].copy_from_slice(&src[si..si + wide]);
        di += dp;
        si += sp;
    }
}

/// The same-buffer variant of copy_block4: read, then write, row by row.
fn copy_block4_same(b: &mut [u8], di: usize, si: usize, p: usize, h: usize) {
    for i in 0..h {
        let v = read32(b, si + i * p);
        write32(b, di + i * p, v);
    }
}

/// RLE_LINES_COPY: `lines` rows of four reference bytes copied down.
fn rle_lines(cur: &mut [u8], other: Option<&[u8]>, dst: usize, ro: usize, pitch: usize, lines: usize) {
    match other {
        Some(o) => copy_block4(cur, dst, pitch, o, ro, pitch, lines),
        None => copy_block4_same(cur, dst, ro, pitch, lines),
    }
}

/// RLE_LINES_COPY_M10: mode-10 INTRA runs; at the top of a cell the
/// reference pixels replicate downward with averaging, otherwise they are
/// stamped out two rows at a time.
fn rle_lines_m10(
    cur: &mut [u8],
    other: Option<&[u8]>,
    dst: usize,
    ro: usize,
    pitch: usize,
    lines: usize,
    is_top: bool,
) {
    let pix = match other {
        Some(o) => read64(o, ro),
        None => read64(cur, ro),
    };
    if is_top {
        let rep = rep64(pix);
        fill64(cur, dst + pitch, rep, (lines << 1) - 1, pitch);
        let b = read64(cur, dst + pitch);
        write64(cur, dst, avg64(pix, b));
    } else {
        fill64(cur, dst, pix, lines << 1, pitch);
    }
}

/// decode_cell_data: lay one cell's blocks over the plane. A cell is a
/// grid of 4-pixel blocks (8-pixel for mode 10); every block is coded
/// line by line — a plain line adds a dyad pair onto the reference row,
/// and the run-length codes continue runs of lines or whole blocks from
/// the reference. v_zoom doubles block height, h_zoom doubles width.
#[allow(clippy::too_many_arguments)]
fn decode_cell_data(
    cur: &mut [u8],
    other: Option<&[u8]>,
    block0: usize,
    ref_base: usize,
    pitch: usize,
    cell: Cell,
    h_zoom: usize,
    v_zoom: usize,
    mode: i32,
    second: usize,
    prim: usize,
    swap: [bool; 2],
    dyads: &[Vec<[i8; 2]>],
    wides: &[Vec<[i8; 4]>],
    plane: &[u8],
    pos: &mut usize,
    last: usize,
) -> io::Result<()> {
    // Pixel reads come from the other buffer only for INTER modes 0..4;
    // INTRA cells and the mode 10/11 path reference the current buffer.
    macro_rules! r16 {
        ($i:expr) => {
            match other {
                Some(o) => read16(o, $i),
                None => read16(cur, $i),
            }
        };
    }
    macro_rules! r32 {
        ($i:expr) => {
            match other {
                Some(o) => read32(o, $i),
                None => read32(cur, $i),
            }
        };
    }
    macro_rules! r64 {
        ($i:expr) => {
            match other {
                Some(o) => read64(o, $i),
                None => read64(cur, $i),
            }
        };
    }

    let has_mv = cell.mv.is_some();
    let blk_row_offset = (pitch << (2 + v_zoom)) - ((cell.width as usize) << 2);
    let line_offset = if v_zoom > 0 { pitch } else { 0 };
    if (cell.height as usize) & v_zoom != 0 || (cell.width as usize) & h_zoom != 0 {
        return Err(invalid("iv32: cell size does not fit the zoom factor"));
    }

    let mut rle_blocks = 0i32;
    let mut skip = false;
    let mut block = block0;
    let mut ref_block = ref_base;
    let mut is_first_row = true;
    let mut cy = 0usize;
    while cy < cell.height as usize {
        let mut cx = 0usize;
        while cx < cell.width as usize {
            let mut ro = ref_block;
            let mut dst = block;
            if rle_blocks > 0 {
                // This block continues a run started by FB/F9/FC.
                if mode <= 4 {
                    if has_mv || !skip {
                        match other {
                            Some(o) => copy_block4(cur, dst, pitch, o, ro, pitch, 4 << v_zoom),
                            None => copy_block4_same(cur, dst, ro, pitch, 4 << v_zoom),
                        }
                    }
                } else if mode == 10 && !has_mv {
                    // RLE block copy at doubled height: the top row of a
                    // cell replicates the reference pixels downward.
                    let pix = r64!(ro);
                    if is_first_row {
                        let rep = rep64(pix);
                        fill64(cur, dst + pitch, rep, 7, pitch);
                        let b = read64(cur, dst + pitch);
                        write64(cur, dst, avg64(pix, b));
                    } else {
                        fill64(cur, dst, pix, 8, pitch);
                    }
                }
                rle_blocks -= 1;
            } else {
                let mut line = 0i32;
                while line < 4 {
                    let mut num_lines = 1i32;
                    let is_top = is_first_row && line == 0;
                    // The primary table serves odd lines, the secondary
                    // even ones; doubled-height modes always use primary.
                    let dsel = if mode <= 4 { (line & 1) as usize } else { 1usize };
                    let tab = if dsel == 0 { second } else { prim };
                    // BUFFER_PRECHECK ahead of every coded byte.
                    if *pos >= last {
                        return Err(invalid("iv32: read past end of cell data"));
                    }
                    let code = plane[*pos];
                    *pos += 1;
                    if code < 248 {
                        let (d1, d2) = if (code as usize) < dyads[tab].len() {
                            if *pos >= last {
                                return Err(invalid("iv32: read past end of cell data"));
                            }
                            let d1 = plane[*pos] as usize;
                            *pos += 1;
                            if d1 >= dyads[tab].len() || d1 >= 248 {
                                return Err(invalid("iv32: invalid dyad index"));
                            }
                            (d1, code as usize)
                        } else {
                            // A quad: two dyad indexes split by the
                            // codebook's quad exponent; the 16+ codebooks
                            // swap them.
                            let c = code as usize - dyads[tab].len();
                            let qe = VQ_TAB[tab].2 as usize;
                            let mut d1 = c / qe;
                            let mut d2 = c % qe;
                            if swap[(line & 1) as usize] {
                                std::mem::swap(&mut d1, &mut d2);
                            }
                            (d1, d2)
                        };
                        if mode <= 4 {
                            // APPLY_DELTA_4: two dyads as 16-bit SWAR
                            // adds onto the reference row.
                            let d = pack_dyad(dyads[tab][d1]);
                            let e = pack_dyad(dyads[tab][d2]);
                            let v = r16!(ro);
                            write16(cur, dst + line_offset, v.wrapping_add(d) & 0x7F7F);
                            let v = r16!(ro + 2);
                            write16(cur, dst + line_offset + 2, v.wrapping_add(e) & 0x7F7F);
                            if mode >= 3 {
                                // The doubled row is the cell's top at the
                                // image top: replicated, else averaged
                                // with the reference.
                                if is_top && cell.ypos == 0 {
                                    let v = read32(cur, dst + pitch);
                                    write32(cur, dst, v);
                                } else {
                                    let a = r32!(ro);
                                    let b = read32(cur, dst + pitch);
                                    write32(cur, dst, avg32(a, b));
                                }
                            }
                        } else if mode == 10 && !has_mv {
                            // APPLY_DELTA_8: two 32-bit deltas on the next
                            // even line; the cell's top line replicates
                            // the reference pixels first.
                            let w1 = pack_wide(wides[tab][d1]);
                            let w2 = pack_wide(wides[tab][d2]);
                            if is_top {
                                let v = rep32(r32!(ro));
                                write32(cur, dst + pitch, v.wrapping_add(w1) & 0x7F7F_7F7F);
                                let v = rep32(r32!(ro + 4));
                                write32(cur, dst + pitch + 4, v.wrapping_add(w2) & 0x7F7F_7F7F);
                            } else {
                                let v = r32!(ro);
                                write32(cur, dst + pitch, v.wrapping_add(w1) & 0x7F7F_7F7F);
                                let v = r32!(ro + 4);
                                write32(cur, dst + pitch + 4, v.wrapping_add(w2) & 0x7F7F_7F7F);
                            }
                            if is_top && cell.ypos == 0 {
                                let v = read64(cur, dst + pitch);
                                write64(cur, dst, v);
                            } else {
                                let a = r64!(ro);
                                let b = read64(cur, dst + pitch);
                                write64(cur, dst, avg64(a, b));
                            }
                        } else {
                            // APPLY_DELTA_1011_INTER: the predicted block
                            // was copied up already; the deltas just ride
                            // onto both output rows.
                            if mode == 10 {
                                let w1 = pack_wide(wides[tab][d1]);
                                let w2 = pack_wide(wides[tab][d2]);
                                let v = read32(cur, dst);
                                write32(cur, dst, v.wrapping_add(w1) & 0x7F7F_7F7F);
                                let v = read32(cur, dst + 4);
                                write32(cur, dst + 4, v.wrapping_add(w2) & 0x7F7F_7F7F);
                                let v = read32(cur, dst + pitch);
                                write32(cur, dst + pitch, v.wrapping_add(w1) & 0x7F7F_7F7F);
                                let v = read32(cur, dst + pitch + 4);
                                write32(cur, dst + pitch + 4, v.wrapping_add(w2) & 0x7F7F_7F7F);
                            } else {
                                let d = pack_dyad(dyads[tab][d1]);
                                let e = pack_dyad(dyads[tab][d2]);
                                let v = read16(cur, dst);
                                write16(cur, dst, v.wrapping_add(d) & 0x7F7F);
                                let v = read16(cur, dst + 2);
                                write16(cur, dst + 2, v.wrapping_add(e) & 0x7F7F);
                                let v = read16(cur, dst + pitch);
                                write16(cur, dst + pitch, v.wrapping_add(d) & 0x7F7F);
                                let v = read16(cur, dst + pitch + 2);
                                write16(cur, dst + pitch + 2, v.wrapping_add(e) & 0x7F7F);
                            }
                        }
                    } else {
                        // Run-length escape codes F9..FF. FC opens a
                        // whole-block run and shares the FD group's tail;
                        // F9 opens a line run and shares FA's.
                        match code {
                            RLE_ESC_FC | RLE_ESC_FF | RLE_ESC_FE | RLE_ESC_FD => {
                                if code == RLE_ESC_FC {
                                    skip = false;
                                    rle_blocks = 1;
                                }
                                // FC continues as FE (code 253).
                                let c = if code == RLE_ESC_FC {
                                    253
                                } else {
                                    code as i32
                                };
                                num_lines = 257 - c - line;
                                if num_lines <= 0 {
                                    return Err(invalid("iv32: RLE code not allowed at this line"));
                                }
                                if mode <= 4 {
                                    rle_lines(cur, other, dst, ro, pitch, (num_lines << v_zoom) as usize);
                                } else if mode == 10 && !has_mv {
                                    rle_lines_m10(
                                        cur,
                                        other,
                                        dst,
                                        ro,
                                        pitch,
                                        num_lines as usize,
                                        is_top,
                                    );
                                }
                            }
                            RLE_ESC_FB => {
                                if *pos >= last {
                                    return Err(invalid("iv32: read past end of cell data"));
                                }
                                let c = plane[*pos];
                                *pos += 1;
                                // set block counter
                                rle_blocks = (c & 0x1F) as i32 - 1;
                                if c >= 64 || rle_blocks < 0 {
                                    return Err(invalid("iv32: invalid RLE-FB counter"));
                                }
                                skip = (c & 0x20) != 0;
                                // enforce next block processing
                                num_lines = 4 - line;
                                if mode >= 10 || has_mv || !skip {
                                    if mode <= 4 {
                                        rle_lines(cur, other, dst, ro, pitch, (num_lines << v_zoom) as usize);
                                    } else if mode == 10 && !has_mv {
                                        rle_lines_m10(
                                            cur,
                                            other,
                                            dst,
                                            ro,
                                            pitch,
                                            num_lines as usize,
                                            is_top,
                                        );
                                    }
                                }
                            }
                            RLE_ESC_F9 | RLE_ESC_FA => {
                                if code == RLE_ESC_F9 {
                                    skip = true;
                                    rle_blocks = 1;
                                }
                                if line != 0 {
                                    return Err(invalid("iv32: RLE code not allowed at this line"));
                                }
                                // enforce next block processing
                                num_lines = 4;
                                if has_mv {
                                    if mode <= 4 {
                                        rle_lines(cur, other, dst, ro, pitch, (num_lines << v_zoom) as usize);
                                    }
                                }
                            }
                            _ => return Err(invalid("iv32: unsupported RLE code")),
                        }
                    }
                    line += num_lines;
                    let adv = pitch * ((num_lines << v_zoom) as usize);
                    ro += adv;
                    dst += adv;
                }
            }
            // move to the next horizontal block
            block += 4 << h_zoom;
            ref_block += 4 << h_zoom;
            cx += 1 + h_zoom;
        }
        // move to the next line of blocks
        block += blk_row_offset;
        ref_block += blk_row_offset;
        is_first_row = false;
        cy += 1 + v_zoom;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::avi::Avi;

    fn fnv64(b: &[u8]) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for &x in b {
            h = (h ^ u64::from(x)).wrapping_mul(0x100_0000_01b3);
        }
        h
    }

    /// Every frame of all five game videos, decoded in stream order, must
    /// hash to what a reference IV32 decoder (ffmpeg) produces for the same
    /// chunk: Y410P planes, values doubled to 0..254.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn decodes_the_game_videos_like_the_reference_decoder() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let cases: &[(&str, &[(usize, u64)])] = &[
            (
                "videos/EXTRO.AVI",
                &[
                    (0, 0x2e6d_2ec5_ce72_852f),
                    (1, 0x1495_2a40_a6f5_d68b),
                    (2, 0x267f_5758_050a_05f5),
                    (3, 0xf406_21df_2656_630d),
                    (300, 0x2b6d_7f36_6a55_5377),
                    (599, 0xbeb6_ce64_b8e6_5c1d),
                ],
            ),
            (
                "videos/WM.AVI",
                &[(0, 0x3f81_80ca_5fd3_d84b), (1, 0xae72_07a3_65ea_b377), (2, 0x7273_463f_bdcc_e59f)],
            ),
            (
                "videos/EM.AVI",
                &[(0, 0x8056_170f_eb88_1fd5), (1, 0x1607_4804_739e_14c9), (2, 0x9854_c196_32c1_7d4f)],
            ),
            (
                "videos/FINALE.AVI",
                &[(0, 0x7d4a_8fcb_bbe3_fbc5), (1, 0x625b_8df6_d208_909d), (2, 0xbfa8_6afa_aaf1_95ed)],
            ),
            (
                "videos/INTRO_2.AVI",
                &[(0, 0x97f9_3cd5_8c60_ef45), (1, 0x7572_f92b_5c77_cb95), (2, 0x7b23_5621_0a14_86dd)],
            ),
        ];
        let mut frames_tested = 0;
        for (name, checks) in cases {
            let avi = Avi::open(&dir.join(name)).unwrap();
            assert_eq!((avi.width, avi.height, &avi.codec), (400, 300, b"IV32"), "{name}");
            let mut dec = Iv32::new();
            for i in 0..avi.frame_count() {
                let ok = dec.decode(avi.frame(i)).unwrap_or_else(|e| panic!("{name}: frame {i}: {e}"));
                assert!(ok, "{name}: frame {i} unexpectedly empty");
                assert_eq!(dec.size(), (400, 300), "{name}: frame {i}");
                if let Some((_, want)) = checks.iter().find(|(k, _)| *k == i) {
                    let (y, u, v) = dec.yuv();
                    let mut frame = y;
                    frame.extend_from_slice(&u);
                    frame.extend_from_slice(&v);
                    // Y410P: quarter-size chroma.
                    assert_eq!(frame.len(), 400 * 300 + 2 * 100 * 75, "{name}: frame {i}");
                    assert_eq!(fnv64(&frame), *want, "{name}: frame {i}");
                    frames_tested += 1;
                }
                if name.ends_with("EXTRO.AVI") && i <= 1 {
                    let rgb = dec.rgb();
                    let want = if i == 0 { 0x42c1_7372_697f_84f5 } else { 0xc459_23c8_78ce_33c8 };
                    assert_eq!(rgb.len(), 400 * 300 * 3);
                    assert_eq!(fnv64(&rgb), want, "EXTRO: rgb frame {i}");
                }
            }
        }
        assert_eq!(frames_tested, 18);
    }
}
