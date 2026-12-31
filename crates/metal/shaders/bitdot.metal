// Reduce one power-of-two segment of a complete 32-lane SIMD group.
// Padding is handled by clamping reads and suppressing surplus stores.
template<uint Lanes>
inline uint4 bitdot_xor(uint4 sum, uint lane) {
    for (uint distance = Lanes >> 1; distance; distance >>= 1) {
        ushort peer = ushort(lane ^ distance);
        sum ^= uint4(simd_shuffle(sum.x, peer), simd_shuffle(sum.y, peer),
                     simd_shuffle(sum.z, peer), simd_shuffle(sum.w, peer));
    }
    return sum;
}

// With one lane per row, each weight is uniform across all 32 lanes.
// Wider segments increase parallelism at the cost of fewer shared reads.
template<uint Lanes>
inline uint4 bitdot_segment(device const uint* src, constant uint4* weights,
                             uint row, uint lane) {
    uint4 sum = uint4(0u);
    for (uint j = lane % Lanes; j < 32; j += Lanes) {
        uint word = src[32u * row + j];
        #pragma unroll
        for (uint bit = 0; bit < 32; ++bit) {
            uint mask = 0u - ((word >> bit) & 1u);
            sum ^= weights[32u * j + bit] & uint4(mask);
        }
    }
    return bitdot_xor<Lanes>(sum, lane);
}

#define BITDOT_SEGMENT(NAME, LANES) \
kernel void NAME(device const uint* src [[buffer(0)]], device uint4* dst [[buffer(1)]], \
                 constant uint* shape [[buffer(2)]], constant uint4* weights [[buffer(3)]], \
                 uint3 gid [[threadgroup_position_in_grid]], uint lane [[thread_index_in_simdgroup]]) { \
    uint row = gid.x * (32u / LANES) + lane / LANES; \
    uint4 sum = bitdot_segment<LANES>(src, weights, min(row, shape[0] - 1u), lane); \
    if (lane % LANES == 0 && row < shape[0]) dst[row] = sum; \
}

BITDOT_SEGMENT(bitdot_1, 1)
BITDOT_SEGMENT(bitdot_2, 2)
BITDOT_SEGMENT(bitdot_4, 4)
BITDOT_SEGMENT(bitdot_8, 8)
#undef BITDOT_SEGMENT

// Reuse a single low-weight load for four independent rows.
kernel void bitdot_rows(device const uint* src [[buffer(0)]],
                        device uint4* dst [[buffer(1)]],
                        constant uint* shape [[buffer(2)]],
                        constant uint4* weights [[buffer(3)]],
                        uint3 gid [[threadgroup_position_in_grid]],
                        uint lane [[thread_index_in_simdgroup]]) {
    uint row = gid.x * 4u;
    uint4 words;
    uint4 sums[4];
    #pragma unroll
    for (uint t = 0; t < 4; ++t) {
        words[t] = src[32u * min(row + t, shape[0] - 1u) + lane];
        sums[t] = uint4(0u);
    }
    #pragma unroll
    for (uint bit = 0; bit < 32; ++bit) {
        uint4 w = weights[32u * lane + bit];
        uint4 mask = uint4(0u) - ((words >> bit) & uint4(1u));
        #pragma unroll
        for (uint t = 0; t < 4; ++t) sums[t] ^= w & uint4(mask[t]);
    }
    #pragma unroll
    for (uint t = 0; t < 4; ++t) {
        uint4 sum = bitdot_xor<32>(sums[t], lane);
        if (lane == 0 && row + t < shape[0]) dst[row + t] = sum;
    }
}

// Read four consecutive words per lane. All lanes share each weight.
kernel void bitdot_vector(device const uint4* src [[buffer(0)]],
                          device uint4* dst [[buffer(1)]],
                          constant uint* shape [[buffer(2)]],
                          constant uint4* weights [[buffer(3)]],
                          uint row [[thread_position_in_grid]]) {
    if (row >= shape[0]) return;
    uint4 a = uint4(0u), b = uint4(0u), c = uint4(0u), d = uint4(0u);
    for (uint j = 0; j < 8; ++j) {
        uint4 words = src[8u * row + j];
        #pragma unroll
        for (uint bit = 0; bit < 32; ++bit) {
            uint4 mask = uint4(0u) - ((words >> bit) & uint4(1u));
            uint i = 128u * j + bit;
            a ^= weights[i] & uint4(mask.x);
            b ^= weights[i + 32u] & uint4(mask.y);
            c ^= weights[i + 64u] & uint4(mask.z);
            d ^= weights[i + 96u] & uint4(mask.w);
        }
    }
    dst[row] = a ^ b ^ c ^ d;
}

// The CPU has transposed the 32-by-32 matrix of uint4 weights. Every
// weight read for a fixed bit now visits adjacent addresses across lanes.
kernel void bitdot_transpose(device const uint* src [[buffer(0)]],
                             device uint4* dst [[buffer(1)]],
                             device const uint4* weights [[buffer(3)]],
                             uint3 gid [[threadgroup_position_in_grid]],
                             uint lane [[thread_index_in_simdgroup]]) {
    uint word = src[32u * gid.x + lane];
    uint4 sum = uint4(0u);
    #pragma unroll
    for (uint bit = 0; bit < 32; ++bit) {
        uint mask = 0u - ((word >> bit) & 1u);
        sum ^= weights[32u * bit + lane] & uint4(mask);
    }
    sum = bitdot_xor<32>(sum, lane);
    if (lane == 0) dst[gid.x] = sum;
}

// Each lane owns one bit of each output limb. The transposed mask at
// [word, lane] selects all 32 input bits contributing to those four bits.
// Parity commutes with XOR, so each output bit needs just one popcount.
kernel void bitdot_parity(device const uint* src [[buffer(0)]],
                          device uint4* dst [[buffer(1)]],
                          device const uint4* weights [[buffer(3)]],
                          uint3 gid [[threadgroup_position_in_grid]],
                          uint lane [[thread_index_in_simdgroup]]) {
    uint4 acc = uint4(0u);
    #pragma unroll
    for (uint j = 0; j < 32; ++j) {
        uint word = src[32u * gid.x + j];
        acc ^= weights[32u * j + lane] & uint4(word);
    }
    uint4 sum = (popcount(acc) & uint4(1u)) << lane;
    sum = bitdot_xor<32>(sum, lane);
    if (lane == 0) dst[gid.x] = sum;
}
