//! **The co-planning Architecture Board aggregate (Phase 3b).**
//!
//! On a goal's Plan phase a roster of board-member agents deliberate in their panes; the Captain reads
//! their output and synthesizes a versioned plan, which is presented behind a durable `GateKind::Plan`
//! withhold and, on approval, decomposed into beads. The board's fold logic lands here once the
//! architecture-board design (the present→fold seam + the worker-cap accounting) is committed — the
//! §0 decomposition deliberately lands this module empty first (Fowler's call: split before the board
//! aggregate is grown, never after).
