// An exact grid covers the flattened batch of adjacent pairs.
kernel void fold_ref32(device const uint4* src [[buffer(0)]],device uint4* dst [[buffer(1)]],
                       constant uint4* p [[buffer(2)]],uint i [[thread_position_in_grid]]) {
    dst[i] = mixed32(src[i],p[0]);
}

kernel void fold_ref64(device const uint4* src [[buffer(0)]],device uint4* dst [[buffer(1)]],
                       constant uint4* p [[buffer(2)]],uint i [[thread_position_in_grid]]) {
    dst[i] = mixed64(src[i],p[0]);
}

kernel void reduce_probe(device const uint4* src [[buffer(0)]],device uint4* dst [[buffer(1)]],
                         uint i [[thread_position_in_grid]]) {
    dst[i] = uint4(reduce64(src[i]),0u,0u);
}
