// Every lane reaches the reductions, including zero-contribution lanes
// when a table is shorter than one threadgroup.
inline uint2 product_xor(uint2 v) {
    return uint2(simd_xor(v.x), simd_xor(v.y));
}

struct ProductPartial {
    uint2 zero;
    uint2 one;
    uint2 leading;
};

// One partial per SIMD group, replicated in every lane.
inline ProductPartial product_partial(device const uint4* src, uint2 shape,
                                      uint local_id, uint group, uint width) {
    uint suffixes = shape.x;
    uint tiles = shape.y;
    uint pair_id = group / tiles;
    uint tile = group % tiles;
    uint base = pair_id * (2u * suffixes);

    // One uint4 holds both endpoints for a given suffix. Neighboring lanes
    // read consecutive suffixes and each lane visits at most eight.
    uint4 even = uint4(0u), odd = uint4(0u), top = uint4(0u);
    for (uint j = tile * width + local_id; j < suffixes; j += tiles * width) {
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
    return ProductPartial{c0, at_one, c2};
}

inline void product_store(device uint2* dst, uint group, ProductPartial v) {
    dst[3u * group] = v.zero;
    dst[3u * group + 1u] = v.zero ^ v.one ^ v.leading;
    dst[3u * group + 2u] = v.leading;
}

kernel void product_round(device const uint4* src [[buffer(0)]],
                          device uint2* dst [[buffer(1)]],
                          constant uint2& shape [[buffer(2)]],
                          uint lane [[thread_index_in_threadgroup]],
                          uint3 group [[threadgroup_position_in_grid]],
                          uint3 size [[threads_per_threadgroup]]) {
    ProductPartial v = product_partial(src, shape, lane, group.x, size.x);
    if (lane == 0u) product_store(dst, group.x, v);
}

// Each SIMD group publishes a single triple. Once all writes are visible,
// the first SIMD group XORs one triple per lane, with unused lanes set to zero.
template<uint Groups>
inline void product_merge(device uint2* dst, threadgroup uint2* scratch,
                          ProductPartial v, uint group, uint subgroup, uint lane) {
    if (lane == 0u) {
        scratch[subgroup] = v.zero;
        scratch[Groups + subgroup] = v.one;
        scratch[2u * Groups + subgroup] = v.leading;
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (subgroup == 0u) {
        ProductPartial item = {uint2(0u), uint2(0u), uint2(0u)};
        if (lane < Groups) {
            item.zero = scratch[lane];
            item.one = scratch[Groups + lane];
            item.leading = scratch[2u * Groups + lane];
        }
        ProductPartial combined = {
            product_xor(item.zero),
            product_xor(item.one),
            product_xor(item.leading)
        };
        if (lane == 0u) product_store(dst, group, combined);
    }
}

#define PRODUCT_GROUPED(NAME, GROUPS) \
kernel void NAME(device const uint4* src [[buffer(0)]], \
                 device uint2* dst [[buffer(1)]], \
                 constant uint2& shape [[buffer(2)]], \
                 uint local_id [[thread_index_in_threadgroup]], \
                 uint3 group [[threadgroup_position_in_grid]], \
                 uint3 size [[threads_per_threadgroup]], \
                 uint subgroup [[simdgroup_index_in_threadgroup]], \
                 uint lane [[thread_index_in_simdgroup]]) { \
    threadgroup uint2 scratch[3 * GROUPS]; \
    ProductPartial v = product_partial(src, shape, local_id, group.x, size.x); \
    product_merge<GROUPS>(dst, scratch, v, group.x, subgroup, lane); \
}

PRODUCT_GROUPED(product_round4, 4)
PRODUCT_GROUPED(product_round8, 8)
#undef PRODUCT_GROUPED
