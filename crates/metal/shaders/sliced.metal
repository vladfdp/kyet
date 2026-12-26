// Exchange the selected row-index bit with the same column-index bit.
// Each lane retains the columns whose bit already agrees with its lane.
// A shuffle fetches the complementary columns from the paired lane.
inline uint sliced_swap(uint word, uint lane, uint step, uint upper) {
    uint peer = simd_shuffle(word, ushort(lane ^ step));
    uint keep = (lane & step) ? upper : ~upper;
    uint shifted = (lane & step) ? (peer >> step) : (peer << step);
    return (word & keep) | (shifted & ~keep);
}

// One group per 32 tables and 1024 consecutive positions. Eight SIMD
// groups share the low dot products. The final row is in table order.
kernel void sliced_dot(device const uint* src [[buffer(0)]],
                       device uint4* dst [[buffer(1)]],
                       constant uint4* weights [[buffer(3)]],
                       uint3 group_id [[threadgroup_position_in_grid]],
                       uint subgroup [[simdgroup_index_in_threadgroup]],
                       uint lane [[thread_index_in_simdgroup]]) {
    threadgroup uint4 partial[256];
    uint4 sum = uint4(0u);
    for (uint tile = subgroup; tile < 32; tile += 8) {
        uint base = 32u * tile;
        uint word = src[1024u * group_id.x + base + lane];
        // Transpose 32 evaluation positions by 32 tables in registers.
        word = sliced_swap(word, lane,  1u, 0xaaaaaaaau);
        word = sliced_swap(word, lane,  2u, 0xccccccccu);
        word = sliced_swap(word, lane,  4u, 0xf0f0f0f0u);
        word = sliced_swap(word, lane,  8u, 0xff00ff00u);
        word = sliced_swap(word, lane, 16u, 0xffff0000u);
        // Each lane now contributes to a distinct table. All 32 lanes
        // access the same weight, independent of the input bits.
        #pragma unroll
        for (uint bit = 0; bit < 32; ++bit) {
            uint mask = 0u - ((word >> bit) & 1u);
            sum ^= weights[base + bit] & uint4(mask);
        }
    }
    partial[32u * subgroup + lane] = sum;
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (subgroup == 0) {
        #pragma unroll
        for (uint peer = 1; peer < 8; ++peer) {
            sum ^= partial[32u * peer + lane];
        }
        dst[group_id.x * 32u + lane] = sum;
    }
}
