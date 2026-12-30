#![forbid(unsafe_code)]

//! Pure-Rust RFC 1321 MD5 implementation for RetroAchievements ROM hashing.
//!
//! Official RetroAchievements Master System hash rule:
//! If the ROM size has a 512-byte copier header (`len % 1024 == 512`), strip the
//! first 512 bytes; then compute lowercase hexadecimal MD5 of the remaining ROM.

const S: [u32; 64] = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9,
    14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15,
    21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
];

const K: [u32; 64] = [
    0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
    0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
    0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
    0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
    0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
    0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
    0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
    0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
];

/// Compute RFC 1321 MD5 digest of arbitrary bytes.
pub fn md5_bytes(data: &[u8]) -> [u8; 16] {
    let mut a0: u32 = 0x6745_2301;
    let mut b0: u32 = 0xefcd_ab89;
    let mut c0: u32 = 0x98ba_dcfe;
    let mut d0: u32 = 0x1032_5476;

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let full_blocks = data.len() / 64;

    for block_idx in 0..full_blocks {
        let block = &data[block_idx * 64..(block_idx + 1) * 64];
        compress(&mut a0, &mut b0, &mut c0, &mut d0, block);
    }

    let rem = &data[full_blocks * 64..];
    let mut tail = [0u8; 128];
    tail[..rem.len()].copy_from_slice(rem);
    tail[rem.len()] = 0x80;
    let total_tail = if rem.len() < 56 { 64 } else { 128 };
    tail[total_tail - 8..total_tail].copy_from_slice(&bit_len.to_le_bytes());

    compress(&mut a0, &mut b0, &mut c0, &mut d0, &tail[..64]);
    if total_tail == 128 {
        compress(&mut a0, &mut b0, &mut c0, &mut d0, &tail[64..128]);
    }

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

#[inline]
fn compress(a0: &mut u32, b0: &mut u32, c0: &mut u32, d0: &mut u32, block: &[u8]) {
    let mut m = [0u32; 16];
    for i in 0..16 {
        m[i] = u32::from_le_bytes([
            block[i * 4],
            block[i * 4 + 1],
            block[i * 4 + 2],
            block[i * 4 + 3],
        ]);
    }
    let mut a = *a0;
    let mut b = *b0;
    let mut c = *c0;
    let mut d = *d0;

    for i in 0..64 {
        let (f, g) = match i {
            0..=15 => ((b & c) | (!b & d), i),
            16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
            32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
            _ => (c ^ (b | !d), (7 * i) % 16),
        };
        let temp = d;
        d = c;
        c = b;
        b = b.wrapping_add(
            a.wrapping_add(f)
                .wrapping_add(K[i])
                .wrapping_add(m[g])
                .rotate_left(S[i]),
        );
        a = temp;
    }

    *a0 = a0.wrapping_add(a);
    *b0 = b0.wrapping_add(b);
    *c0 = c0.wrapping_add(c);
    *d0 = d0.wrapping_add(d);
}

/// Format an MD5 digest as a 32-character lowercase hexadecimal string.
pub fn md5_hex(data: &[u8]) -> String {
    let digest = md5_bytes(data);
    let mut hex = String::with_capacity(32);
    for byte in digest {
        use core::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// Official RetroAchievements Sega Master System ROM hash (MD5, stripping any
/// 512-byte copier header when `rom.len() % 1024 == 512`).
pub fn sms_rom_md5_hex(rom: &[u8]) -> String {
    let payload = if rom.len() >= 512 && rom.len() % 1024 == 512 {
        &rom[512..]
    } else {
        rom
    };
    md5_hex(payload)
}
