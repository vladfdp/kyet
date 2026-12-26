// Fixed-access polynomial product. Each group pair contributes at most eight
// terms to any four-bit slot, so integer carries stay within that slot. Keep
// only its parity bit, including in the high half returned by mulhi.
inline uint2 spaced(uint a, uint b) {
    constexpr uint lanes = 0x11111111u;
    uint2 result = uint2(0u);
    #pragma unroll
    for (uint i = 0; i < 4; ++i) {
        uint x = a & (lanes << i);
        #pragma unroll
        for (uint j = 0; j < 4; ++j) {
            uint y = b & (lanes << j);
            uint mask = lanes << ((i + j) & 3u);
            result ^= uint2(x * y, mulhi(x, y)) & uint2(mask);
        }
    }
    return result;
}

// Karatsuba places the cross term at bit 32, spanning two middle limbs.
inline uint4 raw_kara(uint2 a, uint2 b) {
    uint2 lo = spaced(a.x, b.x);
    uint2 hi = spaced(a.y, b.y);
    uint2 mid = spaced(a.x ^ a.y, b.x ^ b.y) ^ lo ^ hi;
    return uint4(lo.x, lo.y ^ mid.x, hi.x ^ mid.y, hi.y);
}

inline uint2 kara(uint2 a, uint2 b) {
    return reduce64(raw_kara(a, b));
}

inline uint4 mixed_kara(uint4 ab, uint4 r) {
    uint2 d = ab.xy ^ ab.zw;
    return uint4(ab.xy ^ kara(d, r.xy), kara(d, r.zw));
}

// Y^2 = 1 + xY adds the high product to both coordinates.
inline uint4 ext_kara(uint4 a, uint4 b) {
    uint2 hi = kara(a.zw, b.zw);
    uint2 c0 = kara(a.xy, b.xy) ^ hi;
    uint2 both = kara(a.xy ^ a.zw, b.xy ^ b.zw);
    return uint4(c0, both ^ c0 ^ mulx(hi));
}

kernel void fold_kara(device const uint4* src [[buffer(0)]],device uint4* dst [[buffer(1)]],
                      constant uint4* p [[buffer(2)]],uint i [[thread_position_in_grid]]) {
    dst[i] = mixed_kara(src[i],p[0]);
}
