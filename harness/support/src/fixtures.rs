//! Real-collaborator fixtures (§5.3) — real tmux on a private socket, real git in throwaway temp
//! repos, real SQLite in temp databases. Mock only true externals; never an in-process fake for
//! these. Each fixture cleans up on `Drop`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use anyhow::{bail, Context, Result};
use orc_store::Db;
use orc_supervisor::TmuxServer;
use tempfile::TempDir;

/// A real tmux server on a private socket, reaped on drop.
pub struct TmuxFixture {
    server: TmuxServer,
}

impl TmuxFixture {
    pub fn new() -> Self {
        Self {
            server: TmuxServer::ephemeral(),
        }
    }

    pub fn server(&self) -> &TmuxServer {
        &self.server
    }
}

impl Default for TmuxFixture {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TmuxFixture {
    fn drop(&mut self) {
        self.server.kill_server();
    }
}

/// A real, throwaway git repository with one initial commit and deterministic identity.
pub struct GitFixture {
    dir: TempDir,
}

impl GitFixture {
    pub fn new() -> Result<Self> {
        let dir = tempfile::tempdir().context("create temp git dir")?;
        let f = GitFixture { dir };
        f.git(&["init", "-q", "-b", "main"])?;
        f.git(&["config", "user.email", "test@orc.local"])?;
        f.git(&["config", "user.name", "orc test"])?;
        std::fs::write(f.path().join("README.md"), "fixture\n")?;
        f.git(&["add", "-A"])?;
        f.git(&["commit", "-q", "-m", "initial"])?;
        Ok(f)
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    /// Run real git in the fixture repo (deterministic author/committer).
    pub fn git(&self, args: &[&str]) -> Result<Output> {
        let out = Command::new("git")
            .args(args)
            .current_dir(self.path())
            .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
            .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
            .output()
            .with_context(|| format!("git {args:?}"))?;
        if !out.status.success() {
            bail!(
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        Ok(out)
    }

    /// The current `HEAD` commit hash.
    pub fn head(&self) -> Result<String> {
        Ok(
            String::from_utf8_lossy(&self.git(&["rev-parse", "HEAD"])?.stdout)
                .trim()
                .to_owned(),
        )
    }
}

/// A real SQLite database in a temp directory.
pub struct SqliteFixture {
    dir: TempDir,
    path: PathBuf,
}

impl SqliteFixture {
    pub fn new() -> Result<Self> {
        let dir = tempfile::tempdir().context("create temp db dir")?;
        let path = dir.path().join("orc.sqlite");
        Ok(SqliteFixture { dir, path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Open the store (WAL + migrations) at the fixture path.
    pub fn db(&self) -> Result<Db> {
        Ok(Db::open(&self.path)?)
    }

    pub fn dir(&self) -> &Path {
        self.dir.path()
    }
}
