use _metroflow_rust::akm3_calendar_audit;
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    if a.len() != 1 {
        return Err("usage: metroflow-calendar-audit MANIFEST".into());
    }
    #[cfg(target_os = "linux")]
    {
        let mut l = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        if unsafe { libc::getrlimit(libc::RLIMIT_AS, &mut l) } != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        l.rlim_cur = l.rlim_cur.min(l.rlim_max).min(8 * 1024u64.pow(3));
        if unsafe { libc::setrlimit(libc::RLIMIT_AS, &l) } != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    let f = File::open(&a[0])?;
    if f.metadata()?.len() > 64 * 1024 * 1024 {
        return Err("manifest too large".into());
    }
    let mut raw = vec![];
    f.take(64 * 1024 * 1024 + 1).read_to_end(&mut raw)?;
    if raw.len() > 64 * 1024 * 1024 {
        return Err("manifest too large".into());
    }
    let m = serde_json::from_slice(&raw)?;
    let mut r = akm3_calendar_audit::audit(&m)?;
    r["manifest_sha256"] = serde_json::json!(format!("{:x}", Sha256::digest(&raw)));
    println!("{}", serde_json::to_string(&r)?);
    Ok(())
}
