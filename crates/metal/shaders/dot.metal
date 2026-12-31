// The four components hold integer products grouped by the residue
// of their parity bits modulo four. Never add products across a dot:
// XOR keeps carries inside the original four-bit integer slots.
struct DotPartial {
    uint4 lo;
    uint4 hi;
};

struct DotProduct {
    DotPartial low;
    DotPartial high;
    DotPartial middle;
};

inline DotProduct dot_empty() {
    DotPartial zero = {uint4(0u), uint4(0u)};
    DotProduct value = {zero, zero, zero};
    return value;
}

inline void dot_partial(thread DotPartial& sum, uint a, uint b) {
    constexpr uint4 masks = uint4(0x11111111u, 0x22222222u, 0x44444444u, 0x88888888u);
    uint4 x = uint4(a) & masks;
    uint4 y = uint4(b) & masks;
    // To form residue r, combine x_i with y_(r-i mod 4).
    sum.lo ^= (x.xxxx * y) ^ (x.yyyy * y.wxyz)
            ^ (x.zzzz * y.zwxy) ^ (x.wwww * y.yzwx);
    sum.hi ^= mulhi(x.xxxx, y) ^ mulhi(x.yyyy, y.wxyz)
            ^ mulhi(x.zzzz, y.zwxy) ^ mulhi(x.wwww, y.yzwx);
}

inline void dot_add(thread DotProduct& sum, uint2 x, uint2 y) {
    dot_partial(sum.low, x.x, y.x);
    dot_partial(sum.high, x.y, y.y);
    dot_partial(sum.middle, x.x ^ x.y, y.x ^ y.y);
}

inline uint2 dot_parity(thread const DotPartial& sum) {
    constexpr uint4 masks = uint4(0x11111111u, 0x22222222u, 0x44444444u, 0x88888888u);
    uint4 lo = sum.lo & masks;
    uint4 hi = sum.hi & masks;
    return uint2(lo.x ^ lo.y ^ lo.z ^ lo.w, hi.x ^ hi.y ^ hi.z ^ hi.w);
}

// Masking, Karatsuba recombination and field reduction all distribute
// over XOR. Each can be applied once to a lane's accumulated terms.
inline uint4 dot_raw(thread const DotProduct& sum) {
    uint2 lo = dot_parity(sum.low);
    uint2 hi = dot_parity(sum.high);
    uint2 mid = dot_parity(sum.middle) ^ lo ^ hi;
    return uint4(lo.x, lo.y ^ mid.x, hi.x ^ mid.y, hi.y);
}

inline uint4 dot_group_product(uint2 x, uint2 y) {
    DotProduct term = dot_empty();
    dot_add(term, x, y);
    return dot_raw(term);
}

inline uint2 dot_lane_xor(uint2 x, uint lane) {
    #pragma unroll
    for (uint distance = 16u; distance; distance >>= 1u) {
        ushort peer = ushort(lane ^ distance);
        x ^= uint2(simd_shuffle(x.x, peer), simd_shuffle(x.y, peer));
    }
    return x;
}

// One complete SIMD group per row. Lanes beyond a short row contribute
// zero but still participate in every shuffle.
template<bool Deferred>
inline uint4 dot_both(device const uint2* row, device const uint4* weights,
                      uint columns, uint lane) {
    uint4 a = uint4(0u);
    uint4 b = uint4(0u);
    DotProduct first = dot_empty();
    DotProduct second = dot_empty();
    for (uint j = lane; j < columns; j += 32u) {
        uint2 x = row[j];
        uint4 w = weights[j];
        if (Deferred) {
            dot_add(first, x, w.xy);
            dot_add(second, x, w.zw);
        } else {
            a ^= dot_group_product(x, w.xy);
            b ^= dot_group_product(x, w.zw);
        }
    }
    if (Deferred) {
        a = dot_raw(first);
        b = dot_raw(second);
    }
    return uint4(dot_lane_xor(reduce64(a), lane), dot_lane_xor(reduce64(b), lane));
}

#define DOT_BOTH(NAME, DEFER) \
kernel void NAME(device const uint2* src [[buffer(0)]], \
                 device uint4* dst [[buffer(1)]], \
                 constant uint2& shape [[buffer(2)]], \
                 device const uint4* weights [[buffer(3)]], \
                 uint3 group_id [[threadgroup_position_in_grid]], \
                 uint lane [[thread_index_in_simdgroup]]) { \
    uint row = group_id.x; \
    uint4 v = dot_both<DEFER>(src + row * shape.x, weights, shape.x, lane); \
    if (lane == 0u) dst[row] = v; \
}

DOT_BOTH(dot_grouped, false)
DOT_BOTH(dot_deferred, true)
#undef DOT_BOTH

// Two groups per row halve the live accumulator count per thread.
// Both groups read the same input but write disjoint coordinate words.
kernel void dot_split(device const uint2* src [[buffer(0)]],
                      device uint2* dst [[buffer(1)]],
                      constant uint2& shape [[buffer(2)]],
                      device const uint2* weights [[buffer(3)]],
                      uint3 group_id [[threadgroup_position_in_grid]],
                      uint lane [[thread_index_in_simdgroup]]) {
    uint row = group_id.x >> 1u;
    uint coordinate = group_id.x & 1u;
    DotProduct sum = dot_empty();
    for (uint j = lane; j < shape.x; j += 32u) {
        dot_add(sum, src[row * shape.x + j], weights[2u * j + coordinate]);
    }
    uint2 v = dot_lane_xor(reduce64(dot_raw(sum)), lane);
    if (lane == 0u) dst[group_id.x] = v;
}
