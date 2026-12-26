// Inputs are rows of independent chains. Each thread carries its product
// through the next row, so adjacent threads read adjacent factors.
#define PRODUCT_KERNEL(NAME, TYPE, MULTIPLY)                                  \
kernel void NAME(device const TYPE* src [[buffer(0)]],                        \
                 device TYPE* dst [[buffer(1)]],                              \
                 constant uint2& shape [[buffer(2)]],                         \
                 uint i [[thread_position_in_grid]]) {                        \
    TYPE product = src[i];                                                    \
    for (uint row = 1; row < shape.y; ++row) {                                \
        product = MULTIPLY(product, src[row * shape.x + i]);                  \
    }                                                                         \
    dst[i] = product;                                                         \
}

PRODUCT_KERNEL(base_ref32, uint2, ref32)
PRODUCT_KERNEL(base_ref64, uint2, ref64)
PRODUCT_KERNEL(base_kara, uint2, kara)
PRODUCT_KERNEL(extension_ref32, uint4, ext32)
PRODUCT_KERNEL(extension_ref64, uint4, ext64)
PRODUCT_KERNEL(extension_kara, uint4, ext_kara)
#undef PRODUCT_KERNEL
