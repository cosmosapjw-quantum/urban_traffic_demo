//! Cross-process physical-engine admission for one RAW directory on Linux.
//!
//! The two persistent files must never be unlinked/replaced while controllers or
//! children are alive. File::try_lock is Linux flock(LOCK_EX | LOCK_NB), attached
//! to the open file description. Duplicating that description into child stdin
//! retains the lease across fork/exec and parent death. Never explicitly unlock:
//! close-only release leaves inherited descriptors authoritative.
//!
//! This bounds participating Runner ENGINE launches in the shared directory.
//! It does not govern old executables, direct engine launches, or another RAW.
//! The native engine does not consume/close stdin. Tests verify the actual
//! time -> timeout -> prlimit chain keeps the locked inode on child fd 0.
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io,
    path::{Path, PathBuf},
    process::Stdio,
    thread,
    time::{Duration, Instant},
};

pub(super) const LIMIT: usize = 2;
const POLL: Duration = Duration::from_millis(100);

pub(super) struct Lease {
    file: File,
    pub(super) path: PathBuf,
    pub(super) index: usize,
    pub(super) queue_wait_s: f64,
}
impl Lease {
    pub(super) fn inherited_stdin(&self) -> io::Result<Stdio> {
        // try_clone duplicates this same locked OFD; it does not reopen the path.
        // Command installs it on fd 0 without close-on-exec.
        Ok(Stdio::from(self.file.try_clone()?))
    }
}
// Intentionally no Drop::unlock. Dropping File only closes our descriptor.

fn try_in(directory: &Path, started: Instant) -> io::Result<Option<Lease>> {
    for index in 0..LIMIT {
        let path = directory.join(format!("slot_{index}.lock"));
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)?;
        match file.try_lock() {
            Ok(()) => {
                return Ok(Some(Lease {
                    file,
                    path,
                    index,
                    queue_wait_s: started.elapsed().as_secs_f64(),
                }))
            }
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(e)) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(TryLockError::Error(e)) => return Err(e),
        }
    }
    Ok(None)
}

fn acquire_in(directory: &Path) -> io::Result<Lease> {
    if !cfg!(target_os = "linux") {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "physical slot inheritance is validated for Linux only",
        ));
    }
    let started = Instant::now();
    fs::create_dir_all(directory)?;
    let directory = directory.canonicalize()?;
    loop {
        if let Some(lease) = try_in(&directory, started)? {
            return Ok(lease);
        }
        thread::sleep(POLL);
    }
}

pub(super) fn acquire(bin: &Path) -> io::Result<Lease> {
    let root = bin.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "binary directory has no RAW parent",
        )
    })?;
    acquire_in(&root.join("physical_slots"))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::{
        os::unix::fs::MetadataExt,
        process::{Child, Command},
        sync::atomic::{AtomicU64, Ordering},
    };
    const HELPER: &str =
        "adaptive_growth::physical_slots::tests::physical_slots_native_process_helper";
    const MODE: &str = "METROFLOW_PHYSICAL_SLOT_HELPER";
    const DIR: &str = "METROFLOW_PHYSICAL_SLOT_TEST_DIR";
    const ID: &str = "METROFLOW_PHYSICAL_SLOT_TEST_ID";
    const LOCK: &str = "METROFLOW_PHYSICAL_SLOT_TEST_LOCK";
    const TEST_DEADLINE: Duration = Duration::from_secs(10);
    static SERIAL: AtomicU64 = AtomicU64::new(0);

    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!(
                "metroflow-physical-slots-{}-{}-{name}",
                std::process::id(),
                SERIAL.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            // Retain failed fixtures/logs. Successful tests first wait for release.
            if !thread::panicking() {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
    }
    fn wait_for(mut predicate: impl FnMut() -> bool, what: &str) -> io::Result<()> {
        let started = Instant::now();
        while !predicate() {
            if started.elapsed() >= TEST_DEADLINE {
                return Err(io::Error::new(io::ErrorKind::TimedOut, what.to_owned()));
            }
            thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
    fn helper(mode: &str, dir: &Path, id: &str) -> Command {
        let mut c = Command::new(std::env::current_exe().unwrap());
        c.args([
            "--ignored",
            "--exact",
            HELPER,
            "--nocapture",
            "--test-threads=1",
        ])
        .env(MODE, mode)
        .env(DIR, dir)
        .env(ID, id)
        .stdout(Stdio::from(
            File::create_new(dir.join(format!("{id}.stdout"))).unwrap(),
        ))
        .stderr(Stdio::from(
            File::create_new(dir.join(format!("{id}.stderr"))).unwrap(),
        ));
        c
    }
    fn ready(dir: &Path, id: usize) -> PathBuf {
        dir.join(format!("{id}.entered"))
    }
    fn released(dir: &Path, id: usize) -> PathBuf {
        dir.join(format!("{id}.release"))
    }

    // Runs only when explicitly selected by a parent test. It is a tiny native
    // process, never a city engine and never an in-process simulation.
    #[test]
    #[ignore = "subprocess fixture, launched by physical_slots tests"]
    fn physical_slots_native_process_helper() {
        fn run() -> io::Result<()> {
            let mode = std::env::var(MODE).map_err(io::Error::other)?;
            let dir = PathBuf::from(std::env::var(DIR).map_err(io::Error::other)?);
            let id = std::env::var(ID).map_err(io::Error::other)?;
            match mode.as_str() {
                "contender" => {
                    wait_for(|| dir.join("start").exists(), "contender start gate")?;
                    fs::write(dir.join(format!("{id}.ready")), b"ready")?;
                    let lease = acquire_in(&dir.join("physical_slots"))?;
                    fs::write(
                        dir.join(format!("{id}.entered")),
                        format!("{} {:.9}", lease.index, lease.queue_wait_s),
                    )?;
                    wait_for(
                        || dir.join(format!("{id}.release")).exists(),
                        "contender release",
                    )?;
                    drop(lease);
                    fs::write(dir.join(format!("{id}.done")), b"done")?;
                }
                "hold_stdin" => {
                    let expected = PathBuf::from(std::env::var(LOCK).map_err(io::Error::other)?);
                    let a = fs::metadata("/proc/self/fd/0")?;
                    let b = fs::metadata(expected)?;
                    if !a.is_file() || (a.dev(), a.ino()) != (b.dev(), b.ino()) {
                        return Err(io::Error::other(
                            "wrapper chain did not retain locked stdin inode",
                        ));
                    }
                    fs::write(
                        dir.join("grandchild.entered"),
                        format!("{} {} {}", std::process::id(), a.dev(), a.ino()),
                    )?;
                    wait_for(
                        || dir.join("grandchild.release").exists(),
                        "grandchild release",
                    )?;
                    fs::write(dir.join("grandchild.done"), b"done")?;
                }
                "launch_parent" => {
                    let lease = acquire_in(&dir.join("physical_slots"))?;
                    let mut c = Command::new("/usr/bin/time");
                    c.args(["-f", "%U %S %M", "-o"])
                        .arg(dir.join("child.rusage"))
                        .arg("/usr/bin/timeout")
                        .args([
                            "--kill-after=10s",
                            "7200",
                            "/usr/bin/prlimit",
                            "--as=8589934592",
                            "--",
                        ])
                        .arg(std::env::current_exe()?)
                        .args([
                            "--ignored",
                            "--exact",
                            HELPER,
                            "--nocapture",
                            "--test-threads=1",
                        ])
                        .env_clear()
                        .env("PATH", "/usr/bin:/bin")
                        .env("LC_ALL", "C")
                        .env("RAYON_NUM_THREADS", "1")
                        .env(MODE, "hold_stdin")
                        .env(DIR, &dir)
                        .env(ID, "grandchild")
                        .env(LOCK, &lease.path)
                        .stdin(lease.inherited_stdin()?)
                        .stdout(Stdio::from(File::create_new(
                            dir.join("grandchild.stdout"),
                        )?))
                        .stderr(Stdio::from(File::create_new(
                            dir.join("grandchild.stderr"),
                        )?));
                    let _child = c.spawn()?;
                    drop(c);
                    drop(lease); // only inherited descriptors now retain the lock
                    wait_for(
                        || dir.join("parent.release").exists(),
                        "parent test termination",
                    )?;
                }
                _ => return Err(io::Error::other("unknown physical-slot test mode")),
            }
            Ok(())
        }
        run().unwrap();
    }

    #[test]
    fn physical_slots_four_processes_admit_exactly_two_then_queue() {
        let t = Temp::new("concurrent");
        let mut children: Vec<Option<Child>> = (0..4)
            .map(|i| Some(helper("contender", &t.0, &i.to_string()).spawn().unwrap()))
            .collect();
        fs::write(t.0.join("start"), b"start").unwrap();
        wait_for(
            || (0..4).all(|i| t.0.join(format!("{i}.ready")).exists()),
            "all native contenders ready",
        )
        .unwrap();
        wait_for(
            || (0..4).filter(|&i| ready(&t.0, i).exists()).count() >= 2,
            "first two native holders",
        )
        .unwrap();
        assert!(try_in(&t.0.join("physical_slots"), Instant::now())
            .unwrap()
            .is_none());
        thread::sleep(Duration::from_millis(150));
        let first: Vec<usize> = (0..4).filter(|&i| ready(&t.0, i).exists()).collect();
        assert_eq!(
            first.len(),
            2,
            "more than two native processes acquired slots"
        );
        let initial_slots: BTreeSet<_> = first
            .iter()
            .map(|&i| {
                fs::read_to_string(ready(&t.0, i))
                    .unwrap()
                    .split_whitespace()
                    .next()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert_eq!(initial_slots.len(), 2);
        for &i in &first {
            fs::write(released(&t.0, i), b"release").unwrap();
        }
        for &i in &first {
            assert!(children[i].take().unwrap().wait().unwrap().success());
        }
        let second: Vec<usize> = (0..4).filter(|i| !first.contains(i)).collect();
        wait_for(
            || second.iter().all(|&i| ready(&t.0, i).exists()),
            "queued native holders eventually admitted",
        )
        .unwrap();
        assert!(try_in(&t.0.join("physical_slots"), Instant::now())
            .unwrap()
            .is_none());
        for &i in &second {
            let row = fs::read_to_string(ready(&t.0, i)).unwrap();
            let queue: f64 = row.split_whitespace().nth(1).unwrap().parse().unwrap();
            assert!(queue.is_finite() && queue >= 0.);
            fs::write(released(&t.0, i), b"release").unwrap();
        }
        for &i in &second {
            assert!(children[i].take().unwrap().wait().unwrap().success());
        }
        let a = try_in(&t.0.join("physical_slots"), Instant::now())
            .unwrap()
            .unwrap();
        let b = try_in(&t.0.join("physical_slots"), Instant::now())
            .unwrap()
            .unwrap();
        assert_ne!(a.index, b.index);
        drop((a, b));
    }

    #[test]
    fn physical_slots_wrapper_stdin_keeps_lease_after_parent_drop_and_death() {
        let t = Temp::new("inheritance");
        let first = acquire_in(&t.0.join("physical_slots")).unwrap();
        let mut parent = helper("launch_parent", &t.0, "parent").spawn().unwrap();
        wait_for(
            || t.0.join("grandchild.entered").exists(),
            "native grandchild inherited locked fd0 through real wrappers",
        )
        .unwrap();
        parent.kill().unwrap();
        let status = parent.wait().unwrap();
        assert!(!status.success());
        assert!(
            try_in(&t.0.join("physical_slots"), Instant::now())
                .unwrap()
                .is_none(),
            "launching parent died while the native grandchild still holds stdin"
        );
        fs::write(t.0.join("grandchild.release"), b"release").unwrap();
        wait_for(
            || t.0.join("grandchild.done").exists(),
            "native grandchild completed",
        )
        .unwrap();
        let mut returned = None;
        wait_for(
            || {
                returned = try_in(&t.0.join("physical_slots"), Instant::now()).unwrap();
                returned.is_some()
            },
            "inherited lease released after child and wrappers exit",
        )
        .unwrap();
        let returned = returned.unwrap();
        assert_ne!(first.index, returned.index);
        drop((first, returned));
    }

    #[test]
    fn physical_slots_spawn_failure_releases_all_parent_descriptors() {
        fn failed_spawn(dir: &Path) -> io::Result<()> {
            let lease = acquire_in(&dir.join("physical_slots"))?;
            let mut c = Command::new(dir.join("this-program-does-not-exist"));
            c.stdin(lease.inherited_stdin()?);
            let _ = c.spawn()?;
            Err(io::Error::other("unexpected spawn success"))
        }
        let t = Temp::new("spawn-failure");
        let error = failed_spawn(&t.0).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        // Parallel tests may fork while this thread owns a CLOEXEC descriptor.
        // That child releases its inherited copy at exec, not at our RAII drop.
        // Require bounded eventual release, then hold both leases together;
        // an actual leaked descriptor still fails the fixed test deadline.
        let mut released = Vec::new();
        wait_for(|| {
            while released.len() < LIMIT {
                match try_in(&t.0.join("physical_slots"), Instant::now()).unwrap() {
                    Some(slot) => released.push(slot),
                    None => break,
                }
            }
            released.len() == LIMIT
        }, "spawn-failure descriptors did not release").unwrap();
        assert_ne!(released[0].index, released[1].index);
        assert!(try_in(&t.0.join("physical_slots"), Instant::now())
            .unwrap()
            .is_none());
        drop(released);
    }

    #[test]
    fn physical_slots_bin_versions_share_the_same_two_files() {
        let t = Temp::new("bin-versions");
        let a_bin = t.0.join("bin_a");
        let b_bin = t.0.join("bin_b");
        fs::create_dir(&a_bin).unwrap();
        fs::create_dir(&b_bin).unwrap();
        let a = acquire(&a_bin).unwrap();
        let b = acquire(&b_bin).unwrap();
        assert_eq!(a.path.parent(), b.path.parent());
        assert_ne!(a.index, b.index);
        assert!(try_in(a.path.parent().unwrap(), Instant::now())
            .unwrap()
            .is_none());
        drop((a, b));
    }

    use std::collections::BTreeSet;
}
