// Each row holds the two reduced coordinates of r * p_i * X^(4j).
// For a 4-, 8- or 16-bit advance the overflow times 0x1b fits in one limb.
template<uint K>
inline uint4 advance_window(uint4 v) {
    const uint bits = (4u * K) & 31u;
    const uint back = (32u - bits) & 31u;
    uint2 spill = v.yw >> back;
    uint4 result;
    result.xz = (K == 8 ? uint2(0) : v.xz << bits)
              ^ spill ^ (spill << 1) ^ (spill << 3) ^ (spill << 4);
    result.yw = K == 8 ? v.xz : (v.yw << bits) ^ (v.xz >> back);
    // A 32-bit advance can also spill four bits into the upper limb.
    if (K == 8) result.yw ^= (spill >> 31) ^ (spill >> 29) ^ (spill >> 28);
    return result;
}

inline uint window_digit(uint2 d, uint i) {
    return ((i < 8 ? d.x : d.y) >> (4u * (i & 7u))) & 15u;
}

// Public differences only. Horner's rule restores the omitted X^(4Kg).
template<uint K>
inline uint4 mixed_window(uint4 ab, device const uint4* map) {
    uint2 d = ab.xy ^ ab.zw;
    uint4 acc = uint4(0);
    for (uint group = 16 / K; group > 0; --group) {
        if (group != 16 / K) acc = advance_window<K>(acc);
        for (uint j = 0; j < K; ++j) {
            uint digit = window_digit(d, (group - 1) * K + j);
            acc ^= map[16 * j + digit];
        }
    }
    return acc ^ uint4(ab.xy, 0u, 0u);
}

// Fixed-order scan of the single row. No constant-time guarantee.
inline uint4 mixed_scan(uint4 ab, device const uint4* map) {
    uint2 d = ab.xy ^ ab.zw;
    uint4 acc = uint4(0);
    for (uint i = 16; i > 0; --i) {
        if (i != 16) acc = advance_window<1>(acc);
        uint digit = window_digit(d, i - 1);
        for (uint j = 0; j < 16; ++j) {
            acc ^= map[j] & (0u - uint(j == digit));
        }
    }
    return acc ^ uint4(ab.xy, 0u, 0u);
}

// Public experiment. Dispatch complete SIMD groups with >=16 lanes, including
// the last group. Feed padding lanes zeros and guard only the final write.
inline uint4 mixed_shuffle(uint4 ab, device const uint4* map, uint lane) {
    uint4 entry = map[lane & 15u];
    uint2 d = ab.xy ^ ab.zw;
    uint4 acc = uint4(0);
    for (uint i = 16; i > 0; --i) {
        if (i != 16) acc = advance_window<1>(acc);
        ushort digit = ushort(window_digit(d, i - 1));
        acc ^= uint4(simd_shuffle(entry.x, digit), simd_shuffle(entry.y, digit),
                     simd_shuffle(entry.z, digit), simd_shuffle(entry.w, digit));
    }
    return acc ^ uint4(ab.xy, 0u, 0u);
}
