// One complete SIMD group per contiguous row of 2^k base evaluations.
// A lane accumulates two unreduced polynomial products per base element.
// Reduction modulo the Binary64 modulus commutes with XOR, so each lane
// reduces once per coordinate before exchanging four limbs with its peers.
kernel void factor_dot(device const uint2* src [[buffer(0)]],
                       device uint4* dst [[buffer(1)]],
                       constant uint2* shape [[buffer(2)]],
                       device const uint4* weights [[buffer(3)]],
                       uint3 group_id [[threadgroup_position_in_grid]],
                       uint lane [[thread_index_in_simdgroup]]) {
    uint row = group_id.x;
    uint count = shape[0].x;
    uint width = shape[0].y;
    uint4 a = uint4(0u);
    uint4 b = uint4(0u);
    for (uint j = lane; j < count; j += width) {
        uint2 value = src[row * count + j];
        uint4 weight = weights[j];
        a ^= raw_kara(value, weight.xy);
        b ^= raw_kara(value, weight.zw);
    }
    // Even when count < width, every lane reaches every shuffle.
    uint4 sum = uint4(reduce64(a), reduce64(b));
    for (uint distance = width >> 1; distance; distance >>= 1) {
        ushort peer = ushort(lane ^ distance);
        sum ^= uint4(simd_shuffle(sum.x, peer), simd_shuffle(sum.y, peer),
                     simd_shuffle(sum.z, peer), simd_shuffle(sum.w, peer));
    }
    if (lane == 0) dst[row] = sum;
}
