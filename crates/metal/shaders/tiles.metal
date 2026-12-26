// Group the sixteen 32-bit products by the output residue modulo four.
// In residue r, row i uses column (r-i) mod 4. XOR commutes with masking,
// so one vector mask per half extracts the parity bits after summation.
inline uint2 tile_spaced(uint a, uint b) {
    constexpr uint4 masks = uint4(0x11111111u, 0x22222222u, 0x44444444u, 0x88888888u);
    uint4 x = uint4(a) & masks;
    uint4 y = uint4(b) & masks;
    uint4 lo = ((x.xxxx * y) ^ (x.yyyy * y.wxyz)
              ^ (x.zzzz * y.zwxy) ^ (x.wwww * y.yzwx)) & masks;
    uint4 hi = (mulhi(x.xxxx, y) ^ mulhi(x.yyyy, y.wxyz)
              ^ mulhi(x.zzzz, y.zwxy) ^ mulhi(x.wwww, y.yzwx)) & masks;
    return uint2(lo.x ^ lo.y ^ lo.z ^ lo.w, hi.x ^ hi.y ^ hi.z ^ hi.w);
}

template<bool Grouped>
inline uint2 tile_mul(uint2 a, uint2 b) {
    if (!Grouped) return kara(a, b);
    uint2 lo = tile_spaced(a.x, b.x);
    uint2 hi = tile_spaced(a.y, b.y);
    uint2 mid = tile_spaced(a.x ^ a.y, b.x ^ b.y) ^ lo ^ hi;
    return reduce64(uint4(lo.x, lo.y ^ mid.x, hi.x ^ mid.y, hi.y));
}

inline uint2 tile_pick(uint2 v, uint peer) {
    return uint2(simd_shuffle(v.x, ushort(peer)), simd_shuffle(v.y, ushort(peer)));
}

inline uint4 tile_peer(uint4 v, uint peer) {
    return uint4(tile_pick(v.xy, peer), tile_pick(v.zw, peer));
}

// Each lane starts with one mixed result. Each successive aligned
// subgroup of 2, 4, ..., 32 lanes replicates one extension result.
// All lanes participate, including padding outside the logical batch.
template<bool Grouped>
inline uint4 tile_prefix(uint4 ab, constant uint4* params, uint lane) {
    uint steps = params[0].y;
    uint2 d = ab.xy ^ ab.zw;
    uint4 v = uint4(ab.xy ^ tile_mul<Grouped>(d, params[1].xy),
                    tile_mul<Grouped>(d, params[1].zw));
    if (steps > 1u) {
        uint4 neighbor = tile_peer(v, lane ^ 1u);
        uint4 diff = v ^ neighbor;
        uint4 r = params[2];
        // A lane pair shares the two diagonal products. Both lanes
        // compute the third Karatsuba product and reconstruct the result.
        bool odd = (lane & 1u) != 0u;
        uint2 diagonal = tile_mul<Grouped>(odd ? diff.zw : diff.xy, odd ? r.zw : r.xy);
        uint2 both = tile_mul<Grouped>(diff.xy ^ diff.zw, r.xy ^ r.zw);
        uint2 other = tile_pick(diagonal, lane ^ 1u);
        uint2 low = diagonal ^ other;
        uint2 high = odd ? diagonal : other;
        v = (odd ? neighbor : v) ^ uint4(low, both ^ low ^ mulx(high));
    }

    for (uint level = 2; level < steps; ++level) {
        uint distance = 1u << (level - 1u);
        uint4 neighbor = tile_peer(v, lane ^ distance);
        uint4 diff = v ^ neighbor;
        uint4 r = params[level + 1u];
        // Every quartet is now inside a single fold. Its lanes compute
        // low, high, cross and a duplicate cross respectively.
        uint role = lane & 3u;
        uint2 lhs = role == 0u ? diff.xy : (role == 1u ? diff.zw : diff.xy ^ diff.zw);
        uint2 rhs = role == 0u ? r.xy : (role == 1u ? r.zw : r.xy ^ r.zw);
        uint2 product = tile_mul<Grouped>(lhs, rhs);
        uint first = lane & ~3u;
        uint2 high = tile_pick(product, first + 1u);
        uint2 low = tile_pick(product, first) ^ high;
        uint2 both = tile_pick(product, first + 2u);
        uint4 left = (lane & distance) != 0u ? neighbor : v;
        v = left ^ uint4(low, both ^ low ^ mulx(high));
    }
    return v;
}

#define TILE_KERNEL(NAME, GROUPED) \
kernel void NAME(device const uint4* src [[buffer(0)]], \
                 device uint4* dst [[buffer(1)]], \
                 constant uint4* params [[buffer(2)]], \
                 uint3 group_id [[threadgroup_position_in_grid]], \
                 uint lane [[thread_index_in_simdgroup]]) { \
    uint i = 32u * group_id.x + lane; \
    uint count = params[0].x; \
    uint shift = params[0].y - 1u; \
    uint4 ab = i < count ? src[i] : uint4(0u); \
    uint4 v = tile_prefix<GROUPED>(ab, params, lane); \
    if (i < count && (lane & ((1u << shift) - 1u)) == 0u) dst[i >> shift] = v; \
}

TILE_KERNEL(tile_grouped, true)
TILE_KERNEL(tile_control, false)
#undef TILE_KERNEL
