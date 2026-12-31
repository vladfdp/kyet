// One full group per dense extension table, one thread per input. The host
// checks that the width is a power of two in 2..512 within pipeline limits,
// and supplies log2(width) challenges in increasing coordinate order.
kernel void tail(device const uint4* src [[buffer(0)]],
                 device uint4* dst [[buffer(1)]],
                 constant uint4* p [[buffer(2)]],
                 uint lane [[thread_index_in_threadgroup]],
                 uint3 group [[threadgroup_position_in_grid]],
                 uint3 size [[threads_per_threadgroup]]) {
    threadgroup uint4 slots[512];
    slots[lane] = src[group.x * size.x + lane];

    // Every lane reaches each barrier. Within a pass each active lane owns
    // both positions of its pair. The next pass reads only the left results.
    uint round_index = 0;
    for (uint stride = 1u; stride < size.x; stride *= 2u) {
        threadgroup_barrier(mem_flags::mem_threadgroup);
        uint left = 2u * lane * stride;
        if (left < size.x) {
            uint4 a = slots[left];
            uint4 b = slots[left + stride];
            slots[left] = a ^ ext_kara(a ^ b, p[round_index]);
        }
        ++round_index;
    }
    // The final writer and reader of slot zero are both lane zero.
    if (lane == 0u) {
        dst[group.x] = slots[0];
    }
}
