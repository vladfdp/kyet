// One complete SIMD group per partial sum. Every lane reaches the reductions,
// including zero-contribution lanes when a table is shorter than one group.
inline uint2 product_xor(uint2 v) {
    return uint2(simd_xor(v.x), simd_xor(v.y));
}

kernel void product_round(device const uint4* src [[buffer(0)]],
                          device uint2* dst [[buffer(1)]],
                          constant uint2& shape [[buffer(2)]],
                          uint lane [[thread_index_in_threadgroup]],
                          uint3 group [[threadgroup_position_in_grid]],
                          uint3 size [[threads_per_threadgroup]]) {
    uint suffixes = shape.x;
    uint tiles = shape.y;
    uint pair_id = group.x / tiles;
    uint tile = group.x % tiles;
    uint base = pair_id * (2u * suffixes);

    // One uint4 holds both endpoints for a given suffix. Neighboring lanes
    // read consecutive suffixes and each lane visits at most eight.
    uint4 even = uint4(0u), odd = uint4(0u), top = uint4(0u);
    for (uint j = tile * size.x + lane; j < suffixes; j += tiles * size.x) {
        uint4 a = src[base + j];
        uint4 b = src[base + suffixes + j];
        even ^= raw_kara(a.xy, b.xy);
        odd ^= raw_kara(a.zw, b.zw);
        top ^= raw_kara(a.xy ^ a.zw, b.xy ^ b.zw);
    }

    // Remainder modulo the field polynomial is linear over XOR. Defer it
    // until the end of the lane's loop, then exchange only reduced words.
    uint2 c0 = product_xor(reduce64(even));
    uint2 at_one = product_xor(reduce64(odd));
    uint2 c2 = product_xor(reduce64(top));
    if (lane == 0u) {
        dst[3u * group.x] = c0;
        dst[3u * group.x + 1u] = c0 ^ at_one ^ c2;
        dst[3u * group.x + 2u] = c2;
    }
}
