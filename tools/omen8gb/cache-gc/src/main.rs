use std::collections::{HashMap, HashSet};
use std::env;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use larp_pipeline::{CacheKey, Converter};

const SHADERS_TAG: &[u8; 8] = b"VICPSHD1";
const PIPELINES_TAG: &[u8; 8] = b"VICPSOS1";
const MANIFEST_MAGIC: &[u8; 8] = b"VICMAN01";
const BLOB_TAG: &[u8; 8] = b"VICBLOB1";
const BLOB_HEADER_LEN: usize = 8 + 8 + 16;
const VSH_MAGIC: &[u8; 4] = b"VSH1";
const TMP_MIN_AGE_SECS: u64 = 120;
const EPOCHS_FILE: &str = "vyre-compat-epochs.tsv";

/// Exact list of source paths hashed by `crates/larp-gpu/src/shader_cache.rs::build()`
/// in the exact order `larp_shader::sources()` returns them, followed by `shader_cache.rs`.
const SHADER_SOURCE_PATHS: &[&str] = &[
    "crates/larp-shader/src/bvh.rs",
    "crates/larp-shader/src/dxbc.rs",
    "crates/larp-shader/src/dxil.rs",
    "crates/larp-shader/src/emit/bitcode.rs",
    "crates/larp-shader/src/emit/bitcode/opt.rs",
    "crates/larp-shader/src/emit/by_hash.rs",
    "crates/larp-shader/src/emit/container.rs",
    "crates/larp-shader/src/emit/halves.rs",
    "crates/larp-shader/src/emit/lower.rs",
    "crates/larp-shader/src/emit/made.rs",
    "crates/larp-shader/src/emit/mod.rs",
    "crates/larp-shader/src/emit/sampler.rs",
    "crates/larp-shader/src/emit/shader.rs",
    "crates/larp-shader/src/emit/sites.rs",
    "crates/larp-shader/src/emit/threading.rs",
    "crates/larp-shader/src/emit/wave.rs",
    "crates/larp-shader/src/gfx10/fields.rs",
    "crates/larp-shader/src/gfx10/mod.rs",
    "crates/larp-shader/src/gfx10/opcodes.rs",
    "crates/larp-shader/src/gfx10/sp3.rs",
    "crates/larp-shader/src/io.rs",
    "crates/larp-shader/src/ir.rs",
    "crates/larp-shader/src/lib.rs",
    "crates/larp-shader/src/native.rs",
    "crates/larp-shader/src/resource.rs",
    "crates/larp-shader/src/spill.rs",
    "crates/larp-shader/src/structure.rs",
    "crates/larp-gpu/src/shader_cache.rs",
];

const V01_SWITCHES: &[&str] = &[
    "LARP_LOOP_REPORT",
    "LARP_MESH_EDGE_FLAGS",
    "LARP_SHADER_LOOP_LIMIT",
    "LARP_SHADER_OPT",
];

const CURRENT_SHADER_CACHE_RS: &str =
    include_str!("../../../../crates/larp-gpu/src/shader_cache.rs");

#[derive(Clone, Debug)]
struct Config {
    install_dir: PathBuf,
    cache_dir: PathBuf,
    repo_dir: PathBuf,
    collect: bool,
    keep_rollback: bool,
    keep_wide_math: bool,
    verify_blobs: bool,
    rollback_commit: String,
    v01_commit: String,
}

#[derive(Clone, Copy)]
struct ShaderEnv {
    view_heap_limit: u32,
    view_title_limit: u32,
    wave32: bool,
    host_float_bits: u32,
    host_nvidia: bool,
    native_fp16: bool,
    has_fp16_field: bool,
}

impl Default for ShaderEnv {
    fn default() -> Self {
        Self {
            view_heap_limit: 999_999,
            view_title_limit: 606_782,
            wave32: true,
            host_float_bits: 0,
            host_nvidia: true,
            native_fp16: true,
            has_fp16_field: true,
        }
    }
}

struct HashOnlyConverter {
    id: &'static str,
}

impl Converter for HashOnlyConverter {
    fn id(&self) -> &'static str {
        self.id
    }

    fn version(&self) -> u32 {
        2
    }

    fn convert(&self, _input: &[u8]) -> anyhow::Result<Vec<u8>> {
        bail!("HashOnlyConverter cannot be used for conversion")
    }
}

#[derive(Default, Clone, Copy, Debug)]
struct Stats {
    files: u64,
    bytes: u64,
}

impl Stats {
    fn add(&mut self, bytes: u64) {
        self.files += 1;
        self.bytes += bytes;
    }

    fn add_stats(&mut self, other: Stats) {
        self.files += other.files;
        self.bytes += other.bytes;
    }

    fn mb(self) -> f64 {
        self.bytes as f64 / (1024.0 * 1024.0)
    }

    fn gib(self) -> f64 {
        self.bytes as f64 / (1024.0 * 1024.0 * 1024.0)
    }
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn gib(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0 * 1024.0)
}

fn epoch_default_v02(cur_exe_mtime: &u64) -> u64 {
    cur_exe_mtime.saturating_sub(7200)
}

fn system_time_to_unix(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn running_blocked_processes() -> Vec<String> {
    let Ok(out) = Command::new("tasklist").args(["/NH", "/FO", "CSV"]).output() else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut hits = Vec::new();
    for line in text.lines() {
        let name = line.trim().trim_start_matches('"').split('"').next().unwrap_or("");
        let lower = name.to_ascii_lowercase();
        if matches!(lower.as_str(), "larp.exe" | "cargo.exe" | "rustc.exe" | "dxc.exe")
            && !hits.contains(&lower)
        {
            hits.push(lower);
        }
    }
    hits
}

fn parse_args() -> Result<Config> {
    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let cwd = env::current_dir()?;
    let default_install = find_install_dir(&cwd, exe_dir.as_deref())
        .unwrap_or_else(|| cwd.clone());
    let mut cfg = Config {
        cache_dir: default_install.join("cache-optimized"),
        repo_dir: default_install.join("source-v1.3.0"),
        install_dir: default_install,
        collect: false,
        keep_rollback: true,
        keep_wide_math: false,
        verify_blobs: false,
        rollback_commit: "96d4def".to_owned(),
        v01_commit: "6d27b65".to_owned(),
    };

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--audit" => cfg.collect = false,
            "--collect" => cfg.collect = true,
            "--keep-rollback" => {
                let next = args.next().unwrap_or_else(|| "true".to_owned());
                cfg.keep_rollback = !matches!(next.as_str(), "0" | "false" | "no" | "off");
            }
            "--prune-rollback" => cfg.keep_rollback = false,
            "--keep-wide-math" => cfg.keep_wide_math = true,
            "--verify-blobs" => cfg.verify_blobs = true,
            "--install-dir" => {
                let val = args.next().context("--install-dir expects a path")?;
                cfg.install_dir = PathBuf::from(&val);
                cfg.cache_dir = cfg.install_dir.join("cache-optimized");
                cfg.repo_dir = cfg.install_dir.join("source-v1.3.0");
            }
            "--cache-dir" => {
                cfg.cache_dir = PathBuf::from(args.next().context("--cache-dir expects a path")?);
            }
            "--repo-dir" => {
                cfg.repo_dir = PathBuf::from(args.next().context("--repo-dir expects a path")?);
            }
            "--rollback-commit" => {
                cfg.rollback_commit = args.next().context("--rollback-commit expects a git ref")?;
            }
            "--help" | "-h" => {
                println!(
                    "vyre-cache-gc [--audit | --collect] [--install-dir DIR] [--cache-dir DIR]\n\
                     [--repo-dir DIR] [--prune-rollback] [--keep-wide-math] [--verify-blobs]\n\
                     [--rollback-commit REV]"
                );
                std::process::exit(0);
            }
            other => bail!("unknown argument: {other}"),
        }
    }
    Ok(cfg)
}

fn find_install_dir(cwd: &Path, exe_dir: Option<&Path>) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    for start in [Some(cwd), exe_dir].into_iter().flatten() {
        for ancestor in start.ancestors() {
            candidates.push(ancestor.to_path_buf());
        }
    }
    candidates
        .into_iter()
        .find(|p| p.join("cache-optimized").is_dir() && p.join("bin").is_dir())
}

fn compute_build_digest<'a>(
    sources: impl Iterator<Item = &'a [u8]>,
    switches: &[&str],
    env: ShaderEnv,
) -> [u8; 32] {
    let limit = larp_shader::emit::loop_limit();
    let opt = larp_shader::emit::shader_opt();
    let mut hash = blake3::Hasher::new();
    for source in sources {
        hash.update(&(source.len() as u64).to_le_bytes());
        hash.update(source);
    }
    hash.update(&limit.to_le_bytes());
    hash.update(&env.view_heap_limit.to_le_bytes());
    hash.update(&env.view_title_limit.to_le_bytes());
    hash.update(&[u8::from(env.wave32)]);
    hash.update(&env.host_float_bits.to_le_bytes());
    hash.update(&[u8::from(env.host_nvidia)]);
    for &name in switches {
        hash.update(name.as_bytes());
        hash.update(b"=");
        if name == "LARP_FP16_FULL" && env.native_fp16 && env.has_fp16_field {
            hash.update(b"1");
        }
        hash.update(&[0]);
    }
    if env.has_fp16_field {
        hash.update(&[u8::from(env.native_fp16)]);
    }
    hash.update(&opt.to_le_bytes());
    *hash.finalize().as_bytes()
}

fn current_build_digest(native_fp16: bool) -> [u8; 32] {
    let sources = larp_shader::sources()
        .iter()
        .copied()
        .chain([CURRENT_SHADER_CACHE_RS])
        .map(str::as_bytes);
    compute_build_digest(
        sources,
        larp_shader::SWITCHES,
        ShaderEnv {
            native_fp16,
            ..ShaderEnv::default()
        },
    )
}

fn read_git_files(repo: &Path, rev: &str, paths: &[&str]) -> Result<Vec<Vec<u8>>> {
    let mut child = Command::new("git")
        .current_dir(repo)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("spawning git cat-file in {}", repo.display()))?;

    {
        let mut stdin = child.stdin.take().context("git stdin")?;
        for path in paths {
            writeln!(stdin, "{rev}:{path}")?;
        }
    }
    let out = child.wait_with_output()?;
    if !out.status.success() {
        bail!("git cat-file --batch failed for rev {rev}");
    }

    let data = &out.stdout;
    let mut pos = 0usize;
    let mut result = Vec::with_capacity(paths.len());
    for path in paths {
        let nl = data[pos..]
            .iter()
            .position(|&b| b == b'\n')
            .with_context(|| format!("missing header for {rev}:{path}"))?;
        let header = std::str::from_utf8(&data[pos..pos + nl])?;
        pos += nl + 1;
        if header.ends_with(" missing") {
            bail!("git object missing: {rev}:{path}");
        }
        let size: usize = header
            .split_whitespace()
            .last()
            .and_then(|s| s.parse().ok())
            .with_context(|| format!("bad git header `{header}` for {rev}:{path}"))?;
        result.push(data[pos..pos + size].to_vec());
        pos += size;
        if data.get(pos) == Some(&b'\n') {
            pos += 1;
        }
    }
    Ok(result)
}

fn git_build_digest(repo: &Path, rev: &str, switches: &[&str], env: ShaderEnv) -> Option<[u8; 32]> {
    let files = read_git_files(repo, rev, SHADER_SOURCE_PATHS).ok()?;
    Some(compute_build_digest(files.iter().map(Vec::as_slice), switches, env))
}

fn read_length_prefixed_store(path: &Path, expected_tag: &[u8; 8]) -> Result<(Vec<Vec<u8>>, u64)> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let total_len = file.metadata()?.len();
    let mut reader = BufReader::with_capacity(256 * 1024, file);
    let mut tag = [0u8; 8];
    if reader.read_exact(&mut tag).is_err() || &tag != expected_tag {
        bail!("{} does not start with expected tag", path.display());
    }
    let mut consumed = 8u64;
    let mut records = Vec::new();
    let mut len_buf = [0u8; 4];
    loop {
        match reader.read_exact(&mut len_buf) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e.into()),
        }
        let len = u32::from_le_bytes(len_buf) as usize;
        if consumed + 4 + len as u64 > total_len {
            break;
        }
        let mut body = vec![0u8; len];
        if reader.read_exact(&mut body).is_err() {
            break;
        }
        consumed += 4 + len as u64;
        records.push(body);
    }
    Ok((records, total_len - consumed))
}

fn precompute_container_meta(containers: &[Vec<u8>]) -> Vec<(bool, [u8; 32])> {
    containers
        .iter()
        .map(|c| {
            (
                larp_shader::emit::differs_by_diagnostics(c),
                larp_shader::emit::rules_for(c),
            )
        })
        .collect()
}

fn shader_key_set(
    containers: &[Vec<u8>],
    meta: &[(bool, [u8; 32])],
    build: &[u8; 32],
) -> HashSet<String> {
    let normal = HashOnlyConverter { id: "shader.dxil" };
    let quad = HashOnlyConverter { id: "shader-quad-mask.dxil" };
    let mut keys = HashSet::with_capacity(containers.len() * 2);
    let mut scratch = Vec::new();

    for (c, &(diag, rules)) in containers.iter().zip(meta.iter()) {
        push_keys(&mut keys, &mut scratch, &normal, &quad, build, diag, &rules, c);
    }
    keys
}

#[allow(clippy::too_many_arguments)]
fn push_keys(
    out: &mut HashSet<String>,
    scratch: &mut Vec<u8>,
    normal: &HashOnlyConverter,
    quad: &HashOnlyConverter,
    build: &[u8; 32],
    diagnostics: bool,
    rules: &[u8; 32],
    container: &[u8],
) {
    for diag in if diagnostics { [false, true].as_slice() } else { [false].as_slice() } {
        scratch.clear();
        scratch.extend_from_slice(build);
        scratch.push(1); // wave32 = true on RTX 5050
        scratch.push(u8::from(*diag));
        scratch.extend_from_slice(rules);
        scratch.extend_from_slice(container);
        out.insert(CacheKey::new(normal, scratch).to_hex());
        out.insert(CacheKey::new(quad, scratch).to_hex());
    }
}

fn verify_vsh1_header(path: &Path) -> bool {
    let Ok(mut f) = File::open(path) else { return false };
    let mut buf = [0u8; 8];
    f.read_exact(&mut buf).is_ok() && &buf[..4] == VSH_MAGIC
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ShaderKind {
    CurrentV03,
    CurrentWideMath,
    RollbackV02,
    ObsoleteV01,
    ObsoleteOther,
}

fn dir_stats(dir: &Path) -> Stats {
    let mut s = Stats::default();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                s.add_stats(dir_stats(&path));
            } else if let Ok(meta) = entry.metadata() {
                s.add(meta.len());
            }
        }
    }
    s
}

#[derive(Clone, Debug)]
struct WarmManifest {
    identity_hex: String,
    blob_names: HashSet<String>,
    total_records: usize,
    truncated_bytes: usize,
}

fn read_warm_manifest(path: &Path) -> Result<WarmManifest> {
    let bytes = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    if bytes.len() < 40 || &bytes[..8] != MANIFEST_MAGIC {
        bail!("invalid warm-manifest header in {}", path.display());
    }
    let identity_hex = to_hex(&bytes[8..40]);
    let body = &bytes[40..];
    let mut blob_names = HashSet::new();
    let mut total_records = 0usize;
    for chunk in body.chunks_exact(32) {
        total_records += 1;
        blob_names.insert(to_hex(&chunk[16..32]));
    }
    Ok(WarmManifest {
        identity_hex,
        blob_names,
        total_records,
        truncated_bytes: body.len() % 32,
    })
}

fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}

fn verify_blob_file(path: &Path, verify_hash: bool) -> bool {
    let Ok(meta) = fs::metadata(path) else { return false };
    if meta.len() <= BLOB_HEADER_LEN as u64 {
        return false;
    }
    if !verify_hash {
        let Ok(mut f) = File::open(path) else { return false };
        let mut hdr = [0u8; BLOB_HEADER_LEN];
        if f.read_exact(&mut hdr).is_err() {
            return false;
        }
        let expected_len = u64::from_le_bytes(hdr[8..16].try_into().unwrap_or_default());
        return &hdr[..8] == BLOB_TAG && meta.len() == BLOB_HEADER_LEN as u64 + expected_len;
    }
    let Ok(bytes) = fs::read(path) else { return false };
    if bytes.len() <= BLOB_HEADER_LEN || &bytes[..8] != BLOB_TAG {
        return false;
    }
    let expected_len = u64::from_le_bytes(bytes[8..16].try_into().unwrap_or_default());
    if expected_len != (bytes.len() - BLOB_HEADER_LEN) as u64 {
        return false;
    }
    blake3::hash(&bytes[BLOB_HEADER_LEN..]).as_bytes()[..16] == bytes[16..BLOB_HEADER_LEN]
}

fn blake3_file(path: &Path) -> Result<[u8; 32]> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(*hasher.finalize().as_bytes())
}

fn folder_replace_identity(dir: &Path) -> String {
    let mut files = Vec::new();
    collect_files_sorted(dir, dir, &mut files);
    let mut hasher = blake3::Hasher::new();
    for (rel, full) in files {
        hasher.update(&(rel.len() as u64).to_le_bytes());
        hasher.update(rel.as_bytes());
        if let Ok(h) = blake3_file(&full) {
            hasher.update(&h);
        }
    }
    to_hex(hasher.finalize().as_bytes())
}

fn collect_files_sorted(root: &Path, cur: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = fs::read_dir(cur) else { return };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_files_sorted(root, &p, out);
        } else if p.is_file() {
            let rel = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, p));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct EpochState {
    active_shader_build: String,
    active_replace_id: String,
    active_blobs_dir: String,
    active_era_start: u64,
    rollback_shader_build: String,
    rollback_era_start: u64,
    rollback_era_end: u64,
}

fn load_epochs(path: &Path) -> Option<EpochState> {
    let text = fs::read_to_string(path).ok()?;
    let mut map = HashMap::new();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if let Some((k, v)) = line.split_once('\t') {
            map.insert(k.trim().to_owned(), v.trim().to_owned());
        }
    }
    Some(EpochState {
        active_shader_build: map.get("active_shader_build")?.clone(),
        active_replace_id: map.get("active_replace_id")?.clone(),
        active_blobs_dir: map.get("active_blobs_dir")?.clone(),
        active_era_start: map.get("active_era_start")?.parse().ok()?,
        rollback_shader_build: map.get("rollback_shader_build").cloned().unwrap_or_default(),
        rollback_era_start: map.get("rollback_era_start").and_then(|s| s.parse().ok()).unwrap_or(0),
        rollback_era_end: map.get("rollback_era_end").and_then(|s| s.parse().ok()).unwrap_or(0),
    })
}

fn save_epochs(path: &Path, state: &EpochState) -> Result<()> {
    let tmp = path.with_extension("tsv.tmp");
    let mut w = BufWriter::new(File::create(&tmp)?);
    writeln!(w, "# VYRE compatibility epochs for safe selective cache reuse across builds")?;
    writeln!(w, "active_shader_build\t{}", state.active_shader_build)?;
    writeln!(w, "active_replace_id\t{}", state.active_replace_id)?;
    writeln!(w, "active_blobs_dir\t{}", state.active_blobs_dir)?;
    writeln!(w, "active_era_start\t{}", state.active_era_start)?;
    writeln!(w, "rollback_shader_build\t{}", state.rollback_shader_build)?;
    writeln!(w, "rollback_era_start\t{}", state.rollback_era_start)?;
    writeln!(w, "rollback_era_end\t{}", state.rollback_era_end)?;
    w.flush()?;
    drop(w);
    fs::rename(&tmp, path)?;
    Ok(())
}

fn reconcile_epochs(
    existing: Option<EpochState>,
    cur_shader_build: &str,
    cur_replace_id: &str,
    cur_blobs_dir: &str,
    cur_exe_mtime: u64,
    rollback_shader_build: &str,
    rollback_exe_mtime: u64,
) -> EpochState {
    match existing {
        Some(prev)
            if prev.active_shader_build == cur_shader_build
                && prev.active_replace_id == cur_replace_id
                && prev.active_blobs_dir == cur_blobs_dir =>
        {
            // Future compatible build (or re-run): preserve exact compatibility start timestamp!
            prev
        }
        Some(prev) => {
            // Shader/replacement compatibility genuinely changed -> demote previous active into rollback.
            let new_start = cur_exe_mtime.max(prev.active_era_start + 1);
            EpochState {
                active_shader_build: cur_shader_build.to_owned(),
                active_replace_id: cur_replace_id.to_owned(),
                active_blobs_dir: cur_blobs_dir.to_owned(),
                active_era_start: new_start,
                rollback_shader_build: prev.active_shader_build,
                rollback_era_start: prev.active_era_start,
                rollback_era_end: new_start,
            }
        }
        None => EpochState {
            active_shader_build: cur_shader_build.to_owned(),
            active_replace_id: cur_replace_id.to_owned(),
            active_blobs_dir: cur_blobs_dir.to_owned(),
            // Allow 60s clock skew below bin/larp.exe deployment timestamp
            active_era_start: cur_exe_mtime.saturating_sub(60),
            rollback_shader_build: rollback_shader_build.to_owned(),
            // Backups/vyre-v0.2.0-before-v0.3 was deployed around rollback_exe_mtime (19:19 IST)
            rollback_era_start: rollback_exe_mtime.saturating_sub(420),
            rollback_era_end: cur_exe_mtime.saturating_sub(60),
        },
    }
}

fn prune_empty_hex_subdirs(root: &Path) -> u64 {
    let mut removed = 0u64;
    let Ok(rd) = fs::read_dir(root) else { return 0 };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() && entry.file_name().len() == 2 {
            if fs::read_dir(&p).map_or(false, |mut it| it.next().is_none()) {
                if fs::remove_dir(&p).is_ok() {
                    removed += 1;
                }
            }
        }
    }
    removed
}

fn run(cfg: &Config) -> Result<ExitCode> {
    let blocked = running_blocked_processes();
    if !blocked.is_empty() {
        println!(
            "WARNING: active game/compiler process(es) detected: {}",
            blocked.join(", ")
        );
        if cfg.collect {
            bail!(
                "refusing --collect while active game/compiler processes are running: {}",
                blocked.join(", ")
            );
        }
    }

    // Match host parameters used on OMEN RTX 5050 so `rules_for` / `differs_by_diagnostics` match runtime.
    larp_shader::emit::set_view_heap_limit(999_999);
    larp_shader::emit::set_view_title_limit(606_782);
    larp_shader::emit::set_host_nvidia(true);
    larp_shader::emit::set_host_native_fp16(true);
    larp_shader::emit::set_host_max_wave(32);

    let dstorage_dir = cfg.cache_dir.join("dstorage");
    let images_dir = cfg.cache_dir.join("images");
    let pipelines_dir = cfg.cache_dir.join("pipelines");
    let shaders_dir = cfg.cache_dir.join("shaders");

    let dstorage_stats = dir_stats(&dstorage_dir);
    let images_stats = dir_stats(&images_dir);

    let created_shaders_path = pipelines_dir.join("created-shaders.bin");
    let created_pipelines_path = pipelines_dir.join("created-pipelines.bin");
    let drawn_path = pipelines_dir.join("drawn-pipelines.txt");
    let quad_path = pipelines_dir.join("quad-pipelines.txt");

    let (containers, cs_tail) = read_length_prefixed_store(&created_shaders_path, SHADERS_TAG)?;
    let (pipeline_records, cp_tail) =
        read_length_prefixed_store(&created_pipelines_path, PIPELINES_TAG)?;

    let mut reusable_inputs = Stats::default();
    for p in [&created_shaders_path, &created_pipelines_path, &drawn_path, &quad_path] {
        if let Ok(meta) = fs::metadata(p) {
            reusable_inputs.add(meta.len());
        }
    }

    let build_v03 = current_build_digest(true);
    let build_v03_wide = current_build_digest(false);
    let build_v02 = git_build_digest(
        &cfg.repo_dir,
        &cfg.rollback_commit,
        larp_shader::SWITCHES,
        ShaderEnv {
            native_fp16: true,
            has_fp16_field: true,
            ..ShaderEnv::default()
        },
    );
    let build_v01 = git_build_digest(
        &cfg.repo_dir,
        &cfg.v01_commit,
        V01_SWITCHES,
        ShaderEnv {
            native_fp16: false,
            has_fp16_field: false,
            ..ShaderEnv::default()
        },
    );

    let meta = precompute_container_meta(&containers);
    let keys_v03 = shader_key_set(&containers, &meta, &build_v03);
    let keys_v03_wide = shader_key_set(&containers, &meta, &build_v03_wide);
    let keys_v02 = build_v02
        .as_ref()
        .map(|b| shader_key_set(&containers, &meta, b))
        .unwrap_or_default();
    let keys_v01 = build_v01
        .as_ref()
        .map(|b| shader_key_set(&containers, &meta, b))
        .unwrap_or_default();

    let now_unix = system_time_to_unix(SystemTime::now());
    let mut sh_buckets: HashMap<&'static str, Stats> = HashMap::new();
    let mut delete_shader_paths: Vec<(PathBuf, u64)> = Vec::new();
    let mut shader_total = Stats::default();

    for bucket in fs::read_dir(&shaders_dir)? {
        let bucket = bucket?;
        let bucket_path = bucket.path();
        if !bucket_path.is_dir() {
            if let Ok(m) = bucket.metadata() {
                shader_total.add(m.len());
                if bucket.file_name().to_string_lossy().contains(".tmp") {
                    let age = now_unix.saturating_sub(
                        m.modified().map(system_time_to_unix).unwrap_or(now_unix),
                    );
                    if age >= TMP_MIN_AGE_SECS {
                        sh_buckets.entry("temp_stale").or_default().add(m.len());
                        delete_shader_paths.push((bucket_path, m.len()));
                    } else {
                        sh_buckets.entry("temp_recent_keep").or_default().add(m.len());
                    }
                }
            }
            continue;
        }
        let prefix = bucket.file_name().to_string_lossy().into_owned();
        for entry in fs::read_dir(&bucket_path)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let len = entry.metadata()?.len();
            shader_total.add(len);
            let fname = entry.file_name().to_string_lossy().into_owned();
            if fname.starts_with(".tmp") || fname.ends_with(".tmp") {
                let age = entry
                    .metadata()?
                    .modified()
                    .map(system_time_to_unix)
                    .map_or(0, |mt| now_unix.saturating_sub(mt));
                if age >= TMP_MIN_AGE_SECS {
                    sh_buckets.entry("temp_stale").or_default().add(len);
                    delete_shader_paths.push((path, len));
                } else {
                    sh_buckets.entry("temp_recent_keep").or_default().add(len);
                }
                continue;
            }
            if len == 0 {
                sh_buckets.entry("damaged").or_default().add(len);
                delete_shader_paths.push((path, len));
                continue;
            }
            let key_hex = format!("{prefix}{fname}");
            let kind = if keys_v03.contains(&key_hex) {
                ShaderKind::CurrentV03
            } else if keys_v03_wide.contains(&key_hex) {
                ShaderKind::CurrentWideMath
            } else if keys_v02.contains(&key_hex) {
                ShaderKind::RollbackV02
            } else if keys_v01.contains(&key_hex) {
                ShaderKind::ObsoleteV01
            } else {
                ShaderKind::ObsoleteOther
            };
            let (label, remove) = match kind {
                ShaderKind::CurrentV03 => ("v0.3.0_active", false),
                ShaderKind::CurrentWideMath => ("v0.3.0_wide_math", !cfg.keep_wide_math),
                ShaderKind::RollbackV02 => ("v0.2.0_rollback", !cfg.keep_rollback),
                ShaderKind::ObsoleteV01 => ("v0.1.0_obsolete", true),
                ShaderKind::ObsoleteOther => ("pre_v0.1_or_orphan", true),
            };
            if !remove && !verify_vsh1_header(&path) {
                sh_buckets.entry("damaged").or_default().add(len);
                delete_shader_paths.push((path, len));
                continue;
            }
            sh_buckets.entry(label).or_default().add(len);
            if remove {
                delete_shader_paths.push((path, len));
            }
        }
    }

    // Pipeline blobs & warm manifest classification
    let active_blobs_dirs: Vec<PathBuf> = fs::read_dir(&pipelines_dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();

    // Primary active driver folder (Windows native blobs matching live 621.01 + newest manifest)
    let mut best_blobs_dir: Option<PathBuf> = None;
    let mut best_manifest_mtime = 0u64;
    for d in &active_blobs_dirs {
        let mpath = d.join("warm-manifest-v1.bin");
        if let Ok(meta) = fs::metadata(&mpath) {
            let mt = meta.modified().map(system_time_to_unix).unwrap_or(0);
            if mt >= best_manifest_mtime {
                best_manifest_mtime = mt;
                best_blobs_dir = Some(d.clone());
            }
        }
    }
    let primary_blobs_dir = best_blobs_dir
        .or_else(|| active_blobs_dirs.first().cloned())
        .context("no pipeline blobs directory found under cache-optimized\\pipelines")?;

    let manifest_path = primary_blobs_dir.join("warm-manifest-v1.bin");
    let manifest = read_warm_manifest(&manifest_path)?;
    let manifest_file_len = fs::metadata(&manifest_path)?.len();

    let cur_exe_mtime = fs::metadata(cfg.install_dir.join("bin\\larp.exe"))
        .and_then(|m| m.modified())
        .map(system_time_to_unix)
        .unwrap_or(now_unix);
    let rollback_exe_mtime = fs::metadata(
        cfg.install_dir
            .join("backups\\vyre-v0.2.0-before-v0.3\\larp.exe"),
    )
    .and_then(|m| m.modified())
    .map(system_time_to_unix)
    .unwrap_or(epoch_default_v02(&cur_exe_mtime));
    let v01_exe_mtime = fs::metadata(
        cfg.install_dir
            .join("backups\\vyre-v0.1.0-before-v0.2\\larp.exe"),
    )
    .and_then(|m| m.modified())
    .map(system_time_to_unix)
    .unwrap_or(0);

    let epochs_path = pipelines_dir.join(EPOCHS_FILE);
    let cur_build_hex = to_hex(&build_v03);
    let cur_replace_id = folder_replace_identity(&cfg.install_dir.join("bin\\shader-replace"));
    let blobs_dir_name = primary_blobs_dir
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let rb_build_hex = build_v02.as_ref().map(|b| to_hex(b)).unwrap_or_default();
    let epoch = reconcile_epochs(
        load_epochs(&epochs_path),
        &cur_build_hex,
        &cur_replace_id,
        &blobs_dir_name,
        cur_exe_mtime,
        &rb_build_hex,
        rollback_exe_mtime,
    );

    let mut pso_buckets: HashMap<&'static str, Stats> = HashMap::new();
    let mut delete_pso_paths: Vec<(PathBuf, u64)> = Vec::new();
    let mut manifest_verified_blobs = 0u64;
    let mut pso_total = Stats::default();

    for dir in &active_blobs_dirs {
        let is_primary = dir == &primary_blobs_dir;
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                let len = entry.metadata()?.len();
                pso_total.add(len);
                let name = entry.file_name().to_string_lossy().into_owned();
                if is_primary && name == "warm-manifest-v1.bin" {
                    pso_buckets.entry("v0.3.0_warm_manifest").or_default().add(len);
                } else if name.contains(".tmp") {
                    let age = entry
                        .metadata()?
                        .modified()
                        .map(system_time_to_unix)
                        .map_or(0, |mt| now_unix.saturating_sub(mt));
                    if age >= TMP_MIN_AGE_SECS {
                        pso_buckets.entry("temp_stale").or_default().add(len);
                        delete_pso_paths.push((path, len));
                    } else {
                        pso_buckets.entry("temp_recent_keep").or_default().add(len);
                    }
                } else {
                    pso_buckets.entry("obsolete_other_driver_or_extra").or_default().add(len);
                    if !is_primary {
                        delete_pso_paths.push((path, len));
                    }
                }
                continue;
            }
            let prefix = entry.file_name().to_string_lossy().into_owned();
            for sub in fs::read_dir(&path)? {
                let sub = sub?;
                let bpath = sub.path();
                if !bpath.is_file() {
                    continue;
                }
                let meta = sub.metadata()?;
                let len = meta.len();
                pso_total.add(len);
                let fname = sub.file_name().to_string_lossy().into_owned();
                if fname.starts_with(".tmp") || fname.ends_with(".tmp") {
                    let age = meta
                        .modified()
                        .map(system_time_to_unix)
                        .map_or(0, |mt| now_unix.saturating_sub(mt));
                    if age >= TMP_MIN_AGE_SECS {
                        pso_buckets.entry("temp_stale").or_default().add(len);
                        delete_pso_paths.push((bpath, len));
                    } else {
                        pso_buckets.entry("temp_recent_keep").or_default().add(len);
                    }
                    continue;
                }
                if !is_primary {
                    pso_buckets.entry("obsolete_other_driver_dir").or_default().add(len);
                    delete_pso_paths.push((bpath, len));
                    continue;
                }
                let blob_hex = format!("{prefix}{fname}");
                let in_manifest = manifest.blob_names.contains(&blob_hex);
                let mtime = meta.modified().map(system_time_to_unix).unwrap_or(0);
                if in_manifest {
                    if !verify_blob_file(&bpath, true) {
                        pso_buckets.entry("damaged").or_default().add(len);
                        delete_pso_paths.push((bpath, len));
                        continue;
                    }
                    manifest_verified_blobs += 1;
                    pso_buckets.entry("v0.3.0_manifest_blobs").or_default().add(len);
                    continue;
                }
                if mtime >= epoch.active_era_start {
                    if !verify_blob_file(&bpath, cfg.verify_blobs) {
                        pso_buckets.entry("damaged").or_default().add(len);
                        delete_pso_paths.push((bpath, len));
                        continue;
                    }
                    pso_buckets.entry("v0.3.0_era_blobs").or_default().add(len);
                } else if epoch.rollback_era_start > 0
                    && mtime >= epoch.rollback_era_start
                    && mtime < epoch.rollback_era_end
                {
                    if cfg.keep_rollback && !verify_blob_file(&bpath, cfg.verify_blobs) {
                        pso_buckets.entry("damaged").or_default().add(len);
                        delete_pso_paths.push((bpath, len));
                        continue;
                    }
                    pso_buckets.entry("v0.2.0_rollback").or_default().add(len);
                    if !cfg.keep_rollback {
                        delete_pso_paths.push((bpath, len));
                    }
                } else if v01_exe_mtime > 0 && mtime >= v01_exe_mtime.saturating_sub(3600) {
                    pso_buckets.entry("v0.1.0_obsolete").or_default().add(len);
                    delete_pso_paths.push((bpath, len));
                } else {
                    pso_buckets.entry("pre_v0.1_dec09_obsolete").or_default().add(len);
                    delete_pso_paths.push((bpath, len));
                }
            }
        }
    }

    let total_all = Stats {
        files: dstorage_stats.files + images_stats.files + reusable_inputs.files + shader_total.files + pso_total.files,
        bytes: dstorage_stats.bytes + images_stats.bytes + reusable_inputs.bytes + shader_total.bytes + pso_total.bytes,
    };
    let delete_shader_stats = delete_shader_paths
        .iter()
        .fold(Stats::default(), |mut acc, (_, b)| {
            acc.add(*b);
            acc
        });
    let delete_pso_stats = delete_pso_paths
        .iter()
        .fold(Stats::default(), |mut acc, (_, b)| {
            acc.add(*b);
            acc
        });
    let total_reclaim = Stats {
        files: delete_shader_stats.files + delete_pso_stats.files,
        bytes: delete_shader_stats.bytes + delete_pso_stats.bytes,
    };
    let rollback_kept = if cfg.keep_rollback {
        let s = sh_buckets.get("v0.2.0_rollback").copied().unwrap_or_default();
        let p = pso_buckets.get("v0.2.0_rollback").copied().unwrap_or_default();
        Stats {
            files: s.files + p.files,
            bytes: s.bytes + p.bytes,
        }
    } else {
        Stats::default()
    };

    println!("=== VYRE Cache Audit ({}) ===", cfg.cache_dir.display());
    println!(
        "Total cache size       : {:>7} files | {:>8.2} MB ({:.2} GiB)",
        total_all.files,
        total_all.mb(),
        total_all.gib()
    );
    println!(
        "DirectStorage (reusable): {:>6} files | {:>8.2} MB",
        dstorage_stats.files,
        dstorage_stats.mb()
    );
    println!(
        "Images (reusable)       : {:>6} files | {:>8.2} MB",
        images_stats.files,
        images_stats.mb()
    );
    println!(
        "Pipeline inputs         : {:>6} files | {:>8.2} MB (containers={}, records={}, tails={}/{})",
        reusable_inputs.files,
        reusable_inputs.mb(),
        containers.len(),
        pipeline_records.len(),
        cs_tail,
        cp_tail
    );
    println!(
        "Warm manifest           :      1 file  | {:>8.2} KB (identity={}.., entries={}, verified_blobs={}/{}, tail={} B)",
        manifest_file_len as f64 / 1024.0,
        &manifest.identity_hex[..16],
        manifest.total_records,
        manifest_verified_blobs,
        manifest.blob_names.len(),
        manifest.truncated_bytes
    );
    println!("Shader build v0.3.0     : {}", cur_build_hex);
    if let Some(b2) = &build_v02 {
        println!("Shader build v0.2.0     : {} (rollback)", to_hex(b2));
    }
    if let Some(b1) = &build_v01 {
        println!("Shader build v0.1.0     : {} (superseded)", to_hex(b1));
    }

    println!("\n--- Shader Cache Breakdown (total: {} files, {:.2} MB) ---", shader_total.files, shader_total.mb());
    let mut sk: Vec<_> = sh_buckets.iter().collect();
    sk.sort_by_key(|(k, _)| *k);
    for (k, v) in sk {
        println!("  {:<26} {:>7} files | {:>8.2} MB", k, v.files, v.mb());
    }

    println!("\n--- PSO Blob Breakdown (total: {} files, {:.2} MB) ---", pso_total.files, pso_total.mb());
    let mut pk: Vec<_> = pso_buckets.iter().collect();
    pk.sort_by_key(|(k, _)| *k);
    for (k, v) in pk {
        println!("  {:<28} {:>7} files | {:>8.2} MB", k, v.files, v.mb());
    }

    println!("\n--- Summary ---");
    println!(
        "Preserved active+reusable : {:>7} files | {:>8.2} MB ({:.2} GiB)",
        total_all.files - total_reclaim.files - rollback_kept.files,
        mb(total_all.bytes - total_reclaim.bytes - rollback_kept.bytes),
        gib(total_all.bytes - total_reclaim.bytes - rollback_kept.bytes)
    );
    if cfg.keep_rollback {
        println!(
            "Preserved v0.2.0 rollback : {:>7} files | {:>8.2} MB ({:.2} GiB) [backups\\vyre-v0.2.0-before-v0.3]",
            rollback_kept.files,
            rollback_kept.mb(),
            rollback_kept.gib()
        );
    }
    println!(
        "Obsolete / recoverable    : {:>7} files | {:>8.2} MB ({:.2} GiB)",
        total_reclaim.files,
        total_reclaim.mb(),
        total_reclaim.gib()
    );

    if cfg.collect {
        let mut deleted_files = 0u64;
        let mut deleted_bytes = 0u64;
        let mut errors = 0u64;
        for (p, len) in delete_shader_paths.iter().chain(delete_pso_paths.iter()) {
            match fs::remove_file(p) {
                Ok(()) => {
                    deleted_files += 1;
                    deleted_bytes += *len;
                }
                Err(_) => errors += 1,
            }
        }
        let sh_dirs = prune_empty_hex_subdirs(&shaders_dir);
        let mut pso_dirs = 0u64;
        for d in &active_blobs_dirs {
            pso_dirs += prune_empty_hex_subdirs(d);
            if d != &primary_blobs_dir
                && fs::read_dir(d).map_or(false, |mut it| it.next().is_none())
            {
                let _ = fs::remove_dir(d);
            }
        }
        save_epochs(&epochs_path, &epoch)?;
        println!(
            "\nGC complete: deleted {} files ({:.2} MB / {:.2} GiB), pruned {}/{} empty shader/PSO buckets, errors={}.",
            deleted_files,
            mb(deleted_bytes),
            gib(deleted_bytes),
            sh_dirs,
            pso_dirs,
            errors
        );
        println!(
            "Updated compatibility epoch index: {}",
            epochs_path.display()
        );
    } else {
        println!("\nDry-run audit only (pass --collect to reclaim {:.2} GiB).", total_reclaim.gib());
    }

    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    let cfg = match parse_args() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("vyre-cache-gc: {e:#}");
            return ExitCode::from(2);
        }
    };
    match run(&cfg) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("vyre-cache-gc error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconcile_keeps_era_when_shader_and_replace_match() {
        let initial = reconcile_epochs(
            None,
            "buildA",
            "rep1",
            "blobs-x",
            1_000_000,
            "build0",
            900_000,
        );
        let unchanged = reconcile_epochs(
            Some(initial.clone()),
            "buildA",
            "rep1",
            "blobs-x",
            1_500_000,
            "build0",
            900_000,
        );
        assert_eq!(initial, unchanged);
    }

    #[test]
    fn reconcile_promotes_old_active_to_rollback_on_shader_change() {
        let initial = reconcile_epochs(
            None,
            "buildA",
            "rep1",
            "blobs-x",
            1_000_000,
            "build0",
            900_000,
        );
        let next = reconcile_epochs(
            Some(initial.clone()),
            "buildB",
            "rep1",
            "blobs-x",
            1_500_000,
            "buildA",
            1_000_000,
        );
        assert_eq!(next.rollback_shader_build, "buildA");
        assert_eq!(next.rollback_era_start, initial.active_era_start);
        assert_eq!(next.rollback_era_end, next.active_era_start);
        assert_eq!(next.active_shader_build, "buildB");
    }

    #[test]
    fn blob_header_and_hash_validation() {
        let dir = env::temp_dir().join(format!("vyre-gc-blob-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let ok_path = dir.join("ok");
        let payload = b"compiled-driver-blob";
        let mut data = Vec::new();
        data.extend_from_slice(BLOB_TAG);
        data.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        data.extend_from_slice(&blake3::hash(payload).as_bytes()[..16]);
        data.extend_from_slice(payload);
        fs::write(&ok_path, &data).unwrap();
        assert!(verify_blob_file(&ok_path, true));

        let bad_path = dir.join("bad");
        data[BLOB_HEADER_LEN] ^= 0xff;
        fs::write(&bad_path, &data).unwrap();
        assert!(!verify_blob_file(&bad_path, true));

        let _ = fs::remove_dir_all(&dir);
    }
}
