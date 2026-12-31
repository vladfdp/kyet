// One exact grid of N/2 butterflies at distance 2^i. Insert a zero
// at bit i of the thread index to enumerate left endpoints. Each pair
// owns both writes. Tracked, ordered encoders separate consecutive stages.
kernel void additive_stage(device uint2* values [[buffer(0)]],
                           device const uint2* factors [[buffer(1)]],
                           constant uint2& stage [[buffer(2)]],
                           uint thread_id [[thread_position_in_grid]]) {
    uint block = thread_id >> stage.x;
    uint left = thread_id + (block << stage.x);
    uint right = left + (1u << stage.x);
    uint2 a = values[left];
    uint2 b = values[right];
    // The first coset starts at zero. This branch uses only public indices.
    if (block != 0u) {
        a ^= kara(b, factors[stage.y + block]);
    }
    values[left] = a;
    values[right] = a ^ b;
}
