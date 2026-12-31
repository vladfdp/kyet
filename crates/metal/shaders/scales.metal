// Fan outputs consume a column together. The address space of the column
// pointer is selected by the kernel wrapper. All indexing uses public sizes.
template<uint Step, uint Fan, typename Columns>
inline void scale_scan(device const uint4* src, device uint4* dst,
                       Columns columns, uint2 shape, uint i, uint stride) {
    uint count = shape.x;
    uint bits = shape.y;  // 32, divisible by every compiled Step
    uint4 a = src[i];
    uint4 b = (Fan >= 2 && i + stride < count) ? src[i + stride] : uint4(0u);
    uint4 c = (Fan == 4 && i + 2u * stride < count) ? src[i + 2u * stride] : uint4(0u);
    uint4 d = (Fan == 4 && i + 3u * stride < count) ? src[i + 3u * stride] : uint4(0u);
    uint4 sa = uint4(0u), sb = uint4(0u), sc = uint4(0u), sd = uint4(0u);

    for (uint limb = 0u; limb < 4u; ++limb) {
        uint4 words = uint4(a.x, b.x, c.x, d.x);
        for (uint bit = 0u; bit < bits; bit += Step) {
            #pragma unroll
            for (uint j = 0u; j < Step; ++j) {
                uint4 column = columns[32u * limb + bit + j];
                uint4 mask = uint4(0u) - ((words >> (bit + j)) & 1u);
                sa ^= column & mask.x;
                if (Fan >= 2) sb ^= column & mask.y;
                if (Fan == 4) {
                    sc ^= column & mask.z;
                    sd ^= column & mask.w;
                }
            }
        }
        // Rotate to expose the next limb without an indexed array of registers.
        a = a.yzwx;
        b = b.yzwx;
        c = c.yzwx;
        d = d.yzwx;
    }
    dst[i] = sa;
    if (Fan >= 2 && i + stride < count) dst[i + stride] = sb;
    if (Fan == 4 && i + 2u * stride < count) dst[i + 2u * stride] = sc;
    if (Fan == 4 && i + 3u * stride < count) dst[i + 3u * stride] = sd;
}

#define SCALE_KERNEL(NAME, SPACE, STEP, FAN) \
kernel void NAME(device const uint4* src [[buffer(0)]], \
                 device uint4* dst [[buffer(1)]], \
                 constant uint2& shape [[buffer(2)]], \
                 SPACE const uint4* columns [[buffer(3)]], \
                 uint i [[thread_position_in_grid]], \
                 uint stride [[threads_per_grid]]) { \
    scale_scan<STEP, FAN>(src, dst, columns, shape, i, stride); \
}

SCALE_KERNEL(scale_device_1_1, device, 1, 1)
SCALE_KERNEL(scale_device_1_2, device, 1, 2)
SCALE_KERNEL(scale_device_1_4, device, 1, 4)
SCALE_KERNEL(scale_device_4_1, device, 4, 1)
SCALE_KERNEL(scale_device_4_2, device, 4, 2)
SCALE_KERNEL(scale_device_4_4, device, 4, 4)
SCALE_KERNEL(scale_device_8_1, device, 8, 1)
SCALE_KERNEL(scale_device_8_2, device, 8, 2)
SCALE_KERNEL(scale_device_8_4, device, 8, 4)
SCALE_KERNEL(scale_constant_1_1, constant, 1, 1)
SCALE_KERNEL(scale_constant_1_2, constant, 1, 2)
SCALE_KERNEL(scale_constant_1_4, constant, 1, 4)
SCALE_KERNEL(scale_constant_4_1, constant, 4, 1)
SCALE_KERNEL(scale_constant_4_2, constant, 4, 2)
SCALE_KERNEL(scale_constant_4_4, constant, 4, 4)
SCALE_KERNEL(scale_constant_8_1, constant, 8, 1)
SCALE_KERNEL(scale_constant_8_2, constant, 8, 2)
SCALE_KERNEL(scale_constant_8_4, constant, 8, 4)
#undef SCALE_KERNEL
