//! §5.3 — an integration test drives **real** tmux, **real** git, and **real** SQLite together,
//! with no in-process fakes substituting for them.

use orc_harness::{GitFixture, SqliteFixture, TmuxFixture};

#[test]
fn drives_real_tmux_git_and_sqlite() {
    // Real git: a throwaway repo with a real branch + commit.
    let git = GitFixture::new().unwrap();
    let head0 = git.head().unwrap();
    git.git(&["checkout", "-q", "-b", "feat/x"]).unwrap();
    std::fs::write(git.path().join("a.txt"), "hi\n").unwrap();
    git.git(&["add", "-A"]).unwrap();
    git.git(&["commit", "-q", "-m", "add a"]).unwrap();
    let head1 = git.head().unwrap();
    assert_ne!(head0, head1, "a real commit advanced HEAD");
    assert_eq!(head0.len(), 40, "a real git object id");

    // Real SQLite: durable cursor survives a reopen.
    let sql = SqliteFixture::new().unwrap();
    {
        let db = sql.db().unwrap();
        db.save_cursor("fleet", 9).unwrap();
    }
    let db = sql.db().unwrap();
    assert_eq!(db.load_cursor("fleet").unwrap(), Some(9));

    // Real tmux: a private-socket server with a live pane.
    let tmux = TmuxFixture::new();
    let pane = tmux
        .server()
        .spawn_pane("r-rc", "engineer", "fake", None, "sleep", &["30"])
        .unwrap();
    assert!(tmux.server().find_pane_by_run("r-rc").unwrap().is_some());
    assert!(!tmux.server().pane_is_dead(&pane).unwrap());
}
