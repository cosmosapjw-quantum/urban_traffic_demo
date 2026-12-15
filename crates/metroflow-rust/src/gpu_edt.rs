//! Opt-in CUDA backend for the exact squared Euclidean distance transform (Q12).
//!
//! Compiled only with the cargo feature `gpu-cuda` (kernel in `src/gpu/edt.cu`, built by
//! `build.rs` with nvcc) and used only when `METROFLOW_EDT_BACKEND=cuda`. The CPU path stays the
//! default. A request for CUDA that cannot be met fails closed instead of falling back.

#[cfg(feature = "gpu-cuda")]
extern "C" {
    fn mf_edt_sq_2d_cuda(w: i32, h: i32, obs: *const u8, out: *mut u32) -> i32;
}

/// `true` when METROFLOW_EDT_BACKEND asks for CUDA; unset, empty or `cpu` selects the CPU.
pub fn edt_backend_is_cuda() -> Result<bool, String> {
    match std::env::var("METROFLOW_EDT_BACKEND").as_deref() {
        Err(_) | Ok("") | Ok("cpu") => Ok(false),
        Ok("cuda") if cfg!(feature = "gpu-cuda") => Ok(true),
        Ok("cuda") => Err("METROFLOW_EDT_BACKEND=cuda needs a build with --features gpu-cuda".into()),
        Ok(other) => Err(format!("unknown METROFLOW_EDT_BACKEND {other:?}; use cpu or cuda")),
    }
}

/// Exact squared EDT on the GPU, bit-identical to `fabric_eval::exact_edt_sq_2d_reference`.
#[cfg(feature = "gpu-cuda")]
pub fn exact_edt_sq_2d_cuda(w: usize, h: usize, obs: &[bool]) -> Result<Vec<u32>, String> {
    assert_eq!(obs.len(), w * h);
    if w == 0 || h == 0 {
        return Ok(Vec::new());
    }
    if w > crate::fabric_eval::EDT_I64_MAX_SIDE || h > crate::fabric_eval::EDT_I64_MAX_SIDE {
        return Err(format!("CUDA EDT supports sides up to {}", crate::fabric_eval::EDT_I64_MAX_SIDE));
    }
    let mut out = vec![0u32; w * h];
    // SAFETY: `bool` is one byte holding 0 or 1, so `obs` is a valid buffer of w*h bytes; `out`
    // holds w*h u32 and the kernel writes exactly w*h values; both outlive the call.
    let rc = unsafe { mf_edt_sq_2d_cuda(w as i32, h as i32, obs.as_ptr().cast::<u8>(), out.as_mut_ptr()) };
    if rc == 0 {
        Ok(out)
    } else {
        Err(format!("CUDA EDT failed (code {rc})"))
    }
}

#[cfg(all(test, feature = "gpu-cuda"))]
mod tests {
    use super::exact_edt_sq_2d_cuda;
    use crate::fabric_eval::{exact_edt_sq_2d, exact_edt_sq_2d_reference};

    fn grid(w: usize, h: usize, per_million: u64, mut s: u64) -> Vec<bool> {
        (0..w * h)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                s % 1_000_000 < per_million
            })
            .collect()
    }

    #[test]
    fn cuda_edt_matches_reference_bit_for_bit() {
        let shapes = [(1, 1), (1, 300), (300, 1), (31, 33), (257, 129), (1000, 777), (4100, 37)];
        for (k, &(w, h)) in shapes.iter().enumerate() {
            for (j, d) in [0u64, 500, 20_000, 300_000, 1_000_000].into_iter().enumerate() {
                let obs = grid(w, h, d, 0xA5A5_5A5A ^ ((k * 7 + j) as u64 + 1));
                assert_eq!(exact_edt_sq_2d_cuda(w, h, &obs).unwrap(), exact_edt_sq_2d_reference(w, h, &obs), "{w}x{h} d={d}");
            }
        }
    }

    #[test]
    fn cuda_edt_matches_cpu_on_a_full_size_street_raster() {
        // 6,000 x 6,000 cells (12 km at 2 m) with street lines, as in `fabric_city`.
        let (w, h) = (6000, 6000);
        let mut obs = vec![false; w * h];
        let mut s = 99u64;
        for _ in 0..400 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let (r, c) = ((s % h as u64) as usize, ((s >> 20) % w as u64) as usize);
            for x in 0..w {
                obs[r * w + x] = true;
            }
            for y in 0..h {
                obs[y * w + c] = true;
            }
        }
        assert_eq!(exact_edt_sq_2d_cuda(w, h, &obs).unwrap(), exact_edt_sq_2d(w, h, &obs));
    }
}
