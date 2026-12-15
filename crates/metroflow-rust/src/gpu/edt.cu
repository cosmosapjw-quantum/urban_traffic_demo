// Opt-in CUDA squared Euclidean distance transform (Q12), bit-identical to
// `fabric_eval::exact_edt_sq_2d_reference`: the same two Meijster-Roerdink-Hesselink phases in
// integer arithmetic. Phase 1 runs one thread per column on the row-major raster (coalesced
// reads and writes); a tiled transpose makes columns of the distance field contiguous for
// Phase 2, which runs one thread per row with its lower-envelope stacks laid out row-index
// fastest, so neighbouring threads touch neighbouring addresses. A final transpose restores the
// row-major output. Separators use int64: for w, h <= 2^20 every numerator is bounded by
// 5,497,556,041,729 (MathHarness interval certificate, Q12), far inside int64.
#include <cuda_runtime.h>
#include <stdint.h>

#define TILE 32

__global__ void cols_kernel(const uint8_t* obs, uint32_t* g, int w, int h, uint32_t inf_d) {
    int x = blockIdx.x * blockDim.x + threadIdx.x;
    if (x >= w) return;
    uint32_t prev = inf_d;
    for (int y = 0; y < h; ++y) {
        size_t i = (size_t)y * w + x;
        uint32_t v = obs[i] ? 0u : (y > 0 ? min(prev + 1u, inf_d) : inf_d);
        g[i] = v;
        prev = v;
    }
    for (int y = h - 2; y >= 0; --y) {
        size_t i = (size_t)y * w + x;
        uint32_t cand = g[i + w] + 1u;
        if (cand < g[i]) g[i] = cand;
    }
}

// out[c * rows + r] = in[r * cols + c]
__global__ void transpose_kernel(const uint32_t* in, uint32_t* out, int rows, int cols) {
    __shared__ uint32_t tile[TILE][TILE + 1];
    int c = blockIdx.x * TILE + threadIdx.x;
    int r = blockIdx.y * TILE + threadIdx.y;
    for (int k = 0; k < TILE; k += blockDim.y) {
        if (c < cols && r + k < rows) tile[threadIdx.y + k][threadIdx.x] = in[(size_t)(r + k) * cols + c];
    }
    __syncthreads();
    c = blockIdx.y * TILE + threadIdx.x;
    r = blockIdx.x * TILE + threadIdx.y;
    for (int k = 0; k < TILE; k += blockDim.y) {
        if (c < rows && r + k < cols) out[(size_t)(r + k) * rows + c] = tile[threadIdx.x][threadIdx.y + k];
    }
}

__device__ __forceinline__ int64_t floor_div(int64_t num, int64_t den) {  // den > 0
    int64_t q = num / den;
    return q - ((num % den != 0) && (num < 0));
}

// gT[u * h + y] is the column distance at (u, y); outT[x * h + y] receives the squared distance.
__global__ void rows_kernel(const uint32_t* gT, uint32_t* outT, uint32_t* s, int64_t* t,
                            int w, int h, int y0, int nrows, uint32_t inf_d) {
    int k = blockIdx.x * blockDim.x + threadIdx.x;
    if (k >= nrows) return;
    int y = y0 + k;
    const size_t st = (size_t)nrows;  // stack slot q of row k lives at q * nrows + k
    long long q = -1;
    for (int u = 0; u < w; ++u) {
        uint32_t gu = gT[(size_t)u * h + y];
        if (gu >= inf_d) continue;
        int64_t du = gu;
        while (q >= 0) {
            int v = (int)s[q * st + k];
            int64_t dv = gT[(size_t)v * h + y];
            int64_t sep = floor_div(((int64_t)u * u + du * du) - ((int64_t)v * v + dv * dv), 2 * (int64_t)(u - v));
            if (sep < t[q * st + k]) q -= 1; else break;
        }
        if (q < 0) {
            q = 0;
            s[k] = (uint32_t)u;
            t[k] = 0;
        } else {
            int v = (int)s[q * st + k];
            int64_t dv = gT[(size_t)v * h + y];
            int64_t w_start = floor_div(((int64_t)u * u + du * du) - ((int64_t)v * v + dv * dv), 2 * (int64_t)(u - v)) + 1;
            if (w_start < (int64_t)w) {
                q += 1;
                s[q * st + k] = (uint32_t)u;
                t[q * st + k] = w_start > 0 ? w_start : 0;
            }
        }
    }
    if (q < 0) {
        for (int x = 0; x < w; ++x) outT[(size_t)x * h + y] = 0xFFFFFFFFu;
        return;
    }
    for (int x = w - 1; x >= 0; --x) {
        while (q > 0 && (int64_t)x < t[q * st + k]) q -= 1;
        int u = (int)s[q * st + k];
        uint64_t dx = (uint64_t)(x > u ? x - u : u - x);
        uint64_t dy = gT[(size_t)u * h + y];
        uint64_t d = dx * dx + dy * dy;
        outT[(size_t)x * h + y] = d > 0xFFFFFFFFull ? 0xFFFFFFFFu : (uint32_t)d;
    }
}

// Returns 0 on success, else -1 for an unsupported size or a CUDA error code.
// `obs` holds w*h bytes (0 or 1), row-major; `out` receives w*h squared distances.
extern "C" int mf_edt_sq_2d_cuda(int w, int h, const uint8_t* obs, uint32_t* out) {
    if (w <= 0 || h <= 0 || w > (1 << 20) || h > (1 << 20)) return -1;
    const size_t n = (size_t)w * h;
    const uint32_t inf_d = (uint32_t)(w + h);
    const int rows_per_pass = h < 4096 ? h : 4096;
    uint8_t* d_obs = nullptr;
    uint32_t *d_g = nullptr, *d_gT = nullptr, *d_s = nullptr;
    int64_t* d_t = nullptr;
    cudaError_t e = cudaMalloc(&d_obs, n);
    if (!e) e = cudaMalloc(&d_g, n * sizeof(uint32_t));
    if (!e) e = cudaMalloc(&d_gT, n * sizeof(uint32_t));
    if (!e) e = cudaMalloc(&d_s, (size_t)rows_per_pass * w * sizeof(uint32_t));
    if (!e) e = cudaMalloc(&d_t, (size_t)rows_per_pass * w * sizeof(int64_t));
    if (!e) e = cudaMemcpy(d_obs, obs, n, cudaMemcpyHostToDevice);
    if (!e) {
        cols_kernel<<<(w + 255) / 256, 256>>>(d_obs, d_g, w, h, inf_d);
        dim3 blk(TILE, 8), grd((w + TILE - 1) / TILE, (h + TILE - 1) / TILE);
        transpose_kernel<<<grd, blk>>>(d_g, d_gT, h, w);  // gT[u*h + y] = g[y*w + u]
        e = cudaGetLastError();
    }
    for (int y0 = 0; !e && y0 < h; y0 += rows_per_pass) {
        int nr = (h - y0) < rows_per_pass ? (h - y0) : rows_per_pass;
        rows_kernel<<<(nr + 127) / 128, 128>>>(d_gT, d_g, d_s, d_t, w, h, y0, nr, inf_d);  // d_g holds outT now
        e = cudaGetLastError();
    }
    if (!e) {
        dim3 blk(TILE, 8), grd((h + TILE - 1) / TILE, (w + TILE - 1) / TILE);
        transpose_kernel<<<grd, blk>>>(d_g, d_gT, w, h);  // out[y*w + x] = outT[x*h + y]
        e = cudaGetLastError();
    }
    if (!e) e = cudaMemcpy(out, d_gT, n * sizeof(uint32_t), cudaMemcpyDeviceToHost);
    cudaFree(d_obs);
    cudaFree(d_g);
    cudaFree(d_gT);
    cudaFree(d_s);
    cudaFree(d_t);
    return e == cudaSuccess ? 0 : (int)e;
}
