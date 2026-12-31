// Exactly 32 lanes own one 1,024-bit row. Each lane loads one word and
// XORs the same 32 weights on every invocation, masked by its input bits.
// The 16 KiB constant table is indexed only by public lane and bit numbers.
kernel void packed_dot(device const uint* src [[buffer(0)]],
                       device uint4* dst [[buffer(1)]],
                       constant uint4* weights [[buffer(3)]],
                       uint3 group_id [[threadgroup_position_in_grid]],
                       uint lane [[thread_index_in_simdgroup]]) {
    uint word = src[group_id.x * 32u + lane];
    uint4 sum = uint4(0u);
    #pragma unroll
    for (uint bit = 0; bit < 32; ++bit) {
        uint mask = 0u - ((word >> bit) & 1u);
        sum ^= weights[32u * lane + bit] & uint4(mask);
    }
    #pragma unroll
    for (uint distance = 16; distance; distance >>= 1) {
        ushort peer = ushort(lane ^ distance);
        sum ^= uint4(simd_shuffle(sum.x, peer), simd_shuffle(sum.y, peer),
                     simd_shuffle(sum.z, peer), simd_shuffle(sum.w, peer));
    }
    if (lane == 0) dst[group_id.x] = sum;
}
