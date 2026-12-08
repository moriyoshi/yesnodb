//! `fs_*`: real ZFS, Btrfs, and LVM snapshot providers inside a KVM guest.
//!
//! The routine Cargo suite cannot assume either filesystem, root privileges,
//! or `/dev/kvm`. The opt-in all-in-one driver can: it carries a bootable Linux
//! guest with both filesystem toolchains and runs it with one disposable data
//! disk. The scenario still owns the sequence and assertions; these verbs own
//! only QEMU, the framed serial console, the shipped clients, bounded waits,
//! and the Protobuf RPCs.
//!
//! A base backup intentionally crosses the guest boundary through the normal
//! control-plane stream. The deployed sidecar instead uses the dual-opt-in
//! direct path because it is co-located in the guest, publishes to a stateful
//! Winterbaume S3 endpoint, and is finally proved by restoring through yesnoctl.

use std::fs::{File, OpenOptions};
use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use base64::Engine as _;
use monty_types::{ExcType, MontyException, MontyObject};
use prost::Message;
use tonic::transport::Channel;
use yesno_server::control::pb;
use yesno_server::control::pb::control_plane_client::ControlPlaneClient;

use crate::convert::{dict, int_obj, value_err, whole_obj, Args};
use crate::world::World;

/// Native-filesystem verbs dispatched by the ordinary Monty scenario runner.
pub const OWNS: &[&str] = &[
    "fs_prepare",
    "fs_put",
    "fs_remove",
    "fs_get",
    "fs_disk_usage",
    "fs_server_rss",
    "fs_checkpoint",
    "fs_snapshot_begin",
    "fs_snapshot_count",
    "fs_snapshot_release",
    "fs_basebackup",
    "fs_archive_start",
    "fs_archive_wait",
    "fs_archive_stop",
    "fs_archive_restore",
    "fs_archive_objects",
    "fs_archive_swept",
    "fs_archive_windows",
    "fs_archive_fence",
    "fs_archive_restore_node",
    "fs_archive_bases",
    "fs_wal_end",
    "fs_crash_server",
    "fs_restart_server",
    "fs_writer_start",
    "fs_writer_wait",
    "fs_writer_stop",
    "fs_power_cut",
    "fs_snapshot_wait",
    "fs_mount_isolation",
    "fs_node_configure",
    "fs_node_start",
    "fs_node_stop",
    "fs_node_kill",
    "fs_node_wipe",
    "fs_node_promote",
    "fs_node_state",
    "fs_await",
    "fs_logwrites_mark",
    "fs_logwrites_stop",
    "fs_logwrites_replay",
    "fs_cleanup",
];

const GUEST_WAIT: Duration = Duration::from_secs(90);
/// Where the guest's `yesnod` keeps its control-plane event journal.
const CONTROL_JOURNAL_DIR: &str = "/var/lib/yesno-control";
// One writer RPC. A cut makes the next one fail at once, as the forwarded port
// closes with QEMU; this bounds only a guest that stalls without dying.
const WRITER_RPC_WAIT: Duration = Duration::from_secs(10);
const SERVER_WAIT: Duration = Duration::from_secs(45);
const SNAPSHOT_WAIT: Duration = Duration::from_secs(30);
// Keep fixture boot failure below the guest startup bound while allowing slow CI hosts.
const S3_WAIT: Duration = Duration::from_secs(90);
const CONSOLE_READY: &[u8] = b"__YESNO_E2E_READY__";
// One fixed bucket and prefix are safe because every world owns a private server.
const S3_BUCKET: &str = "yesno-e2e";
const S3_PREFIX: &str = "archive";
// The daemon never runs as root in any guest, whatever the backend.
const DAEMON_USER: &str = "yesno";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Backend {
    Zfs,
    Btrfs,
    Lvm,
    /// A filesystem on a `dm-log-writes` device: every write, flush and FUA
    /// the data disk receives is recorded on a second disk, so the harness
    /// can rebuild what a device with a volatile write cache could hold after
    /// a power loss at any point. No snapshot provider.
    LogWrites(LoggedFs),
}

/// The filesystem the `logwrites-*` backends put on the logged device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoggedFs {
    Ext4,
    Zfs,
    Btrfs,
}

impl LoggedFs {
    /// Make the filesystem on `/dev/mapper/logged` and mount it at the data
    /// directory. The log covers the device from its first write, so
    /// replaying it onto zeroes rebuilds the filesystem too; the discard
    /// switches keep `mkfs` from logging a discard of the whole device, and
    /// ext4's `lazy_*_init=0` keeps the kernel's background zeroing out of
    /// the stretch of log the daemon's writes are in.
    fn make(self) -> &'static str {
        match self {
            Self::Ext4 => {
                "mkfs.ext4 -q -E nodiscard,lazy_itable_init=0,lazy_journal_init=0 /dev/mapper/logged && mkdir -p /mnt/yesno/data && mount /dev/mapper/logged /mnt/yesno/data"
            }
            Self::Zfs => {
                "modprobe zfs && zpool create -f -m /mnt/yesno/data yesno-logged /dev/mapper/logged"
            }
            Self::Btrfs => {
                "modprobe btrfs && mkfs.btrfs -q -f -K /dev/mapper/logged && mkdir -p /mnt/yesno/data && mount /dev/mapper/logged /mnt/yesno/data"
            }
        }
    }

    /// Fail unless the mounted filesystem is the logged device, not the disk
    /// under it. Btrfs and ZFS find their devices by scanning, and the two
    /// carry the same signature; a filesystem that opened the raw disk would
    /// write around the log and every state built from it would be stale.
    fn verify(self) -> &'static str {
        match self {
            Self::Ext4 => "test \"$(findmnt -n -o SOURCE /mnt/yesno/data)\" = /dev/mapper/logged",
            Self::Zfs => "zpool status -P yesno-logged | grep -q /dev/mapper/logged",
            Self::Btrfs => {
                "btrfs filesystem show /mnt/yesno/data | grep -Eq '/dev/(mapper/logged|dm-[0-9]+)$'"
            }
        }
    }

    /// Release the device so the log can be closed: what this flushes is the
    /// last stretch of the log.
    fn detach(self) -> &'static str {
        match self {
            Self::Ext4 | Self::Btrfs => "umount /mnt/yesno/data",
            Self::Zfs => "zpool export yesno-logged",
        }
    }

    /// Mount a rebuilt device, which the replay guest sees as its data disk.
    fn attach(self) -> &'static str {
        match self {
            Self::Ext4 => {
                "mkdir -p /mnt/yesno/data && mount /dev/disk/by-id/virtio-data /mnt/yesno/data"
            }
            // `-f`: every state before the export looks like a pool another
            // host still has open.
            Self::Zfs => "modprobe zfs && zpool import -f -d /dev/disk/by-id yesno-logged",
            Self::Btrfs => {
                "modprobe btrfs && mkdir -p /mnt/yesno/data && mount /dev/disk/by-id/virtio-data /mnt/yesno/data"
            }
        }
    }
}

impl Backend {
    fn parse(value: &str) -> Result<Self, MontyException> {
        match value {
            "zfs" => Ok(Self::Zfs),
            "btrfs" => Ok(Self::Btrfs),
            "lvm" => Ok(Self::Lvm),
            "logwrites-ext4" => Ok(Self::LogWrites(LoggedFs::Ext4)),
            "logwrites-zfs" => Ok(Self::LogWrites(LoggedFs::Zfs)),
            "logwrites-btrfs" => Ok(Self::LogWrites(LoggedFs::Btrfs)),
            other => Err(value_err(format!(
                "fs_prepare(): backend must be 'zfs', 'btrfs', 'lvm', or 'logwrites-' and one of 'ext4', 'zfs', 'btrfs', got '{other}'"
            ))),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Zfs => "zfs",
            Self::Btrfs => "btrfs",
            Self::Lvm => "lvm",
            Self::LogWrites(LoggedFs::Ext4) => "logwrites-ext4",
            Self::LogWrites(LoggedFs::Zfs) => "logwrites-zfs",
            Self::LogWrites(LoggedFs::Btrfs) => "logwrites-btrfs",
        }
    }

    fn data_dir(self) -> &'static str {
        match self {
            Self::Zfs => "/var/lib/yesno",
            Self::Btrfs => "/mnt/yesno/data",
            Self::Lvm => "/mnt/yesno/data",
            Self::LogWrites(_) => "/mnt/yesno/data",
        }
    }

    fn restore_dir(self) -> &'static str {
        match self {
            Self::Zfs => "/var/lib/yesno-restore/data",
            Self::Btrfs => "/mnt/yesno/restored",
            Self::Lvm => "/mnt/yesno/restored",
            Self::LogWrites(_) => "/mnt/yesno/restored",
        }
    }

    /// Grant the daemon account exactly the snapshot privilege the backend can
    /// delegate, and nothing beyond it.
    ///
    /// This is the whole point of running all three guests unprivileged. ZFS
    /// delegates snapshot verbs on one dataset, Btrfs grants them through
    /// directory ownership plus one mount option, and LVM can delegate nothing
    /// at all — which is why it, and only it, needs the second agent process.
    fn delegation(self) -> String {
        match self {
            Self::Zfs => format!(
                "zfs allow {DAEMON_USER} snapshot,destroy,mount yesno-e2e && chown -R {DAEMON_USER}:{DAEMON_USER} /var/lib/yesno /var/lib/yesno-restore"
            ),
            Self::Btrfs => format!(
                "chown {DAEMON_USER}:{DAEMON_USER} /mnt/yesno /mnt/yesno/data /mnt/yesno/snapshots"
            ),
            Self::Lvm | Self::LogWrites(_) => {
                format!("chown {DAEMON_USER}:{DAEMON_USER} /mnt/yesno/data")
            }
        }
    }
}

/// Guest-side Flight and control ports of each node a guest can run: node 0
/// is the `yesnod.service` every scenario starts, node 1 a second daemon in
/// the same guest for replication between processes.
const NODE_GUEST_PORTS: [(u16, u16); 2] = [(50051, 50052), (50061, 50062)];

/// The host ports QEMU forwards to each node's Flight and control ports.
#[derive(Clone, Copy, Debug)]
struct HostPorts {
    flight: [u16; 2],
    control: [u16; 2],
}

impl HostPorts {
    fn allocate() -> Result<Self, String> {
        let mut ports = Vec::with_capacity(4);
        while ports.len() < 4 {
            let port = free_port()?;
            if !ports.contains(&port) {
                ports.push(port);
            }
        }
        Ok(Self {
            flight: [ports[0], ports[1]],
            control: [ports[2], ports[3]],
        })
    }

    fn forwarding(&self) -> String {
        let mut rules = String::from("user,id=net0");
        for node in 0..2 {
            let (flight, control) = NODE_GUEST_PORTS[node];
            rules.push_str(&format!(
                ",hostfwd=tcp:127.0.0.1:{}-:{flight},hostfwd=tcp:127.0.0.1:{}-:{control}",
                self.flight[node], self.control[node]
            ));
        }
        rules
    }
}

/// What a node was last configured as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NodeRole {
    Leader,
    /// Following the node with this index.
    Follower(usize),
}

/// Where a node keeps its unit, configuration, socket and control journal.
struct NodeLayout {
    unit: &'static str,
    config: &'static str,
    socket: &'static str,
    journal: &'static str,
}

const NODE_LAYOUT: [NodeLayout; 2] = [
    NodeLayout {
        unit: "yesnod.service",
        config: "/etc/yesno/yesnod.toml",
        socket: "/run/yesno/control.sock",
        journal: CONTROL_JOURNAL_DIR,
    },
    NodeLayout {
        unit: "yesnod-1.service",
        config: "/etc/yesno/yesnod-1.toml",
        socket: "/run/yesno/control-1.sock",
        journal: "/var/lib/yesno-control-1",
    },
];

/// Node 1's data directory. It is on the guest's root filesystem, ext4 on a
/// virtio disk, which a power cut takes down with everything else.
const NODE1_DATA_DIR: &str = "/var/lib/yesno-node1";

fn node_data_dir(backend: Backend, node: usize) -> &'static str {
    if node == 0 {
        backend.data_dir()
    } else {
        NODE1_DATA_DIR
    }
}

fn replace_once(config: &mut String, from: &str, to: &str) -> Result<(), String> {
    if config.matches(from).count() != 1 {
        return Err(format!("the server configuration has no single `{from}`"));
    }
    *config = config.replacen(from, to, 1);
    Ok(())
}

/// Node `node`'s configuration as `role`. Node 0 as leader is what
/// `fs_prepare` writes, with the backend's snapshot provider; every other
/// combination has none, since a follower takes no snapshots and node 1 has
/// no filesystem of its own to snapshot.
fn node_config(backend: Backend, node: usize, role: NodeRole) -> Result<String, String> {
    let layout = &NODE_LAYOUT[node];
    let mut config = if node == 0 && role == NodeRole::Leader {
        server_config(backend, 0)?
    } else {
        make_server_config(
            node_data_dir(backend, node),
            layout.journal,
            "backend = \"disabled\"",
        )
    };
    let (flight, control) = NODE_GUEST_PORTS[node];
    replace_once(
        &mut config,
        "listen = \"0.0.0.0:50051\"",
        &format!("listen = \"0.0.0.0:{flight}\""),
    )?;
    replace_once(
        &mut config,
        "listen = \"0.0.0.0:50052\"",
        &format!("listen = \"0.0.0.0:{control}\""),
    )?;
    replace_once(
        &mut config,
        "unix_socket = \"/run/yesno/control.sock\"",
        &format!("unix_socket = \"{}\"", layout.socket),
    )?;
    if let NodeRole::Follower(leader) = role {
        replace_once(&mut config, "role = \"leader\"", "role = \"follower\"")?;
        config.push_str(&format!(
            "\n[follower]\nleader = \"http://127.0.0.1:{}\"\npoll_interval_secs = 1\nmax_backoff_secs = 2\nserve_reads = true\n",
            NODE_GUEST_PORTS[leader].1
        ));
    }
    Ok(config)
}

struct Vm {
    child: Child,
    ports: HostPorts,
    console: GuestConsole,
    log: PathBuf,
    qemu_log: PathBuf,
    backend: Backend,
    /// The disks this guest booted from, kept so a power cut can boot them again.
    overlay: PathBuf,
    data: PathBuf,
    /// The `dm-log-writes` log disk, for the `logwrites` backend's run.
    log_disk: Option<PathBuf>,
}

/// The disks a guest boots with: its root overlay, the data disk, and for
/// the `logwrites` backend's run the log disk.
#[derive(Clone, Copy)]
struct GuestDisks<'a> {
    root: &'a Path,
    data: &'a Path,
    log: Option<&'a Path>,
}

struct GuestConsole {
    stream: UnixStream,
    buffered: Vec<u8>,
    log: PathBuf,
    sequence: u64,
}

struct S3Fixture {
    child: Child,
    port: u16,
    log: PathBuf,
}

#[derive(Clone, Debug)]
struct ArchiveStats {
    base_generation: u64,
    event_sequence: u64,
    term: u32,
    cursor_total: u64,
    base_ready: bool,
}

impl ArchiveStats {
    fn metric(&self, name: &str) -> Option<u64> {
        match name {
            "base_generation" => Some(self.base_generation),
            "event_sequence" => Some(self.event_sequence),
            "cursor_total" => Some(self.cursor_total),
            _ => None,
        }
    }
}

/// Where the daemon, the agent and the host each stand with respect to mount
/// namespaces, and what each of them can see under the snapshot directory.
#[derive(Clone, Debug)]
struct MountIsolation {
    daemon_ns: String,
    agent_ns: String,
    host_ns: String,
    isolated: bool,
    daemon_mounts: usize,
    host_mounts: usize,
}

#[derive(Clone, Debug)]
struct RestoreStats {
    base_generation: u64,
    checkpoint_version: u64,
    recovered_version: u64,
    shards: u64,
    bytes: u64,
}

impl GuestConsole {
    fn connect(socket: &Path, log: PathBuf, timeout: Duration) -> Result<Self, String> {
        let deadline = Instant::now() + timeout;
        let stream = loop {
            match UnixStream::connect(socket) {
                Ok(stream) => break stream,
                Err(_) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(error) => {
                    return Err(format!(
                        "cannot connect to guest serial console '{}': {error}",
                        socket.display()
                    ));
                }
            }
        };
        stream
            .set_read_timeout(Some(Duration::from_millis(250)))
            .map_err(|error| format!("cannot set guest console read timeout: {error}"))?;
        stream
            .set_write_timeout(Some(Duration::from_secs(5)))
            .map_err(|error| format!("cannot set guest console write timeout: {error}"))?;
        let mut console = Self {
            stream,
            buffered: Vec::new(),
            log,
            sequence: 0,
        };
        console.read_until(CONSOLE_READY, deadline)?;
        Ok(console)
    }

    fn read_until(&mut self, marker: &[u8], deadline: Instant) -> Result<Vec<u8>, String> {
        loop {
            if let Some(position) = self
                .buffered
                .windows(marker.len())
                .position(|window| window == marker)
            {
                let before = self.buffered.drain(..position).collect();
                self.buffered.drain(..marker.len());
                return Ok(before);
            }
            if Instant::now() >= deadline {
                let serial = std::fs::read(&self.log).unwrap_or_default();
                let start = serial.len().saturating_sub(16 * 1024);
                return Err(format!(
                    "timed out waiting for guest console marker '{}'\nguest serial log (last bytes):\n{}",
                    String::from_utf8_lossy(marker),
                    String::from_utf8_lossy(&serial[start..]),
                ));
            }
            let mut chunk = [0_u8; 8192];
            match self.stream.read(&mut chunk) {
                Ok(0) => return Err("guest serial console closed".into()),
                Ok(length) => {
                    OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(&self.log)
                        .and_then(|mut file| file.write_all(&chunk[..length]))
                        .map_err(|error| format!("cannot append guest console log: {error}"))?;
                    self.buffered.extend_from_slice(&chunk[..length]);
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(error) => return Err(format!("cannot read guest serial console: {error}")),
            }
        }
    }

    fn command(&mut self, command: &str) -> Result<String, String> {
        self.sequence += 1;
        let prefix = format!("__YESNO_E2E_DONE_{}_", self.sequence);
        let framed = format!("{command}\nstatus=$?\nprintf '\\n{prefix}%s__\\n' \"$status\"\n");
        self.stream
            .write_all(framed.as_bytes())
            .map_err(|error| format!("cannot write guest serial command: {error}"))?;
        self.stream
            .flush()
            .map_err(|error| format!("cannot flush guest serial command: {error}"))?;

        let deadline = Instant::now() + GUEST_WAIT;
        let output = self.read_until(prefix.as_bytes(), deadline)?;
        let status = self.read_until(b"__", deadline)?;
        let status = String::from_utf8_lossy(&status)
            .trim()
            .parse::<i32>()
            .map_err(|error| {
                format!("guest serial command returned an invalid status marker: {error}")
            })?;
        let output = String::from_utf8_lossy(&output).trim().to_owned();
        if status == 0 {
            Ok(output)
        } else {
            Err(format!("guest command exited with {status}: {output}"))
        }
    }
}

impl Vm {
    fn command(&mut self, command: &str) -> Result<String, String> {
        self.console.command(command)
    }

    fn diagnostics(&self) -> String {
        let serial = std::fs::read(&self.log).unwrap_or_default();
        let serial_start = serial.len().saturating_sub(16 * 1024);
        let qemu = std::fs::read(&self.qemu_log).unwrap_or_default();
        let qemu_start = qemu.len().saturating_sub(4 * 1024);
        format!(
            "guest serial log (last bytes):\n{}\nQEMU process log (last bytes):\n{}",
            String::from_utf8_lossy(&serial[serial_start..]),
            String::from_utf8_lossy(&qemu[qemu_start..])
        )
    }

    fn snapshot_count(&mut self) -> Result<usize, String> {
        let output = match self.backend {
            Backend::Zfs => self.command("zfs list -H -t snapshot -o name -r yesno-e2e")?,
            Backend::Btrfs => self.command("btrfs subvolume list -o /mnt/yesno/snapshots")?,
            Backend::Lvm => self.command("lvs --noheadings -o lv_name yesno-e2e")?,
            Backend::LogWrites(_) => {
                return Err("the logwrites guest has no snapshot provider".into());
            }
        };
        Ok(output
            .lines()
            .filter(|line| line.contains("yesno-snapshot-"))
            .count())
    }

    fn stop_server(&mut self) -> Result<(), String> {
        self.command("systemctl stop yesnod.service").map(|_| ())
    }
}

impl Drop for Vm {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl S3Fixture {
    fn start(root: &Path, backend: Backend) -> Result<Self, String> {
        let port = free_port()?;
        let log = root.join(format!("{}-winterbaume.log", backend.name()));
        let blobs = root.join(format!("{}-winterbaume-blobs", backend.name()));
        std::fs::create_dir_all(&blobs)
            .map_err(|error| format!("cannot create Winterbaume VFS directory: {error}"))?;
        let stdout = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&log)
            .map_err(|error| format!("cannot create Winterbaume log: {error}"))?;
        let stderr = stdout
            .try_clone()
            .map_err(|error| format!("cannot clone Winterbaume log: {error}"))?;
        let child = Command::new("winterbaume-server")
            .args([
                "--host",
                "0.0.0.0",
                "--port",
                &port.to_string(),
                "--vfs-dir",
            ])
            .arg(blobs)
            .stdout(Stdio::from(stdout))
            .stderr(Stdio::from(stderr))
            .spawn()
            .map_err(|error| format!("cannot start winterbaume-server: {error}"))?;
        let mut fixture = Self { child, port, log };
        let deadline = Instant::now() + S3_WAIT;
        loop {
            if let Some(status) = fixture
                .child
                .try_wait()
                .map_err(|error| format!("cannot poll winterbaume-server: {error}"))?
            {
                return Err(format!(
                    "winterbaume-server exited with {status} before S3 became ready\n{}",
                    fixture.diagnostics()
                ));
            }
            match provision_s3_bucket(port) {
                Ok(()) => return Ok(fixture),
                Err(_) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(error) => {
                    return Err(format!(
                        "Winterbaume S3 did not become ready: {error}\n{}",
                        fixture.diagnostics()
                    ));
                }
            }
        }
    }

    fn diagnostics(&self) -> String {
        let bytes = std::fs::read(&self.log).unwrap_or_default();
        let start = bytes.len().saturating_sub(16 * 1024);
        format!(
            "Winterbaume log (last bytes):\n{}",
            String::from_utf8_lossy(&bytes[start..])
        )
    }
}

impl Drop for S3Fixture {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// One disposable native-filesystem guest owned by a scenario world.
#[derive(Default)]
pub struct FilesystemState {
    vm: Option<Vm>,
    runtime: Option<tokio::runtime::Runtime>,
    lease: Option<Vec<u8>>,
    s3: Option<S3Fixture>,
    archive_running: bool,
    /// Guest boots so far, which names each boot's logs.
    boots: u32,
    writer: Option<Writer>,
    /// The parsed `dm-log-writes` log of a finished `logwrites` run.
    write_log: Option<WriteLog>,
    /// Device states built so far, which names each one's files.
    replays: u32,
    /// What each node was last configured as; `None` for a node never set up.
    nodes: [Option<NodeRole>; 2],
}

/// A host-side writer that inserts one ordinal per commit over the guest's
/// forwarded Flight port, recording each one the server acknowledged.
///
/// It runs on the host, not in the guest, so the record of what was
/// acknowledged survives the power cut it is there to check.
struct Writer {
    thread: std::thread::JoinHandle<()>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    acked: std::sync::Arc<std::sync::Mutex<Vec<u64>>>,
    attempted: std::sync::Arc<std::sync::atomic::AtomicU64>,
    error: std::sync::Arc<std::sync::Mutex<Option<String>>>,
}

/// What a stopped writer reports.
struct WriterReport {
    acked: Vec<u64>,
    attempted: u64,
    error: Option<String>,
}

fn fs_err(verb: &str, error: impl std::fmt::Display) -> MontyException {
    MontyException::new(
        ExcType::RuntimeError,
        Some(format!("{verb}(): filesystem E2E failed: {error}")),
    )
}

fn checked_output(subject: &str, output: Output) -> Result<String, String> {
    if output.status.success() {
        String::from_utf8(output.stdout)
            .map_err(|error| format!("{subject} wrote non-UTF-8 output: {error}"))
    } else {
        Err(format!(
            "{subject} exited with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

fn free_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|error| format!("cannot reserve a QEMU forwarding port: {error}"))?;
    listener
        .local_addr()
        .map(|address| address.port())
        .map_err(|error| format!("cannot inspect a QEMU forwarding port: {error}"))
}

fn provision_s3_bucket(port: u16) -> Result<(), String> {
    let address = format!("127.0.0.1:{port}")
        .parse()
        .map_err(|error| format!("cannot parse Winterbaume address: {error}"))?;
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_millis(500))
        .map_err(|error| format!("cannot connect to Winterbaume: {error}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|error| format!("cannot set Winterbaume read timeout: {error}"))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(|error| format!("cannot set Winterbaume write timeout: {error}"))?;
    let request = format!(
        "PUT /{S3_BUCKET} HTTP/1.1\r\nHost: s3.amazonaws.com\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|error| format!("cannot create Winterbaume bucket: {error}"))?;
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|error| format!("cannot read Winterbaume response: {error}"))?;
    let status = response
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .ok_or_else(|| format!("Winterbaume returned an invalid HTTP response: {response:?}"))?;
    if matches!(status, "200" | "204" | "409") {
        Ok(())
    } else {
        Err(format!(
            "Winterbaume bucket creation returned HTTP {status}: {response}"
        ))
    }
}

/// One S3 request to the fixture, returning the status and the decoded body.
///
/// Raw HTTP, like `provision_s3_bucket`: the fixture does not authenticate, and
/// a client library would add nothing but a dependency to a harness that only
/// needs to list keys and replace one object.
fn s3_request(
    port: u16,
    method: &str,
    target: &str,
    body: &[u8],
) -> Result<(u16, Vec<u8>), String> {
    let address = format!("127.0.0.1:{port}")
        .parse()
        .map_err(|error| format!("cannot parse Winterbaume address: {error}"))?;
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))
        .map_err(|error| format!("cannot connect to Winterbaume: {error}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|error| format!("cannot set Winterbaume read timeout: {error}"))?;
    let head = format!(
        "{method} {target} HTTP/1.1\r\nHost: s3.amazonaws.com\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(body))
        .map_err(|error| format!("cannot send {method} {target} to Winterbaume: {error}"))?;
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .map_err(|error| format!("cannot read Winterbaume response: {error}"))?;
    let split = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or("Winterbaume returned an invalid HTTP response")?;
    let head = String::from_utf8_lossy(&response[..split]).to_ascii_lowercase();
    let status = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|status| status.parse().ok())
        .ok_or_else(|| format!("Winterbaume returned an invalid status line: {head}"))?;
    let payload = &response[split + 4..];
    if !head.contains("transfer-encoding: chunked") {
        return Ok((status, payload.to_vec()));
    }
    let mut decoded = Vec::new();
    let mut rest = payload;
    loop {
        let line_end = rest
            .windows(2)
            .position(|window| window == b"\r\n")
            .ok_or("Winterbaume sent a truncated chunked body")?;
        let size = usize::from_str_radix(
            String::from_utf8_lossy(&rest[..line_end])
                .split(';')
                .next()
                .unwrap_or("")
                .trim(),
            16,
        )
        .map_err(|error| format!("Winterbaume sent an invalid chunk size: {error}"))?;
        rest = &rest[line_end + 2..];
        if size == 0 {
            return Ok((status, decoded));
        }
        if rest.len() < size + 2 {
            return Err("Winterbaume sent a truncated chunk".into());
        }
        decoded.extend_from_slice(&rest[..size]);
        rest = &rest[size + 2..];
    }
}

fn percent_encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
}

/// Every key under `prefix`, with the prefix removed, following continuation
/// tokens so a listing past one page is not silently truncated.
fn s3_list(port: u16, prefix: &str) -> Result<Vec<String>, String> {
    let tag = |body: &str, name: &str| -> Option<String> {
        let open = format!("<{name}>");
        let start = body.find(&open)? + open.len();
        let end = body[start..].find(&format!("</{name}>"))? + start;
        Some(body[start..end].to_owned())
    };
    let mut keys = Vec::new();
    let mut token: Option<String> = None;
    loop {
        let mut target = format!("/{S3_BUCKET}?list-type=2&prefix={}", percent_encode(prefix));
        if let Some(token) = &token {
            target.push_str(&format!("&continuation-token={}", percent_encode(token)));
        }
        let (status, body) = s3_request(port, "GET", &target, &[])?;
        let body = String::from_utf8_lossy(&body).into_owned();
        if status != 200 {
            return Err(format!(
                "listing the archive returned HTTP {status}: {body}"
            ));
        }
        let mut rest = body.as_str();
        while let Some(start) = rest.find("<Key>") {
            let after = &rest[start + 5..];
            let end = after.find("</Key>").ok_or("a listed key was not closed")?;
            keys.push(
                after[..end]
                    .strip_prefix(prefix)
                    .unwrap_or(&after[..end])
                    .to_owned(),
            );
            rest = &after[end + 6..];
        }
        if tag(&body, "IsTruncated").as_deref() != Some("true") {
            keys.sort();
            return Ok(keys);
        }
        token = Some(
            tag(&body, "NextContinuationToken")
                .ok_or("a truncated listing named no continuation token")?,
        );
    }
}

/// The `logwrites` backend's data disk. ext4 writes every inode table at
/// `mkfs` time and the log copies them, so this stays small.
const LOGWRITES_DATA_SIZE: &str = "1G";
const LOGWRITES_DATA_BYTES: u64 = 1 << 30;

// The `dm-log-writes` on-disk format, as the kernel's target writes it: a
// super block in the first logical block, then one entry header per logical
// block, each write's data in the blocks right after its header. Sector and
// length fields count the data device's logical blocks.
const WRITE_LOG_MAGIC: u64 = 0x006A_7366_7773_6872;
const WRITE_LOG_VERSION: u64 = 1;
const LOG_FLUSH: u64 = 1 << 0;
const LOG_FUA: u64 = 1 << 1;
const LOG_DISCARD: u64 = 1 << 2;
const LOG_MARK: u64 = 1 << 3;

/// One entry of a `dm-log-writes` log.
#[derive(Clone, Debug, PartialEq, Eq)]
struct LoggedWrite {
    /// First logical block written, on the data device.
    sector: u64,
    /// Logical blocks written or discarded.
    sectors: u64,
    flags: u64,
    /// Where the written data starts in the log file, in bytes.
    data_at: u64,
    mark: Option<String>,
}

impl LoggedWrite {
    fn is_mark(&self) -> bool {
        self.flags & LOG_MARK != 0
    }

    fn carries_data(&self) -> bool {
        !self.is_mark() && self.sectors > 0
    }

    /// The entry as a scenario sees it: `m:<name>` for a mark, otherwise
    /// `W` ( a write ) or `D` ( a discard ) when it carries blocks, then `F`
    /// for a flush and `U` for FUA.
    fn kind(&self) -> String {
        if let Some(name) = &self.mark {
            return format!("m:{name}");
        }
        let mut kind = String::new();
        if self.sectors > 0 {
            kind.push(if self.flags & LOG_DISCARD != 0 {
                'D'
            } else {
                'W'
            });
        }
        if self.flags & LOG_FLUSH != 0 {
            kind.push('F');
        }
        if self.flags & LOG_FUA != 0 {
            kind.push('U');
        }
        kind
    }
}

/// A finished `logwrites` run: its log, and the root disk its replays boot.
struct WriteLog {
    path: PathBuf,
    block: u64,
    entries: Vec<LoggedWrite>,
    root_overlay: PathBuf,
    fs: LoggedFs,
}

fn read_u64(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap())
}

/// Parse a `dm-log-writes` log. Returns the logical block size and entries.
fn parse_write_log(
    log: &mut (impl std::io::Read + std::io::Seek),
) -> Result<(u64, Vec<LoggedWrite>), String> {
    use std::io::SeekFrom;
    let len = log
        .seek(SeekFrom::End(0))
        .map_err(|error| format!("cannot size the write log: {error}"))?;
    let mut read_at = |at: u64, buf: &mut [u8]| -> Result<(), String> {
        log.seek(SeekFrom::Start(at))
            .and_then(|_| log.read_exact(buf))
            .map_err(|error| format!("cannot read the write log at byte {at}: {error}"))
    };
    let mut super_block = [0u8; 28];
    read_at(0, &mut super_block)?;
    if read_u64(&super_block, 0) != WRITE_LOG_MAGIC {
        return Err("the write log has no dm-log-writes super block".into());
    }
    let version = read_u64(&super_block, 8);
    if version != WRITE_LOG_VERSION {
        return Err(format!(
            "the write log is version {version}, not {WRITE_LOG_VERSION}"
        ));
    }
    let count = read_u64(&super_block, 16);
    let block = u64::from(u32::from_le_bytes(super_block[24..28].try_into().unwrap()));
    if !(512..=65536).contains(&block) || !block.is_power_of_two() {
        return Err(format!(
            "the write log's block size {block} is not a block size"
        ));
    }
    let mut entries = Vec::with_capacity(count.min(1 << 20) as usize);
    let mut at = block;
    let mut header = vec![0u8; block as usize];
    for index in 0..count {
        if at + block > len {
            return Err(format!(
                "the write log ends inside entry {index} of {count}"
            ));
        }
        read_at(at, &mut header)?;
        at += block;
        let (sector, sectors, flags, data_len) = (
            read_u64(&header, 0),
            read_u64(&header, 8),
            read_u64(&header, 16),
            read_u64(&header, 24),
        );
        let mut mark = None;
        let data_at = at;
        if flags & LOG_MARK != 0 {
            let end = 32usize
                .checked_add(data_len as usize)
                .filter(|end| *end <= header.len())
                .ok_or_else(|| {
                    format!("write log entry {index} has a mark longer than its block")
                })?;
            mark = Some(String::from_utf8_lossy(&header[32..end]).into_owned());
        } else if data_len != 0 {
            return Err(format!(
                "write log entry {index} carries inline data, which this reader does not replay"
            ));
        } else if flags & LOG_DISCARD == 0 {
            at = sectors
                .checked_mul(block)
                .and_then(|bytes| at.checked_add(bytes))
                .filter(|end| *end <= len)
                .ok_or_else(|| format!("write log entry {index}'s data runs past the log"))?;
        }
        entries.push(LoggedWrite {
            sector,
            sectors,
            flags,
            data_at,
            mark,
        });
    }
    Ok((block, entries))
}

/// Which of the writes no flush had yet made durable a device state keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keep {
    /// Every one, in order: the cache had written everything back.
    All,
    /// None of them: the cache lost all it held.
    None,
    /// An arbitrary subset, drawn from this seed: the cache wrote some back,
    /// in whatever order it chose.
    Random(u64),
}

/// What one device state was built from.
#[derive(Debug, Default, PartialEq, Eq)]
struct DeviceState {
    /// Entries a flush or FUA had made durable before the point.
    durable: usize,
    /// Writes before the point that nothing had made durable.
    volatile: usize,
    /// Of those, the ones this state keeps.
    kept: usize,
}

/// Choose the entries a device with a volatile write cache can hold after
/// losing power once the first `point` entries had completed.
///
/// `dm-log-writes` logs a write that is neither flush nor FUA only when a
/// flush completes, together with every such write that completed before it,
/// and logs a FUA write as soon as it completes. So an entry before the last
/// flush in `entries[..point]` is durable ( the flush covered it ), a FUA
/// write is durable wherever it is, and every other write after that flush,
/// including the flush's own data unless it was also FUA, is in the cache: it
/// may be on the medium or not, independently of the others.
fn crash_state(entries: &[LoggedWrite], point: usize, keep: Keep) -> (Vec<usize>, DeviceState) {
    let point = point.min(entries.len());
    let barrier = entries[..point]
        .iter()
        .rposition(|entry| entry.flags & LOG_FLUSH != 0);
    let mut chosen = Vec::new();
    let mut state = DeviceState::default();
    for (index, entry) in entries[..point].iter().enumerate() {
        if !entry.carries_data() {
            continue;
        }
        let durable = barrier.is_some_and(|barrier| index < barrier) || entry.flags & LOG_FUA != 0;
        if durable {
            state.durable += 1;
            chosen.push(index);
            continue;
        }
        state.volatile += 1;
        let kept = match keep {
            Keep::All => true,
            Keep::None => false,
            Keep::Random(seed) => {
                // splitmix64 of ( seed, which volatile write ): reproducible
                // from the seed, and well mixed even for seeds 0, 1, 2.
                let mut z =
                    seed.wrapping_add((state.volatile as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                (z ^ (z >> 31)) >> 63 == 1
            }
        };
        if kept {
            state.kept += 1;
            chosen.push(index);
        }
    }
    (chosen, state)
}

/// Write the chosen entries, in log order, onto a zeroed device image.
fn build_device(
    log: &WriteLog,
    chosen: &[usize],
    device: &Path,
    device_bytes: u64,
) -> Result<(), String> {
    use std::os::unix::fs::FileExt as _;
    let source =
        File::open(&log.path).map_err(|error| format!("cannot open the write log: {error}"))?;
    let target = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(device)
        .map_err(|error| format!("cannot create {}: {error}", device.display()))?;
    target
        .set_len(device_bytes)
        .map_err(|error| format!("cannot size {}: {error}", device.display()))?;
    const CHUNK: u64 = 4 << 20;
    let mut buffer = vec![0u8; CHUNK as usize];
    for &index in chosen {
        let entry = &log.entries[index];
        let start = entry.sector * log.block;
        let bytes = entry.sectors * log.block;
        if start + bytes > device_bytes {
            return Err(format!(
                "write log entry {index} writes past the {device_bytes}-byte device"
            ));
        }
        let discard = entry.flags & LOG_DISCARD != 0;
        let mut done = 0;
        while done < bytes {
            let step = (bytes - done).min(CHUNK) as usize;
            if discard {
                buffer[..step].fill(0);
            } else {
                source
                    .read_exact_at(&mut buffer[..step], entry.data_at + done)
                    .map_err(|error| format!("cannot read write log entry {index}: {error}"))?;
            }
            target
                .write_all_at(&buffer[..step], start + done)
                .map_err(|error| format!("cannot write {}: {error}", device.display()))?;
            done += step as u64;
        }
    }
    Ok(())
}

fn image_path(variable: &str, default: &str) -> PathBuf {
    std::env::var_os(variable).map_or_else(|| PathBuf::from(default), PathBuf::from)
}

fn require_file(path: &Path, subject: &str) -> Result<(), String> {
    if path.is_file() {
        Ok(())
    } else {
        Err(format!(
            "{subject} '{}' is missing; run this scenario through scripts/gate-filesystems.sh",
            path.display()
        ))
    }
}

fn qemu_binary() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "qemu-system-x86_64"
    } else if cfg!(target_arch = "aarch64") {
        "qemu-system-aarch64"
    } else {
        "qemu-system-unsupported"
    }
}

fn qemu_machine() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "q35"
    } else {
        "virt,gic-version=host"
    }
}

fn guest_console() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "ttyS0"
    } else {
        "ttyAMA0"
    }
}

/// The root disk's device name, given how many block devices the guest has.
/// The root disk is always declared first.
fn guest_root_device(block_devices: usize) -> String {
    if cfg!(target_arch = "x86_64") {
        "/dev/vda".to_owned()
    } else {
        // QEMU's ARM virtio-mmio transports are enumerated in reverse command
        // order: the first declared block device takes the last letter, vdb
        // beside one data disk and vdc beside a data disk and a log disk.
        let last = b'a' + u8::try_from(block_devices - 1).expect("a handful of disks");
        format!("/dev/vd{}", last as char)
    }
}

fn guest_block_device(drive: &str) -> String {
    if cfg!(target_arch = "x86_64") {
        format!("virtio-blk-pci,drive={drive},serial={drive}")
    } else {
        format!("virtio-blk-device,drive={drive},serial={drive}")
    }
}

fn guest_net_device() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "virtio-net-pci,netdev=net0"
    } else {
        "virtio-net-device,netdev=net0"
    }
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

fn s3_environment(port: u16) -> String {
    format!(
        "AWS_ACCESS_KEY_ID=yesno-e2e AWS_SECRET_ACCESS_KEY=yesno-e2e AWS_DEFAULT_REGION=us-east-1 AWS_ALLOW_HTTP=true AWS_ENDPOINT=http://10.0.2.2:{port} AWS_VIRTUAL_HOSTED_STYLE_REQUEST=false"
    )
}

/// Reclamation runs every two seconds when a window is configured, so a
/// scenario waits seconds for a sweep rather than the hourly default.
const RETENTION_INTERVAL_SECS: u64 = 2;

fn archive_service(port: u16, retention_secs: usize, base_interval_secs: usize) -> String {
    let mut retention = if retention_secs == 0 {
        String::new()
    } else {
        format!(
            " --retention-window {retention_secs}s --retention-min-bases 1 --retention-interval-secs {RETENTION_INTERVAL_SECS}"
        )
    };
    if base_interval_secs != 0 {
        retention.push_str(&format!(" --base-interval {base_interval_secs}s"));
    }
    format!(
        r#"[Unit]
Description=yesno E2E archive sidecar
Requires=yesnod.service
After=yesnod.service network-online.target

[Service]
Type=simple
Environment=AWS_ACCESS_KEY_ID=yesno-e2e
Environment=AWS_SECRET_ACCESS_KEY=yesno-e2e
Environment=AWS_DEFAULT_REGION=us-east-1
Environment=AWS_ALLOW_HTTP=true
Environment=AWS_ENDPOINT=http://10.0.2.2:{port}
Environment=AWS_VIRTUAL_HOSTED_STYLE_REQUEST=false
ExecStart=/usr/local/bin/yesno-archive --endpoint unix:///run/yesno/control.sock --store s3://{S3_BUCKET}/{S3_PREFIX} --work-dir /var/lib/yesno-archive --snapshot-mode server --direct-snapshot-path{retention}
Restart=no
TimeoutStopSec=45
"#
    )
}

fn archive_stats_object(stats: ArchiveStats) -> MontyObject {
    dict(vec![
        ("base_generation", int_obj(stats.base_generation)),
        ("event_sequence", int_obj(stats.event_sequence)),
        ("term", int_obj(u64::from(stats.term))),
        ("cursor_total", int_obj(stats.cursor_total)),
        ("base_ready", MontyObject::Bool(stats.base_ready)),
    ])
}

fn restore_stats_object(stats: RestoreStats) -> MontyObject {
    dict(vec![
        ("base_generation", int_obj(stats.base_generation)),
        ("checkpoint", int_obj(stats.checkpoint_version)),
        ("recovered", int_obj(stats.recovered_version)),
        ("shards", int_obj(stats.shards)),
        ("bytes", int_obj(stats.bytes)),
    ])
}

fn completion_field(output: &str, name: &str) -> Result<u64, String> {
    let prefix = format!("{name}=");
    output
        .split_whitespace()
        .find_map(|field| field.strip_prefix(&prefix))
        .ok_or_else(|| format!("restore completion omitted {name}: {output}"))?
        .parse()
        .map_err(|error| format!("restore completion has an invalid {name}: {error}"))
}

fn parse_restore_stats(output: &str) -> Result<RestoreStats, String> {
    Ok(RestoreStats {
        base_generation: completion_field(output, "base")?,
        checkpoint_version: completion_field(output, "checkpoint")?,
        recovered_version: completion_field(output, "recovered")?,
        shards: completion_field(output, "shards")?,
        bytes: completion_field(output, "bytes")?,
    })
}

fn make_server_config(data_dir: &str, journal_dir: &str, provider: &str) -> String {
    format!(
        r#"[server]
role = "leader"
data_dir = "{data_dir}"
shutdown_grace_secs = 5

[server.flight]
listen = "0.0.0.0:50051"

[server.control]
listen = "0.0.0.0:50052"
unix_socket = "/run/yesno/control.sock"
unix_socket_mode = "0660"
journal_dir = "{journal_dir}"

[server.snapshot]
{provider}

[server.metrics]
listen = ""

[db]
shards = 1

[db.checkpoint]
interval_secs = 3600

[[auth.rule]]
channel = "hostnossl"
principal = "all"
address = "all"
capability = "control-read"
action = "allow"

[[auth.rule]]
channel = "hostnossl"
principal = "all"
address = "all"
capability = "control-admin"
action = "allow"

[[auth.rule]]
channel = "hostnossl"
principal = "all"
address = "all"
capability = "replication"
action = "allow"

[[auth.rule]]
channel = "local"
principal = "uid:0"
address = "all"
capability = "control-read"
action = "allow"

[[auth.rule]]
channel = "local"
principal = "uid:0"
address = "all"
capability = "replication"
action = "allow"
"#,
    )
}

fn server_config(backend: Backend, wal_cap: usize) -> Result<String, String> {
    let provider = match backend {
        Backend::Zfs => {
            "backend = \"zfs\"\nzfs_dataset = \"yesno-e2e\"\nallow_direct_path = true\nlease_ttl_secs = 300"
        }
        Backend::Btrfs => {
            "backend = \"btrfs\"\nbtrfs_snapshot_dir = \"/mnt/yesno/snapshots\"\nallow_direct_path = true\nlease_ttl_secs = 300"
        }
        Backend::LogWrites(_) => "backend = \"disabled\"",
        Backend::Lvm => {
            "backend = \"lvm\"\nallow_direct_path = true\nlease_ttl_secs = 300\n\n[server.snapshot.lvm]\nsource_mount = \"/mnt/yesno/data\"\nvolume_group = \"yesno-e2e\"\nlogical_volume = \"data\"\nmount_dir = \"/mnt/yesno/snapshots\"\nfilesystem = \"ext4\"\nsnapshot_size_gib = 1\noperation_timeout_secs = 30"
        }
    };
    let config = make_server_config(backend.data_dir(), CONTROL_JOURNAL_DIR, provider);
    if wal_cap == 0 {
        return Ok(config);
    }
    // A hard WAL cap is what lets a scenario force a second base generation
    // the way production does: commit past the cap while the sidecar is down,
    // so its reconnect cannot bridge the gap and must re-root. Refused rather
    // than skipped when the anchor line is missing, because a cap that is
    // silently not applied shows up only as a second base that never comes.
    const ANCHOR: &str = "interval_secs = 3600\n";
    if !config.contains(ANCHOR) {
        return Err(format!(
            "cannot apply wal_cap: the server configuration has no `{}` line",
            ANCHOR.trim_end()
        ));
    }
    Ok(config.replacen(
        ANCHOR,
        &format!("{ANCHOR}wal_bytes = {wal_cap}\nmax_wal_bytes = {wal_cap}\n"),
        1,
    ))
}

fn restored_server_config(backend: Backend) -> String {
    make_server_config(
        backend.restore_dir(),
        "/var/lib/yesno-restored-control",
        "backend = \"disabled\"",
    )
}

impl FilesystemState {
    fn runtime(&mut self) -> Result<&tokio::runtime::Runtime, String> {
        if self.runtime.is_none() {
            self.runtime =
                Some(tokio::runtime::Runtime::new().map_err(|error| {
                    format!("cannot start the filesystem E2E runtime: {error}")
                })?);
        }
        Ok(self.runtime.as_ref().expect("runtime was installed"))
    }

    fn vm(&self) -> Result<&Vm, String> {
        self.vm
            .as_ref()
            .ok_or("no filesystem guest; call fs_prepare() first".to_owned())
    }

    fn vm_mut(&mut self) -> Result<&mut Vm, String> {
        self.vm
            .as_mut()
            .ok_or("no filesystem guest; call fs_prepare() first".to_owned())
    }

    fn prepare(
        &mut self,
        root: &Path,
        backend: Backend,
        isolate_mounts: bool,
        wal_cap: usize,
    ) -> Result<(), String> {
        if isolate_mounts && backend != Backend::Lvm {
            // ZFS materializes through a kernel automount the daemon triggers
            // itself, and Btrfs materializes no mount at all, so neither can
            // show anything about propagation across a namespace boundary.
            return Err(format!(
                "fs_prepare(): isolate_mounts is only meaningful for 'lvm', not '{}'",
                backend.name()
            ));
        }
        if self.vm.is_some() {
            return Err("a filesystem guest is already running".into());
        }
        let kvm = Path::new("/dev/kvm");
        if !kvm.exists() {
            return Err("/dev/kvm is not available inside the harness container".into());
        }
        File::open(kvm).map_err(|error| format!("/dev/kvm is not usable: {error}"))?;

        let base = image_path("YESNO_E2E_GUEST_IMAGE", "/opt/yesno-e2e/guest.qcow2");
        let kernel = image_path("YESNO_E2E_GUEST_KERNEL", "/opt/yesno-e2e/vmlinuz");
        require_file(&base, "guest image")?;
        require_file(&kernel, "guest kernel")?;

        let overlay = root.join(format!("{}-root.qcow2", backend.name()));
        let data = root.join(format!("{}-data.raw", backend.name()));
        // Every byte written to the logged device is copied into the log, so
        // its data disk is small: `mkfs.ext4` writes every inode table up
        // front, and a 4 GiB disk would log 64 MiB of them before the daemon
        // starts.
        let logged = match backend {
            Backend::LogWrites(fs) => Some(fs),
            _ => None,
        };
        let data_size = if logged.is_some() {
            LOGWRITES_DATA_SIZE
        } else {
            "4G"
        };
        let log_disk = logged.map(|_| root.join(format!("{}-log.raw", backend.name())));
        if let Some(log_disk) = &log_disk {
            checked_output(
                "qemu-img log disk creation",
                Command::new("qemu-img")
                    .args(["create", "-f", "raw"])
                    .arg(log_disk)
                    .arg("8G")
                    .output()
                    .map_err(|error| format!("cannot start qemu-img: {error}"))?,
            )?;
        }
        checked_output(
            "qemu-img root overlay creation",
            Command::new("qemu-img")
                .args(["create", "-f", "qcow2", "-F", "qcow2", "-b"])
                .arg(&base)
                .arg(&overlay)
                .output()
                .map_err(|error| format!("cannot start qemu-img: {error}"))?,
        )?;
        checked_output(
            "qemu-img data disk creation",
            Command::new("qemu-img")
                .args(["create", "-f", "raw"])
                .arg(&data)
                .arg(data_size)
                .output()
                .map_err(|error| format!("cannot start qemu-img: {error}"))?,
        )?;

        self.boot(
            root,
            backend,
            GuestDisks {
                root: &overlay,
                data: &data,
                log: log_disk.as_deref(),
            },
            HostPorts::allocate()?,
        )?;
        self.nodes = [Some(NodeRole::Leader), None];
        let setup: String = match backend {
            Backend::Zfs => {
                "modprobe zfs && zpool create -f -m /var/lib/yesno yesno-e2e /dev/disk/by-id/virtio-data && zfs set snapdir=visible yesno-e2e && zfs create -o mountpoint=/var/lib/yesno-restore yesno-e2e/restore".to_owned()
            }
            // `user_subvol_rm_allowed` is not decoration: without it an
            // unprivileged owner can create a subvolume but never delete one,
            // so lease release and startup reconciliation would both fail.
            Backend::Btrfs => {
                "modprobe btrfs && mkfs.btrfs -f /dev/disk/by-id/virtio-data && mkdir -p /mnt/yesno && mount -o user_subvol_rm_allowed /dev/disk/by-id/virtio-data /mnt/yesno && btrfs subvolume create /mnt/yesno/data && mkdir -p /mnt/yesno/snapshots".to_owned()
            }
            Backend::Lvm => {
                "modprobe dm_snapshot && pvcreate -ff -y /dev/disk/by-id/virtio-data && vgcreate yesno-e2e /dev/disk/by-id/virtio-data && lvcreate -L 2G -n data yesno-e2e && mkfs.ext4 -q /dev/yesno-e2e/data && mkdir -p /mnt/yesno/data /mnt/yesno/snapshots && mount /dev/yesno-e2e/data /mnt/yesno/data".to_owned()
            }
            Backend::LogWrites(fs) => format!(
                "modprobe dm-log-writes && dmsetup create logged --table \"0 $(blockdev --getsz /dev/disk/by-id/virtio-data) log-writes /dev/disk/by-id/virtio-data /dev/disk/by-id/virtio-log\" && {} && {}",
                fs.make(),
                fs.verify()
            ),
        };
        self.vm_mut()?.command(&setup)?;
        // The listeners' ports lie inside Linux's default ephemeral range,
        // 32768-60999, so an outbound connection -- the sidecar's to S3, a CLI
        // call -- can hold one as its local port when a daemon restarts, and
        // the bind fails with "Address already in use". A restore drill hit it
        // on node 1's control port. Reserving them is the remedy a deployment
        // uses too. In `sysctl.d` as well, because a power cut reboots.
        let ports: Vec<String> = NODE_GUEST_PORTS
            .iter()
            .flat_map(|(flight, control)| [flight.to_string(), control.to_string()])
            .collect();
        self.vm_mut()?.command(&format!(
            "printf 'net.ipv4.ip_local_reserved_ports = {ports}\\n' > /etc/sysctl.d/90-yesno-ports.conf && sysctl -q -w net.ipv4.ip_local_reserved_ports={ports}",
            ports = ports.join(",")
        ))?;
        // The daemon owns its runtime and journal directories because it can
        // no longer create them under a root-owned /var/lib.
        self.vm_mut()?.command(&format!(
            "useradd --system --no-create-home --shell /usr/sbin/nologin {DAEMON_USER} && install -d -m 0755 -o {DAEMON_USER} -g {DAEMON_USER} /run/yesno /var/lib/yesno-control /var/lib/yesno-restored-control"
        ))?;
        self.vm_mut()?.command(&backend.delegation())?;
        let config = shell_quote(&server_config(backend, wal_cap)?);
        self.vm_mut()?.command(&format!(
            "install -d -m 0755 /etc/yesno && printf %s {config} > /etc/yesno/yesnod.toml"
        ))?;
        // The daemon is denied every capability for every backend, so a
        // provider that cannot work under delegation fails here rather than
        // silently passing because the gate handed it root.
        //
        // The control socket's mode is load-bearing for LVM. A root agent
        // whose bounding set holds only CAP_SYS_ADMIN has no CAP_DAC_OVERRIDE,
        // so a socket the daemon owns is unreachable to it through the "other"
        // class. `server.control.unix_socket_mode` and the supplementary group
        // below are what let the two processes share it; leaving the mode to
        // the daemon's umask is what made this fail when the daemon first
        // stopped running as root.
        // `PrivateMounts=yes` gives the daemon its own mount namespace with
        // slave propagation, which is what a container gets from Docker's
        // `bind-propagation=rslave` or Kubernetes' `mountPropagation:
        // HostToContainer`. The daemon must be started *before* any lease
        // mount exists, because a namespace only receives mounts made after it
        // was created — a namespace created later just inherits a copy of the
        // table and would see the mount whatever its propagation says.
        let isolation = if isolate_mounts {
            "\\nPrivateMounts=yes"
        } else {
            ""
        };
        self.vm_mut()?.command(&format!(
            "install -d /etc/systemd/system/yesnod.service.d && printf '[Service]\\nUser={DAEMON_USER}\\nGroup={DAEMON_USER}\\nCapabilityBoundingSet=\\nNoNewPrivileges=true{isolation}\\n' > /etc/systemd/system/yesnod.service.d/unprivileged.conf && systemctl daemon-reload"
        ))?;
        if backend == Backend::Lvm {
            self.vm_mut()?.command(&format!(
                "install -d /etc/systemd/system/yesno-snapshot-agent.service.d && printf '[Service]\\nSupplementaryGroups={DAEMON_USER}\\n' > /etc/systemd/system/yesno-snapshot-agent.service.d/socket-group.conf && systemctl daemon-reload"
            ))?;
        }
        // A deployment's configuration is on disk before its daemon runs, so a
        // power cut can take what the daemon was doing and never the config
        // file. Without this, `fs_power_cut` before anything else synced the
        // guest booted a `yesnod` with no `data_dir` -- found by
        // `filesystems/soak.py`, whose first cut came before any writer ran.
        self.vm_mut()?.command("sync")?;
        self.vm_mut()?.command("systemctl start yesnod.service")?;
        if backend == Backend::Lvm {
            self.vm_mut()?
                .command("systemctl start yesno-snapshot-agent.service")?;
        }
        self.wait_server(SERVER_WAIT)
    }

    /// Start QEMU on existing disks and wait for the guest's console.
    ///
    /// Separate from [`Self::prepare`] so a power cut can boot the same root
    /// overlay and data disk again. Every boot after the first writes its own
    /// logs and console socket, since the first ones were opened `create_new`
    /// and are the record of what happened before the cut.
    fn boot(
        &mut self,
        root: &Path,
        backend: Backend,
        disks: GuestDisks<'_>,
        ports: HostPorts,
    ) -> Result<(), String> {
        let GuestDisks {
            root: overlay,
            data,
            log: log_disk,
        } = disks;
        let kernel = image_path("YESNO_E2E_GUEST_KERNEL", "/opt/yesno-e2e/vmlinuz");
        let suffix = match self.boots {
            0 => String::new(),
            n => format!("-boot{n}"),
        };
        self.boots += 1;
        let log = root.join(format!("{}-serial{suffix}.log", backend.name()));
        let qemu_log = root.join(format!("{}-qemu{suffix}.log", backend.name()));
        let serial_socket = root.join(format!("{}-console{suffix}.sock", backend.name()));
        let process_log = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&qemu_log)
            .map_err(|error| format!("cannot create QEMU process log: {error}"))?;
        let process_err = process_log
            .try_clone()
            .map_err(|error| format!("cannot clone QEMU process log: {error}"))?;
        let forwarding = ports.forwarding();
        let chardev = format!(
            "socket,id=console,path={},server=on,wait=on",
            serial_socket.display()
        );
        let append = format!(
            "root={} rootfstype=ext4 rw rootwait console={} net.ifnames=0 biosdevname=0 systemd.show_status=yes",
            guest_root_device(if log_disk.is_some() { 3 } else { 2 }),
            guest_console()
        );
        let root_device = guest_block_device("root");
        let data_device = guest_block_device("data");
        let mut log_drive = Vec::new();
        if let Some(log_disk) = log_disk {
            log_drive.extend([
                "-drive".to_owned(),
                format!("if=none,id=log,file={},format=raw", log_disk.display()),
                "-device".to_owned(),
                guest_block_device("log"),
            ]);
        }
        let mut child = Command::new(qemu_binary())
            .args(["-machine", qemu_machine(), "-accel", "kvm", "-cpu", "host"])
            .args([
                "-m", "2048", "-smp", "2", "-display", "none", "-monitor", "none", "-chardev",
            ])
            .arg(&chardev)
            .args(["-serial", "chardev:console"])
            .arg("-kernel")
            .arg(&kernel)
            .arg("-append")
            .arg(append)
            .args([
                "-drive",
                &format!("if=none,id=root,file={},format=qcow2", overlay.display()),
            ])
            .args(["-device", &root_device])
            .args([
                "-drive",
                &format!("if=none,id=data,file={},format=raw", data.display()),
            ])
            .args(["-device", &data_device])
            .args(&log_drive)
            .args(["-netdev", &forwarding, "-device", guest_net_device()])
            .args(["-no-reboot"])
            .stdout(Stdio::from(process_log))
            .stderr(Stdio::from(process_err))
            .spawn()
            .map_err(|error| format!("cannot start {}: {error}", qemu_binary()))?;
        let console = match GuestConsole::connect(&serial_socket, log.clone(), GUEST_WAIT) {
            Ok(console) => console,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                let qemu = std::fs::read_to_string(&qemu_log).unwrap_or_default();
                return Err(format!("{error}\nQEMU process log:\n{qemu}"));
            }
        };
        self.vm = Some(Vm {
            child,
            ports,
            console,
            log,
            qemu_log,
            backend,
            overlay: overlay.to_owned(),
            data: data.to_owned(),
            log_disk: log_disk.map(Path::to_owned),
        });

        self.vm_mut()?
            .command("test -b /dev/disk/by-id/virtio-data")?;
        self.vm_mut()?.command(
            "ip link set eth0 up && ip address replace 10.0.2.15/24 dev eth0 && ip route replace default via 10.0.2.2",
        )?;
        Ok(())
    }

    fn endpoint(&self) -> Result<String, String> {
        self.node_endpoint(0)
    }

    fn wait_server(&mut self, timeout: Duration) -> Result<(), String> {
        self.wait_node(0, timeout)
    }

    fn node_endpoint(&self, node: usize) -> Result<String, String> {
        Ok(format!(
            "http://127.0.0.1:{}",
            self.vm()?.ports.control[node]
        ))
    }

    /// The node's control-plane projection: role, term, and whether its
    /// database is open.
    fn node_snapshot(&mut self, node: usize) -> Result<pb::StateSnapshot, String> {
        let endpoint = self.node_endpoint(node)?;
        self.runtime()?
            .block_on(async {
                let channel = tokio::time::timeout(
                    Duration::from_secs(2),
                    Channel::from_shared(endpoint)?.connect(),
                )
                .await
                .map_err(|_| "connection attempt timed out")??;
                Ok::<_, Box<dyn std::error::Error + Send + Sync>>(
                    ControlPlaneClient::new(channel)
                        .get_snapshot(pb::GetSnapshotRequest {})
                        .await?
                        .into_inner(),
                )
            })
            .map_err(|error| error.to_string())
    }

    /// Wait until node `node` serves what its role promises: a leader its
    /// open database, a follower reads. A follower's role is in its control
    /// journal from an earlier process too, so reads are what show this
    /// process is following.
    fn wait_node(&mut self, node: usize, timeout: Duration) -> Result<(), String> {
        let role = self.nodes[node].unwrap_or(NodeRole::Leader);
        let unit = NODE_LAYOUT[node].unit;
        let deadline = Instant::now() + timeout;
        loop {
            let last_error = match self.node_snapshot(node) {
                Ok(snapshot) => match role {
                    NodeRole::Leader if snapshot.database_open => return Ok(()),
                    NodeRole::Leader => "database is not open".to_owned(),
                    NodeRole::Follower(_) if snapshot.role == pb::Role::Follower as i32 => {
                        let probe = format!(
                            "yesno --endpoint http://127.0.0.1:{} count 0 >/dev/null 2>&1 && echo serving || echo not",
                            NODE_GUEST_PORTS[node].0
                        );
                        if self.vm_mut()?.command(&probe)?.trim() == "serving" {
                            return Ok(());
                        }
                        "the follower does not serve reads yet".to_owned()
                    }
                    NodeRole::Follower(_) => format!("role is {:?}", snapshot.role()),
                },
                Err(error) => error,
            };
            if Instant::now() >= deadline {
                let _ = self.vm_mut()?.command(&format!(
                    "cat /sys/class/net/eth0/operstate || true; cat /proc/net/fib_trie || true; cat /proc/net/tcp /proc/net/tcp6 || true; systemctl status {unit} --no-pager -l || true; journalctl -u {unit} --no-pager -n 80 || true"
                ));
                return Err(format!(
                    "node {node} ( {unit} ) did not become ready in the guest; last error: {last_error}\n{}",
                    self.vm()?.diagnostics()
                ));
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    fn node_index(node: usize) -> Result<usize, String> {
        if node < NODE_LAYOUT.len() {
            Ok(node)
        } else {
            Err(format!("node {node} does not exist; nodes are 0 and 1"))
        }
    }

    /// Write node `node`'s configuration as `role`, creating node 1's unit
    /// the first time. Does not start or restart it.
    fn configure_node(&mut self, node: usize, role: NodeRole) -> Result<(), String> {
        let node = Self::node_index(node)?;
        if let NodeRole::Follower(leader) = role {
            if leader == node || Self::node_index(leader).is_err() {
                return Err(format!("node {node} cannot follow node {leader}"));
            }
        }
        let backend = self.vm()?.backend;
        if matches!(backend, Backend::LogWrites(_)) {
            return Err("a logwrites guest runs one node".into());
        }
        let config = shell_quote(&node_config(backend, node, role)?);
        if node == 1 && self.nodes[1].is_none() {
            self.vm_mut()?.command(&format!(
                "sed 's#/etc/yesno/yesnod.toml#/etc/yesno/yesnod-1.toml#' /etc/systemd/system/yesnod.service > /etc/systemd/system/yesnod-1.service && rm -rf /etc/systemd/system/yesnod-1.service.d && cp -r /etc/systemd/system/yesnod.service.d /etc/systemd/system/yesnod-1.service.d && install -d -m 0755 -o {DAEMON_USER} -g {DAEMON_USER} {NODE1_DATA_DIR} {} && systemctl daemon-reload",
                NODE_LAYOUT[1].journal
            ))?;
        }
        // Durable before the daemon reads it, as in `fs_prepare`.
        self.vm_mut()?.command(&format!(
            "printf %s {config} > {} && sync",
            NODE_LAYOUT[node].config
        ))?;
        self.nodes[node] = Some(role);
        Ok(())
    }

    fn configured(&self, node: usize) -> Result<(usize, NodeRole), String> {
        let node = Self::node_index(node)?;
        let role = self.nodes[node]
            .ok_or_else(|| format!("node {node} is not configured; fs_node_configure() it"))?;
        Ok((node, role))
    }

    fn start_node(&mut self, node: usize) -> Result<(), String> {
        let node = self.launch_node(node)?;
        self.wait_node(node, SERVER_WAIT)
    }

    /// Start node `node`'s unit without waiting for it.
    fn launch_node(&mut self, node: usize) -> Result<usize, String> {
        let (node, _) = self.configured(node)?;
        let unit = NODE_LAYOUT[node].unit;
        self.vm_mut()?.command(&format!(
            "install -d -m 0755 -o {DAEMON_USER} -g {DAEMON_USER} /run/yesno && (systemctl reset-failed {unit} >/dev/null 2>&1 || true) && systemctl start {unit}"
        ))?;
        Ok(node)
    }

    fn stop_node(&mut self, node: usize) -> Result<(), String> {
        let (node, _) = self.configured(node)?;
        let unit = NODE_LAYOUT[node].unit;
        self.vm_mut()?.command(&format!("systemctl stop {unit}"))?;
        if node == 0 {
            self.lease = None;
        }
        Ok(())
    }

    fn kill_node(&mut self, node: usize) -> Result<(), String> {
        let (node, _) = self.configured(node)?;
        let unit = NODE_LAYOUT[node].unit;
        self.vm_mut()?.command(&format!(
            "systemctl kill --kill-who=main --signal=KILL {unit} && until systemctl is-failed --quiet {unit}; do sleep 0.1; done"
        ))?;
        if node == 0 {
            self.lease = None;
        }
        Ok(())
    }

    /// Empty a stopped node's data directory, so it can bootstrap again as
    /// a new standby: the operator guide's way to rejoin an old leader.
    fn wipe_node(&mut self, node: usize) -> Result<(), String> {
        let (node, _) = self.configured(node)?;
        let unit = NODE_LAYOUT[node].unit;
        let backend = self.vm()?.backend;
        let dir = node_data_dir(backend, node);
        let output = self.vm_mut()?.command(&format!(
            "if systemctl is-active --quiet {unit}; then echo running; else find {dir} -mindepth 1 -maxdepth 1 ! -name lost+found -exec rm -rf {{}} + && echo wiped; fi"
        ))?;
        match output.trim() {
            "wiped" => Ok(()),
            "running" => Err(format!("node {node} is running; stop it before wiping")),
            other => Err(format!("wiping node {node} printed {other:?}")),
        }
    }

    /// Promote a follower the way the operator guide does, with SIGUSR1,
    /// wait until it serves as leader under a higher term, and rewrite its
    /// configuration as leader so a restart keeps the role.
    fn promote_node(&mut self, node: usize) -> Result<u32, String> {
        let (node, role) = self.configured(node)?;
        if role == NodeRole::Leader {
            return Err(format!("node {node} is already the leader"));
        }
        let unit = NODE_LAYOUT[node].unit;
        let before = self.node_snapshot(node)?.term;
        self.vm_mut()?.command(&format!(
            "systemctl kill --kill-who=main --signal=USR1 {unit}"
        ))?;
        let deadline = Instant::now() + SERVER_WAIT;
        loop {
            match self.node_snapshot(node) {
                Ok(snapshot)
                    if snapshot.role == pb::Role::Leader as i32
                        && snapshot.database_open
                        && snapshot.term > before =>
                {
                    self.configure_node(node, NodeRole::Leader)?;
                    return Ok(snapshot.term);
                }
                result => {
                    if Instant::now() >= deadline {
                        let _ = self
                            .vm_mut()?
                            .command(&format!("journalctl -u {unit} --no-pager -n 60 || true"));
                        return Err(format!(
                            "node {node} did not become leader above term {before}; last: {result:?}\n{}",
                            self.vm()?.diagnostics()
                        ));
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    /// Wait until node `node` reads `want` for `key`, and return what it read
    /// last: a follower is behind by design, so equality is awaited, and the
    /// scenario judges what is left at the deadline.
    fn await_get(&mut self, node: usize, key: u64, want: &[u64]) -> Result<Vec<u64>, String> {
        let node = Self::node_index(node)?;
        let deadline = Instant::now() + SERVER_WAIT;
        loop {
            // A read can fail while a standby has not yet received the key
            // or is still bootstrapping; that is "not yet", like a short one.
            let read = self.vm_mut()?.command(&format!(
                "yesno --endpoint http://127.0.0.1:{} get {key} 2>/tmp/yesno-e2e-await.err || {{ cat /tmp/yesno-e2e-await.err; echo __YESNO_E2E_GET_FAILED__; }}",
                NODE_GUEST_PORTS[node].0
            ))?;
            let got = if read.contains("__YESNO_E2E_GET_FAILED__") {
                Err(read
                    .replace("__YESNO_E2E_GET_FAILED__", "")
                    .trim()
                    .to_owned())
            } else {
                read.lines()
                    .filter(|line| !line.trim().is_empty())
                    .map(|line| line.trim().parse::<u64>())
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|error| format!("yesno get printed something else: {error}: {read}"))
            };
            match got {
                Ok(got) if got == want => return Ok(got),
                Ok(got) if Instant::now() >= deadline => return Ok(got),
                Err(error) if Instant::now() >= deadline => {
                    let journal = self.vm_mut()?.command(&format!(
                        "journalctl -u {} --no-pager | grep -v -e 'already open' -e AlreadyOpen -e 'connected leader' -e 'time.busy' | tail -n 80 || true",
                        NODE_LAYOUT[node].unit
                    ))?;
                    return Err(format!(
                        "node {node} never read key {key}: {error}\n{journal}"
                    ));
                }
                _ => {}
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    fn checkpoint(&mut self, node: usize) -> Result<u64, String> {
        let endpoint = self.node_endpoint(Self::node_index(node)?)?;
        self.runtime()?
            .block_on(async move {
                let channel = Channel::from_shared(endpoint)?.connect().await?;
                Ok::<_, Box<dyn std::error::Error + Send + Sync>>(
                    ControlPlaneClient::new(channel)
                        .checkpoint(pb::CheckpointRequest {})
                        .await?
                        .into_inner()
                        .watermark,
                )
            })
            .map_err(|error| error.to_string())
    }

    fn begin_snapshot(&mut self) -> Result<(String, usize, u64, bool), String> {
        if self.lease.is_some() {
            return Err("a snapshot lease is already held".into());
        }
        let endpoint = self.endpoint()?;
        let (lease, direct) = self
            .runtime()?
            .block_on(async move {
                let channel = Channel::from_shared(endpoint)?.connect().await?;
                let mut client = ControlPlaneClient::new(channel);
                let lease = client
                    .begin_base_snapshot(pb::BeginBaseSnapshotRequest {})
                    .await?
                    .into_inner();
                let file = lease
                    .files
                    .first()
                    .ok_or("snapshot lease contains no files")?;
                let mut chunks = client
                    .fetch_snapshot_file(pb::FetchSnapshotFileRequest {
                        lease_id: lease.lease_id.clone(),
                        name: file.name.clone(),
                        // This caller wants the path, never the bytes, so it
                        // has no chunks to place.
                        allow_sparse: false,
                        allow_direct_path: true,
                    })
                    .await?
                    .into_inner();
                let chunk = chunks
                    .message()
                    .await?
                    .ok_or("direct-path stream is empty")?;
                let direct = matches!(
                    chunk.payload,
                    Some(pb::snapshot_file_chunk::Payload::DirectPath(ref path)) if !path.is_empty()
                ) && chunk.last
                    && chunk.total_size == file.size;
                Ok::<_, Box<dyn std::error::Error + Send + Sync>>((lease, direct))
            })
            .map_err(|error| error.to_string())?;
        let source = match pb::BaseSnapshotSource::try_from(lease.source) {
            Ok(pb::BaseSnapshotSource::Zfs) => "zfs",
            Ok(pb::BaseSnapshotSource::Btrfs) => "btrfs",
            Ok(pb::BaseSnapshotSource::Lvm) => "lvm",
            Ok(pb::BaseSnapshotSource::Ebs) => "ebs",
            Ok(pb::BaseSnapshotSource::Portable) => "portable",
            _ => "unspecified",
        }
        .to_owned();
        let files = lease.files.len();
        let ttl = lease.lease_ttl_secs;
        self.lease = Some(lease.lease_id);
        Ok((source, files, ttl, direct && lease.direct_path_available))
    }

    fn release_snapshot(&mut self) -> Result<(), String> {
        let lease_id = self.lease.take().ok_or("no snapshot lease is held")?;
        let endpoint = self.endpoint()?;
        self.runtime()?
            .block_on(async move {
                let channel = Channel::from_shared(endpoint)?.connect().await?;
                ControlPlaneClient::new(channel)
                    .release_base_snapshot(pb::ReleaseBaseSnapshotRequest { lease_id })
                    .await?;
                Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
            })
            .map_err(|error| error.to_string())
    }

    fn basebackup(
        &mut self,
        target: PathBuf,
    ) -> Result<yesno_server_utils::basebackup::BaseBackupReport, String> {
        let options =
            yesno_server_utils::basebackup::BasebackupOptions::plaintext(self.endpoint()?, target);
        self.runtime()?
            .block_on(yesno_server_utils::basebackup::run(options))
            .map_err(|error| error.to_string())
    }

    fn wait_snapshot_count(&mut self, expected: usize, timeout: Duration) -> Result<(), String> {
        let deadline = Instant::now() + timeout;
        loop {
            let count = self.vm_mut()?.snapshot_count()?;
            if count == expected {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "snapshot count stayed at {count}, expected {expected}\n{}",
                    self.vm()?.diagnostics()
                ));
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    /// Remove `( key, ordinal )` pairs through the forwarded Flight port.
    ///
    /// From the host, like the power-loss writer, because the guest's `yesno`
    /// CLI has no remove command. A long run needs one: a live set that only
    /// grows cannot show whether space stops growing.
    fn remove(&mut self, node: usize, key: u64, ordinals: Vec<u64>) -> Result<u64, String> {
        let node = Self::node_index(node)?;
        let endpoint = format!("http://127.0.0.1:{}", self.vm()?.ports.flight[node]);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| format!("cannot start a client runtime: {e}"))?;
        runtime.block_on(async {
            let mut client = tokio::time::timeout(
                WRITER_RPC_WAIT,
                yesno_flight::YesnoClient::connect(endpoint),
            )
            .await
            .map_err(|_| "connecting timed out".to_owned())?
            .map_err(|e| format!("cannot connect: {e}"))?;
            tokio::time::timeout(
                WRITER_RPC_WAIT,
                client.remove(ordinals.into_iter().map(|ordinal| (key, ordinal))),
            )
            .await
            .map_err(|_| "remove timed out".to_owned())?
            .map_err(|e| format!("remove failed: {e}"))
        })
    }

    /// The data directory's apparent and allocated bytes, from `du` in the
    /// guest, so a long run can watch the space a real `yesnod` keeps.
    ///
    /// The control journal is reported beside it, because `yesnod` reads that
    /// whole history into memory at start, so it is the first suspect when the
    /// daemon's resident set grows across restarts.
    fn disk_usage(&mut self) -> Result<(u64, u64, u64), String> {
        let dir = self.vm()?.backend.data_dir();
        let output = self.vm_mut()?.command(&format!(
            "du -s -B1 --apparent-size {dir} | cut -f1 && du -s -B1 {dir} | cut -f1 && \
             du -s -B1 --apparent-size {CONTROL_JOURNAL_DIR} | cut -f1"
        ))?;
        let mut numbers = output
            .lines()
            .filter_map(|line| line.trim().parse::<u64>().ok());
        match (numbers.next(), numbers.next(), numbers.next()) {
            (Some(bytes), Some(allocated), Some(journal)) => Ok((bytes, allocated, journal)),
            _ => Err(format!("du printed something unexpected: {output}")),
        }
    }

    /// `yesnod`'s own resident set, in bytes. Unlike `process_rss` in the
    /// in-process harness this is one daemon's, measured in its own process.
    fn server_rss(&mut self) -> Result<u64, String> {
        let output = self.vm_mut()?.command(
            "awk '/^VmRSS/{print $2}' /proc/$(systemctl show -p MainPID --value yesnod.service)/status",
        )?;
        output
            .trim()
            .parse::<u64>()
            .map(|kib| kib * 1024)
            .map_err(|error| format!("cannot read yesnod's VmRSS from '{output}': {error}"))
    }

    fn get_on(&mut self, node: usize, key: u64) -> Result<Vec<u64>, String> {
        let node = Self::node_index(node)?;
        let output = self.vm_mut()?.command(&format!(
            "yesno --endpoint http://127.0.0.1:{} get {key} 2>/dev/null",
            NODE_GUEST_PORTS[node].0
        ))?;
        output
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                line.trim()
                    .parse()
                    .map_err(|error| format!("yesno get returned an invalid ordinal: {error}"))
            })
            .collect()
    }

    fn start_archive(
        &mut self,
        root: &Path,
        retention_secs: usize,
        base_interval_secs: usize,
    ) -> Result<(), String> {
        if self.archive_running {
            return Err("yesno-archive is already running".into());
        }
        let backend = self.vm()?.backend;
        if self.s3.is_none() {
            self.s3 = Some(S3Fixture::start(root, backend)?);
        }
        let port = self.s3.as_ref().expect("S3 fixture was installed").port;
        let service = shell_quote(&archive_service(port, retention_secs, base_interval_secs));
        self.vm_mut()?.command(&format!(
            "install -d -m 0755 /var/lib/yesno-archive && printf %s {service} > /etc/systemd/system/yesno-archive-e2e.service && systemctl daemon-reload && systemctl reset-failed yesno-archive-e2e.service >/dev/null 2>&1 || true"
        ))?;
        if let Err(error) = self
            .vm_mut()?
            .command("systemctl start yesno-archive-e2e.service && systemctl is-active --quiet yesno-archive-e2e.service")
        {
            return Err(format!("{error}\n{}", self.archive_diagnostics()));
        }
        self.archive_running = true;
        Ok(())
    }

    fn archive_state(&mut self) -> Result<Option<ArchiveStats>, String> {
        let encoded = self.vm_mut()?.command(
            "if test -s /var/lib/yesno-archive/state.pb; then base64 -w0 /var/lib/yesno-archive/state.pb; fi",
        )?;
        if encoded.is_empty() {
            return Ok(None);
        }
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded.trim())
            .map_err(|error| format!("cannot decode archive state copied from guest: {error}"))?;
        let state = yesno_server_utils::archive::pb::ArchiveState::decode(bytes.as_slice())
            .map_err(|error| format!("cannot decode archive state protobuf: {error}"))?;
        yesno_server_utils::archive::validate_state(&state)
            .map_err(|error| format!("archive state is invalid: {error}"))?;
        let cursor_total = state
            .wal_cursors
            .iter()
            .try_fold(0_u64, |total, cursor| {
                total.checked_add(cursor.archived_lsn)
            })
            .ok_or("archive cursor total overflowed")?;
        Ok(Some(ArchiveStats {
            base_generation: state.base_generation,
            event_sequence: state.event_sequence,
            term: state.term,
            cursor_total,
            base_ready: !state.latest_base_manifest.is_empty(),
        }))
    }

    fn archive_diagnostics(&mut self) -> String {
        let guest = self
            .vm_mut()
            .and_then(|vm| {
                vm.command(
                    "systemctl status yesno-archive-e2e.service --no-pager -l || true; journalctl -u yesno-archive-e2e.service --no-pager -n 100 || true; systemctl status yesno-snapshot-agent.service --no-pager -l || true; journalctl -u yesno-snapshot-agent.service --no-pager -n 100 || true; journalctl -u yesnod.service --no-pager -n 100 || true",
                )
            })
            .unwrap_or_else(|error| format!("cannot read guest archive diagnostics: {error}"));
        let s3 = self.s3.as_ref().map_or_else(
            || "Winterbaume was not started".to_owned(),
            S3Fixture::diagnostics,
        );
        format!("guest archive diagnostics:\n{guest}\n{s3}")
    }

    fn wait_archive(
        &mut self,
        metric: &str,
        expected: u64,
        timeout: Duration,
    ) -> Result<ArchiveStats, String> {
        if !matches!(
            metric,
            "base_generation" | "event_sequence" | "cursor_total"
        ) {
            return Err(format!("unknown archive metric '{metric}'"));
        }
        let deadline = Instant::now() + timeout;
        let mut last = None;
        loop {
            if let Some(stats) = self.archive_state()? {
                let observed = stats.metric(metric).expect("metric was validated");
                if observed >= expected {
                    return Ok(stats);
                }
                last = Some(stats);
            }
            if self
                .vm_mut()?
                .command("systemctl is-active --quiet yesno-archive-e2e.service")
                .is_err()
            {
                self.archive_running = false;
                return Err(format!(
                    "yesno-archive stopped before {metric} reached {expected}; last state: {last:?}\n{}",
                    self.archive_diagnostics()
                ));
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "timed out waiting for archive {metric} >= {expected}; last state: {last:?}\n{}",
                    self.archive_diagnostics()
                ));
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    fn stop_archive(&mut self) -> Result<(), String> {
        if !self.archive_running {
            return Err("yesno-archive is not running".into());
        }
        self.vm_mut()?
            .command("systemctl stop yesno-archive-e2e.service")?;
        self.archive_running = false;
        Ok(())
    }

    /// Every object under the archive prefix, listed through the S3 endpoint
    /// and named relative to the prefix, so a count measures the store and not
    /// anything the sidecar reports about itself.
    fn archive_objects(&self) -> Result<Vec<String>, String> {
        let port = self
            .s3
            .as_ref()
            .ok_or("Winterbaume has not been started")?
            .port;
        s3_list(port, &format!("{S3_PREFIX}/"))
    }

    /// Wait until the archive holds fewer than `before` objects. This is the
    /// proof that reclamation reached the store, and it fails if nothing is
    /// ever deleted.
    fn wait_swept(&mut self, before: usize, timeout: Duration) -> Result<Vec<String>, String> {
        let deadline = Instant::now() + timeout;
        loop {
            let objects = self.archive_objects()?;
            if objects.len() < before {
                return Ok(objects);
            }
            if self.archive_running
                && self
                    .vm_mut()?
                    .command("systemctl is-active --quiet yesno-archive-e2e.service")
                    .is_err()
            {
                self.archive_running = false;
                return Err(format!(
                    "yesno-archive stopped before it reclaimed anything\n{}",
                    self.archive_diagnostics()
                ));
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "archive still holds {} objects, expected fewer than {before}, after {timeout:?}\n{}",
                    objects.len(),
                    self.archive_diagnostics()
                ));
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    /// Wait until the archive holds at most `most` base manifests, counted
    /// through the S3 endpoint, and return the count. The proof that
    /// reclamation converges on what the window keeps; a timeout prints the
    /// sidecar's journal, which says what each pass did.
    fn wait_bases(&mut self, most: usize, timeout: Duration) -> Result<usize, String> {
        let deadline = Instant::now() + timeout;
        loop {
            let count = self
                .archive_objects()?
                .iter()
                .filter(|key| key.ends_with("/manifest.pb"))
                .count();
            if count <= most {
                return Ok(count);
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "the archive still holds {count} base manifests, expected at most {most}, after {timeout:?}\n{}",
                    self.archive_diagnostics()
                ));
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    /// Replace the writer lease out from under the running sidecar with an
    /// unconditional PUT, which is how another writer's takeover looks to it:
    /// its stored version no longer matches, so its next conditional renewal
    /// is refused. The lease written is already expired, so a sidecar started
    /// afterwards takes it over by compare-and-swap instead of waiting.
    ///
    /// Winterbaume's conditional put is not atomic: it checks `If-Match` and
    /// writes in two steps, and eight puts racing on one ETag measured all
    /// winning more often than not. A renewal in flight when the replacement
    /// lands can therefore pass its check before it and write after it,
    /// erasing the takeover, which is how this scenario once watched an
    /// unfenced sidecar reclaim. So the replacement is read back after a pause
    /// far longer than a put takes, and written again until it has survived.
    fn fence_archive(&mut self) -> Result<(), String> {
        const FOREIGN: [u8; 16] = [0xfe; 16];
        let port = self
            .s3
            .as_ref()
            .ok_or("Winterbaume has not been started")?
            .port;
        let lease = yesno_server_utils::archive::pb::ArchiveWriterLease {
            schema_version: yesno_server_utils::archive::SCHEMA_VERSION,
            owner_id: FOREIGN.to_vec(),
            expires_unix_millis: 0,
        };
        // `writer.pb` is the archive crate's private name for the lease object.
        let target = format!("/{S3_BUCKET}/{S3_PREFIX}/writer.pb");
        for _ in 0..10 {
            let (status, _) = s3_request(port, "PUT", &target, &lease.encode_to_vec())?;
            if status != 200 {
                return Err(format!("replacing the writer lease returned HTTP {status}"));
            }
            std::thread::sleep(Duration::from_secs(1));
            let (status, body) = s3_request(port, "GET", &target, &[])?;
            if status != 200 {
                return Err(format!(
                    "reading the writer lease back returned HTTP {status}"
                ));
            }
            let held = yesno_server_utils::archive::pb::ArchiveWriterLease::decode(&body[..])
                .map_err(|error| format!("the writer lease read back is malformed: {error}"))?;
            if held.owner_id == FOREIGN {
                return Ok(());
            }
        }
        Err("a racing renewal overwrote the replacement writer lease ten times".into())
    }

    /// Restore the archive's newest state into node `node`'s data directory
    /// and start that node on it as a leader of its own, while node 0 and the
    /// sidecar keep running: a restore drill, as an operator would run one on
    /// a spare host, reading an archive that is still being written and
    /// reclaimed. The node's previous directory and control journal are
    /// emptied first, so each drill restores from nothing.
    fn restore_archive_into_node(&mut self, node: usize) -> Result<RestoreStats, String> {
        let node = Self::node_index(node)?;
        if node == 0 {
            return Err("node 0 is the archived database; restore into node 1".into());
        }
        let port = self
            .s3
            .as_ref()
            .ok_or("Winterbaume has not been started")?
            .port;
        let backend = self.vm()?.backend;
        let dir = node_data_dir(backend, node);
        if self.nodes[node].is_some() {
            self.stop_node(node)?;
        }
        self.vm_mut()?.command(&format!(
            "rm -rf {dir} {journal} && install -d -m 0755 -o {DAEMON_USER} -g {DAEMON_USER} {journal}",
            journal = NODE_LAYOUT[node].journal
        ))?;
        let output = self.vm_mut()?.command(&format!(
            "{} yesnoctl restore --store s3://{S3_BUCKET}/{S3_PREFIX} --target {dir}",
            s3_environment(port)
        ))?;
        let stats = parse_restore_stats(&output)?;
        self.vm_mut()?
            .command(&format!("chown -R {DAEMON_USER}:{DAEMON_USER} {dir}"))?;
        self.configure_node(node, NodeRole::Leader)?;
        self.start_node(node)?;
        Ok(stats)
    }

    /// The sum over shards of node `node`'s WAL end, from the replication
    /// status: what an archive that holds every commit has as its cursor total.
    fn wal_end(&mut self, node: usize) -> Result<u64, String> {
        use yesno_server::replication::pb::replication_client::ReplicationClient;
        let endpoint = self.node_endpoint(Self::node_index(node)?)?;
        let status = self
            .runtime()?
            .block_on(async {
                let channel = tokio::time::timeout(
                    Duration::from_secs(2),
                    Channel::from_shared(endpoint)?.connect(),
                )
                .await
                .map_err(|_| "connection attempt timed out")??;
                Ok::<_, Box<dyn std::error::Error + Send + Sync>>(
                    ReplicationClient::new(channel)
                        .status(yesno_server::replication::pb::StatusRequest::default())
                        .await?
                        .into_inner(),
                )
            })
            .map_err(|error| error.to_string())?;
        status
            .end_lsn
            .iter()
            .try_fold(0_u64, |total, end| total.checked_add(*end))
            .ok_or_else(|| "the WAL end overflowed".to_owned())
    }

    /// The recovery windows the archive offers, read by the shipped
    /// `yesnoctl restore --inspect` from inside the guest.
    fn archive_windows(&mut self) -> Result<Vec<MontyObject>, String> {
        let port = self
            .s3
            .as_ref()
            .ok_or("Winterbaume has not been started")?
            .port;
        let output = self.vm_mut()?.command(&format!(
            "{} yesnoctl restore --store s3://{S3_BUCKET}/{S3_PREFIX} --inspect",
            s3_environment(port)
        ))?;
        output
            .lines()
            .filter(|line| line.starts_with("window:"))
            .map(|line| {
                let field = |name: &str| -> Result<&str, String> {
                    let prefix = format!("{name}=");
                    line.split_whitespace()
                        .find_map(|token| token.strip_prefix(&prefix))
                        .ok_or_else(|| format!("window line omitted {name}: {line}"))
                };
                let (checkpoint_time, end_time) = field("times")?
                    .split_once("..")
                    .ok_or_else(|| format!("window line has no time range: {line}"))?;
                Ok(dict(vec![
                    (
                        "base_generation",
                        int_obj(field("base")?.parse().map_err(|error| {
                            format!("window line has an invalid base: {error}")
                        })?),
                    ),
                    (
                        "checkpoint_time",
                        MontyObject::String(checkpoint_time.to_owned()),
                    ),
                    ("end_time", MontyObject::String(end_time.to_owned())),
                    ("active", MontyObject::Bool(field("active")? == "true")),
                ]))
            })
            .collect()
    }

    fn restore_archive(&mut self, at: Option<&str>) -> Result<RestoreStats, String> {
        if self.archive_running {
            return Err("stop yesno-archive before restoring its archive".into());
        }
        let backend = self.vm()?.backend;
        let port = self
            .s3
            .as_ref()
            .ok_or("Winterbaume has not been started")?
            .port;
        self.vm_mut()?.stop_server()?;
        let target_time = at.map_or_else(String::new, |at| {
            format!(" --target-time {}", shell_quote(at))
        });
        let output = self.vm_mut()?.command(&format!(
            "{} yesnoctl restore --store s3://{S3_BUCKET}/{S3_PREFIX} --target {}{target_time}",
            s3_environment(port),
            shell_quote(backend.restore_dir())
        ))?;
        let stats = parse_restore_stats(&output)?;
        // yesnoctl restores as an operator, so hand the tree to the daemon
        // account before the unprivileged unit is asked to open it.
        self.vm_mut()?.command(&format!(
            "chown -R {DAEMON_USER}:{DAEMON_USER} {}",
            shell_quote(backend.restore_dir())
        ))?;
        let config = shell_quote(&restored_server_config(backend));
        self.vm_mut()?.command(&format!(
            "printf %s {config} > /etc/yesno/yesnod.toml && systemctl start yesnod.service"
        ))?;
        self.wait_server(SERVER_WAIT)?;
        Ok(stats)
    }

    /// Read the mount-namespace topology out of the guest.
    ///
    /// `isolated` is the assertion that keeps the rest honest. A daemon
    /// sharing the host's namespace sees every snapshot mount trivially, so
    /// without this the propagation assertions would pass on a deployment that
    /// proves nothing about propagation at all.
    fn mount_isolation(&mut self) -> Result<MountIsolation, String> {
        // One shell round trip: three namespace links and two mount counts,
        // each counted from inside the namespace it describes.
        let output = self.vm_mut()?.command(
            r#"dpid=$(systemctl show -p MainPID --value yesnod.service); apid=$(systemctl show -p MainPID --value yesno-snapshot-agent.service); count() { nsenter -t "$1" -m -- findmnt -rno TARGET | awk '/^\/mnt\/yesno\/snapshots\//{n++} END{print n+0}'; }; printf 'daemon_ns=%s agent_ns=%s host_ns=%s daemon_mounts=%s host_mounts=%s\n' "$(readlink /proc/$dpid/ns/mnt)" "$(readlink /proc/$apid/ns/mnt)" "$(readlink /proc/1/ns/mnt)" "$(count $dpid)" "$(count 1)""#,
        )?;
        let field = |name: &str| -> Result<String, String> {
            let prefix = format!("{name}=");
            output
                .split_whitespace()
                .find_map(|token| token.strip_prefix(&prefix))
                .map(ToOwned::to_owned)
                .ok_or_else(|| format!("guest mount report omitted {name}: {output}"))
        };
        let count = |name: &str| -> Result<usize, String> {
            field(name)?
                .parse()
                .map_err(|error| format!("guest mount report has an invalid {name}: {error}"))
        };
        let daemon_ns = field("daemon_ns")?;
        let host_ns = field("host_ns")?;
        Ok(MountIsolation {
            isolated: daemon_ns != host_ns,
            agent_ns: field("agent_ns")?,
            daemon_mounts: count("daemon_mounts")?,
            host_mounts: count("host_mounts")?,
            daemon_ns,
            host_ns,
        })
    }

    /// Start the host-side writer on `key`, from ordinal `from` upward.
    ///
    /// Syncs the guest first, so that the setup `fs_prepare` wrote to the root
    /// disk, and every earlier commit, is on the disks before the writer's
    /// commits start. Then the only state a power cut can lose is the state
    /// this writer is racing, which is what the scenario is asking about.
    fn start_writer(&mut self, key: u64, from: u64) -> Result<(), String> {
        use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
        use std::sync::{Arc, Mutex};

        if self.writer.is_some() {
            return Err("a writer is already running".into());
        }
        let endpoint = format!("http://127.0.0.1:{}", self.vm()?.ports.flight[0]);
        self.vm_mut()?.command("sync")?;
        let stop = Arc::new(AtomicBool::new(false));
        let acked = Arc::new(Mutex::new(Vec::new()));
        let attempted = Arc::new(AtomicU64::new(from));
        let error = Arc::new(Mutex::new(None));
        let thread = {
            let (stop, acked, attempted, error) = (
                stop.clone(),
                acked.clone(),
                attempted.clone(),
                error.clone(),
            );
            std::thread::spawn(move || {
                let fail = |message: String| *error.lock().unwrap() = Some(message);
                let runtime = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(e) => return fail(format!("cannot start the writer runtime: {e}")),
                };
                runtime.block_on(async {
                    let mut client = match tokio::time::timeout(
                        WRITER_RPC_WAIT,
                        yesno_flight::YesnoClient::connect(endpoint),
                    )
                    .await
                    {
                        Ok(Ok(client)) => client,
                        Ok(Err(e)) => return fail(format!("cannot connect: {e}")),
                        Err(_) => return fail("connecting timed out".into()),
                    };
                    let mut ordinal = from;
                    while !stop.load(Ordering::Acquire) {
                        // Published before the request, so `attempted` bounds
                        // everything the server could have seen, acknowledged
                        // or not.
                        attempted.store(ordinal + 1, Ordering::Release);
                        match tokio::time::timeout(
                            WRITER_RPC_WAIT,
                            client.insert(std::iter::once((key, ordinal))),
                        )
                        .await
                        {
                            Ok(Ok(_)) => acked.lock().unwrap().push(ordinal),
                            Ok(Err(e)) => return fail(format!("insert {ordinal}: {e}")),
                            Err(_) => return fail(format!("insert {ordinal} timed out")),
                        }
                        ordinal += 1;
                    }
                });
            })
        };
        self.writer = Some(Writer {
            thread,
            stop,
            acked,
            attempted,
            error,
        });
        Ok(())
    }

    /// Wait until the writer has `count` acknowledgements; fail if it died first.
    fn wait_writer(&mut self, count: usize, timeout: Duration) -> Result<usize, String> {
        let writer = self.writer.as_ref().ok_or("no writer is running")?;
        let deadline = Instant::now() + timeout;
        loop {
            let have = writer.acked.lock().unwrap().len();
            if have >= count {
                return Ok(have);
            }
            if writer.thread.is_finished() {
                let error = writer.error.lock().unwrap().clone();
                return Err(format!(
                    "the writer stopped after {have} acknowledgements: {}",
                    error.unwrap_or_else(|| "no error recorded".into())
                ));
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "{have} of {count} acknowledgements before the deadline"
                ));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn stop_writer(&mut self) -> Result<WriterReport, String> {
        use std::sync::atomic::Ordering;
        let writer = self.writer.take().ok_or("no writer is running")?;
        writer.stop.store(true, Ordering::Release);
        writer
            .thread
            .join()
            .map_err(|_| "the writer thread panicked".to_owned())?;
        let acked = std::mem::take(&mut *writer.acked.lock().unwrap());
        let error = writer.error.lock().unwrap().take();
        Ok(WriterReport {
            acked,
            attempted: writer.attempted.load(Ordering::Acquire),
            error,
        })
    }

    /// Cut the guest's power, then boot it again on the same disks.
    ///
    /// SIGKILL to QEMU is the cut: the guest kernel never runs again, so
    /// whatever sat in its page cache unflushed is gone, which a killed
    /// `yesnod` alone cannot show because the guest kernel would still hold
    /// its writes. What QEMU itself had written is in the host's page cache
    /// and survives, so this models a device that keeps everything it was
    /// handed. A drive that loses what its own cache held is the
    /// `logwrites-*` backends' job ( `fs_logwrites_replay` ).
    fn power_cut(&mut self, root: &Path) -> Result<(), String> {
        if self.archive_running {
            return Err("stop the archive sidecar before cutting the power".into());
        }
        if matches!(self.vm()?.backend, Backend::LogWrites(_)) {
            return Err(
                "the logwrites guest is not power-cut: end it with fs_logwrites_stop() and build crash states with fs_logwrites_replay()".into(),
            );
        }
        let vm = self
            .vm
            .take()
            .ok_or("no filesystem guest; call fs_prepare() first")?;
        let (backend, ports) = (vm.backend, vm.ports);
        let (overlay, data) = (vm.overlay.clone(), vm.data.clone());
        // `Vm`'s drop is the cut: `Child::kill` is SIGKILL, then a wait.
        drop(vm);
        self.lease = None;
        self.boot(
            root,
            backend,
            GuestDisks {
                root: &overlay,
                data: &data,
                log: None,
            },
            ports,
        )?;
        let remount = match backend {
            Backend::Zfs => {
                "modprobe zfs && (zpool list yesno-e2e >/dev/null 2>&1 || zpool import -f yesno-e2e)"
            }
            Backend::Btrfs => {
                "modprobe btrfs && mkdir -p /mnt/yesno && (mountpoint -q /mnt/yesno || mount -o user_subvol_rm_allowed /dev/disk/by-id/virtio-data /mnt/yesno)"
            }
            Backend::Lvm => {
                "modprobe dm_snapshot && vgchange -ay yesno-e2e && mkdir -p /mnt/yesno/data && (mountpoint -q /mnt/yesno/data || mount /dev/yesno-e2e/data /mnt/yesno/data)"
            }
            Backend::LogWrites(_) => unreachable!("refused above"),
        };
        self.vm_mut()?.command(remount)?;
        self.vm_mut()?
            .command(&format!(
                "install -d -m 0755 -o {DAEMON_USER} -g {DAEMON_USER} /run/yesno && systemctl start yesnod.service"
            ))?;
        if backend == Backend::Lvm {
            self.vm_mut()?
                .command("systemctl start yesno-snapshot-agent.service")?;
        }
        if self.nodes[1].is_some() {
            self.launch_node(1)?;
        }
        // Leaders first: a follower serves reads only once it reaches its
        // leader, which may be either node after a failover.
        for leaders in [true, false] {
            for node in 0..NODE_LAYOUT.len() {
                if let Some(role) = self.nodes[node] {
                    if (role == NodeRole::Leader) == leaders {
                        self.wait_node(node, SERVER_WAIT)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Record a named mark in the write log, after every write that had
    /// completed and been flushed by now.
    fn logwrites_mark(&mut self, name: &str) -> Result<(), String> {
        if !matches!(self.vm()?.backend, Backend::LogWrites(_)) {
            return Err("marks need a logwrites backend".into());
        }
        if name.is_empty()
            || name.len() > 64
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        {
            return Err(format!("mark name {name:?} must be 1-64 of [A-Za-z0-9._-]"));
        }
        self.vm_mut()?
            .command(&format!("dmsetup message logged 0 mark {name}"))?;
        Ok(())
    }

    /// Stop the daemon, unmount, close the log and power the guest off, then
    /// parse the log. Returns each entry's kind.
    fn logwrites_stop(&mut self) -> Result<Vec<String>, String> {
        let Backend::LogWrites(fs) = self.vm()?.backend else {
            return Err("fs_logwrites_stop() needs a logwrites backend".into());
        };
        if self.writer.is_some() || self.archive_running {
            return Err("stop the writer and the archive sidecar first".into());
        }
        self.vm_mut()?.stop_server()?;
        // The closing mark updates the log's super block, which the target
        // rewrites only on a mark or a FUA write, so the entry count covers
        // everything unmounting flushed.
        let status = self.vm_mut()?.command(&format!(
            "{} && dmsetup message logged 0 mark end && dmsetup status logged && dmsetup remove logged && sync",
            fs.detach()
        ))?;
        let vm = self.vm.take().ok_or("no filesystem guest")?;
        let path = vm
            .log_disk
            .clone()
            .ok_or("the logwrites guest has no log disk")?;
        let root_overlay = vm.overlay.clone();
        drop(vm);
        self.lease = None;
        let mut file = File::open(&path)
            .map_err(|error| format!("cannot open {}: {error}", path.display()))?;
        let (block, entries) = parse_write_log(&mut file)?;
        // Removing the target logs whatever completed without a flush after
        // it ( Btrfs leaves one write so after unmounting ), then appends its
        // own `dm-log-writes-end` mark. Neither is a flush or FUA, so the
        // closing mark still bounds every durability promise in the log.
        let closing = entries.iter().rev().find(|entry| {
            entry.mark.as_deref() != Some("dm-log-writes-end")
                && (entry.is_mark() || entry.flags & (LOG_FLUSH | LOG_FUA) != 0)
        });
        if closing.and_then(|entry| entry.mark.as_deref()) != Some("end") {
            let tail: Vec<_> = entries
                .iter()
                .rev()
                .take(8)
                .map(LoggedWrite::kind)
                .collect();
            return Err(format!(
                "the write log does not end with its closing mark: {} entries parsed, the last ( newest first ) {tail:?}; the target's status was {:?}",
                entries.len(),
                status.trim()
            ));
        }
        let kinds = entries.iter().map(LoggedWrite::kind).collect();
        self.write_log = Some(WriteLog {
            path,
            block,
            entries,
            root_overlay,
            fs,
        });
        Ok(kinds)
    }

    /// Build the device a power loss after the first `point` log entries
    /// could have left, boot a guest on it, and start the daemon there.
    fn logwrites_replay(
        &mut self,
        root: &Path,
        point: usize,
        keep: Keep,
    ) -> Result<DeviceState, String> {
        if self.vm.is_some() {
            return Err("a filesystem guest is still running; fs_cleanup() it first".into());
        }
        let log = self
            .write_log
            .as_ref()
            .ok_or("no write log; run fs_logwrites_stop() first")?;
        if point > log.entries.len() {
            return Err(format!(
                "point {point} is past the log's {} entries",
                log.entries.len()
            ));
        }
        let (chosen, state) = crash_state(&log.entries, point, keep);
        self.replays += 1;
        let n = self.replays;
        let device = root.join(format!("logwrites-replay{n}.raw"));
        let overlay = root.join(format!("logwrites-replay{n}-root.qcow2"));
        // Each state is booted once and then only read for its logs, so the
        // previous one's disks go before the next is built.
        if n > 1 {
            let _ = std::fs::remove_file(root.join(format!("logwrites-replay{}.raw", n - 1)));
            let _ =
                std::fs::remove_file(root.join(format!("logwrites-replay{}-root.qcow2", n - 1)));
        }
        build_device(log, &chosen, &device, LOGWRITES_DATA_BYTES)?;
        checked_output(
            "qemu-img replay root overlay creation",
            Command::new("qemu-img")
                .args(["create", "-f", "qcow2", "-F", "qcow2", "-b"])
                .arg(&log.root_overlay)
                .arg(&overlay)
                .output()
                .map_err(|error| format!("cannot start qemu-img: {error}"))?,
        )?;
        let fs = log.fs;
        self.boot(
            root,
            Backend::LogWrites(fs),
            GuestDisks {
                root: &overlay,
                data: &device,
                log: None,
            },
            HostPorts::allocate()?,
        )?;
        self.nodes = [Some(NodeRole::Leader), None];
        self.vm_mut()?.command(&format!(
            "{} && install -d -m 0755 -o {DAEMON_USER} -g {DAEMON_USER} /run/yesno && systemctl start yesnod.service",
            fs.attach()
        ))?;
        self.wait_server(SERVER_WAIT)?;
        Ok(state)
    }

    fn cleanup(&mut self) -> Result<(), String> {
        if self.archive_running {
            self.stop_archive()?;
        }
        if self.writer.is_some() {
            self.stop_writer()?;
        }
        let Some(mut vm) = self.vm.take() else {
            return Err("no filesystem guest; call fs_prepare() first".into());
        };
        let stopped = vm.stop_server();
        drop(vm);
        self.s3.take();
        self.lease = None;
        self.archive_running = false;
        stopped
    }
}

impl World {
    pub(crate) fn call_filesystems(
        &mut self,
        verb: &str,
        a: &Args<'_>,
    ) -> Result<MontyObject, MontyException> {
        match verb {
            "fs_prepare" => {
                a.exact(1)?;
                a.kw_allowed(&["isolate_mounts", "wal_cap"])?;
                let isolate_mounts = a.kw_bool("isolate_mounts", false)?;
                let backend = Backend::parse(a.str_at(0)?)?;
                let wal_cap = a.kw_usize_min("wal_cap", 0, 1)?;
                self.filesystems
                    .prepare(&self.root, backend, isolate_mounts, wal_cap)
                    .map_err(|error| fs_err(verb, error))?;
                Ok(MontyObject::String(backend.name().to_owned()))
            }
            "fs_mount_isolation" => {
                a.exact(0)?;
                a.no_kwargs()?;
                let isolation = self
                    .filesystems
                    .mount_isolation()
                    .map_err(|error| fs_err(verb, error))?;
                Ok(dict(vec![
                    ("daemon_ns", MontyObject::String(isolation.daemon_ns)),
                    ("agent_ns", MontyObject::String(isolation.agent_ns)),
                    ("host_ns", MontyObject::String(isolation.host_ns)),
                    ("isolated", MontyObject::Bool(isolation.isolated)),
                    ("daemon_mounts", whole_obj(isolation.daemon_mounts)),
                    ("host_mounts", whole_obj(isolation.host_mounts)),
                ]))
            }
            "fs_put" => {
                a.exact(2)?;
                a.kw_allowed(&["node"])?;
                let node = a.kw_usize_min("node", 0, 0)?;
                if node >= NODE_GUEST_PORTS.len() {
                    return Err(value_err(format!("{verb}(): node must be 0 or 1")));
                }
                let key = a.u64(0)?;
                let ordinals = a.u64_list(1)?;
                let input = ordinals
                    .iter()
                    .map(|ordinal| format!("{key},{ordinal}\n"))
                    .collect::<String>();
                let command = format!(
                    "printf %s {} | yesno --endpoint http://127.0.0.1:{} put -",
                    shell_quote(&input),
                    NODE_GUEST_PORTS[node].0
                );
                self.filesystems
                    .vm_mut()
                    .and_then(|vm| vm.command(&command))
                    .map_err(|error| fs_err(verb, error))?;
                Ok(whole_obj(ordinals.len()))
            }
            "fs_remove" => {
                a.exact(2)?;
                a.kw_allowed(&["node"])?;
                let node = a.kw_usize_min("node", 0, 0)?;
                let key = a.u64(0)?;
                let ordinals = a.u64_list(1)?;
                if ordinals.is_empty() {
                    return Err(value_err(format!("{verb}(): nothing to remove")));
                }
                self.filesystems
                    .remove(node, key, ordinals)
                    .map(int_obj)
                    .map_err(|error| fs_err(verb, error))
            }
            "fs_disk_usage" => {
                a.exact(0)?;
                a.no_kwargs()?;
                let (bytes, allocated, journal) = self
                    .filesystems
                    .disk_usage()
                    .map_err(|error| fs_err(verb, error))?;
                Ok(dict(vec![
                    ("bytes", int_obj(bytes)),
                    ("allocated", int_obj(allocated)),
                    ("journal_bytes", int_obj(journal)),
                ]))
            }
            "fs_server_rss" => {
                a.exact(0)?;
                a.no_kwargs()?;
                self.filesystems
                    .server_rss()
                    .map(int_obj)
                    .map_err(|error| fs_err(verb, error))
            }
            "fs_get" => {
                a.exact(1)?;
                a.kw_allowed(&["node"])?;
                let node = a.kw_usize_min("node", 0, 0)?;
                self.filesystems
                    .get_on(node, a.u64(0)?)
                    .map(|values| MontyObject::List(values.into_iter().map(int_obj).collect()))
                    .map_err(|error| fs_err(verb, error))
            }
            "fs_checkpoint" => {
                a.exact(0)?;
                a.kw_allowed(&["node"])?;
                let node = a.kw_usize_min("node", 0, 0)?;
                self.filesystems
                    .checkpoint(node)
                    .map(int_obj)
                    .map_err(|error| fs_err(verb, error))
            }
            "fs_snapshot_begin" => {
                a.exact(0)?;
                a.no_kwargs()?;
                let (source, files, ttl, direct) = self
                    .filesystems
                    .begin_snapshot()
                    .map_err(|error| fs_err(verb, error))?;
                Ok(dict(vec![
                    ("source", MontyObject::String(source)),
                    ("files", whole_obj(files)),
                    ("ttl", int_obj(ttl)),
                    ("direct", MontyObject::Bool(direct)),
                ]))
            }
            "fs_snapshot_count" => {
                a.exact(0)?;
                a.no_kwargs()?;
                self.filesystems
                    .vm_mut()
                    .and_then(Vm::snapshot_count)
                    .map(whole_obj)
                    .map_err(|error| fs_err(verb, error))
            }
            "fs_snapshot_release" => {
                a.exact(0)?;
                a.no_kwargs()?;
                self.filesystems
                    .release_snapshot()
                    .map_err(|error| fs_err(verb, error))?;
                Ok(MontyObject::None)
            }
            "fs_basebackup" => {
                a.exact(1)?;
                a.no_kwargs()?;
                let target = self.scenario_path(a.str_at(0)?, verb)?;
                let report = self
                    .filesystems
                    .basebackup(target)
                    .map_err(|error| fs_err(verb, error))?;
                Ok(dict(vec![
                    ("shards", int_obj(report.shards as u64)),
                    ("checkpoint", int_obj(report.checkpoint_version)),
                    ("recovered", int_obj(report.recovered_version)),
                    ("bytes", int_obj(report.bytes)),
                    ("allocated", int_obj(report.allocated)),
                ]))
            }
            "fs_archive_start" => {
                a.exact(0)?;
                a.kw_allowed(&["retention_secs", "base_interval_secs"])?;
                let retention_secs = a.kw_usize_min("retention_secs", 0, 1)?;
                let base_interval_secs = a.kw_usize_min("base_interval_secs", 0, 1)?;
                self.filesystems
                    .start_archive(&self.root, retention_secs, base_interval_secs)
                    .map_err(|error| fs_err(verb, error))?;
                Ok(MontyObject::String("winterbaume".to_owned()))
            }
            "fs_archive_wait" => {
                a.exact(3)?;
                a.no_kwargs()?;
                let metric = a.str_at(0)?;
                let expected = a.u64(1)?;
                let timeout = Duration::from_millis(a.u64(2)?);
                self.filesystems
                    .wait_archive(metric, expected, timeout)
                    .map(archive_stats_object)
                    .map_err(|error| fs_err(verb, error))
            }
            "fs_archive_stop" => {
                a.exact(0)?;
                a.no_kwargs()?;
                self.filesystems
                    .stop_archive()
                    .map_err(|error| fs_err(verb, error))?;
                Ok(MontyObject::Bool(true))
            }
            "fs_archive_restore" => {
                a.between(0, 1)?;
                a.no_kwargs()?;
                let at = a.opt_str(0)?;
                self.filesystems
                    .restore_archive(at.as_deref())
                    .map(restore_stats_object)
                    .map_err(|error| fs_err(verb, error))
            }
            "fs_archive_objects" => {
                a.exact(0)?;
                a.no_kwargs()?;
                self.filesystems
                    .archive_objects()
                    .map(|keys| {
                        MontyObject::List(keys.into_iter().map(MontyObject::String).collect())
                    })
                    .map_err(|error| fs_err(verb, error))
            }
            "fs_archive_swept" => {
                a.exact(2)?;
                a.no_kwargs()?;
                let before = a.usize_at(0)?;
                let timeout = Duration::from_millis(a.u64(1)?);
                self.filesystems
                    .wait_swept(before, timeout)
                    .map(|keys| {
                        MontyObject::List(keys.into_iter().map(MontyObject::String).collect())
                    })
                    .map_err(|error| fs_err(verb, error))
            }
            "fs_archive_windows" => {
                a.exact(0)?;
                a.no_kwargs()?;
                self.filesystems
                    .archive_windows()
                    .map(MontyObject::List)
                    .map_err(|error| fs_err(verb, error))
            }
            "fs_archive_restore_node" => {
                a.exact(1)?;
                a.no_kwargs()?;
                let node = a.usize_at(0)?;
                self.filesystems
                    .restore_archive_into_node(node)
                    .map(restore_stats_object)
                    .map_err(|error| fs_err(verb, error))
            }
            "fs_archive_bases" => {
                a.exact(2)?;
                a.no_kwargs()?;
                let most = a.usize_at(0)?;
                let timeout = Duration::from_millis(a.u64(1)?);
                self.filesystems
                    .wait_bases(most, timeout)
                    .map(|count| int_obj(count as u64))
                    .map_err(|error| fs_err(verb, error))
            }
            "fs_wal_end" => {
                a.exact(0)?;
                a.kw_allowed(&["node"])?;
                let node = a.kw_usize_min("node", 0, 0)?;
                self.filesystems
                    .wal_end(node)
                    .map(int_obj)
                    .map_err(|error| fs_err(verb, error))
            }
            "fs_archive_fence" => {
                a.exact(0)?;
                a.no_kwargs()?;
                self.filesystems
                    .fence_archive()
                    .map_err(|error| fs_err(verb, error))?;
                Ok(MontyObject::None)
            }
            "fs_crash_server" => {
                a.exact(0)?;
                a.no_kwargs()?;
                self.filesystems
                    .vm_mut()
                    .and_then(|vm| vm.command("systemctl kill --kill-who=main --signal=KILL yesnod.service && until systemctl is-failed --quiet yesnod.service; do sleep 0.1; done"))
                    .map_err(|error| fs_err(verb, error))?;
                self.filesystems.lease = None;
                Ok(MontyObject::None)
            }
            "fs_restart_server" => {
                a.exact(0)?;
                a.no_kwargs()?;
                self.filesystems
                    .vm_mut()
                    .and_then(|vm| vm.command("systemctl reset-failed yesnod.service && systemctl start yesnod.service"))
                    .map_err(|error| fs_err(verb, error))?;
                self.filesystems
                    .wait_server(SERVER_WAIT)
                    .map_err(|error| fs_err(verb, error))?;
                Ok(MontyObject::None)
            }
            "fs_writer_start" => {
                a.exact(1)?;
                a.kw_allowed(&["start"])?;
                let key = a.u64(0)?;
                let from = a.kw_usize_min("start", 0, 0)? as u64;
                self.filesystems
                    .start_writer(key, from)
                    .map_err(|error| fs_err(verb, error))?;
                Ok(MontyObject::None)
            }
            "fs_writer_wait" => {
                a.exact(1)?;
                a.kw_allowed(&["timeout_ms"])?;
                let count = a.usize_at(0)?;
                let timeout = Duration::from_millis(a.kw_usize("timeout_ms", 60_000)? as u64);
                self.filesystems
                    .wait_writer(count, timeout)
                    .map(whole_obj)
                    .map_err(|error| fs_err(verb, error))
            }
            "fs_writer_stop" => {
                a.exact(0)?;
                a.no_kwargs()?;
                let report = self
                    .filesystems
                    .stop_writer()
                    .map_err(|error| fs_err(verb, error))?;
                Ok(dict(vec![
                    (
                        "acked",
                        MontyObject::List(report.acked.into_iter().map(int_obj).collect()),
                    ),
                    ("attempted", int_obj(report.attempted)),
                    (
                        "error",
                        report.error.map_or(MontyObject::None, MontyObject::String),
                    ),
                ]))
            }
            "fs_power_cut" => {
                a.exact(0)?;
                a.no_kwargs()?;
                self.filesystems
                    .power_cut(&self.root)
                    .map_err(|error| fs_err(verb, error))?;
                Ok(MontyObject::None)
            }
            "fs_snapshot_wait" => {
                a.exact(1)?;
                a.no_kwargs()?;
                let expected = usize::try_from(a.u64(0)?).map_err(|_| {
                    value_err(format!("{verb}(): snapshot count does not fit usize"))
                })?;
                self.filesystems
                    .wait_snapshot_count(expected, SNAPSHOT_WAIT)
                    .map_err(|error| fs_err(verb, error))?;
                Ok(whole_obj(expected))
            }
            "fs_node_configure" => {
                a.between(2, 3)?;
                a.no_kwargs()?;
                let node = a.usize_at(0)?;
                let role = match a.str_at(1)? {
                    "leader" => {
                        a.exact(2)?;
                        NodeRole::Leader
                    }
                    "follower" => {
                        a.exact(3)?;
                        NodeRole::Follower(a.usize_at(2)?)
                    }
                    other => {
                        return Err(value_err(format!(
                            "{verb}(): role must be 'leader' or 'follower', got '{other}'"
                        )))
                    }
                };
                self.filesystems
                    .configure_node(node, role)
                    .map_err(|error| fs_err(verb, error))?;
                Ok(MontyObject::None)
            }
            "fs_node_start" | "fs_node_stop" | "fs_node_kill" | "fs_node_wipe" => {
                a.exact(1)?;
                a.no_kwargs()?;
                let node = a.usize_at(0)?;
                let fs = &mut self.filesystems;
                match verb {
                    "fs_node_start" => fs.start_node(node),
                    "fs_node_stop" => fs.stop_node(node),
                    "fs_node_kill" => fs.kill_node(node),
                    _ => fs.wipe_node(node),
                }
                .map_err(|error| fs_err(verb, error))?;
                Ok(MontyObject::None)
            }
            "fs_node_promote" => {
                a.exact(1)?;
                a.no_kwargs()?;
                let term = self
                    .filesystems
                    .promote_node(a.usize_at(0)?)
                    .map_err(|error| fs_err(verb, error))?;
                Ok(int_obj(u64::from(term)))
            }
            "fs_node_state" => {
                a.exact(1)?;
                a.no_kwargs()?;
                let node = FilesystemState::node_index(a.usize_at(0)?)
                    .map_err(|error| fs_err(verb, error))?;
                let snapshot = self
                    .filesystems
                    .node_snapshot(node)
                    .map_err(|error| fs_err(verb, error))?;
                let role = match snapshot.role() {
                    pb::Role::Leader => "leader",
                    pb::Role::Follower => "follower",
                    _ => "other",
                };
                Ok(dict(vec![
                    ("role", MontyObject::String(role.to_owned())),
                    ("term", int_obj(u64::from(snapshot.term))),
                    ("database_open", MontyObject::Bool(snapshot.database_open)),
                ]))
            }
            "fs_await" => {
                a.exact(3)?;
                a.no_kwargs()?;
                let node = a.usize_at(0)?;
                let key = a.u64(1)?;
                let want = a.u64_list(2)?;
                self.filesystems
                    .await_get(node, key, &want)
                    .map(|values| MontyObject::List(values.into_iter().map(int_obj).collect()))
                    .map_err(|error| fs_err(verb, error))
            }
            "fs_logwrites_mark" => {
                a.exact(1)?;
                a.no_kwargs()?;
                let name = a.str_at(0)?.to_owned();
                self.filesystems
                    .logwrites_mark(&name)
                    .map_err(|error| fs_err(verb, error))?;
                Ok(MontyObject::None)
            }
            "fs_logwrites_stop" => {
                a.exact(0)?;
                a.no_kwargs()?;
                let kinds = self
                    .filesystems
                    .logwrites_stop()
                    .map_err(|error| fs_err(verb, error))?;
                Ok(MontyObject::List(
                    kinds.into_iter().map(MontyObject::String).collect(),
                ))
            }
            "fs_logwrites_replay" => {
                a.between(2, 3)?;
                a.no_kwargs()?;
                let point = a.usize_at(0)?;
                let keep = match a.str_at(1)? {
                    "all" => Keep::All,
                    "none" => Keep::None,
                    "random" => Keep::Random(a.u64(2)?),
                    other => {
                        return Err(value_err(format!(
                            "{verb}(): keep must be 'all', 'none' or 'random', got '{other}'"
                        )))
                    }
                };
                let state = self
                    .filesystems
                    .logwrites_replay(&self.root, point, keep)
                    .map_err(|error| fs_err(verb, error))?;
                Ok(dict(vec![
                    ("durable", whole_obj(state.durable)),
                    ("volatile", whole_obj(state.volatile)),
                    ("kept", whole_obj(state.kept)),
                ]))
            }
            "fs_cleanup" => {
                a.exact(0)?;
                a.no_kwargs()?;
                self.filesystems
                    .cleanup()
                    .map_err(|error| fs_err(verb, error))?;
                Ok(MontyObject::Bool(true))
            }
            _ => Err(value_err(format!("{verb}() is not a filesystem verb"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A log in the kernel's layout: super block, then per entry a header
    /// block and, for a write, its data blocks.
    fn synthetic_log(block: usize, entries: &[(u64, u64, u64, &[u8])]) -> Vec<u8> {
        let mut log = vec![0u8; block];
        log[0..8].copy_from_slice(&WRITE_LOG_MAGIC.to_le_bytes());
        log[8..16].copy_from_slice(&WRITE_LOG_VERSION.to_le_bytes());
        log[16..24].copy_from_slice(&(entries.len() as u64).to_le_bytes());
        log[24..28].copy_from_slice(&(block as u32).to_le_bytes());
        for &(sector, sectors, flags, payload) in entries {
            let mut header = vec![0u8; block];
            header[0..8].copy_from_slice(&sector.to_le_bytes());
            header[8..16].copy_from_slice(&sectors.to_le_bytes());
            header[16..24].copy_from_slice(&flags.to_le_bytes());
            if flags & LOG_MARK != 0 {
                header[24..32].copy_from_slice(&(payload.len() as u64).to_le_bytes());
                header[32..32 + payload.len()].copy_from_slice(payload);
                log.extend_from_slice(&header);
            } else {
                log.extend_from_slice(&header);
                if flags & LOG_DISCARD == 0 {
                    let mut data = payload.to_vec();
                    data.resize(sectors as usize * block, 0);
                    log.extend_from_slice(&data);
                }
            }
        }
        log
    }

    #[test]
    fn a_write_log_parses_into_its_entries() {
        let log = synthetic_log(
            512,
            &[
                (8, 2, 0, b"aa"),
                (0, 0, LOG_FLUSH, b""),
                (0, 0, LOG_MARK, b"acked-0"),
                (16, 1, LOG_FUA | LOG_FLUSH, b"cc"),
                (4, 4, LOG_DISCARD, b""),
            ],
        );
        let (block, entries) = parse_write_log(&mut std::io::Cursor::new(&log)).unwrap();
        assert_eq!(block, 512);
        let kinds: Vec<_> = entries.iter().map(LoggedWrite::kind).collect();
        assert_eq!(kinds, ["W", "F", "m:acked-0", "WFU", "D"]);
        assert_eq!(&log[entries[0].data_at as usize..][..2], b"aa");
        assert_eq!(&log[entries[3].data_at as usize..][..2], b"cc");
        assert_eq!(entries[4].sectors, 4);

        let mut short = log.clone();
        short.truncate(log.len() - 600);
        assert!(parse_write_log(&mut std::io::Cursor::new(&short)).is_err());
        let mut bad = log;
        bad[0] ^= 1;
        assert!(parse_write_log(&mut std::io::Cursor::new(&bad)).is_err());
    }

    /// Before the last flush everything is durable, FUA is durable anywhere,
    /// and every other write after that flush is up to the cache.
    #[test]
    fn a_crash_state_keeps_what_flushes_made_durable() {
        let write = |flags| LoggedWrite {
            sector: 0,
            sectors: 1,
            flags,
            data_at: 0,
            mark: None,
        };
        let flush = LoggedWrite {
            sectors: 0,
            ..write(LOG_FLUSH)
        };
        let entries = vec![
            write(0),         // 0: covered by the flush at 2
            write(0),         // 1: covered by the flush at 2
            flush.clone(),    // 2
            write(LOG_FUA),   // 3: durable on its own
            write(0),         // 4: volatile until the flush at 5 covers it
            write(LOG_FLUSH), // 5: a flush carrying data; its own data is volatile
            write(0),         // 6: volatile
        ];
        let (chosen, state) = crash_state(&entries, 7, Keep::None);
        assert_eq!(chosen, [0, 1, 3, 4]);
        assert_eq!(
            state,
            DeviceState {
                durable: 4,
                volatile: 2,
                kept: 0
            }
        );

        let (chosen, state) = crash_state(&entries, 5, Keep::None);
        assert_eq!(chosen, [0, 1, 3]);
        assert_eq!(
            state,
            DeviceState {
                durable: 3,
                volatile: 1,
                kept: 0
            }
        );
        let (chosen, _) = crash_state(&entries, 5, Keep::All);
        assert_eq!(chosen, [0, 1, 3, 4]);

        let (chosen, state) = crash_state(&entries, 2, Keep::None);
        assert!(chosen.is_empty());
        assert_eq!(state.volatile, 2);

        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..64 {
            let (chosen, state) = crash_state(&entries, 7, Keep::Random(seed));
            assert!(chosen.starts_with(&[0, 1, 3, 4]));
            assert_eq!(state.durable, 4);
            assert_eq!(state.kept, chosen.len() - 4);
            assert_eq!(crash_state(&entries, 7, Keep::Random(seed)).0, chosen);
            seen.insert(chosen);
        }
        assert_eq!(seen.len(), 4, "every subset of the two volatile writes");
    }
}
