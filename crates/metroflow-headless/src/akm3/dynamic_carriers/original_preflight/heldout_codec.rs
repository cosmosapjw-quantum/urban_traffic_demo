//! Separate streaming compressed representation of the unchanged canonical state.
use super::*;
const MAGIC13: &[u8; 8] = b"MFK13SZ1";
const DECODE_CAP: u64 = 2 * 1024u64.pow(3);
struct Bounded<W> {
    inner: W,
    n: u64,
    cap: u64,
}
impl<W: Write> Write for Bounded<W> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if self.n.saturating_add(b.len() as u64) > self.cap {
            return Err(std::io::Error::other("K13 encoded checkpoint cap"));
        }
        let n = self.inner.write(b)?;
        self.n += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}
struct Canonical<W> {
    inner: W,
    n: u64,
    h: Sha256,
}
impl<W: Write> Write for Canonical<W> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if self.n.saturating_add(b.len() as u64) > DECODE_CAP {
            return Err(std::io::Error::other("K13 canonical state byte cap"));
        }
        let n = self.inner.write(b)?;
        self.n += n as u64;
        self.h.update(&b[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}
pub(super) fn digest(s: &State) -> Result<(String, u64)> {
    let mut w = Canonical {
        inner: std::io::sink(),
        n: 0,
        h: Sha256::new(),
    };
    serde_json::to_writer(&mut w, s).map_err(io_error_json)?;
    Ok((format!("{:x}", w.h.finalize()), w.n))
}
fn io_error_json(e: serde_json::Error) -> String {
    e.to_string()
}
pub(super) fn save(s: &State, path: &Path) -> Result<(String, u64, u64)> {
    let tmp = path.with_extension(format!("stage.{}", std::process::id()));
    let f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(io_error)?;
    let mut f = BufWriter::with_capacity(65536, f);
    f.write_all(MAGIC13)
        .and_then(|_| f.write_all(&[0; 40]))
        .map_err(io_error)?;
    let bounded = Bounded {
        inner: f,
        n: 0,
        cap: MAX_CHECKPOINT - 48,
    };
    let enc = zstd::stream::write::Encoder::new(bounded, 3).map_err(io_error)?;
    let mut w = Canonical {
        inner: enc,
        n: 0,
        h: Sha256::new(),
    };
    serde_json::to_writer(&mut w, s).map_err(io_error_json)?;
    w.flush().map_err(io_error)?;
    let n = w.n;
    let h = w.h.finalize();
    let b = w.inner.finish().map_err(io_error)?;
    let bytes = b.n + 48;
    let mut f = b.inner;
    f.seek(SeekFrom::Start(8))
        .and_then(|_| f.write_all(&n.to_le_bytes()))
        .and_then(|_| f.write_all(&h))
        .and_then(|_| f.flush())
        .map_err(io_error)?;
    f.get_ref().sync_all().map_err(io_error)?;
    drop(f);
    fs::rename(&tmp, path).map_err(io_error)?;
    File::open(
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )
    .and_then(|f| f.sync_all())
    .map_err(io_error)?;
    Ok((format!("{:x}", h), n, bytes))
}
pub(super) fn load(input: &Input, identity: &str, path: &Path) -> Result<State> {
    let mut f = File::open(path).map_err(io_error)?;
    let size = f.metadata().map_err(io_error)?.len();
    let (mut magic, mut b, mut expected) = ([0u8; 8], [0u8; 8], [0u8; 32]);
    f.read_exact(&mut magic)
        .and_then(|_| f.read_exact(&mut b))
        .and_then(|_| f.read_exact(&mut expected))
        .map_err(io_error)?;
    let n = u64::from_le_bytes(b);
    if &magic != MAGIC13 || size <= 48 || size > MAX_CHECKPOINT || n == 0 || n > DECODE_CAP {
        return Err("K13 compressed checkpoint framing or cap".into());
    }
    let mut dec = zstd::stream::read::Decoder::new(f).map_err(io_error)?;
    dec.window_log_max(27).map_err(io_error)?;
    let mut r = DigestReader {
        inner: BufReader::with_capacity(65536, dec.take(n + 1)),
        h: Sha256::new(),
        n: 0,
    };
    let s: State = serde_json::from_reader(&mut r).map_err(io_error_json)?;
    if r.n != n || r.h.finalize().as_slice() != expected {
        return Err("K13 canonical payload length or digest".into());
    }
    s.validate_against(input, identity)?;
    Ok(s)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compressed_state_matches_legacy_canonical_and_rejects_corruption() {
        let x = small("robust_red", 4).unwrap();
        let mut s = State::new(&x).unwrap();
        let c = order(&x);
        let mut sc = Scratch::new(x.edges.len());
        let mut w = Work::default();
        while s.tick < 12 * HZ {
            s.step(&x, &c, CalendarMode::Indexed, &mut sc, &mut w)
                .unwrap();
        }
        let p = std::env::temp_dir().join(format!("k13-codec-{}.bin", std::process::id()));
        let (h, n, bytes) = save(&s, &p).unwrap();
        assert_eq!((h, n), state_digest(&s).unwrap());
        assert_eq!(fs::metadata(&p).unwrap().len(), bytes);
        assert_eq!(load(&x, &s.input_sha, &p).unwrap(), s);
        let mut f = OpenOptions::new().write(true).open(&p).unwrap();
        f.seek(SeekFrom::Start(16)).unwrap();
        f.write_all(&[0; 32]).unwrap();
        f.sync_all().unwrap();
        assert!(load(&x, &s.input_sha, &p).is_err());
        fs::remove_file(p).unwrap();
    }
}
