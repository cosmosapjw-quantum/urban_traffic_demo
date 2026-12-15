//! Independent bounded MFWHOLE4 access census, port of the R7 Python reader.
//! Not a replacement for the full engine checkpoint validator.
use rayon::prelude::*;
use serde_json::{json, Value};
use std::{
    fs::File,
    io::{self, BufReader, Read},
    path::Path,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn bad(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}
fn need(b: bool, s: &str) -> io::Result<()> {
    if b {
        Ok(())
    } else {
        Err(bad(s))
    }
}
struct Reader {
    f: BufReader<File>,
    pos: u64,
    size: u64,
}
impl Reader {
    fn new(p: &Path) -> Result<Self> {
        let f = File::open(p)?;
        let size = f.metadata()?.len();
        Ok(Self {
            f: BufReader::with_capacity(1024 * 1024, f),
            pos: 0,
            size,
        })
    }
    fn end(&self, n: u64) -> io::Result<u64> {
        let p = self
            .pos
            .checked_add(n)
            .ok_or_else(|| bad("offset overflow"))?;
        need(p <= self.size, "truncated wire")?;
        Ok(p)
    }
    fn read(&mut self, b: &mut [u8]) -> io::Result<()> {
        let end = self.end(b.len() as u64)?;
        self.f.read_exact(b)?;
        self.pos = end;
        Ok(())
    }
    fn u(&mut self) -> io::Result<u64> {
        let mut b = [0; 8];
        self.read(&mut b)?;
        Ok(u64::from_le_bytes(b))
    }
    fn count(&mut self) -> io::Result<u64> {
        let n = self.u()?;
        need(n <= self.size / 8, "bounded count")?;
        Ok(n)
    }
    fn skip(&mut self, n: u64) -> io::Result<()> {
        let p = self.end(n)?;
        self.f
            .seek_relative(i64::try_from(n).map_err(|_| bad("seek range"))?)?;
        self.pos = p;
        Ok(())
    }
    fn skip_rows(&mut self, n: u64, w: u64) -> io::Result<()> {
        self.skip(n.checked_mul(w).ok_or_else(|| bad("row bytes"))?)
    }
    fn text(&mut self) -> Result<String> {
        let n = self.count()?;
        need(n <= 65536, "identity length")?;
        let mut b = vec![0; n as usize];
        self.read(&mut b)?;
        Ok(String::from_utf8(b)?)
    }
    fn queue(&mut self, rows: &mut u64, packets: &mut u64) -> io::Result<()> {
        let (mut prev, mut codes) = (0, 0);
        for _ in 0..self.count()? {
            self.skip(8)?;
            let n = self.count()?;
            let k = self.u()?;
            need(n > 0 && k <= 7, "packet kind")?;
            *rows = rows.checked_add(n).ok_or_else(|| bad("road rows"))?;
            *packets = packets.checked_add(1).ok_or_else(|| bad("packets"))?;
            if k == 1 {
                self.skip_rows(n, 48)?;
                continue;
            }
            self.skip(16)?;
            if k == 0 {
                self.skip_rows(n, 24)?;
                continue;
            }
            if k & 1 != 0 {
                need(prev == n, "previous keys")?
            } else {
                self.skip_rows(n, 8)?
            }
            prev = n;
            if k < 4 {
                self.skip_rows(n, 16)?;
                continue;
            }
            let v = self.count()?;
            need((1..=256).contains(&v), "dict count")?;
            self.skip_rows(v, 16)?;
            if k & 2 != 0 {
                need(codes == n, "previous codes")?
            } else {
                self.skip(n)?
            }
            codes = n;
        }
        Ok(())
    }
}
type Counts = [u64; 11];
fn block(b: &[u8]) -> io::Result<Counts> {
    need(
        !b.is_empty() && b.len() % 32 == 0 && b.len() <= 256 * 32,
        "stage block shape",
    )?;
    let m = b.len() / 32;
    let mut words = [[0u64; 256]; 3];
    for (i, r) in b.chunks_exact(32).enumerate() {
        need(
            u64::from_le_bytes(r[..8].try_into().unwrap()) <= u32::MAX as u64,
            "leg domain",
        )?;
        for j in 0..3 {
            words[j][i] = u64::from_le_bytes(r[8 * (j + 1)..8 * (j + 2)].try_into().unwrap());
        }
    }
    let mut c = [0usize; 3];
    for j in 0..3 {
        let x = &mut words[j][..m];
        x.sort_unstable();
        c[j] = 1 + x.windows(2).filter(|z| z[0] != z[1]).count();
    }
    let cap = m.max(4).next_power_of_two();
    let cost = 4 * m + c.iter().map(|k| (8 * m).min(m + 8 * k)).sum::<usize>() + 128;
    let cost2 = 20 * m + (8 * m).min(m + 8 * c[2]) + 128;
    Ok([
        1,
        m as u64,
        c[0] as u64,
        c[1] as u64,
        c[2] as u64,
        u64::from(c[0] == 1),
        u64::from(c[1] == 1),
        u64::from(c[2] == 1),
        u64::from(cost < 28 * cap),
        (28 * cap).saturating_sub(cost) as u64,
        (28 * cap).saturating_sub(cost2) as u64,
    ])
}
pub fn run(path: &str, workers: usize) -> Result<Value> {
    need([1, 4].contains(&workers), "workers")?;
    let mut f = Reader::new(Path::new(path))?;
    let mut magic = [0; 8];
    f.read(&mut magic)?;
    need(&magic == b"MFWHOLE4", "magic")?;
    let identity = f.text()?;
    let _road = f.text()?;
    let t = f.u()?;
    let (mut rows, mut packets) = (0, 0);
    for _ in 0..f.count()? {
        f.skip(64)?;
        f.queue(&mut rows, &mut packets)?;
        let n = f.count()?;
        f.skip_rows(n, 16)?;
    }
    for _ in 0..f.count()? {
        f.queue(&mut rows, &mut packets)?;
    }
    f.skip(56)?;
    let n = f.count()?;
    f.skip_rows(n, 40)?;
    for w in [40, 40, 8, 8, 8] {
        let n = f.count()?;
        f.skip_rows(n, w)?;
    }
    let events = f.count()?;
    let mut n = events;
    let packed = f.u()?;
    need(packed <= 1, "event flag")?;
    if packed == 1 {
        while n > 0 {
            let k = f.count()?;
            need(k > 0 && k <= n, "event run")?;
            f.skip(20)?;
            f.skip_rows(k, 24)?;
            n -= k;
        }
    } else {
        for _ in 0..n {
            f.skip(16)?;
            let flag = f.u()?;
            need(flag <= 1, "dest flag")?;
            f.skip(8 * flag + 32)?;
        }
    }
    let start = f.pos;
    need(f.u()? == t, "journey clock")?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()?;
    let mut stats = vec![];
    for name in ["entry", "egress", "internal"] {
        let mut n = f.count()?;
        need(n <= f.size / 32, "stage count")?;
        let mut sum = [0u64; 11];
        // One bounded batch (~2MiB). Indexed outputs, checked integer reduction.
        let mut buf = vec![0u8; 256 * 256 * 32];
        while n > 0 {
            let m = n.min(256 * 256) as usize;
            f.read(&mut buf[..m * 32])?;
            let parts = pool.install(|| {
                buf[..m * 32]
                    .par_chunks(256 * 32)
                    .map(block)
                    .collect::<Vec<_>>()
            });
            for part in parts {
                let c = part?;
                for j in 0..11 {
                    sum[j] = sum[j]
                        .checked_add(c[j])
                        .ok_or_else(|| bad("census counter"))?;
                }
            }
            n -= m as u64;
        }
        stats.push(json!({"name":name,"blocks":sum[0],"rows":sum[1],"mass_unique_sum":sum[2],"birth_unique_sum":sum[3],"delay_unique_sum":sum[4],
      "mass_constant_blocks":sum[5],"birth_constant_blocks":sum[6],"delay_constant_blocks":sum[7],"compact_candidates":sum[8],
      "all_columns_net_lower":sum[9],"delay_only_net_lower":sum[10]}));
    }
    Ok(
        json!({"scope":"independent wire offset and decoded Access block census; not full checkpoint validation","time_s":f64::from_bits(t),"identity":identity,
    "road_rows":rows,"road_packets":packets,"event_rows":events,"journey_offset":start,"stages":stats,"stage_end":f.pos}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_block_counts() {
        let mut b = vec![];
        for i in 0..256u64 {
            for x in [i, i, 0, i % 5] {
                b.extend_from_slice(&x.to_le_bytes());
            }
        }
        let c = block(&b).unwrap();
        assert_eq!(&c[..9], &[1, 256, 256, 1, 5, 0, 1, 0, 1]);
        assert!(block(&b[..31]).is_err());
    }
}
