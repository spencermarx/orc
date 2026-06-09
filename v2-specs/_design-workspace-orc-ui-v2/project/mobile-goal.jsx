/* Orc mobile — work surfaces (Goal build/graph/plan, Session, Conversation sheet, Command palette, New goal) */

function MRail({current}){
  const phases=['Investigate','Plan','Decompose','Dispatch','Setup','Build','Review','Deliver'];
  return (
    <div className="m-rail">
      {phases.map((p,i)=>{
        const cls=i<current?'done':(i===current?'now':'');
        return (
          <div className={"m-phase "+cls} key={i}>
            <div className="node">{i<current?'✓':(i===current?<svg className="m-spin" viewBox="0 0 24 24" width="11" height="11" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round"><path d="M21 12a9 9 0 1 1-6.219-8.56"/></svg>:'')}</div>
            {i<phases.length-1 && <span className="conn"></span>}
            <span className="nm">{p}</span>
          </div>
        );
      })}
    </div>
  );
}

function MGoalHead({state}){
  return (
    <div className="m-top"><span className="m-back">{Ico.back}</span><div style={{minWidth:0}}><div className="m-ttl mono">feat/rate-limiting</div><div className="m-sub">Captain · 4 workers · 1 awaiting you</div></div><span className="grow"></span><span className="m-pill">$4.10</span></div>
  );
}

/* ---------- Goal · Build (bead bento) ---------- */
function MBead({sc,id,name,status,warm,tag,lines,foot}){
  return (
    <div className={"m-bcard"+(warm?' warm':'')}>
      <div className="m-bcard-h"><span className={"dot "+sc}></span><span className="bid">{id}</span><span className="bnm">{name}</span><span className="bst">{status}</span></div>
      {tag && <div className="tagchip">{tag}</div>}
      <div className={"term"+(warm?' warm':'')}>{lines}</div>
      <div className="m-bcard-f">{foot.map((f,i)=><span key={i}>{f}</span>)}</div>
    </div>
  );
}
function MGoalBuild(){
  return (
    <div className="mscreen">
      <MGoalHead/>
      <MRail current={5}/>
      <div className="m-toolrow"><span className="m-seg"><b className="on">Bento</b><b>Graph</b></span><span className="m-sub">4 beads</span></div>
      <div className="m-scroll">
        <div className="m-pad" style={{paddingTop:8}}>
          <MBead sc="green" id="bd-a1b2" name="limiter-middleware" status="WORKING"
            lines={<><div className="l d">$ pnpm test middleware</div><div className="l c">✓ token bucket refills</div><div className="l c">✓ rejects over limit</div><div className="l">› writing rate headers<span className="cur"></span></div></>}
            foot={["work/rl/bd-a1b2","12m","$1.20"]}/>
          <MBead sc="blue" id="bd-3e9c" name="config-endpoint" status="REVIEWING · R2"
            lines={<><div className="l d">reviewer: changes requested</div><div className="l a">! validate negative limits</div><div className="l">› applying feedback<span className="cur"></span></div></>}
            foot={["work/rl/bd-3e9c","20m","$0.90"]}/>
          <MBead sc="amber" warm id="bd-c3d4" name="rate-limit-tests" status="QUESTION"
            lines={<><div className="l">need a decision to proceed:</div><div className="l a">? mock redis or a real instance?</div><div className="l d">paused — awaiting you</div></>}
            foot={["work/rl/bd-c3d4","8m","$0.40"]}/>
          <MBead sc="blue" id="bd-merge" name="integration" status="RESOLVING" tag="Conflict-resolver"
            lines={<><div className="l d">context: bd-a1b2 ↔ bd-3e9c</div><div className="l a">⚠ both touched routes.ts</div><div className="l">› reconciling order<span className="cur"></span></div></>}
            foot={["work/rl/goal","3m","$0.30"]}/>
        </div>
      </div>
      <div className="m-convbar"><span className="nub"></span><span className="who">Captain</span><span className="ph">3 building · 1 in review…</span><span className="up">⌃</span></div>
    </div>
  );
}

/* ---------- Goal · Build (vertical graph) ---------- */
function MGoalGraph(){
  return (
    <div className="mscreen">
      <MGoalHead/>
      <MRail current={5}/>
      <div className="m-toolrow"><span className="m-seg"><b>Bento</b><b className="on">Graph</b></span><span className="m-sub">top → down</span></div>
      <div className="m-scroll">
        <div className="m-graph">
          <svg width="100%" height="100%" style={{position:'absolute',inset:0}} preserveAspectRatio="none">
            <path className="gedge" d="M 201 70 C 201 110 120 110 120 150" />
            <path className="gedge" d="M 201 70 C 201 110 282 110 282 150" />
            <path className="gedge" d="M 120 222 C 120 262 201 262 201 302" />
            <path className="gedge" d="M 282 222 C 282 262 201 262 201 302" />
          </svg>
          <div className="m-gnode green" style={{marginBottom:54}}><div className="gid">bd-a1b2</div><div className="gnm">limiter-middleware</div><div className="gst">Working</div></div>
          <div style={{display:'flex',gap:12,justifyContent:'center',marginBottom:54}}>
            <div className="m-gnode blue" style={{width:148,margin:0}}><div className="gid">bd-3e9c</div><div className="gnm">config-endpoint</div><div className="gst">Reviewing</div></div>
            <div className="m-gnode amber" style={{width:148,margin:0}}><div className="gid">bd-c3d4</div><div className="gnm">rate-limit-tests</div><div className="gst">Question</div></div>
          </div>
          <div className="m-gnode blue"><div className="gid">bd-merge</div><div className="gnm">integration</div><div className="gst">Conflict-resolver</div></div>
        </div>
      </div>
      <div className="m-convbar"><span className="nub"></span><span className="who">Captain</span><span className="ph">message…</span><span className="up">⌃</span></div>
    </div>
  );
}

/* ---------- Goal · Plan (co-planning — a key mobile approval) ---------- */
function MGoalPlan(){
  return (
    <div className="mscreen">
      <div className="m-top"><span className="m-back">{Ico.back}</span><div style={{minWidth:0}}><div className="m-ttl mono">feat/rate-limiting</div><div className="m-sub">Captain · Planning · board of 5</div></div></div>
      <MRail current={1}/>
      <div className="m-scroll">
        <div className="m-pad">
          <div className="m-sech" style={{margin:'0 0 8px'}}>Decisions · 1</div>
          <div className="m-decision">
            <div className="dh">⚑ Your call</div>
            <div className="dq">Window strategy: the board is split on fixed vs sliding window.</div>
            <div className="opts"><span className="opt">Fixed</span><span className="opt on">Sliding ✓</span></div>
          </div>
          <div className="m-sech" style={{margin:'4px 0 8px'}}>Proposed plan · plan.md</div>
          <div className="m-plandoc">
            <h1>Rate limiting for public API endpoints</h1>
            <div className="m-docmeta"><span>round 2</span><span>·</span><span>board of 5</span></div>
            <p>Redis-backed rate limiting on every public endpoint, runtime-configurable, with per-key overrides — without changing client contracts.</p>
            <h2>Approach</h2>
            <ul><li>Sliding-window token-bucket limiter as middleware</li><li>Limits read from config; hot-reloaded via an admin endpoint</li><li>Standard <code>X-RateLimit-*</code> + <code>Retry-After</code> headers</li></ul>
            <h2>Risks</h2>
            <ul><li>Redis latency on the hot path — local fallback</li><li>Clock skew across instances for the window</li></ul>
          </div>
        </div>
      </div>
      <div className="m-actions"><span className="m-btn">Send feedback</span><span className="m-btn prim">Approve plan →</span></div>
    </div>
  );
}

/* ---------- Session (engineer; Engineer|Reviewer swap, not split) ---------- */
function MSession(){
  return (
    <div className="mscreen">
      <div className="m-top"><span className="m-back">{Ico.back}</span><div style={{minWidth:0}}><div className="m-ttl mono">bd-c3d4 · rate-limit-tests</div><div className="m-sub" style={{color:'var(--amber)'}}>● Awaiting your answer</div></div></div>
      <div className="m-toolrow" style={{paddingBottom:10,borderBottom:'1px solid var(--stroke)'}}><span className="m-seg"><b className="on">Engineer</b><b>Reviewer</b></span><span className="m-pill">$0.40 · 90k</span></div>
      <div className="m-stream">
        <div className="d">$ pnpm test rate-limit</div>
        <div>writing integration tests for the refill window…</div>
        <div className="a">? mock redis or use a real instance?</div>
        <div className="d">— signalled question, paused —</div>
        <div className="took"><span className="tag">You · took over</span>use a real redis via testcontainers; mock only in unit tests</div>
        <div className="c">› resuming with testcontainers<span className="cur"></span></div>
      </div>
      <div className="m-composer">
        <div className="status">Agent is stopped — you're driving</div>
        <div className="box"><div className="inp">Message…</div><span className="m-cbtn send">Send</span></div>
      </div>
    </div>
  );
}

/* ---------- Conversation sheet (the dock, pulled up over a Goal) ---------- */
function MConversation(){
  return (
    <div className="mscreen" style={{position:'relative'}}>
      <MGoalHead/>
      <MRail current={5}/>
      <div className="m-scroll"><div className="m-pad" style={{opacity:.4}}><div className="m-bcard"><div className="m-bcard-h"><span className="dot green"></span><span className="bid">bd-a1b2</span><span className="bnm">limiter-middleware</span></div><div className="term" style={{margin:'0 12px 10px'}}><div className="l c">✓ token bucket refills</div></div></div></div></div>
      <div className="m-sheet-scrim"></div>
      <div className="m-sheet">
        <div className="m-sheet-h"><span className="nub"></span><span className="who">Captain</span><span className="x">✕</span></div>
        <div className="m-turns">
          <div className="m-turn live"><span className="role">Captain</span>3 beads building, 1 in review. Integrating bd-a1b2 ↔ bd-3e9c via the conflict-resolver.</div>
          <div className="m-turn you"><span className="role">You · took over</span>prioritise the tests bead, hold delivery until I review</div>
          <div className="m-turn live"><span className="role">Captain</span><span style={{color:'var(--acc2)'}}>✓</span> re-prioritised. bd-c3d4 moved ahead; delivery gated on your review.</div>
        </div>
        <div className="m-composer" style={{paddingBottom:18}}>
          <div className="status">Captain is live — message will be queued</div>
          <div className="box"><div className="inp">Message…</div><span className="m-cbtn queue">Queue</span></div>
        </div>
      </div>
    </div>
  );
}

/* ---------- Command palette (Search tab) ---------- */
function MPalette(){
  return (
    <div className="mscreen">
      <div className="m-search"><div className="m-searchbox"><span className="g">›</span><span className="q">rate<span className="cur"></span></span></div></div>
      <div className="m-scroll">
        <div className="m-pglabel">Jump to</div>
        <div className="m-presult"><span className="pl"><span className="dot green"></span><span className="nmx">rate-limiting</span></span><span className="pp">wrkbelt</span></div>
        <div className="m-presult"><span className="pl"><span className="dot amber"></span><span className="nmx">bd-c3d4 · rate-limit-tests</span></span><span className="pp">wrkbelt</span></div>
        <div className="m-pglabel">Chat with</div>
        <div className="m-presult"><span className="pl"><span className="dot green"></span><span className="nmx">Captain · rate-limiting</span></span><span className="pp">reach</span></div>
        <div className="m-pglabel">Act</div>
        <div className="m-presult"><span className="pl"><span className="dot amber"></span><span className="nmx">Answer top inbox item</span></span><span className="pp">bd-c3d4</span></div>
        <div className="m-presult"><span className="pl"><span className="dot red"></span><span className="nmx">Stop bd-c3d4</span></span><span className="pp">engineer</span></div>
      </div>
      <MTabBar active="search"/>
    </div>
  );
}

/* ---------- New goal (full-screen pushed) ---------- */
function MNewGoal(){
  return (
    <div className="mscreen">
      <div className="m-top"><span className="m-back">{Ico.back}</span><span className="m-ttl">New goal</span><span className="grow"></span><span className="m-sub">wrkbelt</span></div>
      <div className="m-scroll">
        <div className="m-pad">
          <div className="m-field">
            <div className="fl">Describe the goal</div>
            <div className="inp tall">Add rate limiting to all public API endpoints. Use Redis for the token bucket.<span className="cur"></span></div>
          </div>
          <div className="m-field">
            <div className="fl">Bring a plan or a direction <span className="fh">optional</span></div>
            <div className="inp">Paste a full plan, sketch a direction, or leave blank…</div>
            <div className="m-modehint"><span className="l">Board will</span><span className="m-seg" style={{fontSize:11}}><b>Draft</b><b>Extend</b><b className="on">Review</b></span></div>
          </div>
          <div className="m-field">
            <div className="row"><div className="fl" style={{marginBottom:0}}>Shape the plan with me</div><span className="m-toggle on"><i></i></span></div>
            <div className="fh" style={{marginTop:7}}>On → you join the board's loop before any engineer is dispatched. Off → runs autonomously (YOLO).</div>
          </div>
        </div>
      </div>
      <div className="m-actions"><span className="m-btn prim" style={{flex:1}}>Create goal →</span></div>
    </div>
  );
}

Object.assign(window,{MGoalBuild,MGoalGraph,MGoalPlan,MSession,MConversation,MPalette,MNewGoal});
