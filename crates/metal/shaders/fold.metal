// p[1] holds the output count, outputs per thread and dependent repetitions.
// Padding keeps every source lane active through every shuffle. Even with
// multiple outputs, adjacent threads read consecutive pairs on each iteration.
#define FOLD_KERNEL(NAME, MAP, EXPR) \
kernel void NAME(device const uint4* src [[buffer(0)]],device uint4* dst [[buffer(1)]], \
                 constant uint4* p [[buffer(2)]], MAP \
                 uint i [[thread_position_in_grid]], uint lane [[thread_index_in_simdgroup]], \
                 uint grid [[threads_per_grid]]) { \
    for (uint j=0; j<max(1u,p[1].y); ++j) { \
        uint offset = i + j * grid; \
        bool active = offset < p[1].x; \
        uint4 ab = active ? src[offset] : uint4(0u); \
        for (uint k=0; k<p[1].z; ++k) { ab = EXPR; } \
        if (active) dst[offset] = ab; \
    } \
}

#define WITH_MAP device const uint4* map [[buffer(3)]],
FOLD_KERNEL(fold_ref32, , mixed32(ab,p[0]))
FOLD_KERNEL(fold_ref64, , mixed64(ab,p[0]))
FOLD_KERNEL(fold_kara, , mixed_kara(ab,p[0]))
FOLD_KERNEL(fold_win1, WITH_MAP, mixed_window<1>(ab,map))
FOLD_KERNEL(fold_win2, WITH_MAP, mixed_window<2>(ab,map))
FOLD_KERNEL(fold_win4, WITH_MAP, mixed_window<4>(ab,map))
FOLD_KERNEL(fold_win8, WITH_MAP, mixed_window<8>(ab,map))
FOLD_KERNEL(fold_win16, WITH_MAP, mixed_window<16>(ab,map))
FOLD_KERNEL(fold_scan, WITH_MAP, mixed_scan(ab,map))
FOLD_KERNEL(fold_shuffle, WITH_MAP, mixed_shuffle(ab,map,lane))
#undef FOLD_KERNEL
#undef WITH_MAP

kernel void reduce_probe(device const uint4* src [[buffer(0)]],device uint4* dst [[buffer(1)]],
                         uint i [[thread_position_in_grid]]) {
    dst[i] = uint4(reduce64(src[i]),0u,0u);
}
