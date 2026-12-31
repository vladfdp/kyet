#include <metal_stdlib>
using namespace metal;

// Binary64 in two little-endian 32-bit limbs. The modulus tail is 0x1b.
inline uint2 next_x(uint2 a) {
    return (a << 1) ^ uint2(0x1bu & (0u - (a.y >> 31)), a.x >> 31);
}

// Every product contributing to one residue class modulo four has up to
// eight summands. Keeping the parity bit in each four-bit slot gives CLMUL.
// Adapted from kyet-metal's spaced-bit experiment at 0924a65.
inline uint2 spaced(uint a, uint b) {
    uint2 acc = 0u;
    #pragma unroll
    for (uint i = 0; i < 4; ++i) {
        const uint x = a & (0x11111111u << i);
        #pragma unroll
        for (uint j = 0; j < 4; ++j) {
            const uint y = b & (0x11111111u << j);
            const uint parity = 0x11111111u << ((i + j) & 3u);
            acc ^= uint2(x * y, mulhi(x, y)) & parity;
        }
    }
    return acc;
}

inline uint2 product(uint2 a, uint2 b) {
#if KIND == 0
    // Native 64-bit shift-and-add reference, processing one bit at a time.
    ulong x = as_type<ulong>(a), y = as_type<ulong>(b), p = 0;
    for (uint i = 0; i < 64; ++i) {
        p ^= x & (0ul - (y & 1ul));
        y >>= 1;
        x = (x << 1) ^ (0x1bul & (0ul - (x >> 63)));
    }
    return as_type<uint2>(p);
#elif KIND == 1
    // Horner on nibbles. No data-dependent memory lookup.
    uint2 x1 = next_x(a), x2 = next_x(x1), x3 = next_x(x2);
    uint2 p = 0u;
    for (int i = 15; i >= 0; --i) {
        const uint digit = (i >= 8 ? b.y : b.x) >> ((i & 7) * 4);
        const uint r = p.y >> 28;
        p = (p << 4) ^ uint2(r ^ (r << 1) ^ (r << 3) ^ (r << 4), p.x >> 28);
        p ^= a  & (0u - ( digit       & 1));
        p ^= x1 & (0u - ((digit >> 1) & 1));
        p ^= x2 & (0u - ((digit >> 2) & 1));
        p ^= x3 & (0u - ((digit >> 3) & 1));
    }
    return p;
#else
    uint2 lo = spaced(a.x, b.x), hi = spaced(a.y, b.y);
    const uint2 cross = spaced(a.x ^ a.y, b.x ^ b.y) ^ lo ^ hi;
    lo.y ^= cross.x;
    hi.x ^= cross.y;
    hi.x ^= (hi.y >> 31) ^ (hi.y >> 29) ^ (hi.y >> 28);
    uint carry = (hi.x >> 31) ^ (hi.x >> 29) ^ (hi.x >> 28);
    return lo ^ hi ^ (hi << 1) ^ (hi << 3) ^ (hi << 4) ^ uint2(0u, carry);
#endif
}

inline void butterfly(thread uint2 &a, thread uint2 &b, uint2 t) {
    a ^= product(b, t);
    b ^= a;
}

// The row with 2^k twiddles starts at element 2^k - 1.
kernel void stage(device uint2 *x [[buffer(0)]], device const uint2 *tw [[buffer(1)]],
                  constant uint2 &shape [[buffer(2)]], uint i [[thread_position_in_grid]]) {
    const uint s = shape.y, j = i >> s, left = i + (j << s), right = left + (1u << s);
    uint2 a = x[left], b = x[right];
    butterfly(a, b, tw[(shape.x >> (s+1)) - 1 + j]);
    x[left] = a;
    x[right] = b;
}

// One thread owns a column of four entries across two adjacent levels.
kernel void radix4(device uint2 *x [[buffer(0)]], device const uint2 *tw [[buffer(1)]],
                   constant uint2 &shape [[buffer(2)]], uint i [[thread_position_in_grid]]) {
    const uint s = shape.y, j = i >> (s - 1), h = 1u << (s - 1);
    const uint left = i + (j * 3 * h), root = (shape.x >> (s + 1)) - 1 + j;
    uint2 a = x[left], b = x[left + h], c = x[left + 2*h], d = x[left + 3*h];
    butterfly(a, c, tw[root]);
    butterfly(b, d, tw[root]);
    butterfly(a, b, tw[2*root + 1]);
    butterfly(c, d, tw[2*root + 2]);
    x[left] = a;
    x[left + h] = b;
    x[left + 2*h] = c;
    x[left + 3*h] = d;
}

// One group handles a contiguous suffix transform of twice its thread count.
kernel void tile(device uint2 *x [[buffer(0)]], device const uint2 *tw [[buffer(1)]],
                 constant uint2 &shape [[buffer(2)]], threadgroup uint2 *v [[threadgroup(0)]],
                 uint g [[threadgroup_position_in_grid]], uint lane [[thread_index_in_threadgroup]]) {
    const uint h = 1u << shape.y, start = g * 2 * h, i = g*h + lane;
    v[lane] = x[start + lane];
    v[lane + h] = x[start + lane + h];
    threadgroup_barrier(mem_flags::mem_threadgroup);
    for (int s = int(shape.y); s >= 0; --s) {
        const uint l = lane + ((lane >> s) << s), r = l + (1u << s);
        uint2 a = v[l], b = v[r];
        butterfly(a, b, tw[(shape.x >> (s+1)) - 1 + (i >> s)]);
        v[l] = a;
        v[r] = b;
        threadgroup_barrier(mem_flags::mem_threadgroup);
    }
    x[start + lane] = v[lane];
    x[start + lane + h] = v[lane + h];
}

// One 32-lane SIMD group owns 64 entries. Each lane holds one butterfly.
// Before the next level it exchanges the inner pair with the opposite lane.
kernel void shuffle64(device uint2 *x [[buffer(0)]], device const uint2 *tw [[buffer(1)]],
                      constant uint2 &shape [[buffer(2)]], uint i [[thread_position_in_grid]]) {
    const uint left = i + (i & ~31u);
    uint2 a = x[left], b = x[left + 32];
    butterfly(a, b, tw[(shape.x >> 6) - 1 + (i >> 5)]);
    for (int s = 4; s >= 0; --s) {
        const ushort h = ushort(1u << s);
        const bool upper = (i & h) != 0;
        const uint2 other = simd_shuffle_xor(upper ? a : b, h);
        if (upper) a = other;
        else b = other;
        butterfly(a, b, tw[(shape.x >> (s+1)) - 1 + (i >> s)]);
    }
    simdgroup_barrier(mem_flags::mem_device);
    x[2*i] = a;
    x[2*i + 1] = b;
}

// For public inputs only. At large strides, all 32 lanes have the same twiddle.
// Lanes 0..15 cache its nibble multiples. Lanes 16..31 cache X^32 times those.
template<bool FOUR>
inline uint2 window(uint2 x, uint2 w, uint lane) {
    const uint2 w1 = next_x(w), w2 = next_x(w1), w3 = next_x(w2);
    uint2 map = (w & (0u - (lane & 1u))) ^ (w1 & (0u - ((lane >> 1) & 1u))) ^
                (w2 & (0u - ((lane >> 2) & 1u))) ^ (w3 & (0u - ((lane >> 3) & 1u)));
    if (lane >= 16) {
        uint h = map.y;
        map = uint2(h ^ (h << 1) ^ (h << 3) ^ (h << 4),
                    map.x ^ (h >> 31) ^ (h >> 29) ^ (h >> 28));
    }
    const uint top = map.y >> 16;
    const uint2 map16 = (map << 16) ^ uint2(top ^ (top << 1) ^ (top << 3) ^ (top << 4), map.x >> 16);
    uint2 value = 0u;
    #pragma unroll
    for (int j = FOUR ? 3 : 7; j >= 0; --j) {
        const uint2 a = x >> (4*j);
        const uint r = value.y >> 28;
        value = (value << 4) ^ uint2(r ^ (r << 1) ^ (r << 3) ^ (r << 4), value.x >> 28);
        value ^= simd_shuffle(map, ushort(a.x & 15));
        value ^= simd_shuffle(map, ushort(16 + (a.y & 15)));
        if (FOUR) {
            value ^= simd_shuffle(map16, ushort((a.x >> 16) & 15));
            value ^= simd_shuffle(map16, ushort(16 + ((a.y >> 16) & 15)));
        }
    }
    return value;
}

kernel void public_window(device uint2 *x [[buffer(0)]], device const uint2 *tw [[buffer(1)]],
                          constant uint2 &shape [[buffer(2)]], uint i [[thread_position_in_grid]],
                          uint lane [[thread_index_in_simdgroup]]) {
    const uint s = shape.y, j = i >> s, left = i + (j << s), right = left + (1u << s);
    const uint2 t = tw[(shape.x >> (s+1)) - 1 + j], b = x[right];
    const uint2 a = x[left] ^ window<(KIND == 2)>(b, t, lane);
    x[left] = a;
    x[right] = b ^ a;
}
