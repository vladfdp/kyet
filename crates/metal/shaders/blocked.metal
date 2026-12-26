// One complete 32-lane SIMD group owns Rows adjacent 1,024-bit rows.
// Each lane reads its 32 transposed uint4 masks once for the whole block.
// Input addresses, weight addresses and tail handling depend only on geometry.
template<uint Rows>
inline void bitdot_block(device const uint* src, device uint4* dst,
                         device const uint4* weights, uint count,
                         uint group, uint lane) {
    uint first = group * Rows;
    if (first >= count) return;  // Uniform across the whole SIMD group.

    uint base[Rows];
    uint4 acc[Rows];
    #pragma unroll
    for (uint t = 0; t < Rows; ++t) {
        base[t] = 32u * min(first + t, count - 1u);
        acc[t] = uint4(0u);
    }

    // Keep the row loop in registers and limit the live weight loads.
    #pragma unroll 4
    for (uint j = 0; j < 32; ++j) {
        uint4 mask = weights[32u * j + lane];
        #pragma unroll
        for (uint t = 0; t < Rows; ++t) {
            uint word = src[base[t] + j];
            acc[t] ^= mask & uint4(word);
        }
    }

    // Parity distributes over XOR. Each lane supplies one distinct bit
    // of every limb. Even padded rows reach every shuffle before discarding.
    #pragma unroll
    for (uint t = 0; t < Rows; ++t) {
        uint4 bits = (popcount(acc[t]) & uint4(1u)) << lane;
        uint4 sum = bitdot_xor<32>(bits, lane);
        if (lane == 0u && first + t < count) dst[first + t] = sum;
    }
}

#define BITDOT_BLOCK(NAME, ROWS) \
kernel void NAME(device const uint* src [[buffer(0)]], \
                 device uint4* dst [[buffer(1)]], \
                 constant uint* shape [[buffer(2)]], \
                 device const uint4* weights [[buffer(3)]], \
                 uint3 gid [[threadgroup_position_in_grid]], \
                 uint lane [[thread_index_in_simdgroup]]) { \
    bitdot_block<ROWS>(src, dst, weights, shape[0], gid.x, lane); \
}

BITDOT_BLOCK(bitdot_block2, 2)
BITDOT_BLOCK(bitdot_block4, 4)
BITDOT_BLOCK(bitdot_block8, 8)
#undef BITDOT_BLOCK

// Two neighboring lanes own the even and odd words of each row. Reuse
// their low weights across Rows independent dots before exchanging sums.
template<uint Rows>
inline void bitdot_panels(device const uint* src, device uint4* dst, uint count,
                          constant uint4* weights, uint group, uint lane) {
    uint first = group * (16u * Rows) + lane / 2u;
    uint4 sums[Rows];
    #pragma unroll
    for (uint r = 0; r < Rows; ++r) sums[r] = uint4(0u);
    for (uint j = lane & 1u; j < 32u; j += 2u) {
        uint words[Rows];
        #pragma unroll
        for (uint r = 0; r < Rows; ++r) {
            uint row = min(first + 16u * r, count - 1u);
            words[r] = src[row * 32u + j];
        }
        #pragma unroll
        for (uint bit = 0; bit < 32u; ++bit) {
            uint4 weight = weights[j * 32u + bit];
            #pragma unroll
            for (uint r = 0; r < Rows; ++r) {
                uint mask = 0u - ((words[r] >> bit) & 1u);
                sums[r] ^= weight & uint4(mask);
            }
        }
    }
    #pragma unroll
    for (uint r = 0; r < Rows; ++r) {
        uint row = first + 16u * r;
        uint4 sum = bitdot_xor<2>(sums[r], lane);
        if ((lane & 1u) == 0 && row < count) dst[row] = sum;
    }
}

#define BITDOT_PANEL(NAME, ROWS) \
kernel void NAME(device const uint* src [[buffer(0)]], device uint4* dst [[buffer(1)]], \
                 constant uint* shape [[buffer(2)]], constant uint4* weights [[buffer(3)]], \
                 uint3 gid [[threadgroup_position_in_grid]], uint lane [[thread_index_in_simdgroup]]) { \
    bitdot_panels<ROWS>(src, dst, shape[0], weights, gid.x, lane); \
}

BITDOT_PANEL(bitdot_panel2, 2)
BITDOT_PANEL(bitdot_panel4, 4)
#undef BITDOT_PANEL
