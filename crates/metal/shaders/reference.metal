// GF(2)[X] / (X^64 + X^4 + X^3 + X + 1), low 32 bits first.
inline uint2 mulx(uint2 a) {
    uint mod = 0x1bu & (0u - (a.y >> 31));
    return (a << 1) ^ uint2(mod, a.x >> 31);
}

// Reduce all 128 bits, including bit 127. The high word times 0x1b can
// overflow by four bits. Fold that overflow into the high word first.
inline uint2 reduce64(uint4 full) {
    uint2 h = full.zw;
    h.x ^= (h.y >> 31) ^ (h.y >> 29) ^ (h.y >> 28);
    uint carry = (h.x >> 31) ^ (h.x >> 29) ^ (h.x >> 28);
    return full.xy ^ h ^ (h << 1) ^ (h << 3) ^ (h << 4) ^ uint2(0u, carry);
}

// Both multipliers visit all 64 coefficients in increasing order.
inline uint2 ref32(uint2 a, uint2 b) {
    uint2 p = uint2(0u);
    for (uint i = 0; i < 64; ++i) {
        p ^= a & (0u - (b.x & 1u));
        b = (b >> 1) | uint2(b.y << 31, 0u);
        a = mulx(a);
    }
    return p;
}

inline uint2 ref64(uint2 a, uint2 b) {
    ulong x = ulong(a.x) | (ulong(a.y) << 32);
    ulong y = ulong(b.x) | (ulong(b.y) << 32);
    ulong p = 0;
    for (uint i = 0; i < 64; ++i) {
        p ^= x & (0ul - (y & 1ul));
        y >>= 1;
        x = (x << 1) ^ (0x1bul & (0ul - (x >> 63)));
    }
    return uint2(uint(p), uint(p >> 32));
}

// A pair of base elements occupies the same four words as its folded value.
inline uint4 mixed32(uint4 ab, uint4 r) {
    uint2 d = ab.xy ^ ab.zw;
    return uint4(ab.xy ^ ref32(r.xy, d), ref32(r.zw, d));
}

inline uint4 mixed64(uint4 ab, uint4 r) {
    uint2 d = ab.xy ^ ab.zw;
    return uint4(ab.xy ^ ref64(r.xy, d), ref64(r.zw, d));
}

// Karatsuba in Y with Y^2 = 1 + XY. The constant coordinate is ac + bd,
// which also cancels the diagonal terms in (a+b)(c+d).
inline uint4 ext32(uint4 a, uint4 b) {
    uint2 bd = ref32(a.zw, b.zw);
    uint2 low = ref32(a.xy, b.xy) ^ bd;
    uint2 cross = ref32(a.xy ^ a.zw, b.xy ^ b.zw) ^ low;
    return uint4(low, cross ^ mulx(bd));
}

inline uint4 ext64(uint4 a, uint4 b) {
    uint2 bd = ref64(a.zw, b.zw);
    uint2 low = ref64(a.xy, b.xy) ^ bd;
    uint2 cross = ref64(a.xy ^ a.zw, b.xy ^ b.zw) ^ low;
    return uint4(low, cross ^ mulx(bd));
}
